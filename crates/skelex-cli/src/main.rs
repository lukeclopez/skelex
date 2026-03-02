mod commands;
mod context;
mod viz;

use clap::{Parser, Subcommand};
use skelex_core::Result;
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
pub enum OutputFormat {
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
    tracing::subscriber::set_global_default(subscriber)
        .map_err(|e| skelex_core::AppError::Validation { message: e.to_string() })?;

    match cli.command {
        Commands::Index {
            paths,
            output,
            jobs,
        } => {
            info!("Indexing files...");
            commands::index::execute(paths, output, jobs)?;
        }
        Commands::Query {
            query,
            database,
            mode,
            limit,
        } => {
            let mode_str = match mode {
                QueryMode::Search => "search",
                QueryMode::Centrality => "centrality",
                QueryMode::Dependencies => "dependencies",
                QueryMode::Dependents => "dependents",
            };
            commands::query::execute(&query, database, mode_str, limit)?;
        }
        Commands::Viz {
            database,
            output,
            filter,
            open,
            format,
        } => {
            commands::viz::execute(database, output, filter, open, format)?;
        }
        Commands::Stats { database } => {
            commands::stats::execute(database)?;
        }
        Commands::Callers {
            function,
            database,
            depth,
        } => {
            commands::callers::execute(&function, database, depth)?;
        }
        Commands::Callees {
            function,
            database,
            depth,
        } => {
            commands::callees::execute(&function, database, depth)?;
        }
        Commands::Mcp { database, stdio, port } => {
            commands::mcp::execute(database, stdio, port)?;
        }
        Commands::Setup { output } => {
            commands::setup::execute(output)?;
        }
    }

    Ok(())
}
