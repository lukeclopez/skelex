use thiserror::Error;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("Parse error: {message}")]
    Parse {
        message: String,
        file: Option<String>,
        line: Option<usize>,
    },

    #[error("Storage error: {0}")]
    Storage(#[from] rusqlite::Error),

    #[error("Database not found: {path}")]
    DatabaseNotFound { path: String },

    #[error("No files found matching pattern: {pattern}")]
    NoFilesFound { pattern: String },

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Graph error: {message}")]
    Graph { message: String },

    #[error("MCP protocol error: {message}")]
    McpProtocol { message: String },

    #[error("Validation error: {message}")]
    Validation { message: String },

    #[error("Tree-sitter error: {0}")]
    TreeSitter(#[from] tree_sitter::LanguageError),

    #[error("Tree-sitter query error: {0}")]
    TreeSitterQuery(#[from] tree_sitter::QueryError),

    #[error("Glob pattern error: {0}")]
    GlobPattern(#[from] glob::PatternError),

    #[error("Glob error: {0}")]
    Glob(#[from] glob::GlobError),

    #[error("WalkDir error: {0}")]
    WalkDir(#[from] walkdir::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Thread pool build error: {0}")]
    ThreadPool(#[from] rayon::ThreadPoolBuildError),
}

pub type Result<T> = std::result::Result<T, AppError>;
