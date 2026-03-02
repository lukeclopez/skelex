use rayon::prelude::*;
use skelex_core::{collect_files, parse_file, DependencyGraph, Result, Storage};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use tracing::info;

pub fn execute(patterns: Vec<String>, output: PathBuf, jobs: Option<usize>) -> Result<()> {
    let start = Instant::now();

    if let Some(j) = jobs {
        rayon::ThreadPoolBuilder::new()
            .num_threads(j)
            .build_global()?;
    }

    let files = collect_files(&patterns)?;
    info!("Found {} Elixir files", files.len());

    if files.is_empty() {
        return Err(skelex_core::AppError::NoFilesFound {
            pattern: patterns.join(", "),
        });
    }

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

    info!(
        "Built graph with {} nodes and {} edges",
        dep_graph.node_count(),
        dep_graph.edge_count()
    );

    let storage = Arc::new(Storage::new(&output)?);
    storage.save_graph(&dep_graph)?;

    let elapsed = start.elapsed();
    info!(
        "Indexing complete in {:.2}s. Database saved to {}",
        elapsed.as_secs_f64(),
        output.display()
    );

    Ok(())
}
