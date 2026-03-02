use skelex_core::{AppError, GraphNode, Storage};
use std::path::PathBuf;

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
    pub limit: usize,
}

pub struct QueryResult {
    pub query: String,
    pub nodes: Vec<GraphNode>,
}

pub fn execute(input: QueryInput) -> Result<QueryResult, AppError> {
    let storage = Storage::open(&input.database)?;

    let nodes = match input.mode {
        QueryMode::Search => storage.search(&input.query, input.limit)?,
        QueryMode::Centrality => storage.query_by_centrality(&input.query, input.limit)?,
        QueryMode::Dependencies => storage.query_dependencies(&input.query, input.limit)?,
        QueryMode::Dependents => storage.query_dependents(&input.query, input.limit)?,
    };

    Ok(QueryResult {
        query: input.query,
        nodes,
    })
}
