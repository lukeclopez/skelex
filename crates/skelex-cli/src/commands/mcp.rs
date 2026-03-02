use skelex_core::{Result, Storage};
use skelex_mcp::McpServer;
use std::path::PathBuf;
use std::sync::Arc;

pub fn execute(database: PathBuf, stdio: bool, port: u16) -> Result<()> {
    if stdio {
        let storage = Arc::new(Storage::open(&database)?);
        let mut server = McpServer::new(storage);
        server.run_stdio().map_err(|e| skelex_core::AppError::McpProtocol {
            message: e.to_string(),
        })?;
    } else {
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(McpServer::run_http(database, port))
            .map_err(|e| skelex_core::AppError::McpProtocol {
                message: e.to_string(),
            })?;
    }

    Ok(())
}
