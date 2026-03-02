use crate::mcp::protocol::{Tool, ToolCallResult, ToolInputSchema};
use crate::storage::Storage;
use serde_json::{json, Value};
use std::sync::Arc;

pub struct ToolRegistry {
    storage: Arc<Storage>,
}

impl ToolRegistry {
    pub fn new(storage: Arc<Storage>) -> Self {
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
        ]
    }

    pub fn call_tool(&self, name: &str, arguments: Option<Value>) -> ToolCallResult {
        let args = arguments.unwrap_or(json!({}));
        
        match name {
            "search_code" => self.tool_search_code(&args),
            "index_status" => self.tool_index_status(),
            "find_callers" => self.tool_find_callers(&args),
            "find_callees" => self.tool_find_callees(&args),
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

        let limit = args
            .get("limit")
            .and_then(|v| v.as_u64())
            .unwrap_or(20) as usize;

        let results = match mode {
            "search" => self.storage.search(query, limit),
            "centrality" => self.storage.query_by_centrality(query, limit),
            "dependencies" => self.storage.query_dependencies(query, limit),
            "dependents" => self.storage.query_dependents(query, limit),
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
        match self.storage.get_stats() {
            Ok(stats) => {
                let mut output = String::from("=== Skelex Index Status ===\n\n");
                output.push_str(&format!("Modules:   {}\n", stats.module_count));
                output.push_str(&format!("Functions: {}\n", stats.function_count));
                output.push_str(&format!("Edges:     {}\n", stats.edge_count));
                output.push_str(&format!("Files:     {}\n", stats.file_count));

                if !stats.top_modules.is_empty() {
                    output.push_str("\nTop modules by connections:\n");
                    for (i, (name, count)) in stats.top_modules.iter().enumerate() {
                        output.push_str(&format!("  {}. {} ({} connections)\n", i + 1, name, count));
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

        let depth = args
            .get("depth")
            .and_then(|v| v.as_u64())
            .unwrap_or(3) as usize;

        match self.storage.find_callers(function, depth) {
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

        let depth = args
            .get("depth")
            .and_then(|v| v.as_u64())
            .unwrap_or(3) as usize;

        match self.storage.find_callees(function, depth) {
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
}
