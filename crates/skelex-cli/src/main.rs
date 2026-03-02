mod commands;
mod viz;

use clap::{Parser, Subcommand};
use skelex_core::AppError;
use std::num::NonZeroUsize;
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
        mode: CliQueryMode,

        /// Maximum number of results (must be > 0)
        #[arg(short = 'n', long, default_value = "20")]
        limit: NonZeroUsize,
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
enum CliQueryMode {
    #[default]
    Search,
    Centrality,
    Dependencies,
    Dependents,
}

#[derive(Clone, Debug, Default, clap::ValueEnum)]
pub enum OutputFormat {
    #[default]
    Svg,
    Dot,
    Json,
}

fn setup_tracing(verbose: bool) -> Result<(), AppError> {
    let level = if verbose { Level::DEBUG } else { Level::INFO };

    let subscriber = FmtSubscriber::builder()
        .with_max_level(level)
        .with_target(false)
        .finish();

    tracing::subscriber::set_global_default(subscriber).map_err(|e| AppError::Validation {
        message: e.to_string(),
    })
}

fn main() -> Result<(), AppError> {
    let cli = Cli::parse();
    setup_tracing(cli.verbose)?;

    match cli.command {
        Commands::Index {
            paths,
            output,
            jobs,
        } => {
            info!("Indexing files...");
            let input = commands::index::IndexInput {
                patterns: paths,
                output,
                jobs,
            };
            commands::index::execute(input)?;
        }

        Commands::Query {
            query,
            database,
            mode,
            limit,
        } => {
            let mode = match mode {
                CliQueryMode::Search => commands::query::QueryMode::Search,
                CliQueryMode::Centrality => commands::query::QueryMode::Centrality,
                CliQueryMode::Dependencies => commands::query::QueryMode::Dependencies,
                CliQueryMode::Dependents => commands::query::QueryMode::Dependents,
            };
            let input = commands::query::QueryInput {
                query,
                database,
                mode,
                limit,
            };
            let result = commands::query::execute(input)?;
            print_query_result(&result);
        }

        Commands::Viz {
            database,
            output,
            filter,
            open,
            format,
        } => {
            let input = commands::viz::VizInput {
                database,
                output,
                filter,
                open,
                format,
            };
            commands::viz::execute(input)?;
        }

        Commands::Stats { database } => {
            let input = commands::stats::StatsInput { database };
            let result = commands::stats::execute(input)?;
            print_stats(&result.stats);
        }

        Commands::Callers {
            function,
            database,
            depth,
        } => {
            let input = commands::callers::CallersInput {
                function,
                database,
                depth,
            };
            let result = commands::callers::execute(input)?;
            print_caller_callee_result(&result.function, &result.levels, "Callers");
        }

        Commands::Callees {
            function,
            database,
            depth,
        } => {
            let input = commands::callees::CalleesInput {
                function,
                database,
                depth,
            };
            let result = commands::callees::execute(input)?;
            print_caller_callee_result(&result.function, &result.levels, "Callees");
        }

        Commands::Mcp {
            database,
            stdio,
            port,
        } => {
            let input = commands::mcp::McpInput {
                database,
                stdio,
                port,
            };
            commands::mcp::execute(input)?;
        }

        Commands::Setup { output } => {
            let input = commands::setup::SetupInput { output };
            let result = commands::setup::execute(input)?;
            print_setup_result(&result);
        }
    }

    Ok(())
}

fn print_stats(stats: &skelex_core::Stats) {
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
}

fn print_query_result(result: &commands::query::QueryResult) {
    if result.nodes.is_empty() {
        println!("No results found for '{}'", result.query);
        return;
    }

    println!("Results for '{}':\n", result.query);
    for (i, node) in result.nodes.iter().enumerate() {
        println!(
            "{}. {} ({}:{})",
            i + 1,
            node.signature(),
            node.file_path.as_deref().unwrap_or("unknown"),
            node.line.unwrap_or(0)
        );
    }
}

fn print_caller_callee_result(function: &str, levels: &[Vec<skelex_core::GraphNode>], label: &str) {
    if levels.is_empty() || levels.iter().all(|l| l.is_empty()) {
        println!("No {} found for '{}'", label.to_lowercase(), function);
        return;
    }

    println!("{} of '{}':\n", label, function);
    for (level, nodes) in levels.iter().enumerate() {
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
}

fn print_setup_result(result: &commands::setup::SetupResult) {
    println!("\n✅ Agent configuration files generated:");
    for file in &result.files_created {
        println!("   - {}", file);
    }
    println!("\nRestart your IDE to enable Skelex MCP tools.");
}
