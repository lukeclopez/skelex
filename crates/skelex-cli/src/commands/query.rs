use skelex_core::{AppError, GraphNode, Workspace};
use std::num::NonZeroUsize;
use std::path::PathBuf;
use tracing::{info, info_span};

#[derive(Clone, Debug)]
pub enum QueryMode {
    Search,
    Centrality,
    Dependencies,
    Dependents,
}

pub struct QueryInput {
    pub query: String,
    pub directory: PathBuf,
    pub mode: QueryMode,
    pub limit: NonZeroUsize,
    pub language: Option<String>,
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
        language = ?input.language,
    );
    let _guard = span.enter();

    let mut workspace = Workspace::open(&input.directory)?;
    let limit = input.limit.get();

    // If a specific language is requested, query only that
    if let Some(ref lang_name) = input.language {
        if !workspace.is_indexed(lang_name) {
            return Err(AppError::Validation {
                message: format!(
                    "Language '{}' not indexed. Indexed: {:?}",
                    lang_name,
                    workspace.indexed_languages()
                ),
            });
        }

        let storage = workspace.open_language_storage(lang_name)?;
        let nodes = match input.mode {
            QueryMode::Search => storage.search(&input.query, limit)?,
            QueryMode::Centrality => storage.query_by_centrality(&input.query, limit)?,
            QueryMode::Dependencies => storage.query_dependencies(&input.query, limit)?,
            QueryMode::Dependents => storage.query_dependents(&input.query, limit)?,
        };

        return Ok(QueryResult {
            query: input.query,
            nodes,
        });
    }

    // Query all indexed languages and merge results
    let mut all_nodes = Vec::new();
    for lang_name in workspace
        .indexed_languages()
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>()
    {
        if let Ok(storage) = workspace.open_language_storage(&lang_name) {
            let nodes = match input.mode {
                QueryMode::Search => storage.search(&input.query, limit),
                QueryMode::Centrality => storage.query_by_centrality(&input.query, limit),
                QueryMode::Dependencies => storage.query_dependencies(&input.query, limit),
                QueryMode::Dependents => storage.query_dependents(&input.query, limit),
            };

            if let Ok(mut nodes) = nodes {
                info!("Found {} results in {}", nodes.len(), lang_name);
                all_nodes.append(&mut nodes);
            }
        }
    }

    all_nodes.truncate(limit);

    Ok(QueryResult {
        query: input.query,
        nodes: all_nodes,
    })
}
