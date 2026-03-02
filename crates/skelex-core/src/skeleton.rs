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

/// Generate a skeleton from source code.
///
/// Note: This function defaults to Elixir for backward compatibility.
/// For explicit language detection, use `generate_skeleton_from_source_with_path`.
pub fn generate_skeleton_from_source(source: &str, detail: DetailLevel) -> Result<String> {
    let registry = LanguageRegistry::new();
    let lang = registry
        .get_by_name("elixir")
        .ok_or_else(|| AppError::Parse {
            message: "Elixir language support not available".to_string(),
            file: None,
            line: None,
        })?;
    lang.generate_skeleton(source, detail)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_minimal_skeleton() {
        let source = r#"
defmodule MyApp.Example do
  @moduledoc "Example module"

  @doc "Says hello"
  @spec hello(String.t()) :: :ok
  def hello(name) do
    IO.puts("Hello, #{name}!")
  end

  defp private_func do
    :ok
  end
end
"#;
        let skeleton = generate_skeleton_from_source(source, DetailLevel::Minimal).unwrap();
        assert!(skeleton.contains("defmodule MyApp.Example do"));
        assert!(skeleton.contains("def hello"));
        assert!(skeleton.contains("defp private_func"));
        assert!(!skeleton.contains("@doc"));
        assert!(!skeleton.contains("@spec"));
    }

    #[test]
    fn test_standard_skeleton() {
        let source = r#"
defmodule MyApp.Example do
  @doc "Says hello"
  @spec hello(String.t()) :: :ok
  def hello(name) do
    IO.puts("Hello, #{name}!")
  end
end
"#;
        let skeleton = generate_skeleton_from_source(source, DetailLevel::Standard).unwrap();
        assert!(skeleton.contains("defmodule MyApp.Example do"));
        assert!(skeleton.contains("def hello"));
    }
}
