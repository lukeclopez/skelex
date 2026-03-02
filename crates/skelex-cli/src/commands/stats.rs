use skelex_core::{AppError, Stats, Workspace};
use std::path::PathBuf;

pub struct StatsInput {
    pub directory: PathBuf,
    pub language: Option<String>,
}

pub struct StatsResult {
    pub stats: Stats,
    pub language: Option<String>,
}

pub fn execute(input: StatsInput) -> Result<StatsResult, AppError> {
    let mut workspace = Workspace::open(&input.directory)?;

    // If a specific language is requested, show only that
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

        let stats = workspace.language_stats(lang_name)?;
        return Ok(StatsResult {
            stats,
            language: Some(lang_name.clone()),
        });
    }

    // Aggregate stats across all languages
    let workspace_stats = workspace.combined_stats()?;

    let combined = Stats {
        module_count: workspace_stats.total_modules(),
        function_count: workspace_stats.total_functions(),
        edge_count: workspace_stats.total_edges(),
        file_count: workspace_stats.total_files(),
        top_modules: workspace_stats
            .languages
            .values()
            .flat_map(|s| s.top_modules.clone())
            .take(10)
            .collect(),
    };

    Ok(StatsResult {
        stats: combined,
        language: None,
    })
}
