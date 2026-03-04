mod parser;
mod skeleton;

use crate::error::Result;
use crate::languages::LanguageSupport;
use crate::parser::ParseResult;
use crate::skeleton::DetailLevel;
use std::path::Path;

/// Elixir language support implementation.
pub struct ElixirLanguage;

impl LanguageSupport for ElixirLanguage {
    fn name(&self) -> &'static str {
        "elixir"
    }

    fn display_name(&self) -> &'static str {
        "Elixir"
    }

    fn file_extensions(&self) -> &[&'static str] {
        &["ex", "exs"]
    }

    fn ignored_dirs(&self) -> &[&'static str] {
        &["_build", "deps", ".elixir_ls", "node_modules"]
    }

    fn default_index_patterns(&self) -> &[&'static str] {
        &["lib/**/*.ex", "test/**/*.exs"]
    }

    fn tree_sitter_language(&self) -> tree_sitter::Language {
        tree_sitter_elixir::language()
    }

    fn parse_source(&self, source: &str, path: &Path) -> Result<ParseResult> {
        parser::parse_source(source, path)
    }

    fn generate_skeleton(&self, source: &str, detail: DetailLevel) -> Result<String> {
        skeleton::generate_skeleton_from_source(source, detail)
    }

    fn caller_edge_types(&self) -> &[&'static str] {
        &["call", "use"]
    }

    fn callee_edge_types(&self) -> &[&'static str] {
        &["call", "use"]
    }

    fn importer_edge_types(&self) -> &[&'static str] {
        &["use", "import", "alias"]
    }

    fn importee_edge_types(&self) -> &[&'static str] {
        &["use", "import", "alias"]
    }

    fn impact_edge_types(&self) -> &[&'static str] {
        &["call", "use", "import", "alias", "implement"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_elixir_language_properties() {
        let lang = ElixirLanguage;
        assert_eq!(lang.name(), "elixir");
        assert_eq!(lang.display_name(), "Elixir");
        assert!(lang.file_extensions().contains(&"ex"));
        assert!(lang.file_extensions().contains(&"exs"));
    }

    #[test]
    fn test_elixir_matches_file() {
        let lang = ElixirLanguage;
        assert!(lang.matches_file(Path::new("lib/my_app.ex")));
        assert!(lang.matches_file(Path::new("test/my_app_test.exs")));
        assert!(!lang.matches_file(Path::new("src/main.rs")));
    }

    #[test]
    fn test_elixir_ignored_dirs() {
        let lang = ElixirLanguage;
        assert!(lang.is_ignored_dir(Path::new("_build")));
        assert!(lang.is_ignored_dir(Path::new("deps")));
        assert!(lang.is_ignored_dir(Path::new(".git")));
        assert!(!lang.is_ignored_dir(Path::new("lib")));
    }
}
