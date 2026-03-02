use crate::viz as viz_module;
use crate::OutputFormat;
use skelex_core::{Result, Storage};
use std::path::PathBuf;
use tracing::info;

pub fn execute(
    database: PathBuf,
    output: PathBuf,
    filter: Option<String>,
    open: bool,
    format: OutputFormat,
) -> Result<()> {
    let storage = Storage::open(&database)?;
    let dep_graph = storage.load_graph()?;

    let content = match format {
        OutputFormat::Dot => viz_module::to_dot(&dep_graph, filter.as_deref())?,
        OutputFormat::Svg => viz_module::to_svg(&dep_graph, filter.as_deref())?,
        OutputFormat::Json => viz_module::to_json(&dep_graph, filter.as_deref())?,
    };

    std::fs::write(&output, &content)?;
    info!("Graph written to {}", output.display());

    if open {
        open::that(&output).map_err(|e| skelex_core::AppError::Io(e))?;
    }

    Ok(())
}
