mod parser;
mod skeleton;

use crate::error::Result;
use crate::languages::LanguageSupport;
use crate::parser::ParseResult;
use crate::skeleton::DetailLevel;
use std::path::Path;

/// Rust language support implementation.
pub struct RustLanguage;

impl LanguageSupport for RustLanguage {
    fn name(&self) -> &'static str {
        "rust"
    }

    fn display_name(&self) -> &'static str {
        "Rust"
    }

    fn file_extensions(&self) -> &[&'static str] {
        &["rs"]
    }

    fn ignored_dirs(&self) -> &[&'static str] {
        &["target", "node_modules", ".cargo"]
    }

    fn default_index_patterns(&self) -> &[&'static str] {
        &["crates/**/*.rs", "src/**/*.rs"]
    }

    fn tree_sitter_language(&self) -> tree_sitter::Language {
        tree_sitter_rust::language()
    }

    fn parse_source(&self, source: &str, path: &Path) -> Result<ParseResult> {
        parser::parse_source(source, path)
    }

    fn generate_skeleton(&self, source: &str, detail: DetailLevel) -> Result<String> {
        skeleton::generate_skeleton_from_source(source, detail)
    }

    fn importer_edge_types(&self) -> &[&'static str] {
        &["use"]
    }

    fn importee_edge_types(&self) -> &[&'static str] {
        &["use"]
    }

    fn impact_edge_types(&self) -> &[&'static str] {
        &["call", "use", "implement"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rust_language_properties() {
        let lang = RustLanguage;
        assert_eq!(lang.name(), "rust");
        assert_eq!(lang.display_name(), "Rust");
        assert!(lang.file_extensions().contains(&"rs"));
    }

    #[test]
    fn test_rust_matches_file() {
        let lang = RustLanguage;
        assert!(lang.matches_file(Path::new("src/main.rs")));
        assert!(lang.matches_file(Path::new("src/lib.rs")));
        assert!(!lang.matches_file(Path::new("lib/my_app.ex")));
    }

    #[test]
    fn test_rust_ignored_dirs() {
        let lang = RustLanguage;
        assert!(lang.is_ignored_dir(Path::new("target")));
        assert!(lang.is_ignored_dir(Path::new(".git")));
        assert!(!lang.is_ignored_dir(Path::new("src")));
    }
}
