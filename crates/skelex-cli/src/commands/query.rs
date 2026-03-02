use skelex_core::{AppError, GraphNode, Storage};
use std::num::NonZeroUsize;
use std::path::PathBuf;
use tracing::info_span;

#[derive(Clone, Debug)]
pub enum QueryMode {
    Search,
    Centrality,
    Dependencies,
    Dependents,
}

pub struct QueryInput {
    pub query: String,
    pub database: PathBuf,
    pub mode: QueryMode,
    pub limit: NonZeroUsize,
}

pub struct QueryResult {
    pub query: String,
    pub nodes: Vec<GraphNode>,
}

pub fn execute(input: QueryInput) -> Result<QueryResult, AppError> {
    let span = info_span!(
        "cmd.query",
        query = %input.query,
        mode = ?input.mode,
        limit = input.limit.get(),
        result_count = tracing::field::Empty,
    );
    let _guard = span.enter();

    let storage = Storage::open(&input.database)?;
    let limit = input.limit.get();

    let nodes = match input.mode {
        QueryMode::Search => storage.search(&input.query, limit)?,
        QueryMode::Centrality => storage.query_by_centrality(&input.query, limit)?,
        QueryMode::Dependencies => storage.query_dependencies(&input.query, limit)?,
        QueryMode::Dependents => storage.query_dependents(&input.query, limit)?,
    };

    tracing::Span::current().record("result_count", nodes.len());

    Ok(QueryResult {
        query: input.query,
        nodes,
    })
}
