use skelex_core::AppError;
use std::fs;
use std::path::PathBuf;
use tracing::info;

pub struct SetupInput {
    pub output: PathBuf,
}

pub struct SetupResult {
    pub files_created: Vec<String>,
}

pub fn execute(input: SetupInput) -> Result<SetupResult, AppError> {
    info!("Generating agent configuration files...");

    let mut files_created = Vec::new();

    let abs_path = fs::canonicalize(&input.output)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| input.output.to_string_lossy().into_owned());

    // Windsurf config
    let windsurf_dir = input.output.join(".windsurf");
    fs::create_dir_all(&windsurf_dir)?;
    let windsurf_config = serde_json::json!({
        "mcpServers": {
            "skelex": {
                "command": "skelex",
                "args": ["mcp", "--stdio", "-C", &abs_path],
                "alwaysAllow": [
                    "get_context_capsule",
                    "get_impact_graph",
                    "get_skeleton",
                    "search_code",
                    "find_callers",
                    "find_callees",
                    "index_status"
                ]
            }
        }
    });
    fs::write(
        windsurf_dir.join("mcp.json"),
        serde_json::to_string_pretty(&windsurf_config)?,
    )?;
    info!("Created .windsurf/mcp.json");
    files_created.push(".windsurf/mcp.json".to_string());

    // Cursor config
    let cursor_dir = input.output.join(".cursor");
    fs::create_dir_all(&cursor_dir)?;
    let cursor_config = serde_json::json!({
        "mcpServers": {
            "skelex": {
                "command": "skelex",
                "args": ["mcp", "--stdio", "-C", &abs_path]
            }
        }
    });
    fs::write(
        cursor_dir.join("mcp.json"),
        serde_json::to_string_pretty(&cursor_config)?,
    )?;
    info!("Created .cursor/mcp.json");
    files_created.push(".cursor/mcp.json".to_string());

    // Claude config
    let claude_dir = input.output.join(".claude");
    fs::create_dir_all(&claude_dir)?;
    let claude_md = r#"# Skelex MCP Integration

This project uses Skelex for Elixir dependency graph analysis.

## Available Tools

- `get_context_capsule` - Get smart context for a task (pivot files + skeletons)
- `get_impact_graph` - Show blast radius before refactoring
- `get_skeleton` - Token-efficient file skeletons (70-96% reduction)
- `search_code` - Full-text search with centrality ranking
- `find_callers` / `find_callees` - Trace function call chains
- `index_status` - Codebase statistics

## Usage Tips

1. Before making changes, use `get_impact_graph` to understand affected code
2. Use `get_context_capsule` to get focused context for your task
3. Use `get_skeleton` for token-efficient file views
"#;
    fs::write(claude_dir.join("CLAUDE.md"), claude_md)?;
    info!("Created .claude/CLAUDE.md");
    files_created.push(".claude/CLAUDE.md".to_string());

    Ok(SetupResult { files_created })
}
