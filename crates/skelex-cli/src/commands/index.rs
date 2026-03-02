use rayon::prelude::*;
use skelex_core::{collect_files, parse_file, AppError, DependencyGraph, Storage};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tracing::info;

pub struct IndexInput {
    pub patterns: Vec<String>,
    pub output: PathBuf,
    pub jobs: Option<usize>,
}

pub struct IndexResult {
    pub files_found: usize,
    pub files_parsed: usize,
    pub node_count: usize,
    pub edge_count: usize,
    pub duration: Duration,
    pub output_path: PathBuf,
}

pub fn execute(input: IndexInput) -> Result<IndexResult, AppError> {
    let start = Instant::now();

    if let Some(j) = input.jobs {
        rayon::ThreadPoolBuilder::new()
            .num_threads(j)
            .build_global()?;
    }

    let files = collect_files(&input.patterns)?;
    info!("Found {} Elixir files", files.len());

    if files.is_empty() {
        return Err(AppError::NoFilesFound {
            pattern: input.patterns.join(", "),
        });
    }

    let files_found = files.len();

    let results: Vec<_> = files
        .par_iter()
        .filter_map(|path| {
            match parse_file(path) {
                Ok(result) => Some(result),
                Err(e) => {
                    tracing::warn!("Failed to parse {}: {}", path.display(), e);
                    None
                }
            }
        })
        .collect();

    info!("Parsed {} files successfully", results.len());

    let mut dep_graph = DependencyGraph::new();
    for result in &results {
        dep_graph.add_parse_result(result);
    }

    dep_graph.resolve_aliases();

    let node_count = dep_graph.node_count();
    let edge_count = dep_graph.edge_count();

    info!(
        "Built graph with {} nodes and {} edges",
        node_count, edge_count
    );

    let storage = Arc::new(Storage::new(&input.output)?);
    storage.save_graph(&dep_graph)?;

    let duration = start.elapsed();
    info!(
        "Indexing complete in {:.2}s. Database saved to {}",
        duration.as_secs_f64(),
        input.output.display()
    );

    Ok(IndexResult {
        files_found,
        files_parsed: results.len(),
        node_count,
        edge_count,
        duration,
        output_path: input.output,
    })
}
