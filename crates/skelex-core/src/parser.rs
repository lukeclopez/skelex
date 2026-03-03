use crate::error::{AppError, Result};
use crate::languages::LanguageRegistry;
use glob::glob;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct ParseResult {
    pub file_path: PathBuf,
    pub modules: Vec<ModuleDecl>,
    pub functions: Vec<FunctionDecl>,
    pub imports: Vec<ImportDecl>,
    pub aliases: Vec<AliasDecl>,
    pub uses: Vec<UseDecl>,
    pub calls: Vec<CallSite>,
}

#[derive(Debug, Clone)]
pub struct ModuleDecl {
    pub name: String,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct FunctionDecl {
    pub module: String,
    pub name: String,
    pub arity: usize,
    pub line: usize,
    pub is_private: bool,
}

#[derive(Debug, Clone)]
pub struct ImportDecl {
    pub module: String,
    pub target: String,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct AliasDecl {
    pub module: String,
    pub target: String,
    pub as_name: Option<String>,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct UseDecl {
    pub module: String,
    pub target: String,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct CallSite {
    pub module: String,
    pub function: String,
    pub callee_module: Option<String>,
    pub callee_function: String,
    pub arity: usize,
    pub line: usize,
}

/// Collect files matching the given patterns, using the language registry to filter.
pub fn collect_files(patterns: &[String]) -> Result<Vec<PathBuf>> {
    let registry = LanguageRegistry::new();
    collect_files_with_registry(patterns, &registry)
}

/// Collect files matching the given patterns, using a specific language registry.
pub fn collect_files_with_registry(
    patterns: &[String],
    registry: &LanguageRegistry,
) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();

    for pattern in patterns {
        let path = Path::new(pattern);

        if path.is_file() {
            if registry.detect_language(path).is_some() {
                files.push(path.to_path_buf());
            }
        } else if path.is_dir() {
            for entry in WalkDir::new(path)
                .follow_links(true)
                .into_iter()
                .filter_entry(|e| !is_ignored_dir_for_registry(e.path(), registry))
            {
                let entry = match entry {
                    Ok(e) => e,
                    Err(e) => {
                        tracing::debug!("Skipping path during traversal: {}", e);
                        continue;
                    }
                };
                if entry.file_type().is_file() && registry.detect_language(entry.path()).is_some() {
                    files.push(entry.path().to_path_buf());
                }
            }
        } else {
            for entry in glob(pattern)? {
                let path = entry?;
                if path.is_file() && registry.detect_language(&path).is_some() {
                    files.push(path);
                } else if path.is_dir() {
                    for entry in WalkDir::new(&path)
                        .follow_links(true)
                        .into_iter()
                        .filter_entry(|e| !is_ignored_dir_for_registry(e.path(), registry))
                    {
                        let entry = match entry {
                            Ok(e) => e,
                            Err(e) => {
                                tracing::debug!("Skipping path during traversal: {}", e);
                                continue;
                            }
                        };
                        if entry.file_type().is_file()
                            && registry.detect_language(entry.path()).is_some()
                        {
                            files.push(entry.path().to_path_buf());
                        }
                    }
                }
            }
        }
    }

    files.sort();
    files.dedup();

    Ok(files)
}

fn is_ignored_dir_for_registry(path: &Path, registry: &LanguageRegistry) -> bool {
    for lang in registry.all() {
        if lang.is_ignored_dir(path) {
            return true;
        }
    }
    false
}

/// Collect files for a specific language only.
pub fn collect_files_for_language(
    patterns: &[String],
    language: &dyn crate::languages::LanguageSupport,
) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();

    for pattern in patterns {
        let path = Path::new(pattern);

        if path.is_file() {
            if language.matches_file(path) {
                files.push(path.to_path_buf());
            }
        } else if path.is_dir() {
            for entry in WalkDir::new(path)
                .follow_links(true)
                .into_iter()
                .filter_entry(|e| !language.is_ignored_dir(e.path()))
            {
                let entry = match entry {
                    Ok(e) => e,
                    Err(e) => {
                        tracing::debug!("Skipping path during traversal: {}", e);
                        continue;
                    }
                };
                if entry.file_type().is_file() && language.matches_file(entry.path()) {
                    files.push(entry.path().to_path_buf());
                }
            }
        } else {
            for entry in glob(pattern)? {
                let path = entry?;
                if path.is_file() && language.matches_file(&path) {
                    files.push(path);
                } else if path.is_dir() {
                    for entry in WalkDir::new(&path)
                        .follow_links(true)
                        .into_iter()
                        .filter_entry(|e| !language.is_ignored_dir(e.path()))
                    {
                        let entry = match entry {
                            Ok(e) => e,
                            Err(e) => {
                                tracing::debug!("Skipping path during traversal: {}", e);
                                continue;
                            }
                        };
                        if entry.file_type().is_file() && language.matches_file(entry.path()) {
                            files.push(entry.path().to_path_buf());
                        }
                    }
                }
            }
        }
    }

    files.sort();
    files.dedup();

    Ok(files)
}

/// Parse a file using automatic language detection.
pub fn parse_file(path: &Path) -> Result<ParseResult> {
    let source = std::fs::read_to_string(path)?;
    parse_source(&source, path)
}

/// Parse source code using automatic language detection based on file extension.
pub fn parse_source(source: &str, path: &Path) -> Result<ParseResult> {
    let registry = LanguageRegistry::new();
    parse_source_with_registry(source, path, &registry)
}

/// Parse source code using a specific language registry.
pub fn parse_source_with_registry(
    source: &str,
    path: &Path,
    registry: &LanguageRegistry,
) -> Result<ParseResult> {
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

    lang.parse_source(source, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_parse_simple_module() {
        let source = r#"
defmodule MyApp.Example do
  def hello(name) do
    IO.puts("Hello, #{name}!")
  end

  defp private_func do
    :ok
  end
end
"#;
        let path = PathBuf::from("test.ex");
        let result = parse_source(source, &path).unwrap();

        assert_eq!(result.modules.len(), 1);
        assert_eq!(result.modules[0].name, "MyApp.Example");
        assert!(!result.functions.is_empty());
    }

    #[test]
    fn test_detect_elixir_file() {
        let registry = LanguageRegistry::new();
        assert!(registry.detect_language(Path::new("foo.ex")).is_some());
        assert!(registry.detect_language(Path::new("foo.exs")).is_some());
        assert!(registry.detect_language(Path::new("foo.rs")).is_some()); // Rust is now supported
        assert!(registry.detect_language(Path::new("foo")).is_none());
    }
}
