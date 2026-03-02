use crate::protocol::*;
use crate::tools::ToolRegistry;
use axum::{
    extract::State,
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use serde_json::{json, Value};
use skelex_core::{Storage, Workspace};
use std::io::{BufRead, BufReader, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tower_http::cors::{Any, CorsLayer};
use tracing::{debug, error, info};

pub struct McpServer {
    tools: ToolRegistry,
    initialized: bool,
}

#[derive(Clone)]
struct HttpState {
    workspace_dir: PathBuf,
}

impl McpServer {
    pub fn new(storage: Arc<Mutex<Storage>>) -> Self {
        Self {
            tools: ToolRegistry::new(storage),
            initialized: false,
        }
    }

    /// Create a new MCP server from a workspace directory with auto-indexing
    pub fn new_workspace(workspace_dir: &Path) -> Result<Self, skelex_core::AppError> {
        let mut workspace = Workspace::open(workspace_dir)?;

        // Auto-index if needed
        let indexed_count = workspace.auto_index()?;
        if indexed_count > 0 {
            tracing::info!(
                "Auto-indexed {} language(s) before starting MCP server",
                indexed_count
            );
        }

        // Get the first indexed language's storage, or return error if none indexed
        let languages = workspace.indexed_languages();
        if languages.is_empty() {
            return Err(skelex_core::AppError::Validation {
                message: "No languages indexed and no supported source files found. Ensure your project contains supported source files (e.g., *.rs, *.ex).".to_string(),
            });
        }

        // Use the first language's storage for now
        // TODO: Support multi-language queries in MCP
        let storage = Arc::new(Mutex::new(
            workspace.open_language_storage_owned(languages[0])?,
        ));

        Ok(Self {
            tools: ToolRegistry::new(storage),
            initialized: false,
        })
    }

    pub async fn run_http_workspace(
        workspace_dir: PathBuf,
        port: u16,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        info!("Starting MCP server on http://{}", addr);

        let state = HttpState { workspace_dir };

        let cors = CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any);

        let app = Router::new()
            .route("/mcp", post(handle_mcp_request))
            .route("/health", get(handle_health))
            .layer(cors)
            .with_state(state);

        let listener = tokio::net::TcpListener::bind(addr).await?;
        info!("MCP server listening on http://{}", addr);

        axum::serve(listener, app).await?;
        Ok(())
    }

    pub fn run_stdio(&mut self) -> Result<(), Box<dyn std::error::Error>> {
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

        debug!(
            "Calling tool: {} with args: {:?}",
            call_params.name, call_params.arguments
        );
        let result = self
            .tools
            .call_tool(&call_params.name, call_params.arguments);

        Some(JsonRpcResponse::success(
            id,
            serde_json::to_value(result).unwrap(),
        ))
    }
}

async fn handle_mcp_request(
    State(state): State<HttpState>,
    Json(request): Json<JsonRpcRequest>,
) -> (StatusCode, Json<JsonRpcResponse>) {
    let workspace_dir = state.workspace_dir.clone();

    // Use spawn_blocking to handle database operations
    let result = tokio::task::spawn_blocking(move || {
        let mut server = match McpServer::new_workspace(&workspace_dir) {
            Ok(s) => s,
            Err(e) => {
                return JsonRpcResponse::error(
                    request.id.clone(),
                    error_codes::INTERNAL_ERROR,
                    format!("Workspace error: {}", e),
                );
            }
        };

        let message = serde_json::to_string(&request).unwrap_or_default();

        server
            .handle_message(&message)
            .unwrap_or_else(|| JsonRpcResponse::success(None, json!({})))
    })
    .await;

    match result {
        Ok(response) => (StatusCode::OK, Json(response)),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(JsonRpcResponse::error(
                None,
                error_codes::INTERNAL_ERROR,
                format!("Server error: {}", e),
            )),
        ),
    }
}

async fn handle_health() -> (StatusCode, &'static str) {
    (StatusCode::OK, "OK")
}
