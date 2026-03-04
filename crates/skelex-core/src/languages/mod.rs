pub mod elixir;
pub mod rust;

use crate::error::Result;
use crate::parser::ParseResult;
use crate::skeleton::DetailLevel;
use std::path::Path;

/// Trait for language-specific parsing and skeleton generation.
///
/// Each supported language implements this trait to provide:
/// - File extension matching
/// - Tree-sitter grammar
/// - Source code parsing into `ParseResult`
/// - Skeleton generation at various detail levels
/// - Default index patterns for file discovery
/// - Edge type definitions for graph queries
pub trait LanguageSupport: Send + Sync {
    /// Language identifier (e.g., "elixir", "rust", "typescript")
    fn name(&self) -> &'static str;

    /// Display name (e.g., "Elixir", "Rust", "TypeScript")
    fn display_name(&self) -> &'static str;

    /// File extensions this language handles (without dot)
    fn file_extensions(&self) -> &[&'static str];

    /// Directories to ignore during file collection
    fn ignored_dirs(&self) -> &[&'static str];

    /// Default glob patterns for discovering source files
    fn default_index_patterns(&self) -> &[&'static str];

    /// Get the tree-sitter language grammar
    fn tree_sitter_language(&self) -> tree_sitter::Language;

    /// Parse source code into a ParseResult
    fn parse_source(&self, source: &str, path: &Path) -> Result<ParseResult>;

    /// Generate a code skeleton at the given detail level
    fn generate_skeleton(&self, source: &str, detail: DetailLevel) -> Result<String>;

    /// Detect if a file belongs to this language (by extension)
    fn matches_file(&self, path: &Path) -> bool {
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| self.file_extensions().contains(&ext))
            .unwrap_or(false)
    }

    /// Check if a directory should be ignored during file collection
    fn is_ignored_dir(&self, path: &Path) -> bool {
        path.file_name()
            .and_then(|name| name.to_str())
            .map(|name| self.ignored_dirs().contains(&name) || name.starts_with('.'))
            .unwrap_or(false)
    }

    /// Edge types that represent a caller relationship
    fn caller_edge_types(&self) -> &[&'static str] {
        &["call"]
    }

    /// Edge types that represent a callee relationship
    fn callee_edge_types(&self) -> &[&'static str] {
        &["call"]
    }

    /// Edge types that represent an importer relationship
    fn importer_edge_types(&self) -> &[&'static str] {
        &["import"]
    }

    /// Edge types that represent an importee relationship
    fn importee_edge_types(&self) -> &[&'static str] {
        &["import"]
    }

    /// Edge types that represent an impact relationship
    fn impact_edge_types(&self) -> &[&'static str] {
        &["call", "import"]
    }
}

/// Registry of all supported languages.
pub struct LanguageRegistry {
    languages: Vec<Box<dyn LanguageSupport>>,
}

impl Default for LanguageRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl LanguageRegistry {
    /// Create a new registry with all built-in languages registered.
    pub fn new() -> Self {
        let mut registry = Self { languages: vec![] };
        registry.register(Box::new(elixir::ElixirLanguage));
        registry.register(Box::new(rust::RustLanguage));
        registry
    }

    /// Register a new language support implementation.
    pub fn register(&mut self, language: Box<dyn LanguageSupport>) {
        self.languages.push(language);
    }

    /// Detect which language a file belongs to based on its path.
    pub fn detect_language(&self, path: &Path) -> Option<&dyn LanguageSupport> {
        self.languages
            .iter()
            .map(|l| l.as_ref())
            .find(|l| l.matches_file(path))
    }

    /// Get a language by its identifier name.
    pub fn get_by_name(&self, name: &str) -> Option<&dyn LanguageSupport> {
        self.languages
            .iter()
            .map(|l| l.as_ref())
            .find(|l| l.name() == name)
    }

    /// Iterate over all registered languages.
    pub fn all(&self) -> impl Iterator<Item = &dyn LanguageSupport> {
        self.languages.iter().map(|l| l.as_ref())
    }

    /// Get the list of all registered language names.
    pub fn language_names(&self) -> Vec<&'static str> {
        self.languages.iter().map(|l| l.name()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_has_elixir() {
        let registry = LanguageRegistry::new();
        let elixir = registry.get_by_name("elixir");
        assert!(elixir.is_some());
        assert_eq!(elixir.unwrap().display_name(), "Elixir");
    }

    #[test]
    fn test_detect_elixir_file() {
        let registry = LanguageRegistry::new();

        let ex_path = Path::new("lib/my_app/user.ex");
        let exs_path = Path::new("test/my_app_test.exs");
        let rs_path = Path::new("src/main.rs");
        let py_path = Path::new("script.py");

        assert!(registry.detect_language(ex_path).is_some());
        assert!(registry.detect_language(exs_path).is_some());
        assert!(registry.detect_language(rs_path).is_some()); // Rust is now supported
        assert!(registry.detect_language(py_path).is_none()); // Python not yet supported
    }
}
