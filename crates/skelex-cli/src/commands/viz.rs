use crate::viz as viz_module;
use crate::OutputFormat;
use skelex_core::{AppError, Storage};
use std::path::PathBuf;
use tracing::info;

pub struct VizInput {
    pub database: PathBuf,
    pub output: PathBuf,
    pub filter: Option<String>,
    pub open: bool,
    pub format: OutputFormat,
}

pub struct VizResult {
    pub output_path: PathBuf,
    pub opened: bool,
}

pub fn execute(input: VizInput) -> Result<VizResult, AppError> {
    let storage = Storage::open(&input.database)?;
    let dep_graph = storage.load_graph()?;

    let content = match input.format {
        OutputFormat::Dot => viz_module::to_dot(&dep_graph, input.filter.as_deref())?,
        OutputFormat::Svg => viz_module::to_svg(&dep_graph, input.filter.as_deref())?,
        OutputFormat::Json => viz_module::to_json(&dep_graph, input.filter.as_deref())?,
    };

    std::fs::write(&input.output, &content)?;
    info!("Graph written to {}", input.output.display());

    let opened = if input.open {
        open::that(&input.output).map_err(AppError::Io)?;
        true
    } else {
        false
    };

    Ok(VizResult {
        output_path: input.output,
        opened,
    })
}
