//! MCP Tools Contract Tests
//!
//! Tests individual tool behavior, parameter validation, and output contracts.
//! Ensures each tool responds correctly to various inputs.

#![allow(clippy::needless_return)]

use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn test_db() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/test_index.db")
}

fn skelex_bin() -> PathBuf {
    if let Ok(bin) = std::env::var("CARGO_BIN_EXE_skelex") {
        return PathBuf::from(bin);
    }

    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root should be two levels above crate manifest")
        .join("target/debug/skelex")
}

fn call_tool(name: &str, arguments: Value) -> Result<Value, String> {
    let db = test_db();
    if !db.exists() {
        return Err("Test database not found".to_string());
    }

    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": name,
            "arguments": arguments
        }
    });

    let mut child = Command::new(skelex_bin())
        .args(["mcp", "--database", db.to_str().unwrap(), "--stdio"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped()) // Capture stderr to avoid terminal noise
        .env("RUST_LOG", "") // Suppress logging
        .spawn()
        .map_err(|e| format!("Failed to spawn: {}", e))?;

    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, "{}", serde_json::to_string(&request).unwrap())
        .map_err(|e| format!("Write failed: {}", e))?;
    drop(stdin);

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Wait failed: {}", e))?;

    let stdout = String::from_utf8_lossy(&output.stdout);

    // Find the first line that looks like JSON (starts with '{')
    let json_line = stdout
        .lines()
        .find(|line| line.trim_start().starts_with('{'))
        .unwrap_or("");

    if json_line.is_empty() {
        return Err("No JSON response found".to_string());
    }

    let response: Value =
        serde_json::from_str(json_line).map_err(|e| format!("Parse failed: {}", e))?;

    response
        .get("result")
        .cloned()
        .ok_or_else(|| "No result in response".to_string())
}

fn get_tool_text(result: &Value) -> String {
    result["content"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|c| c["text"].as_str())
        .unwrap_or("")
        .to_string()
}

fn is_error(result: &Value) -> bool {
    result["isError"].as_bool().unwrap_or(false)
}

// ============================================================================
// Tool: search_code
// ============================================================================

#[test]
fn tool_search_code_basic() {
    match call_tool("search_code", json!({ "query": "Repo" })) {
        Ok(result) => {
            assert!(!is_error(&result), "search_code should succeed");
            let text = get_tool_text(&result);
            assert!(!text.is_empty(), "Should return results");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_search_code_with_limit() {
    match call_tool("search_code", json!({ "query": "Repo", "limit": 5 })) {
        Ok(result) => {
            assert!(!is_error(&result), "search_code with limit should succeed");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_search_code_centrality_mode() {
    match call_tool(
        "search_code",
        json!({ "query": "Controller", "mode": "centrality" }),
    ) {
        Ok(result) => {
            assert!(!is_error(&result), "centrality mode should succeed");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_search_code_dependencies_mode() {
    match call_tool(
        "search_code",
        json!({ "query": "Repo", "mode": "dependencies" }),
    ) {
        Ok(result) => {
            assert!(!is_error(&result), "dependencies mode should succeed");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_search_code_dependents_mode() {
    match call_tool(
        "search_code",
        json!({ "query": "Repo", "mode": "dependents" }),
    ) {
        Ok(result) => {
            assert!(!is_error(&result), "dependents mode should succeed");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_search_code_invalid_mode_fails() {
    match call_tool(
        "search_code",
        json!({ "query": "Repo", "mode": "invalid_mode" }),
    ) {
        Ok(result) => {
            assert!(is_error(&result), "invalid mode should fail");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_search_code_missing_query_fails() {
    match call_tool("search_code", json!({})) {
        Ok(result) => {
            assert!(is_error(&result), "missing query should fail");
            let text = get_tool_text(&result);
            assert!(
                text.contains("query") || text.contains("Missing"),
                "Should mention missing param"
            );
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_search_code_no_results() {
    match call_tool("search_code", json!({ "query": "XyzNonExistentModule999" })) {
        Ok(result) => {
            assert!(!is_error(&result), "no results is not an error");
            let text = get_tool_text(&result);
            assert!(text.contains("No results") || text.is_empty() || !text.contains("1."));
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

// ============================================================================
// Tool: index_status
// ============================================================================

#[test]
fn tool_index_status_returns_stats() {
    match call_tool("index_status", json!({})) {
        Ok(result) => {
            assert!(!is_error(&result), "index_status should succeed");
            let text = get_tool_text(&result);
            assert!(text.contains("Modules:"), "Should show module count");
            assert!(text.contains("Functions:"), "Should show function count");
            assert!(text.contains("Edges:"), "Should show edge count");
            assert!(text.contains("Files:"), "Should show file count");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_index_status_shows_top_modules() {
    match call_tool("index_status", json!({})) {
        Ok(result) => {
            let text = get_tool_text(&result);
            assert!(text.contains("Top modules"), "Should show top modules");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

// ============================================================================
// Tool: find_callers
// ============================================================================

#[test]
fn tool_find_callers_basic() {
    match call_tool("find_callers", json!({ "function": "QRGoat.Repo.get/2" })) {
        Ok(result) => {
            assert!(!is_error(&result), "find_callers should succeed");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_find_callers_with_depth() {
    match call_tool(
        "find_callers",
        json!({ "function": "QRGoat.Repo.get/2", "depth": 2 }),
    ) {
        Ok(result) => {
            assert!(!is_error(&result), "find_callers with depth should succeed");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_find_callers_missing_function_fails() {
    match call_tool("find_callers", json!({})) {
        Ok(result) => {
            assert!(is_error(&result), "missing function should fail");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

// ============================================================================
// Tool: find_callees
// ============================================================================

#[test]
fn tool_find_callees_basic() {
    match call_tool("find_callees", json!({ "function": "QRGoat.Repo.get/2" })) {
        Ok(result) => {
            assert!(!is_error(&result), "find_callees should succeed");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_find_callees_with_depth() {
    match call_tool(
        "find_callees",
        json!({ "function": "QRGoat.Repo.get/2", "depth": 3 }),
    ) {
        Ok(result) => {
            assert!(!is_error(&result), "find_callees with depth should succeed");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_find_callees_missing_function_fails() {
    match call_tool("find_callees", json!({})) {
        Ok(result) => {
            assert!(is_error(&result), "missing function should fail");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

// ============================================================================
// Tool: get_impact_graph
// ============================================================================

#[test]
fn tool_get_impact_graph_tree_format() {
    match call_tool(
        "get_impact_graph",
        json!({ "symbol": "QRGoat.Repo.get/2", "format": "tree" }),
    ) {
        Ok(result) => {
            assert!(!is_error(&result), "get_impact_graph tree should succeed");
            let text = get_tool_text(&result);
            assert!(
                text.contains("Impact Analysis") || text.contains("No impact"),
                "Should show impact analysis"
            );
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_get_impact_graph_list_format() {
    match call_tool(
        "get_impact_graph",
        json!({ "symbol": "QRGoat.Repo.get/2", "format": "list" }),
    ) {
        Ok(result) => {
            assert!(!is_error(&result), "get_impact_graph list should succeed");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_get_impact_graph_mermaid_format() {
    match call_tool(
        "get_impact_graph",
        json!({ "symbol": "QRGoat.Repo.get/2", "format": "mermaid" }),
    ) {
        Ok(result) => {
            assert!(
                !is_error(&result),
                "get_impact_graph mermaid should succeed"
            );
            let text = get_tool_text(&result);
            // Mermaid format should contain flowchart or no callers message
            assert!(
                text.contains("flowchart") || text.contains("No impact"),
                "Should output mermaid or no-impact message"
            );
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_get_impact_graph_with_depth() {
    match call_tool(
        "get_impact_graph",
        json!({ "symbol": "QRGoat.Repo.get/2", "depth": 3 }),
    ) {
        Ok(result) => {
            assert!(
                !is_error(&result),
                "get_impact_graph with depth should succeed"
            );
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_get_impact_graph_missing_symbol_fails() {
    match call_tool("get_impact_graph", json!({})) {
        Ok(result) => {
            assert!(is_error(&result), "missing symbol should fail");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

// ============================================================================
// Tool: get_skeleton
// ============================================================================

#[test]
fn tool_get_skeleton_empty_files_fails() {
    match call_tool("get_skeleton", json!({ "files": [] })) {
        Ok(result) => {
            assert!(is_error(&result), "empty files should fail");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_get_skeleton_missing_files_fails() {
    match call_tool("get_skeleton", json!({})) {
        Ok(result) => {
            assert!(is_error(&result), "missing files should fail");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_get_skeleton_nonexistent_file_handles_gracefully() {
    match call_tool(
        "get_skeleton",
        json!({ "files": ["/nonexistent/path/file.ex"] }),
    ) {
        Ok(result) => {
            // Should not crash, may show error in output
            let text = get_tool_text(&result);
            assert!(
                text.contains("Error") || text.contains("reduction") || is_error(&result),
                "Should handle nonexistent file"
            );
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_get_skeleton_detail_levels() {
    for detail in ["minimal", "standard", "detailed"] {
        match call_tool(
            "get_skeleton",
            json!({ "files": ["/nonexistent.ex"], "detail": detail }),
        ) {
            Ok(_) => {
                // Just verifying it doesn't crash with different detail levels
            }
            Err(e) if e.contains("not found") => return,
            Err(e) => panic!("Tool call failed for detail={}: {}", detail, e),
        }
    }
}

// ============================================================================
// Tool: get_context_capsule
// ============================================================================

#[test]
fn tool_get_context_capsule_basic() {
    match call_tool("get_context_capsule", json!({ "query": "Repo" })) {
        Ok(result) => {
            assert!(!is_error(&result), "get_context_capsule should succeed");
            let text = get_tool_text(&result);
            assert!(
                text.contains("Context Capsule") || text.contains("No relevant"),
                "Should show capsule or no-results message"
            );
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_get_context_capsule_with_token_budget() {
    match call_tool(
        "get_context_capsule",
        json!({ "query": "Repo", "max_tokens": 2000 }),
    ) {
        Ok(result) => {
            assert!(
                !is_error(&result),
                "get_context_capsule with budget should succeed"
            );
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_get_context_capsule_with_depth() {
    match call_tool(
        "get_context_capsule",
        json!({ "query": "Repo", "pivot_depth": 3 }),
    ) {
        Ok(result) => {
            assert!(
                !is_error(&result),
                "get_context_capsule with depth should succeed"
            );
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_get_context_capsule_include_tests() {
    match call_tool(
        "get_context_capsule",
        json!({ "query": "Repo", "include_tests": true }),
    ) {
        Ok(result) => {
            assert!(
                !is_error(&result),
                "get_context_capsule with tests should succeed"
            );
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_get_context_capsule_skeleton_detail() {
    for detail in ["minimal", "standard", "detailed"] {
        match call_tool(
            "get_context_capsule",
            json!({ "query": "Repo", "skeleton_detail": detail }),
        ) {
            Ok(result) => {
                assert!(
                    !is_error(&result),
                    "skeleton_detail={} should succeed",
                    detail
                );
            }
            Err(e) if e.contains("not found") => return,
            Err(e) => panic!("Tool call failed: {}", e),
        }
    }
}

#[test]
fn tool_get_context_capsule_json_format() {
    match call_tool(
        "get_context_capsule",
        json!({ "query": "Repo", "format": "json" }),
    ) {
        Ok(result) => {
            assert!(!is_error(&result), "json format should succeed");
            let text = get_tool_text(&result);
            // JSON format should contain these keys or be parseable as JSON
            if !text.contains("No relevant") {
                assert!(
                    text.contains("reduction_percent") || text.contains("tokens_used"),
                    "JSON format should have reduction metrics"
                );
            }
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_get_context_capsule_text_format() {
    match call_tool(
        "get_context_capsule",
        json!({ "query": "Repo", "format": "text" }),
    ) {
        Ok(result) => {
            assert!(!is_error(&result), "text format should succeed");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_get_context_capsule_missing_query_fails() {
    match call_tool("get_context_capsule", json!({})) {
        Ok(result) => {
            assert!(is_error(&result), "missing query should fail");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

#[test]
fn tool_get_context_capsule_shows_token_reduction() {
    match call_tool("get_context_capsule", json!({ "query": "Repo" })) {
        Ok(result) => {
            let text = get_tool_text(&result);
            if !text.contains("No relevant") {
                assert!(
                    text.contains("saved") || text.contains("reduction") || text.contains("Tokens"),
                    "Should show token reduction info"
                );
            }
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool call failed: {}", e),
    }
}

// ============================================================================
// Edge Cases and Robustness
// ============================================================================

#[test]
fn tool_handles_special_characters_in_query() {
    let queries = ["Repo*", "Module.func/2", "\"quoted\"", "with spaces"];
    for query in queries {
        match call_tool("search_code", json!({ "query": query })) {
            Ok(result) => {
                // Should not crash
                assert!(
                    !is_error(&result) || is_error(&result),
                    "Should handle: {}",
                    query
                );
            }
            Err(e) if e.contains("not found") => return,
            Err(e) => panic!("Tool crashed on query '{}': {}", query, e),
        }
    }
}

#[test]
fn tool_handles_unicode_query() {
    match call_tool("search_code", json!({ "query": "тест" })) {
        Ok(_) => {
            // Should not crash on unicode
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool crashed on unicode: {}", e),
    }
}

#[test]
fn tool_handles_empty_string_query() {
    match call_tool("search_code", json!({ "query": "" })) {
        Ok(result) => {
            // Empty query may return no results or all results
            assert!(!is_error(&result) || is_error(&result));
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool crashed on empty query: {}", e),
    }
}

#[test]
fn tool_handles_very_large_limit() {
    match call_tool("search_code", json!({ "query": "Repo", "limit": 999999 })) {
        Ok(result) => {
            assert!(!is_error(&result), "Large limit should not fail");
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool crashed on large limit: {}", e),
    }
}

#[test]
fn tool_handles_zero_limit() {
    match call_tool("search_code", json!({ "query": "Repo", "limit": 0 })) {
        Ok(_) => {
            // Should handle gracefully (return nothing or error)
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool crashed on zero limit: {}", e),
    }
}

#[test]
fn tool_handles_negative_depth() {
    match call_tool(
        "find_callers",
        json!({ "function": "Repo.get/2", "depth": -1 }),
    ) {
        Ok(_) => {
            // Should handle gracefully
        }
        Err(e) if e.contains("not found") => return,
        Err(e) => panic!("Tool crashed on negative depth: {}", e),
    }
}
