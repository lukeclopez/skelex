use skelex_core::AppError;
use skelex_mcp::McpServer;
use std::path::PathBuf;

pub struct McpInput {
    pub directory: PathBuf,
    pub stdio: bool,
    pub port: u16,
}

pub fn execute(input: McpInput) -> Result<(), AppError> {
    if input.stdio {
        let mut server = McpServer::new_workspace(&input.directory)?;
        server.run_stdio().map_err(|e| AppError::McpProtocol {
            message: e.to_string(),
        })?;
        Ok(())
    } else {
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(McpServer::run_http_workspace(input.directory, input.port))
            .map_err(|e| AppError::McpProtocol {
                message: e.to_string(),
            })?;
        Ok(())
    }
}
