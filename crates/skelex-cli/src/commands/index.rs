use rayon::prelude::*;
use skelex_core::{collect_files_for_language, parse_file, AppError, DependencyGraph, Workspace};
use std::path::PathBuf;
use std::time::Instant;
use tracing::{info, info_span};

pub struct IndexInput {
    pub patterns: Vec<String>,
    pub directory: PathBuf,
    pub jobs: Option<usize>,
    pub language: Option<String>,
}

pub fn execute(input: IndexInput) -> Result<(), AppError> {
    let span = info_span!(
        "cmd.index",
        patterns = ?input.patterns,
        directory = %input.directory.display(),
        language = ?input.language,
    );
    let _guard = span.enter();

    let start = Instant::now();

    if let Some(j) = input.jobs {
        rayon::ThreadPoolBuilder::new()
            .num_threads(j)
            .build_global()?;
    }

    let mut workspace = Workspace::open(&input.directory)?;

    // Determine which languages to index
    let languages_to_index: Vec<String> = if let Some(ref lang_name) = input.language {
        if workspace.registry().get_by_name(lang_name).is_none() {
            return Err(AppError::Validation {
                message: format!(
                    "Unknown language '{}'. Supported: {}",
                    lang_name,
                    workspace.registry().language_names().join(", ")
                ),
            });
        }
        vec![lang_name.clone()]
    } else {
        workspace
            .registry()
            .language_names()
            .iter()
            .map(|s| s.to_string())
            .collect()
    };

    info!(
        "Indexing {} language(s): {}",
        languages_to_index.len(),
        languages_to_index.join(", ")
    );

    for lang_name in &languages_to_index {
        let lang = workspace.registry().get_by_name(lang_name).unwrap();
        let display_name = lang.display_name().to_string();

        info!("Indexing {} files...", display_name);

        let files = collect_files_for_language(&input.patterns, lang)?;

        if files.is_empty() {
            info!("No {} files found, skipping", display_name);
            continue;
        }

        info!("Found {} {} files", files.len(), display_name);

        let results: Vec<_> = files
            .par_iter()
            .filter_map(|path| match parse_file(path) {
                Ok(result) => Some(result),
                Err(e) => {
                    tracing::warn!("Failed to parse {}: {}", path.display(), e);
                    None
                }
            })
            .collect();

        info!(
            "Parsed {} {} files successfully",
            results.len(),
            display_name
        );

        let mut dep_graph = DependencyGraph::new();
        for result in &results {
            dep_graph.add_parse_result(result);
        }
        dep_graph.resolve_aliases();

        info!(
            "{}: {} nodes, {} edges",
            display_name,
            dep_graph.node_count(),
            dep_graph.edge_count()
        );

        workspace.save_language_graph(
            lang_name,
            &dep_graph,
            input.patterns.clone(),
            files.len(),
        )?;
    }

    let duration = start.elapsed();
    info!(
        "Indexing complete in {:.2}s. Data saved to {}",
        duration.as_secs_f64(),
        workspace.skelex_dir().display()
    );

    Ok(())
}
