use crate::mcp::protocol::*;
use crate::mcp::tools::ToolRegistry;
use crate::storage::Storage;
use anyhow::Result;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::sync::Arc;
use tracing::{debug, error, info};

pub struct McpServer {
    tools: ToolRegistry,
    initialized: bool,
}

impl McpServer {
    pub fn new(storage: Arc<Storage>) -> Self {
        Self {
            tools: ToolRegistry::new(storage),
            initialized: false,
        }
    }

    pub fn run_stdio(&mut self) -> Result<()> {
        info!("Starting MCP server in stdio mode");

        let stdin = std::io::stdin();
        let mut stdout = std::io::stdout();
        let reader = BufReader::new(stdin.lock());

        for line in reader.lines() {
            let line = match line {
                Ok(l) => l,
                Err(e) => {
                    error!("Failed to read line: {}", e);
                    continue;
                }
            };

            if line.trim().is_empty() {
                continue;
            }

            debug!("Received: {}", line);

            let response = self.handle_message(&line);

            if let Some(resp) = response {
                let resp_str = serde_json::to_string(&resp)?;
                debug!("Sending: {}", resp_str);
                writeln!(stdout, "{}", resp_str)?;
                stdout.flush()?;
            }
        }

        Ok(())
    }

    fn handle_message(&mut self, message: &str) -> Option<JsonRpcResponse> {
        let request: JsonRpcRequest = match serde_json::from_str(message) {
            Ok(req) => req,
            Err(e) => {
                return Some(JsonRpcResponse::error(
                    None,
                    error_codes::PARSE_ERROR,
                    format!("Parse error: {}", e),
                ));
            }
        };

        let id = request.id.clone();

        match request.method.as_str() {
            "initialize" => self.handle_initialize(id, request.params),
            "initialized" => {
                debug!("Client confirmed initialization");
                None
            }
            "tools/list" => self.handle_tools_list(id),
            "tools/call" => self.handle_tools_call(id, request.params),
            "ping" => Some(JsonRpcResponse::success(id, json!({}))),
            _ => Some(JsonRpcResponse::error(
                id,
                error_codes::METHOD_NOT_FOUND,
                format!("Method not found: {}", request.method),
            )),
        }
    }

    fn handle_initialize(
        &mut self,
        id: Option<Value>,
        params: Option<Value>,
    ) -> Option<JsonRpcResponse> {
        let _params: InitializeParams = match params {
            Some(p) => match serde_json::from_value(p) {
                Ok(params) => params,
                Err(e) => {
                    return Some(JsonRpcResponse::error(
                        id,
                        error_codes::INVALID_PARAMS,
                        format!("Invalid initialize params: {}", e),
                    ));
                }
            },
            None => {
                return Some(JsonRpcResponse::error(
                    id,
                    error_codes::INVALID_PARAMS,
                    "Missing initialize params",
                ));
            }
        };

        self.initialized = true;
        info!("MCP server initialized");

        let result = InitializeResult {
            protocol_version: MCP_PROTOCOL_VERSION.to_string(),
            capabilities: ServerCapabilities {
                tools: Some(ToolsCapability {
                    list_changed: false,
                }),
            },
            server_info: ServerInfo {
                name: "skelex".to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
            },
        };

        Some(JsonRpcResponse::success(
            id,
            serde_json::to_value(result).unwrap(),
        ))
    }

    fn handle_tools_list(&self, id: Option<Value>) -> Option<JsonRpcResponse> {
        let tools = self.tools.list_tools();
        let result = ToolsListResult { tools };

        Some(JsonRpcResponse::success(
            id,
            serde_json::to_value(result).unwrap(),
        ))
    }

    fn handle_tools_call(
        &self,
        id: Option<Value>,
        params: Option<Value>,
    ) -> Option<JsonRpcResponse> {
        let call_params: ToolCallParams = match params {
            Some(p) => match serde_json::from_value(p) {
                Ok(params) => params,
                Err(e) => {
                    return Some(JsonRpcResponse::error(
                        id,
                        error_codes::INVALID_PARAMS,
                        format!("Invalid tool call params: {}", e),
                    ));
                }
            },
            None => {
                return Some(JsonRpcResponse::error(
                    id,
                    error_codes::INVALID_PARAMS,
                    "Missing tool call params",
                ));
            }
        };

        debug!("Calling tool: {} with args: {:?}", call_params.name, call_params.arguments);
        let result = self.tools.call_tool(&call_params.name, call_params.arguments);

        Some(JsonRpcResponse::success(
            id,
            serde_json::to_value(result).unwrap(),
        ))
    }
}
