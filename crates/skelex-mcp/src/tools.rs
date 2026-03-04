use crate::capsule::{CapsuleConfig, CapsuleGenerator};
use crate::protocol::{Tool, ToolCallResult, ToolInputSchema};
use serde_json::{json, Value};
use skelex_core::{generate_skeleton, DetailLevel, GraphNode, Storage};
use std::sync::{Arc, Mutex};

pub struct ToolRegistry {
    storage: Arc<Mutex<Storage>>,
}

impl ToolRegistry {
    pub fn new(storage: Arc<Mutex<Storage>>) -> Self {
        Self { storage }
    }

    pub fn list_tools(&self) -> Vec<Tool> {
        vec![
            Tool {
                name: "search_code".to_string(),
                description: "Full-text search across the Elixir codebase with optional centrality ranking. Use this to find modules, functions, or patterns.".to_string(),
                input_schema: ToolInputSchema {
                    schema_type: "object".to_string(),
                    properties: Some(json!({
                        "query": {
                            "type": "string",
                            "description": "Search query (supports FTS5 syntax: phrases, prefix*, OR, AND, NOT)"
                        },
                        "mode": {
                            "type": "string",
                            "enum": ["search", "centrality", "dependencies", "dependents"],
                            "default": "search",
                            "description": "Search mode: search (FTS5), centrality (most connected), dependencies (what it uses), dependents (what uses it)"
                        },
                        "limit": {
                            "type": "integer",
                            "default": 20,
                            "description": "Maximum number of results to return"
                        }
                    })),
                    required: Some(vec!["query".to_string()]),
                },
            },
            Tool {
                name: "index_status".to_string(),
                description: "Return current index statistics: module count, function count, edge count, file count, and top modules by connections.".to_string(),
                input_schema: ToolInputSchema {
                    schema_type: "object".to_string(),
                    properties: Some(json!({})),
                    required: None,
                },
            },
            Tool {
                name: "find_callers".to_string(),
                description: "Find all functions that call a given function. Use before refactoring to understand impact.".to_string(),
                input_schema: ToolInputSchema {
                    schema_type: "object".to_string(),
                    properties: Some(json!({
                        "function": {
                            "type": "string",
                            "description": "Function to find callers for (e.g., 'MyApp.Repo.get/2')"
                        },
                        "depth": {
                            "type": "integer",
                            "default": 3,
                            "description": "Depth of caller chain to traverse"
                        }
                    })),
                    required: Some(vec!["function".to_string()]),
                },
            },
            Tool {
                name: "find_callees".to_string(),
                description: "Find all functions that a given function calls. Use to understand dependencies.".to_string(),
                input_schema: ToolInputSchema {
                    schema_type: "object".to_string(),
                    properties: Some(json!({
                        "function": {
                            "type": "string",
                            "description": "Function to find callees for (e.g., 'MyApp.Controller.index/2')"
                        },
                        "depth": {
                            "type": "integer",
                            "default": 3,
                            "description": "Depth of callee chain to traverse"
                        }
                    })),
                    required: Some(vec!["function".to_string()]),
                },
            },
            Tool {
                name: "find_importers".to_string(),
                description: "Find all modules that use or import a given module. Use before refactoring macros or constants to understand impact.".to_string(),
                input_schema: ToolInputSchema {
                    schema_type: "object".to_string(),
                    properties: Some(json!({
                        "module": {
                            "type": "string",
                            "description": "Module to find importers for (e.g., 'MyApp.Constants')"
                        },
                        "depth": {
                            "type": "integer",
                            "default": 3,
                            "description": "Depth of importer chain to traverse"
                        }
                    })),
                    required: Some(vec!["module".to_string()]),
                },
            },
            Tool {
                name: "find_importees".to_string(),
                description: "Find all modules that a given module uses or imports.".to_string(),
                input_schema: ToolInputSchema {
                    schema_type: "object".to_string(),
                    properties: Some(json!({
                        "module": {
                            "type": "string",
                            "description": "Module to find importees for (e.g., 'MyApp.Controller')"
                        },
                        "depth": {
                            "type": "integer",
                            "default": 3,
                            "description": "Depth of importee chain to traverse"
                        }
                    })),
                    required: Some(vec!["module".to_string()]),
                },
            },
            Tool {
                name: "get_impact_graph".to_string(),
                description: "Show all code affected if a symbol changes. Use before refactoring to understand the blast radius of changes.".to_string(),
                input_schema: ToolInputSchema {
                    schema_type: "object".to_string(),
                    properties: Some(json!({
                        "symbol": {
                            "type": "string",
                            "description": "Fully qualified name (e.g., 'MyApp.Repo.get/2')"
                        },
                        "depth": {
                            "type": "integer",
                            "default": 5,
                            "description": "Maximum traversal depth"
                        },
                        "format": {
                            "type": "string",
                            "enum": ["list", "tree", "mermaid"],
                            "default": "tree",
                            "description": "Output format: list (flat), tree (indented hierarchy), mermaid (diagram)"
                        }
                    })),
                    required: Some(vec!["symbol".to_string()]),
                },
            },
            Tool {
                name: "get_skeleton".to_string(),
                description: "Return token-efficient skeletons of files (70-90% token reduction). Shows module structure, function signatures, and optionally docs/specs without implementation bodies.".to_string(),
                input_schema: ToolInputSchema {
                    schema_type: "object".to_string(),
                    properties: Some(json!({
                        "files": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "File paths to skeletonize"
                        },
                        "detail": {
                            "type": "string",
                            "enum": ["minimal", "standard", "detailed"],
                            "default": "standard",
                            "description": "Detail level: minimal (signatures only), standard (+docs/specs), detailed (+moduledoc/types)"
                        }
                    })),
                    required: Some(vec!["files".to_string()]),
                },
            },
            Tool {
                name: "get_context_capsule".to_string(),
                description: "Return the most relevant code for a task. Pivot files are returned in full, supporting files as token-efficient skeletons. Use this to get focused context for a coding task.".to_string(),
                input_schema: ToolInputSchema {
                    schema_type: "object".to_string(),
                    properties: Some(json!({
                        "query": {
                            "type": "string",
                            "description": "Natural-language task description (e.g., 'add rate limiting to authentication')"
                        },
                        "max_tokens": {
                            "type": "integer",
                            "default": 8000,
                            "description": "Token budget for the capsule"
                        },
                        "pivot_depth": {
                            "type": "integer",
                            "default": 2,
                            "description": "Graph traversal depth from pivot nodes"
                        },
                        "include_tests": {
                            "type": "boolean",
                            "default": false,
                            "description": "Include test files in results"
                        },
                        "skeleton_detail": {
                            "type": "string",
                            "enum": ["minimal", "standard", "detailed"],
                            "default": "standard",
                            "description": "Detail level for skeleton files"
                        },
                        "format": {
                            "type": "string",
                            "enum": ["text", "json"],
                            "default": "text",
                            "description": "Output format"
                        }
                    })),
                    required: Some(vec!["query".to_string()]),
                },
            },
        ]
    }

    pub fn call_tool(&self, name: &str, arguments: Option<Value>) -> ToolCallResult {
        let args = arguments.unwrap_or(json!({}));

        match name {
            "search_code" => self.tool_search_code(&args),
            "index_status" => self.tool_index_status(),
            "find_callers" => self.tool_find_callers(&args),
            "find_callees" => self.tool_find_callees(&args),
            "find_importers" => self.tool_find_importers(&args),
            "find_importees" => self.tool_find_importees(&args),
            "get_impact_graph" => self.tool_get_impact_graph(&args),
            "get_skeleton" => self.tool_get_skeleton(&args),
            "get_context_capsule" => self.tool_get_context_capsule(&args),
            _ => ToolCallResult::error(format!("Unknown tool: {}", name)),
        }
    }

    fn tool_search_code(&self, args: &Value) -> ToolCallResult {
        let query = match args.get("query").and_then(|v| v.as_str()) {
            Some(q) => q,
            None => return ToolCallResult::error("Missing required parameter: query"),
        };

        let mode = args
            .get("mode")
            .and_then(|v| v.as_str())
            .unwrap_or("search");

        let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(20) as usize;

        let results = match mode {
            "search" => self.storage.lock().unwrap().search(query, limit),
            "centrality" => self
                .storage
                .lock()
                .unwrap()
                .query_by_centrality(query, limit),
            "dependencies" => self
                .storage
                .lock()
                .unwrap()
                .query_dependencies(query, limit),
            "dependents" => self.storage.lock().unwrap().query_dependents(query, limit),
            _ => return ToolCallResult::error(format!("Invalid mode: {}", mode)),
        };

        match results {
            Ok(nodes) => {
                if nodes.is_empty() {
                    return ToolCallResult::text(format!("No results found for '{}'", query));
                }

                let mut output = format!("Found {} results for '{}':\n\n", nodes.len(), query);
                for (i, node) in nodes.iter().enumerate() {
                    output.push_str(&format!(
                        "{}. {} ({}:{})\n",
                        i + 1,
                        node.signature(),
                        node.file_path.as_deref().unwrap_or("unknown"),
                        node.line.unwrap_or(0)
                    ));
                }
                ToolCallResult::text(output)
            }
            Err(e) => ToolCallResult::error(format!("Search failed: {}", e)),
        }
    }

    fn tool_index_status(&self) -> ToolCallResult {
        match self.storage.lock().unwrap().get_stats() {
            Ok(stats) => {
                let mut output = String::from("=== Skelex Index Status ===\n\n");
                output.push_str(&format!("Modules:   {}\n", stats.module_count));
                output.push_str(&format!("Functions: {}\n", stats.function_count));
                output.push_str(&format!("Edges:     {}\n", stats.edge_count));
                output.push_str(&format!("Files:     {}\n", stats.file_count));

                if !stats.top_modules.is_empty() {
                    output.push_str("\nTop modules by connections:\n");
                    for (i, (name, count)) in stats.top_modules.iter().enumerate() {
                        output.push_str(&format!(
                            "  {}. {} ({} connections)\n",
                            i + 1,
                            name,
                            count
                        ));
                    }
                }

                ToolCallResult::text(output)
            }
            Err(e) => ToolCallResult::error(format!("Failed to get stats: {}", e)),
        }
    }

    fn tool_find_callers(&self, args: &Value) -> ToolCallResult {
        let function = match args.get("function").and_then(|v| v.as_str()) {
            Some(f) => f,
            None => return ToolCallResult::error("Missing required parameter: function"),
        };

        let depth = args.get("depth").and_then(|v| v.as_u64()).unwrap_or(3) as usize;

        match self.storage.lock().unwrap().find_callers(function, depth) {
            Ok(callers) => {
                if callers.iter().all(|level| level.is_empty()) {
                    return ToolCallResult::text(format!("No callers found for '{}'", function));
                }

                let mut output = format!("Callers of '{}':\n\n", function);
                for (level, nodes) in callers.iter().enumerate() {
                    if !nodes.is_empty() {
                        output.push_str(&format!("Level {}:\n", level + 1));
                        for node in nodes {
                            output.push_str(&format!(
                                "  - {} ({}:{})\n",
                                node.signature(),
                                node.file_path.as_deref().unwrap_or("unknown"),
                                node.line.unwrap_or(0)
                            ));
                        }
                    }
                }
                ToolCallResult::text(output)
            }
            Err(e) => ToolCallResult::error(format!("Failed to find callers: {}", e)),
        }
    }

    fn tool_find_callees(&self, args: &Value) -> ToolCallResult {
        let function = match args.get("function").and_then(|v| v.as_str()) {
            Some(f) => f,
            None => return ToolCallResult::error("Missing required parameter: function"),
        };

        let depth = args.get("depth").and_then(|v| v.as_u64()).unwrap_or(3) as usize;

        match self.storage.lock().unwrap().find_callees(function, depth) {
            Ok(callees) => {
                if callees.iter().all(|level| level.is_empty()) {
                    return ToolCallResult::text(format!("No callees found for '{}'", function));
                }

                let mut output = format!("Callees of '{}':\n\n", function);
                for (level, nodes) in callees.iter().enumerate() {
                    if !nodes.is_empty() {
                        output.push_str(&format!("Level {}:\n", level + 1));
                        for node in nodes {
                            output.push_str(&format!(
                                "  - {} ({}:{})\n",
                                node.signature(),
                                node.file_path.as_deref().unwrap_or("unknown"),
                                node.line.unwrap_or(0)
                            ));
                        }
                    }
                }
                ToolCallResult::text(output)
            }
            Err(e) => ToolCallResult::error(format!("Failed to find callees: {}", e)),
        }
    }

    fn tool_find_importers(&self, args: &Value) -> ToolCallResult {
        let module = match args.get("module").and_then(|v| v.as_str()) {
            Some(m) => m,
            None => return ToolCallResult::error("Missing required parameter: module"),
        };

        let depth = args.get("depth").and_then(|v| v.as_u64()).unwrap_or(3) as usize;

        match self.storage.lock().unwrap().find_importers(module, depth) {
            Ok(importers) => {
                if importers.iter().all(|level| level.is_empty()) {
                    return ToolCallResult::text(format!("No importers found for '{}'", module));
                }

                let mut output = format!("Importers of '{}':\n\n", module);
                for (level, nodes) in importers.iter().enumerate() {
                    if !nodes.is_empty() {
                        output.push_str(&format!("Level {}:\n", level + 1));
                        for node in nodes {
                            output.push_str(&format!(
                                "  - {} ({}:{})\n",
                                node.signature(),
                                node.file_path.as_deref().unwrap_or("unknown"),
                                node.line.unwrap_or(0)
                            ));
                        }
                    }
                }
                ToolCallResult::text(output)
            }
            Err(e) => ToolCallResult::error(format!("Failed to find importers: {}", e)),
        }
    }

    fn tool_find_importees(&self, args: &Value) -> ToolCallResult {
        let module = match args.get("module").and_then(|v| v.as_str()) {
            Some(m) => m,
            None => return ToolCallResult::error("Missing required parameter: module"),
        };

        let depth = args.get("depth").and_then(|v| v.as_u64()).unwrap_or(3) as usize;

        match self.storage.lock().unwrap().find_importees(module, depth) {
            Ok(importees) => {
                if importees.iter().all(|level| level.is_empty()) {
                    return ToolCallResult::text(format!("No importees found for '{}'", module));
                }

                let mut output = format!("Importees of '{}':\n\n", module);
                for (level, nodes) in importees.iter().enumerate() {
                    if !nodes.is_empty() {
                        output.push_str(&format!("Level {}:\n", level + 1));
                        for node in nodes {
                            output.push_str(&format!(
                                "  - {} ({}:{})\n",
                                node.signature(),
                                node.file_path.as_deref().unwrap_or("unknown"),
                                node.line.unwrap_or(0)
                            ));
                        }
                    }
                }
                ToolCallResult::text(output)
            }
            Err(e) => ToolCallResult::error(format!("Failed to find importees: {}", e)),
        }
    }

    fn tool_get_impact_graph(&self, args: &Value) -> ToolCallResult {
        let symbol = match args.get("symbol").and_then(|v| v.as_str()) {
            Some(s) => s,
            None => return ToolCallResult::error("Missing required parameter: symbol"),
        };

        let depth = args.get("depth").and_then(|v| v.as_u64()).unwrap_or(5) as usize;

        let format = args
            .get("format")
            .and_then(|v| v.as_str())
            .unwrap_or("tree");

        match self.storage.lock().unwrap().find_impacts(symbol, depth) {
            Ok(impacts) => {
                if impacts.iter().all(|level| level.is_empty()) {
                    return ToolCallResult::text(format!(
                        "No impact found for '{}'. This symbol has no callers or importers.",
                        symbol
                    ));
                }

                let total_affected: usize = impacts.iter().map(|l| l.len()).sum();
                let output = match format {
                    "list" => self.format_impact_list(symbol, &impacts, total_affected),
                    "mermaid" => self.format_impact_mermaid(symbol, &impacts),
                    _ => self.format_impact_tree(symbol, &impacts, total_affected),
                };

                ToolCallResult::text(output)
            }
            Err(e) => ToolCallResult::error(format!("Failed to get impact graph: {}", e)),
        }
    }

    fn format_impact_list(&self, symbol: &str, callers: &[Vec<GraphNode>], total: usize) -> String {
        let mut output = format!(
            "=== Impact Analysis for '{}' ===\nTotal affected: {} functions\n\n",
            symbol, total
        );

        for (level, nodes) in callers.iter().enumerate() {
            for node in nodes {
                output.push_str(&format!(
                    "[L{}] {} ({}:{})\n",
                    level + 1,
                    node.signature(),
                    node.file_path.as_deref().unwrap_or("unknown"),
                    node.line.unwrap_or(0)
                ));
            }
        }
        output
    }

    fn format_impact_tree(&self, symbol: &str, callers: &[Vec<GraphNode>], total: usize) -> String {
        let mut output = format!(
            "=== Impact Analysis for '{}' ===\nTotal affected: {} functions\n\n{}\n",
            symbol, total, symbol
        );

        for (level, nodes) in callers.iter().enumerate() {
            let indent = "  ".repeat(level + 1);
            let prefix = if level == 0 {
                "├── "
            } else {
                "└── "
            };
            for node in nodes {
                output.push_str(&format!(
                    "{}{}{}  ({}:{})\n",
                    indent,
                    prefix,
                    node.signature(),
                    node.file_path.as_deref().unwrap_or("?"),
                    node.line.unwrap_or(0)
                ));
            }
        }
        output
    }

    fn format_impact_mermaid(&self, symbol: &str, callers: &[Vec<GraphNode>]) -> String {
        let mut output = String::from("```mermaid\nflowchart BT\n");
        let symbol_id = symbol.replace(['.', '/'], "_");
        output.push_str(&format!("    {}[\"{}\"]\n", symbol_id, symbol));

        let mut seen = std::collections::HashSet::new();
        seen.insert(symbol.to_string());

        for nodes in callers.iter() {
            for node in nodes {
                let sig = node.signature();
                if seen.insert(sig.clone()) {
                    let node_id = sig.replace(['.', '/'], "_");
                    output.push_str(&format!("    {}[\"{}\"] --> {}\n", node_id, sig, symbol_id));
                }
            }
        }

        output.push_str("```\n");
        output
    }

    fn tool_get_skeleton(&self, args: &Value) -> ToolCallResult {
        let files = match args.get("files") {
            Some(Value::Array(arr)) => arr
                .iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect::<Vec<_>>(),
            _ => {
                return ToolCallResult::error("Missing required parameter: files (array of paths)")
            }
        };

        if files.is_empty() {
            return ToolCallResult::error("files array cannot be empty");
        }

        let detail = args
            .get("detail")
            .and_then(|v| v.as_str())
            .unwrap_or("standard");

        let detail_level = match detail {
            "minimal" => DetailLevel::Minimal,
            "detailed" => DetailLevel::Detailed,
            _ => DetailLevel::Standard,
        };

        let mut output = String::new();
        let mut total_original = 0usize;
        let mut total_skeleton = 0usize;

        for file_path in &files {
            match generate_skeleton(file_path, detail_level) {
                Ok(skeleton) => {
                    let original_size = std::fs::read_to_string(file_path)
                        .map(|s| s.split_whitespace().count())
                        .unwrap_or(0);
                    let skeleton_size = skeleton.split_whitespace().count();

                    total_original += original_size;
                    total_skeleton += skeleton_size;

                    output.push_str(&format!("// === {} ===\n", file_path));
                    output.push_str(&skeleton);
                    output.push_str("\n\n");
                }
                Err(e) => {
                    output.push_str(&format!("// === {} ===\n// Error: {}\n\n", file_path, e));
                }
            }
        }

        if total_original > 0 {
            let reduction =
                ((total_original - total_skeleton) as f64 / total_original as f64 * 100.0) as usize;
            output.insert_str(
                0,
                &format!(
                    "// Token reduction: ~{}% ({} -> {} tokens)\n\n",
                    reduction, total_original, total_skeleton
                ),
            );
        }

        ToolCallResult::text(output)
    }

    fn tool_get_context_capsule(&self, args: &Value) -> ToolCallResult {
        let query = match args.get("query").and_then(|v| v.as_str()) {
            Some(q) => q,
            None => return ToolCallResult::error("Missing required parameter: query"),
        };

        let max_tokens = args
            .get("max_tokens")
            .and_then(|v| v.as_u64())
            .unwrap_or(8000) as usize;

        let pivot_depth = args
            .get("pivot_depth")
            .and_then(|v| v.as_u64())
            .unwrap_or(2) as usize;

        let include_tests = args
            .get("include_tests")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let skeleton_detail = match args
            .get("skeleton_detail")
            .and_then(|v| v.as_str())
            .unwrap_or("standard")
        {
            "minimal" => DetailLevel::Minimal,
            "detailed" => DetailLevel::Detailed,
            _ => DetailLevel::Standard,
        };

        let format = args
            .get("format")
            .and_then(|v| v.as_str())
            .unwrap_or("text");

        let config = CapsuleConfig {
            max_tokens,
            pivot_depth,
            include_tests,
            skeleton_detail,
        };

        let generator = CapsuleGenerator::new(Arc::clone(&self.storage));

        match generator.generate(query, &config) {
            Ok(capsule) => {
                if capsule.pivots.is_empty() && capsule.supporting.is_empty() {
                    return ToolCallResult::text(format!(
                        "No relevant code found for '{}'. Try a different query or ensure the codebase is indexed.",
                        query
                    ));
                }

                let output = match format {
                    "json" => capsule.to_json().to_string(),
                    _ => capsule.to_text(),
                };

                ToolCallResult::text(output)
            }
            Err(e) => ToolCallResult::error(format!("Failed to generate context capsule: {}", e)),
        }
    }
}
