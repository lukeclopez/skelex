use skelex_core::{AppError, GraphNode, Workspace};
use std::path::PathBuf;

pub struct CallersInput {
    pub function: String,
    pub directory: PathBuf,
    pub depth: usize,
    pub language: Option<String>,
}

pub struct CallersResult {
    pub function: String,
    pub levels: Vec<Vec<GraphNode>>,
}

pub fn execute(input: CallersInput) -> Result<CallersResult, AppError> {
    let mut workspace = Workspace::open(&input.directory)?;

    // If specific language requested, search only that
    if let Some(ref lang_name) = input.language {
        let storage = workspace.open_language_storage(lang_name)?;
        let levels = storage.find_callers(&input.function, input.depth)?;
        return Ok(CallersResult {
            function: input.function,
            levels,
        });
    }

    // Search all indexed languages
    let mut all_levels: Vec<Vec<GraphNode>> = vec![Vec::new(); input.depth];
    for lang_name in workspace
        .indexed_languages()
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>()
    {
        if let Ok(storage) = workspace.open_language_storage(&lang_name) {
            if let Ok(levels) = storage.find_callers(&input.function, input.depth) {
                for (i, level) in levels.into_iter().enumerate() {
                    if i < all_levels.len() {
                        all_levels[i].extend(level);
                    }
                }
            }
        }
    }

    Ok(CallersResult {
        function: input.function,
        levels: all_levels,
    })
}
