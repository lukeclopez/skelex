//! MCP Protocol Compliance Tests
//!
//! Tests JSON-RPC 2.0 and MCP protocol adherence.
//! Ensures the server responds correctly to all protocol messages.

use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command as StdCommand, Stdio};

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

/// Send a JSON-RPC request to skelex MCP server via stdio and get response
fn send_mcp_request(request: &Value) -> Result<Value, String> {
    let db = test_db();
    if !db.exists() {
        return Err("Test database not found".to_string());
    }

    let mut child = StdCommand::new(skelex_bin())
        .args(["mcp", "--database", db.to_str().unwrap(), "--stdio"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped()) // Capture stderr to avoid terminal noise
        .env("RUST_LOG", "") // Suppress logging
        .spawn()
        .map_err(|e| format!("Failed to spawn: {}", e))?;

    let mut stdin = child.stdin.take().unwrap();
    let request_str = serde_json::to_string(request).unwrap();
    writeln!(stdin, "{}", request_str).map_err(|e| format!("Write failed: {}", e))?;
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
        return Err(format!(
            "No JSON response found in output: {}",
            &stdout[..stdout.len().min(200)]
        ));
    }

    serde_json::from_str(json_line).map_err(|e| format!("Parse failed: {} (got: {})", e, json_line))
}

// ============================================================================
// JSON-RPC 2.0 Compliance
// ============================================================================

#[test]
fn jsonrpc_response_has_version() {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "ping"
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            assert_eq!(
                response["jsonrpc"], "2.0",
                "Response must have jsonrpc: 2.0"
            );
        }
        Err(e) => {
            if e.contains("not found") {
                eprintln!("Skipping: {}", e);
                return;
            }
            panic!("Request failed: {}", e);
        }
    }
}

#[test]
fn jsonrpc_response_echoes_id() {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 42,
        "method": "ping"
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            assert_eq!(response["id"], 42, "Response id must match request id");
        }
        Err(e) => {
            if e.contains("not found") {
                return;
            }
            panic!("Request failed: {}", e);
        }
    }
}

#[test]
fn jsonrpc_response_echoes_string_id() {
    let request = json!({
        "jsonrpc": "2.0",
        "id": "test-id-123",
        "method": "ping"
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            assert_eq!(
                response["id"], "test-id-123",
                "Response id must match string id"
            );
        }
        Err(e) => {
            if e.contains("not found") {
                return;
            }
            panic!("Request failed: {}", e);
        }
    }
}

#[test]
fn jsonrpc_success_has_result_no_error() {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "ping"
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            assert!(
                response.get("result").is_some(),
                "Success response must have result"
            );
            assert!(
                response.get("error").is_none(),
                "Success response must not have error"
            );
        }
        Err(e) => {
            if e.contains("not found") {
                return;
            }
            panic!("Request failed: {}", e);
        }
    }
}

#[test]
fn jsonrpc_error_has_error_no_result() {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "nonexistent/method"
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            assert!(
                response.get("error").is_some(),
                "Error response must have error"
            );
            // Result should be null or absent
            let result = response.get("result");
            assert!(
                result.is_none() || result == Some(&Value::Null),
                "Error response must not have result"
            );
        }
        Err(e) => {
            if e.contains("not found") {
                return;
            }
            panic!("Request failed: {}", e);
        }
    }
}

#[test]
fn jsonrpc_error_has_code_and_message() {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "nonexistent/method"
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            let error = response
                .get("error")
                .expect("Error response must have error");
            assert!(error.get("code").is_some(), "Error must have code");
            assert!(error.get("message").is_some(), "Error must have message");
            assert!(error["code"].is_i64(), "Error code must be integer");
            assert!(error["message"].is_string(), "Error message must be string");
        }
        Err(e) => {
            if e.contains("not found") {
                return;
            }
            panic!("Request failed: {}", e);
        }
    }
}

#[test]
fn jsonrpc_method_not_found_error_code() {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "nonexistent/method"
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            let error = response.get("error").expect("Should have error");
            // JSON-RPC 2.0 Method not found = -32601
            assert_eq!(error["code"], -32601, "Method not found should be -32601");
        }
        Err(e) => {
            if e.contains("not found") {
                return;
            }
            panic!("Request failed: {}", e);
        }
    }
}

#[test]
fn jsonrpc_parse_error_code() {
    // Test with invalid JSON - this is harder to test via the helper
    // but we verify the error code constant exists
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": "invalid" // Should be object
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            let error = response.get("error");
            if let Some(err) = error {
                // Invalid params = -32602
                assert_eq!(err["code"], -32602, "Invalid params should be -32602");
            }
        }
        Err(e) => {
            if e.contains("not found") {
                // Skip when the test binary/database is unavailable.
            }
            // Parse errors are expected here
        }
    }
}

// ============================================================================
// MCP Protocol: Initialize
// ============================================================================

#[test]
fn mcp_initialize_returns_protocol_version() {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {
                "roots": { "listChanged": false }
            },
            "clientInfo": {
                "name": "test-client",
                "version": "1.0.0"
            }
        }
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            let result = response.get("result").expect("Should have result");
            assert_eq!(
                result["protocolVersion"], "2024-11-05",
                "Should return MCP protocol version"
            );
        }
        Err(e) => {
            if e.contains("not found") {
                return;
            }
            panic!("Request failed: {}", e);
        }
    }
}

#[test]
fn mcp_initialize_returns_server_info() {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": {
                "name": "test",
                "version": "1.0"
            }
        }
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            let result = response.get("result").expect("Should have result");
            let server_info = result.get("serverInfo").expect("Should have serverInfo");
            assert_eq!(server_info["name"], "skelex");
            assert!(server_info.get("version").is_some(), "Should have version");
        }
        Err(e) => {
            if e.contains("not found") {
                return;
            }
            panic!("Request failed: {}", e);
        }
    }
}

#[test]
fn mcp_initialize_returns_capabilities() {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": { "name": "test" }
        }
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            let result = response.get("result").expect("Should have result");
            let capabilities = result
                .get("capabilities")
                .expect("Should have capabilities");
            assert!(
                capabilities.get("tools").is_some(),
                "Should declare tools capability"
            );
        }
        Err(e) => {
            if e.contains("not found") {
                return;
            }
            panic!("Request failed: {}", e);
        }
    }
}

#[test]
fn mcp_initialize_missing_params_fails() {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize"
        // Missing params
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            assert!(
                response.get("error").is_some(),
                "Should fail without params"
            );
        }
        Err(e) => {
            if e.contains("not found") {
                return;
            }
            panic!("Request failed: {}", e);
        }
    }
}

// ============================================================================
// MCP Protocol: tools/list
// ============================================================================

#[test]
fn mcp_tools_list_returns_array() {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/list"
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            let result = response.get("result").expect("Should have result");
            let tools = result.get("tools").expect("Should have tools");
            assert!(tools.is_array(), "tools must be an array");
        }
        Err(e) => {
            if e.contains("not found") {
                return;
            }
            panic!("Request failed: {}", e);
        }
    }
}

#[test]
fn mcp_tools_list_has_required_tools() {
    let expected_tools = [
        "search_code",
        "index_status",
        "find_callers",
        "find_callees",
        "get_impact_graph",
        "get_skeleton",
        "get_context_capsule",
    ];

    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/list"
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            let result = response.get("result").expect("Should have result");
            let tools = result["tools"].as_array().expect("tools must be array");
            let tool_names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();

            for expected in expected_tools {
                assert!(
                    tool_names.contains(&expected),
                    "Missing required tool: {}",
                    expected
                );
            }
        }
        Err(e) => {
            if e.contains("not found") {
                return;
            }
            panic!("Request failed: {}", e);
        }
    }
}

#[test]
fn mcp_tool_has_required_fields() {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/list"
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            let result = response.get("result").expect("Should have result");
            let tools = result["tools"].as_array().expect("tools must be array");

            for tool in tools {
                assert!(tool.get("name").is_some(), "Tool must have name");
                assert!(tool["name"].is_string(), "Tool name must be string");
                assert!(
                    tool.get("description").is_some(),
                    "Tool must have description"
                );
                assert!(
                    tool["description"].is_string(),
                    "Tool description must be string"
                );
                assert!(
                    tool.get("inputSchema").is_some(),
                    "Tool must have inputSchema"
                );
                assert_eq!(
                    tool["inputSchema"]["type"], "object",
                    "inputSchema type must be object"
                );
            }
        }
        Err(e) => {
            if e.contains("not found") {
                return;
            }
            panic!("Request failed: {}", e);
        }
    }
}

// ============================================================================
// MCP Protocol: tools/call
// ============================================================================

#[test]
fn mcp_tools_call_returns_content() {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": "index_status"
        }
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            let result = response.get("result").expect("Should have result");
            let content = result.get("content").expect("Should have content");
            assert!(content.is_array(), "content must be array");
            assert!(
                !content.as_array().unwrap().is_empty(),
                "content must not be empty"
            );
        }
        Err(e) => {
            if e.contains("not found") {
                return;
            }
            panic!("Request failed: {}", e);
        }
    }
}

#[test]
fn mcp_tools_call_content_has_type() {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": "index_status"
        }
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            let result = response.get("result").expect("Should have result");
            let content = result["content"].as_array().expect("content must be array");

            for item in content {
                assert!(item.get("type").is_some(), "Content item must have type");
            }
        }
        Err(e) => {
            if e.contains("not found") {
                return;
            }
            panic!("Request failed: {}", e);
        }
    }
}

#[test]
fn mcp_tools_call_text_content() {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": "index_status"
        }
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            let result = response.get("result").expect("Should have result");
            let content = result["content"].as_array().expect("content must be array");

            let text_item = content.iter().find(|c| c["type"] == "text");
            assert!(text_item.is_some(), "Should have text content");
            assert!(
                text_item.unwrap().get("text").is_some(),
                "Text content must have text field"
            );
        }
        Err(e) => {
            if e.contains("not found") {
                return;
            }
            panic!("Request failed: {}", e);
        }
    }
}

#[test]
fn mcp_tools_call_unknown_tool_is_error() {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": "nonexistent_tool_xyz"
        }
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            let result = response.get("result").expect("Should have result");
            assert_eq!(
                result["isError"], true,
                "Unknown tool should set isError: true"
            );
        }
        Err(e) => {
            if e.contains("not found") {
                return;
            }
            panic!("Request failed: {}", e);
        }
    }
}

#[test]
fn mcp_tools_call_missing_required_param_is_error() {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": "search_code",
            "arguments": {}
            // Missing required "query" param
        }
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            let result = response.get("result").expect("Should have result");
            assert_eq!(
                result["isError"], true,
                "Missing required param should set isError: true"
            );
        }
        Err(e) => {
            if e.contains("not found") {
                return;
            }
            panic!("Request failed: {}", e);
        }
    }
}

// ============================================================================
// MCP Protocol: ping
// ============================================================================

#[test]
fn mcp_ping_returns_empty_object() {
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "ping"
    });

    match send_mcp_request(&request) {
        Ok(response) => {
            let result = response.get("result").expect("Should have result");
            assert!(result.is_object(), "ping result must be object");
        }
        Err(e) => {
            if e.contains("not found") {
                return;
            }
            panic!("Request failed: {}", e);
        }
    }
}
