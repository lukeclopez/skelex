use skelex_core::{AppError, Stats, Storage};
use std::path::PathBuf;

pub struct StatsInput {
    pub database: PathBuf,
}

pub struct StatsResult {
    pub stats: Stats,
}

pub fn execute(input: StatsInput) -> Result<StatsResult, AppError> {
    let storage = Storage::open(&input.database)?;
    let stats = storage.get_stats()?;
    Ok(StatsResult { stats })
}
