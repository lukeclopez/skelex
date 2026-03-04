use crate::error::{AppError, Result};
use crate::languages::LanguageRegistry;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailLevel {
    Minimal,
    Standard,
    Detailed,
}

/// Generate a skeleton from a file path using automatic language detection.
pub fn generate_skeleton(file_path: &str, detail: DetailLevel) -> Result<String> {
    let path = Path::new(file_path);
    let source = std::fs::read_to_string(path)?;
    generate_skeleton_from_source_with_path(&source, path, detail)
}

/// Generate a skeleton from source code with explicit path for language detection.
pub fn generate_skeleton_from_source_with_path(
    source: &str,
    path: &Path,
    detail: DetailLevel,
) -> Result<String> {
    let registry = LanguageRegistry::new();
    let lang = registry
        .detect_language(path)
        .ok_or_else(|| AppError::Parse {
            message: format!(
                "No language support for file extension: {}",
                path.extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("unknown")
            ),
            file: Some(path.display().to_string()),
            line: None,
        })?;
    lang.generate_skeleton(source, detail)
}
