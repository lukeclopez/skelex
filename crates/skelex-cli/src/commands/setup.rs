use skelex_core::Result;
use std::fs;
use std::path::PathBuf;
use tracing::info;

pub fn execute(output: PathBuf) -> Result<()> {
    info!("Generating agent configuration files...");

    // Windsurf config
    let windsurf_dir = output.join(".windsurf");
    fs::create_dir_all(&windsurf_dir)?;
    let windsurf_config = serde_json::json!({
        "mcpServers": {
            "skelex": {
                "command": "skelex",
                "args": ["mcp", "--stdio"],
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

    // Cursor config
    let cursor_dir = output.join(".cursor");
    fs::create_dir_all(&cursor_dir)?;
    let cursor_config = serde_json::json!({
        "mcpServers": {
            "skelex": {
                "command": "skelex",
                "args": ["mcp", "--stdio"]
            }
        }
    });
    fs::write(
        cursor_dir.join("mcp.json"),
        serde_json::to_string_pretty(&cursor_config)?,
    )?;
    info!("Created .cursor/mcp.json");

    // Claude config
    let claude_dir = output.join(".claude");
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

    println!("\n✅ Agent configuration files generated:");
    println!("   - .windsurf/mcp.json");
    println!("   - .cursor/mcp.json");
    println!("   - .claude/CLAUDE.md");
    println!("\nRestart your IDE to enable Skelex MCP tools.");

    Ok(())
}
