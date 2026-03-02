use skelex_core::{AppError, GraphNode, Storage};
use std::path::PathBuf;

pub struct CalleesInput {
    pub function: String,
    pub database: PathBuf,
    pub depth: usize,
}

pub struct CalleesResult {
    pub function: String,
    pub levels: Vec<Vec<GraphNode>>,
}

pub fn execute(input: CalleesInput) -> Result<CalleesResult, AppError> {
    let storage = Storage::open(&input.database)?;
    let levels = storage.find_callees(&input.function, input.depth)?;

    Ok(CalleesResult {
        function: input.function,
        levels,
    })
}
