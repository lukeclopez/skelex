use skelex_core::{AppError, Storage};
use skelex_mcp::McpServer;
use std::path::PathBuf;
use std::sync::Arc;

pub struct McpInput {
    pub database: PathBuf,
    pub stdio: bool,
    pub port: u16,
}

pub fn execute(input: McpInput) -> Result<(), AppError> {
    if input.stdio {
        let storage = Arc::new(Storage::open(&input.database)?);
        let mut server = McpServer::new(storage);
        server.run_stdio().map_err(|e| AppError::McpProtocol {
            message: e.to_string(),
        })?;
        Ok(())
    } else {
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(McpServer::run_http(input.database, input.port))
            .map_err(|e| AppError::McpProtocol {
                message: e.to_string(),
            })?;
        Ok(())
    }
}
