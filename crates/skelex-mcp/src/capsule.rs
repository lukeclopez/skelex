use skelex_core::{generate_skeleton, DetailLevel, GraphNode, Result, Storage};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub struct CapsuleConfig {
    pub max_tokens: usize,
    pub pivot_depth: usize,
    pub include_tests: bool,
    pub skeleton_detail: DetailLevel,
}

impl Default for CapsuleConfig {
    fn default() -> Self {
        Self {
            max_tokens: 8000,
            pivot_depth: 2,
            include_tests: false,
            skeleton_detail: DetailLevel::Standard,
        }
    }
}

#[derive(Debug)]
pub struct PivotFile {
    pub path: String,
    pub module: String,
    pub content: String,
    pub reason: String,
    pub tokens: usize,
}

#[derive(Debug)]
pub struct SupportingFile {
    pub path: String,
    pub module: String,
    pub skeleton: String,
    pub detail: String,
    pub tokens: usize,
}

#[derive(Debug)]
pub struct ContextCapsule {
    pub query: String,
    pub tokens_used: usize,
    pub tokens_saved: usize,
    pub reduction_percent: usize,
    pub pivots: Vec<PivotFile>,
    pub supporting: Vec<SupportingFile>,
}

pub struct CapsuleGenerator {
    storage: Arc<Mutex<Storage>>,
}

impl CapsuleGenerator {
    pub fn new(storage: Arc<Mutex<Storage>>) -> Self {
        Self { storage }
    }

    pub fn generate(&self, query: &str, config: &CapsuleConfig) -> Result<ContextCapsule> {
        // Step 1: Find pivot nodes using FTS5 search + centrality ranking
        let pivot_nodes = self.select_pivot_nodes(query, config)?;

        // Step 2: Find supporting nodes via BFS traversal
        let supporting_nodes = self.select_supporting_nodes(&pivot_nodes, config)?;

        // Step 3: Allocate token budget
        // Budget: 60% pivots, 30% supporting, 10% metadata
        let pivot_budget = (config.max_tokens as f64 * 0.60) as usize;
        let supporting_budget = (config.max_tokens as f64 * 0.30) as usize;

        // Step 4: Build pivot files (full content)
        let (pivots, pivot_tokens, pivot_original) =
            self.build_pivot_files(&pivot_nodes, pivot_budget, query)?;

        // Step 5: Build supporting files (skeletons)
        let (supporting, supporting_tokens, supporting_original) =
            self.build_supporting_files(&supporting_nodes, &pivots, supporting_budget, config)?;

        let tokens_used = pivot_tokens + supporting_tokens;
        let tokens_original = pivot_original + supporting_original;
        let tokens_saved = tokens_original.saturating_sub(tokens_used);
        let reduction_percent = if tokens_original > 0 {
            (tokens_saved as f64 / tokens_original as f64 * 100.0) as usize
        } else {
            0
        };

        Ok(ContextCapsule {
            query: query.to_string(),
            tokens_used,
            tokens_saved,
            reduction_percent,
            pivots,
            supporting,
        })
    }

    fn select_pivot_nodes(&self, query: &str, config: &CapsuleConfig) -> Result<Vec<GraphNode>> {
        // Get FTS5 search results
        let search_results = self.storage.lock().unwrap().search(query, 50)?;

        // Get centrality-ranked results
        let centrality_results = self
            .storage
            .lock()
            .unwrap()
            .query_by_centrality(query, 50)?;

        // Combine and score: 0.6 * relevance + 0.4 * centrality
        let mut scored: HashMap<String, (GraphNode, f64)> = HashMap::new();

        // Score by search relevance (position in results)
        for (i, node) in search_results.iter().enumerate() {
            let relevance_score = 1.0 - (i as f64 / 50.0);
            scored.insert(node.id.to_string(), (node.clone(), relevance_score * 0.6));
        }

        // Add centrality score
        for (i, node) in centrality_results.iter().enumerate() {
            let centrality_score = 1.0 - (i as f64 / 50.0);
            scored
                .entry(node.id.to_string())
                .and_modify(|(_, score)| *score += centrality_score * 0.4)
                .or_insert((node.clone(), centrality_score * 0.4));
        }

        // Sort by combined score and filter
        let mut sorted: Vec<_> = scored.into_values().collect();
        sorted.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        // Filter out test files if not included
        let pivots: Vec<GraphNode> = sorted
            .into_iter()
            .filter(|(node, _)| {
                if !config.include_tests {
                    if let Some(ref path) = node.file_path {
                        if path.contains("/test/") || path.ends_with("_test.exs") {
                            return false;
                        }
                    }
                }
                true
            })
            .take(10) // Max 10 pivot nodes
            .map(|(node, _)| node)
            .collect();

        Ok(pivots)
    }

    fn select_supporting_nodes(
        &self,
        pivot_nodes: &[GraphNode],
        config: &CapsuleConfig,
    ) -> Result<Vec<GraphNode>> {
        let mut supporting = Vec::new();
        let mut seen: HashSet<String> = pivot_nodes.iter().map(|n| n.id.to_string()).collect();

        // BFS from each pivot node
        for pivot in pivot_nodes {
            // Get both callers and callees
            let function_sig = pivot.signature();

            if let Ok(callers) = self
                .storage
                .lock()
                .unwrap()
                .find_callers(&function_sig, config.pivot_depth)
            {
                for level in callers {
                    for node in level {
                        if seen.insert(node.id.to_string()) {
                            // Filter test files if not included
                            if !config.include_tests {
                                if let Some(ref path) = node.file_path {
                                    if path.contains("/test/") || path.ends_with("_test.exs") {
                                        continue;
                                    }
                                }
                            }
                            supporting.push(node);
                        }
                    }
                }
            }

            if let Ok(callees) = self
                .storage
                .lock()
                .unwrap()
                .find_callees(&function_sig, config.pivot_depth)
            {
                for level in callees {
                    for node in level {
                        if seen.insert(node.id.to_string()) {
                            if !config.include_tests {
                                if let Some(ref path) = node.file_path {
                                    if path.contains("/test/") || path.ends_with("_test.exs") {
                                        continue;
                                    }
                                }
                            }
                            supporting.push(node);
                        }
                    }
                }
            }
        }

        // Limit supporting nodes
        supporting.truncate(50);
        Ok(supporting)
    }

    fn build_pivot_files(
        &self,
        nodes: &[GraphNode],
        budget: usize,
        query: &str,
    ) -> Result<(Vec<PivotFile>, usize, usize)> {
        let mut pivots = Vec::new();
        let mut total_tokens = 0usize;
        let mut total_original = 0usize;

        // Group nodes by file
        let mut files: HashMap<String, Vec<&GraphNode>> = HashMap::new();
        for node in nodes {
            if let Some(ref path) = node.file_path {
                files.entry(path.clone()).or_default().push(node);
            }
        }

        for (path, file_nodes) in files {
            if total_tokens >= budget {
                break;
            }

            let content = match std::fs::read_to_string(&path) {
                Ok(c) => c,
                Err(_) => continue,
            };

            let tokens = estimate_tokens(&content);
            total_original += tokens;

            // Only include if within budget
            if total_tokens + tokens <= budget {
                let module = file_nodes
                    .first()
                    .map(|n| n.module.clone())
                    .unwrap_or_default();

                let reason = format!("Match for '{}' ({} functions)", query, file_nodes.len());

                pivots.push(PivotFile {
                    path: path.clone(),
                    module,
                    content,
                    reason,
                    tokens,
                });

                total_tokens += tokens;
            }
        }

        Ok((pivots, total_tokens, total_original))
    }

    fn build_supporting_files(
        &self,
        nodes: &[GraphNode],
        pivot_files: &[PivotFile],
        budget: usize,
        config: &CapsuleConfig,
    ) -> Result<(Vec<SupportingFile>, usize, usize)> {
        let mut supporting = Vec::new();
        let mut total_tokens = 0usize;
        let mut total_original = 0usize;

        // Files already in pivots
        let pivot_paths: HashSet<_> = pivot_files.iter().map(|p| &p.path).collect();

        // Group nodes by file
        let mut files: HashMap<String, Vec<&GraphNode>> = HashMap::new();
        for node in nodes {
            if let Some(ref path) = node.file_path {
                if !pivot_paths.contains(path) {
                    files.entry(path.clone()).or_default().push(node);
                }
            }
        }

        for (path, file_nodes) in files {
            if total_tokens >= budget {
                break;
            }

            // Read original for token comparison
            let original_content = match std::fs::read_to_string(&path) {
                Ok(c) => c,
                Err(_) => continue,
            };
            let original_tokens = estimate_tokens(&original_content);
            total_original += original_tokens;

            // Generate skeleton
            let skeleton = match generate_skeleton(&path, config.skeleton_detail) {
                Ok(s) => s,
                Err(_) => continue,
            };

            let tokens = estimate_tokens(&skeleton);

            if total_tokens + tokens <= budget {
                let module = file_nodes
                    .first()
                    .map(|n| n.module.clone())
                    .unwrap_or_default();

                let detail = match config.skeleton_detail {
                    DetailLevel::Minimal => "minimal",
                    DetailLevel::Standard => "standard",
                    DetailLevel::Detailed => "detailed",
                };

                supporting.push(SupportingFile {
                    path: path.clone(),
                    module,
                    skeleton,
                    detail: detail.to_string(),
                    tokens,
                });

                total_tokens += tokens;
            }
        }

        Ok((supporting, total_tokens, total_original))
    }
}

/// Estimate token count using whitespace-split approximation
/// More accurate than character count, less accurate than tiktoken
pub fn estimate_tokens(text: &str) -> usize {
    // Rough approximation: ~4 characters per token on average
    // But also count whitespace-separated words
    let word_count = text.split_whitespace().count();
    let char_estimate = text.len() / 4;

    // Use the larger of the two estimates
    word_count.max(char_estimate)
}

impl ContextCapsule {
    pub fn to_text(&self) -> String {
        let mut output = String::new();

        output.push_str(&format!("=== Context Capsule for '{}' ===\n", self.query));
        output.push_str(&format!(
            "Tokens: {} used, {} saved ({}% reduction)\n\n",
            self.tokens_used, self.tokens_saved, self.reduction_percent
        ));

        if !self.pivots.is_empty() {
            output.push_str("## Pivot Files (full content)\n\n");
            for pivot in &self.pivots {
                output.push_str(&format!("### {} ({} tokens)\n", pivot.path, pivot.tokens));
                output.push_str(&format!("// Reason: {}\n", pivot.reason));
                output.push_str(&pivot.content);
                output.push_str("\n\n");
            }
        }

        if !self.supporting.is_empty() {
            output.push_str("## Supporting Files (skeletons)\n\n");
            for file in &self.supporting {
                output.push_str(&format!(
                    "### {} ({} tokens, {} detail)\n",
                    file.path, file.tokens, file.detail
                ));
                output.push_str(&file.skeleton);
                output.push_str("\n\n");
            }
        }

        output
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "query": self.query,
            "tokens_used": self.tokens_used,
            "tokens_saved": self.tokens_saved,
            "reduction_percent": self.reduction_percent,
            "pivots": self.pivots.iter().map(|p| {
                serde_json::json!({
                    "path": p.path,
                    "module": p.module,
                    "content": p.content,
                    "reason": p.reason,
                    "tokens": p.tokens
                })
            }).collect::<Vec<_>>(),
            "supporting": self.supporting.iter().map(|s| {
                serde_json::json!({
                    "path": s.path,
                    "module": s.module,
                    "skeleton": s.skeleton,
                    "detail": s.detail,
                    "tokens": s.tokens
                })
            }).collect::<Vec<_>>()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_estimate_tokens() {
        let text = "defmodule MyApp.Accounts do\n  def get_user(id) do\n    Repo.get(User, id)\n  end\nend";
        let tokens = estimate_tokens(text);
        assert!(tokens > 0);
        assert!(tokens < text.len()); // Should be less than character count
    }

    #[test]
    fn test_capsule_config_default() {
        let config = CapsuleConfig::default();
        assert_eq!(config.max_tokens, 8000);
        assert_eq!(config.pivot_depth, 2);
        assert!(!config.include_tests);
    }
}
