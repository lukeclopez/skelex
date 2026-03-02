use skelex_core::{AppError, GraphNode, Storage};
use std::path::PathBuf;

pub struct CallersInput {
    pub function: String,
    pub database: PathBuf,
    pub depth: usize,
}

pub struct CallersResult {
    pub function: String,
    pub levels: Vec<Vec<GraphNode>>,
}

pub fn execute(input: CallersInput) -> Result<CallersResult, AppError> {
    let storage = Storage::open(&input.database)?;
    let levels = storage.find_callers(&input.function, input.depth)?;

    Ok(CallersResult {
        function: input.function,
        levels,
    })
}
