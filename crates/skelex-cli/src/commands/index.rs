use rayon::prelude::*;
use skelex_core::{collect_files, parse_file, AppError, DependencyGraph, Storage};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use tracing::{info, info_span};

pub struct IndexInput {
    pub patterns: Vec<String>,
    pub output: PathBuf,
    pub jobs: Option<usize>,
}

pub fn execute(input: IndexInput) -> Result<(), AppError> {
    let span = info_span!(
        "cmd.index",
        patterns = ?input.patterns,
        output = %input.output.display(),
        file_count = tracing::field::Empty,
        node_count = tracing::field::Empty,
        edge_count = tracing::field::Empty,
        duration_ms = tracing::field::Empty,
    );
    let _guard = span.enter();

    let start = Instant::now();

    if let Some(j) = input.jobs {
        rayon::ThreadPoolBuilder::new()
            .num_threads(j)
            .build_global()?;
    }

    let files = collect_files(&input.patterns)?;
    tracing::Span::current().record("file_count", files.len());
    info!("Found {} Elixir files", files.len());

    if files.is_empty() {
        return Err(AppError::NoFilesFound {
            pattern: input.patterns.join(", "),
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

    let node_count = dep_graph.node_count();
    let edge_count = dep_graph.edge_count();
    tracing::Span::current().record("node_count", node_count);
    tracing::Span::current().record("edge_count", edge_count);

    info!(
        "Built graph with {} nodes and {} edges",
        node_count, edge_count
    );

    let storage = Arc::new(Storage::new(&input.output)?);
    storage.save_graph(&dep_graph)?;

    let duration = start.elapsed();
    tracing::Span::current().record("duration_ms", duration.as_millis() as u64);
    info!(
        "Indexing complete in {:.2}s. Database saved to {}",
        duration.as_secs_f64(),
        input.output.display()
    );

    Ok(())
}
