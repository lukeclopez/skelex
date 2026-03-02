mod graph;
mod mcp;
mod parser;
mod skeleton;
mod storage;
mod viz;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;

#[derive(Parser)]
#[command(name = "skelex")]
#[command(author, version, about = "Elixir dependency graph analyzer", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Enable verbose logging
    #[arg(short, long, global = true)]
    verbose: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Index Elixir files and build dependency graph
    Index {
        /// Path(s) to index - supports glob patterns
        #[arg(required = true)]
        paths: Vec<String>,

        /// Output database file
        #[arg(short, long, default_value = "skelex.db")]
        output: PathBuf,

        /// Number of parallel workers (default: number of CPUs)
        #[arg(short = 'j', long)]
        jobs: Option<usize>,
    },

    /// Query the dependency graph
    Query {
        /// Search query (supports FTS5 syntax)
        query: String,

        /// Database file to query
        #[arg(short, long, default_value = "skelex.db")]
        database: PathBuf,

        /// Query mode
        #[arg(short, long, default_value = "search")]
        mode: QueryMode,

        /// Maximum number of results
        #[arg(short = 'n', long, default_value = "20")]
        limit: usize,
    },

    /// Visualize the dependency graph
    Viz {
        /// Database file to visualize
        #[arg(default_value = "skelex.db")]
        database: PathBuf,

        /// Output file (SVG format)
        #[arg(short, long, default_value = "graph.svg")]
        output: PathBuf,

        /// Filter to specific module pattern
        #[arg(short, long)]
        filter: Option<String>,

        /// Open the generated SVG in default viewer
        #[arg(long)]
        open: bool,

        /// Output format
        #[arg(short = 'F', long, default_value = "svg")]
        format: OutputFormat,
    },

    /// Show statistics about the indexed codebase
    Stats {
        /// Database file
        #[arg(default_value = "skelex.db")]
        database: PathBuf,
    },

    /// Find callers of a function
    Callers {
        /// Function to find callers for (e.g., "MyModule.function/2")
        function: String,

        /// Database file
        #[arg(short = 'D', long, default_value = "skelex.db")]
        database: PathBuf,

        /// Depth of caller chain to traverse
        #[arg(short = 'd', long, default_value = "1")]
        depth: usize,
    },

    /// Find callees of a function
    Callees {
        /// Function to find callees for (e.g., "MyModule.function/2")
        function: String,

        /// Database file
        #[arg(short = 'D', long, default_value = "skelex.db")]
        database: PathBuf,

        /// Depth of callee chain to traverse
        #[arg(short = 'd', long, default_value = "1")]
        depth: usize,
    },

    /// Start MCP server for AI agent integration
    Mcp {
        /// Database file to serve
        #[arg(short, long, default_value = "skelex.db")]
        database: PathBuf,

        /// Use stdio transport (for direct agent integration)
        #[arg(long)]
        stdio: bool,

        /// HTTP server port (default: 7821)
        #[arg(short, long, default_value = "7821")]
        port: u16,
    },

    /// Generate agent configuration files
    Setup {
        /// Output directory (defaults to current directory)
        #[arg(short, long, default_value = ".")]
        output: PathBuf,
    },
}

#[derive(Clone, Debug, Default, clap::ValueEnum)]
enum QueryMode {
    #[default]
    Search,
    Centrality,
    Dependencies,
    Dependents,
}

#[derive(Clone, Debug, Default, clap::ValueEnum)]
enum OutputFormat {
    #[default]
    Svg,
    Dot,
    Json,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    let level = if cli.verbose {
        Level::DEBUG
    } else {
        Level::INFO
    };

    let subscriber = FmtSubscriber::builder()
        .with_max_level(level)
        .with_target(false)
        .finish();
    tracing::subscriber::set_global_default(subscriber)?;

    match cli.command {
        Commands::Index {
            paths,
            output,
            jobs,
        } => {
            info!("Indexing files...");
            cmd_index(paths, output, jobs)?;
        }
        Commands::Query {
            query,
            database,
            mode,
            limit,
        } => {
            cmd_query(&query, database, mode, limit)?;
        }
        Commands::Viz {
            database,
            output,
            filter,
            open,
            format,
        } => {
            cmd_viz(database, output, filter, open, format)?;
        }
        Commands::Stats { database } => {
            cmd_stats(database)?;
        }
        Commands::Callers {
            function,
            database,
            depth,
        } => {
            cmd_callers(&function, database, depth)?;
        }
        Commands::Callees {
            function,
            database,
            depth,
        } => {
            cmd_callees(&function, database, depth)?;
        }
        Commands::Mcp { database, stdio, port } => {
            cmd_mcp(database, stdio, port)?;
        }
        Commands::Setup { output } => {
            cmd_setup(output)?;
        }
    }

    Ok(())
}

fn cmd_index(patterns: Vec<String>, output: PathBuf, jobs: Option<usize>) -> Result<()> {
    use rayon::prelude::*;
    use std::sync::Arc;
    use std::time::Instant;

    let start = Instant::now();

    if let Some(j) = jobs {
        rayon::ThreadPoolBuilder::new()
            .num_threads(j)
            .build_global()?;
    }

    let files = parser::collect_files(&patterns)?;
    info!("Found {} Elixir files", files.len());

    if files.is_empty() {
        anyhow::bail!("No Elixir files found matching the given patterns");
    }

    let results: Vec<_> = files
        .par_iter()
        .filter_map(|path| {
            match parser::parse_file(path) {
                Ok(result) => Some(result),
                Err(e) => {
                    tracing::warn!("Failed to parse {}: {}", path.display(), e);
                    None
                }
            }
        })
        .collect();

    info!("Parsed {} files successfully", results.len());

    let mut dep_graph = graph::DependencyGraph::new();
    for result in &results {
        dep_graph.add_parse_result(result);
    }

    dep_graph.resolve_aliases();

    info!(
        "Built graph with {} nodes and {} edges",
        dep_graph.node_count(),
        dep_graph.edge_count()
    );

    let storage = Arc::new(storage::Storage::new(&output)?);
    storage.save_graph(&dep_graph)?;

    let elapsed = start.elapsed();
    info!(
        "Indexing complete in {:.2}s. Database saved to {}",
        elapsed.as_secs_f64(),
        output.display()
    );

    Ok(())
}

fn cmd_query(query: &str, database: PathBuf, mode: QueryMode, limit: usize) -> Result<()> {
    let storage = storage::Storage::open(&database)?;

    let results = match mode {
        QueryMode::Search => storage.search(query, limit)?,
        QueryMode::Centrality => storage.query_by_centrality(query, limit)?,
        QueryMode::Dependencies => storage.query_dependencies(query, limit)?,
        QueryMode::Dependents => storage.query_dependents(query, limit)?,
    };

    if results.is_empty() {
        println!("No results found for '{}'", query);
        return Ok(());
    }

    println!("Results for '{}':\n", query);
    for (i, node) in results.iter().enumerate() {
        println!(
            "{}. {} ({}:{})",
            i + 1,
            node.signature(),
            node.file_path.as_deref().unwrap_or("unknown"),
            node.line.unwrap_or(0)
        );
    }

    Ok(())
}

fn cmd_viz(
    database: PathBuf,
    output: PathBuf,
    filter: Option<String>,
    open: bool,
    format: OutputFormat,
) -> Result<()> {
    let storage = storage::Storage::open(&database)?;
    let dep_graph = storage.load_graph()?;

    let content = match format {
        OutputFormat::Dot => viz::to_dot(&dep_graph, filter.as_deref())?,
        OutputFormat::Svg => viz::to_svg(&dep_graph, filter.as_deref())?,
        OutputFormat::Json => viz::to_json(&dep_graph, filter.as_deref())?,
    };

    std::fs::write(&output, &content)?;
    info!("Graph written to {}", output.display());

    if open {
        open::that(&output)?;
    }

    Ok(())
}

fn cmd_stats(database: PathBuf) -> Result<()> {
    let storage = storage::Storage::open(&database)?;
    let stats = storage.get_stats()?;

    println!("=== Skelex Statistics ===\n");
    println!("Modules:   {}", stats.module_count);
    println!("Functions: {}", stats.function_count);
    println!("Edges:     {}", stats.edge_count);
    println!("Files:     {}", stats.file_count);
    println!();

    if !stats.top_modules.is_empty() {
        println!("Top modules by connections:");
        for (i, (name, count)) in stats.top_modules.iter().enumerate() {
            println!("  {}. {} ({} connections)", i + 1, name, count);
        }
    }

    Ok(())
}

fn cmd_callers(function: &str, database: PathBuf, depth: usize) -> Result<()> {
    let storage = storage::Storage::open(&database)?;
    let callers = storage.find_callers(function, depth)?;

    if callers.is_empty() {
        println!("No callers found for '{}'", function);
        return Ok(());
    }

    println!("Callers of '{}':\n", function);
    for (level, nodes) in callers.iter().enumerate() {
        if !nodes.is_empty() {
            println!("Level {}:", level + 1);
            for node in nodes {
                println!(
                    "  - {} ({}:{})",
                    node.signature(),
                    node.file_path.as_deref().unwrap_or("unknown"),
                    node.line.unwrap_or(0)
                );
            }
        }
    }

    Ok(())
}

fn cmd_callees(function: &str, database: PathBuf, depth: usize) -> Result<()> {
    let storage = storage::Storage::open(&database)?;
    let callees = storage.find_callees(function, depth)?;

    if callees.is_empty() {
        println!("No callees found for '{}'", function);
        return Ok(());
    }

    println!("Callees of '{}':\n", function);
    for (level, nodes) in callees.iter().enumerate() {
        if !nodes.is_empty() {
            println!("Level {}:", level + 1);
            for node in nodes {
                println!(
                    "  - {} ({}:{})",
                    node.signature(),
                    node.file_path.as_deref().unwrap_or("unknown"),
                    node.line.unwrap_or(0)
                );
            }
        }
    }

    Ok(())
}

fn cmd_mcp(database: PathBuf, stdio: bool, port: u16) -> Result<()> {
    use std::sync::Arc;

    if stdio {
        let storage = Arc::new(storage::Storage::open(&database)?);
        let mut server = mcp::McpServer::new(storage);
        server.run_stdio()?;
    } else {
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(mcp::McpServer::run_http(database, port))?;
    }

    Ok(())
}

fn cmd_setup(output: PathBuf) -> Result<()> {
    use std::fs;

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
