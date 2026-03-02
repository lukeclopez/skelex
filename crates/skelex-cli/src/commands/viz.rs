use crate::viz as viz_module;
use crate::OutputFormat;
use skelex_core::{AppError, DependencyGraph, Workspace};
use std::path::PathBuf;
use tracing::info;

pub struct VizInput {
    pub directory: PathBuf,
    pub output: PathBuf,
    pub filter: Option<String>,
    pub open: bool,
    pub format: OutputFormat,
    pub language: Option<String>,
}

pub fn execute(input: VizInput) -> Result<(), AppError> {
    let mut workspace = Workspace::open(&input.directory)?;

    // If specific language requested, visualize only that
    let dep_graph = if let Some(ref lang_name) = input.language {
        let storage = workspace.open_language_storage(lang_name)?;
        storage.load_graph()?
    } else {
        // Merge graphs from all indexed languages
        let mut combined = DependencyGraph::new();
        for lang_name in workspace
            .indexed_languages()
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>()
        {
            if let Ok(storage) = workspace.open_language_storage(&lang_name) {
                if let Ok(graph) = storage.load_graph() {
                    combined.merge(&graph);
                }
            }
        }
        combined
    };

    let content = match input.format {
        OutputFormat::Dot => viz_module::to_dot(&dep_graph, input.filter.as_deref())?,
        OutputFormat::Svg => viz_module::to_svg(&dep_graph, input.filter.as_deref())?,
        OutputFormat::Json => viz_module::to_json(&dep_graph, input.filter.as_deref())?,
    };

    std::fs::write(&input.output, &content)?;
    info!("Graph written to {}", input.output.display());

    if input.open {
        open::that(&input.output).map_err(AppError::Io)?;
    }

    Ok(())
}
