use crate::error::{AppError, Result};
use crate::graph::DependencyGraph;
use crate::languages::LanguageRegistry;
use crate::parser::{collect_files_for_language, parse_file};
use crate::storage::{EdgeTypes, Stats, Storage};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Directory name for skelex workspace data
const SKELEX_DIR: &str = ".skelex";
/// Manifest file name
const MANIFEST_FILE: &str = "manifest.json";

/// Workspace manifest stored in `.skelex/manifest.json`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceManifest {
    /// Manifest schema version
    pub version: u32,
    /// Per-language metadata
    pub languages: HashMap<String, LanguageMetadata>,
}

/// Metadata for a single indexed language
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanguageMetadata {
    /// Database filename (relative to .skelex/)
    pub database: String,
    /// Glob patterns that were indexed
    pub paths: Vec<String>,
    /// ISO 8601 timestamp of last index
    pub indexed_at: String,
    /// Number of files indexed
    pub file_count: usize,
    /// Number of nodes in the graph
    pub node_count: usize,
    /// Number of edges in the graph
    pub edge_count: usize,
}

impl Default for WorkspaceManifest {
    fn default() -> Self {
        Self {
            version: 1,
            languages: HashMap::new(),
        }
    }
}

impl WorkspaceManifest {
    /// Load manifest from a path, or return default if not found
    pub fn load(path: &Path) -> Result<Self> {
        if path.exists() {
            let content = fs::read_to_string(path)?;
            let manifest: Self = serde_json::from_str(&content)?;
            Ok(manifest)
        } else {
            Ok(Self::default())
        }
    }

    /// Save manifest to a path
    pub fn save(&self, path: &Path) -> Result<()> {
        let content = serde_json::to_string_pretty(self)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, content)?;
        Ok(())
    }

    /// Update metadata for a language
    pub fn update_language(
        &mut self,
        language: &str,
        paths: Vec<String>,
        file_count: usize,
        node_count: usize,
        edge_count: usize,
    ) {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| chrono_format_iso8601(d.as_secs()))
            .unwrap_or_else(|_| "unknown".to_string());

        self.languages.insert(
            language.to_string(),
            LanguageMetadata {
                database: format!("{}.db", language),
                paths,
                indexed_at: now,
                file_count,
                node_count,
                edge_count,
            },
        );
    }

    /// Remove a language from the manifest
    pub fn remove_language(&mut self, language: &str) {
        self.languages.remove(language);
    }
}

/// Format seconds since epoch as ISO 8601
fn chrono_format_iso8601(secs: u64) -> String {
    // Simple ISO 8601 formatting without external chrono dependency
    let days_since_epoch = secs / 86400;
    let time_of_day = secs % 86400;

    // Calculate year, month, day from days since 1970-01-01
    let (year, month, day) = days_to_ymd(days_since_epoch);
    let hours = time_of_day / 3600;
    let minutes = (time_of_day % 3600) / 60;
    let seconds = time_of_day % 60;

    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        year, month, day, hours, minutes, seconds
    )
}

/// Convert days since epoch to (year, month, day)
fn days_to_ymd(days: u64) -> (u64, u64, u64) {
    // Simplified calculation - good enough for our purposes
    let mut remaining = days as i64;
    let mut year = 1970i64;

    loop {
        let days_in_year = if is_leap_year(year) { 366 } else { 365 };
        if remaining < days_in_year {
            break;
        }
        remaining -= days_in_year;
        year += 1;
    }

    let days_in_months: [i64; 12] = if is_leap_year(year) {
        [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    } else {
        [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    };

    let mut month = 1i64;
    for days_in_month in days_in_months.iter() {
        if remaining < *days_in_month {
            break;
        }
        remaining -= days_in_month;
        month += 1;
    }

    (year as u64, month as u64, (remaining + 1) as u64)
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

/// Build EdgeTypes from a LanguageSupport implementation.
fn edge_types_from_language(lang: &dyn crate::languages::LanguageSupport) -> EdgeTypes {
    EdgeTypes {
        caller: lang
            .caller_edge_types()
            .iter()
            .map(|s| s.to_string())
            .collect(),
        callee: lang
            .callee_edge_types()
            .iter()
            .map(|s| s.to_string())
            .collect(),
        importer: lang
            .importer_edge_types()
            .iter()
            .map(|s| s.to_string())
            .collect(),
        importee: lang
            .importee_edge_types()
            .iter()
            .map(|s| s.to_string())
            .collect(),
        impact: lang
            .impact_edge_types()
            .iter()
            .map(|s| s.to_string())
            .collect(),
    }
}

/// Multi-language workspace manager.
///
/// Manages per-language databases in a `.skelex/` directory:
/// ```text
/// project/
/// ├── .skelex/
/// │   ├── manifest.json   # Language → DB mapping + metadata
/// │   ├── elixir.db       # Elixir dependency graph
/// │   ├── rust.db         # Rust dependency graph
/// │   └── typescript.db   # TypeScript dependency graph
/// ├── lib/
/// ├── src/
/// └── assets/
/// ```
pub struct Workspace {
    /// Root directory of the workspace
    root: PathBuf,
    /// Workspace manifest
    manifest: WorkspaceManifest,
    /// Cached storage connections (language_name -> Storage)
    storages: HashMap<String, Storage>,
    /// Language registry for parsing
    registry: LanguageRegistry,
}

impl Workspace {
    /// Open or create a workspace at the given root directory.
    pub fn open(root: &Path) -> Result<Self> {
        let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        let manifest_path = root.join(SKELEX_DIR).join(MANIFEST_FILE);
        let manifest = WorkspaceManifest::load(&manifest_path)?;

        Ok(Self {
            root,
            manifest,
            storages: HashMap::new(),
            registry: LanguageRegistry::new(),
        })
    }

    /// Get the workspace root directory
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Get the .skelex directory path
    pub fn skelex_dir(&self) -> PathBuf {
        self.root.join(SKELEX_DIR)
    }

    /// Get the manifest file path
    pub fn manifest_path(&self) -> PathBuf {
        self.skelex_dir().join(MANIFEST_FILE)
    }

    /// Get the database path for a language
    pub fn database_path(&self, language: &str) -> PathBuf {
        self.skelex_dir().join(format!("{}.db", language))
    }

    /// Get the manifest
    pub fn manifest(&self) -> &WorkspaceManifest {
        &self.manifest
    }

    /// Get the language registry
    pub fn registry(&self) -> &LanguageRegistry {
        &self.registry
    }

    /// Get all indexed language names
    pub fn indexed_languages(&self) -> Vec<&str> {
        self.manifest.languages.keys().map(|s| s.as_str()).collect()
    }

    /// Check if a language has been indexed
    pub fn is_indexed(&self, language: &str) -> bool {
        self.manifest.languages.contains_key(language)
    }

    /// Get metadata for a language
    pub fn language_metadata(&self, language: &str) -> Option<&LanguageMetadata> {
        self.manifest.languages.get(language)
    }

    /// Ensure the .skelex directory exists
    pub fn ensure_skelex_dir(&self) -> Result<()> {
        let dir = self.skelex_dir();
        if !dir.exists() {
            fs::create_dir_all(&dir)?;
        }
        Ok(())
    }

    /// Save a graph for a specific language.
    ///
    /// Creates/updates the language-specific database and updates the manifest.
    pub fn save_language_graph(
        &mut self,
        language: &str,
        graph: &DependencyGraph,
        indexed_paths: Vec<String>,
        file_count: usize,
    ) -> Result<()> {
        self.ensure_skelex_dir()?;

        let db_path = self.database_path(language);
        let edge_types = self.edge_types_for_language(language);
        let storage = Storage::new(&db_path, edge_types)?;

        storage.save_graph(graph)?;

        self.manifest.update_language(
            language,
            indexed_paths,
            file_count,
            graph.node_count(),
            graph.edge_count(),
        );
        self.manifest.save(&self.manifest_path())?;

        // Cache the storage
        self.storages.insert(language.to_string(), storage);

        Ok(())
    }

    /// Open storage for a specific language (returns reference).
    pub fn open_language_storage(&mut self, language: &str) -> Result<&Storage> {
        if !self.storages.contains_key(language) {
            let db_path = self.database_path(language);
            if !db_path.exists() {
                return Err(AppError::DatabaseNotFound {
                    path: db_path.display().to_string(),
                });
            }
            let edge_types = self.edge_types_for_language(language);
            let storage = Storage::open(&db_path, edge_types)?;
            self.storages.insert(language.to_string(), storage);
        }
        Ok(self.storages.get(language).unwrap())
    }

    /// Open storage for a specific language (returns owned Storage).
    pub fn open_language_storage_owned(&self, language: &str) -> Result<Storage> {
        let db_path = self.database_path(language);
        if !db_path.exists() {
            return Err(AppError::DatabaseNotFound {
                path: db_path.display().to_string(),
            });
        }
        let edge_types = self.edge_types_for_language(language);
        Storage::open(&db_path, edge_types)
    }

    /// Build edge types for a language from its LanguageSupport implementation.
    fn edge_types_for_language(&self, language: &str) -> EdgeTypes {
        if let Some(lang) = self.registry().get_by_name(language) {
            edge_types_from_language(lang)
        } else {
            // Minimal fallback for unknown languages
            EdgeTypes {
                caller: vec!["call".to_string()],
                callee: vec!["call".to_string()],
                importer: vec!["import".to_string()],
                importee: vec!["import".to_string()],
                impact: vec!["call".to_string(), "import".to_string()],
            }
        }
    }

    /// Get stats for a specific language
    pub fn language_stats(&mut self, language: &str) -> Result<Stats> {
        let storage = self.open_language_storage(language)?;
        storage.get_stats()
    }

    /// Get combined stats across all indexed languages
    pub fn combined_stats(&mut self) -> Result<WorkspaceStats> {
        let mut total = WorkspaceStats::default();

        for language in self
            .indexed_languages()
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>()
        {
            if let Ok(stats) = self.language_stats(&language) {
                total.languages.insert(language.clone(), stats);
            }
        }

        Ok(total)
    }

    /// Search across a specific language
    pub fn search_language(
        &mut self,
        language: &str,
        query: &str,
        limit: usize,
    ) -> Result<Vec<crate::graph::GraphNode>> {
        let storage = self.open_language_storage(language)?;
        storage.search(query, limit)
    }

    /// Search across all indexed languages
    pub fn search_all(
        &mut self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<(String, Vec<crate::graph::GraphNode>)>> {
        let mut results = Vec::new();

        for language in self
            .indexed_languages()
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>()
        {
            if let Ok(nodes) = self.search_language(&language, query, limit) {
                if !nodes.is_empty() {
                    results.push((language, nodes));
                }
            }
        }

        Ok(results)
    }

    /// Load graph for a specific language
    pub fn load_language_graph(&mut self, language: &str) -> Result<DependencyGraph> {
        let storage = self.open_language_storage(language)?;
        storage.load_graph()
    }

    /// Delete a language's database and remove from manifest
    pub fn remove_language(&mut self, language: &str) -> Result<()> {
        // Remove from cache
        self.storages.remove(language);

        // Delete database file
        let db_path = self.database_path(language);
        if db_path.exists() {
            fs::remove_file(&db_path)?;
        }

        // Update manifest
        self.manifest.remove_language(language);
        self.manifest.save(&self.manifest_path())?;

        Ok(())
    }

    /// Get the latest modification time of source files for a language
    pub fn get_latest_source_time(
        &self,
        language: &str,
        patterns: &[String],
    ) -> Result<SystemTime> {
        let lang = self
            .registry()
            .get_by_name(language)
            .ok_or_else(|| AppError::Validation {
                message: format!("Unknown language '{}'", language),
            })?;

        let files = collect_files_for_language(patterns, lang)?;

        let mut latest_time = SystemTime::UNIX_EPOCH;

        for file_path in &files {
            if let Ok(metadata) = fs::metadata(file_path) {
                if let Ok(modified) = metadata.modified() {
                    if modified > latest_time {
                        latest_time = modified;
                    }
                }
            }
        }

        Ok(latest_time)
    }

    /// Get the modification time of the index for a language
    pub fn get_index_time(&self, language: &str) -> Result<SystemTime> {
        let db_path = self.database_path(language);
        if db_path.exists() {
            let metadata = fs::metadata(&db_path)?;
            metadata.modified().map_err(AppError::Io)
        } else {
            Ok(SystemTime::UNIX_EPOCH)
        }
    }

    /// Check if re-indexing is needed for a language
    pub fn needs_reindex(&self, language: &str, patterns: &[String]) -> Result<bool> {
        if !self.is_indexed(language) {
            return Ok(true);
        }

        let latest_source_time = self.get_latest_source_time(language, patterns)?;
        let index_time = self.get_index_time(language)?;

        Ok(latest_source_time > index_time)
    }

    /// Auto-index a language if needed
    pub fn auto_index_language(&mut self, language: &str, patterns: &[String]) -> Result<bool> {
        if !self.needs_reindex(language, patterns)? {
            return Ok(false); // No indexing needed
        }

        tracing::info!("Auto-indexing {} language...", language);

        let lang = self
            .registry()
            .get_by_name(language)
            .ok_or_else(|| AppError::Validation {
                message: format!("Unknown language '{}'", language),
            })?;

        let files = collect_files_for_language(patterns, lang)?;

        if files.is_empty() {
            tracing::info!("No {} files found, skipping", language);
            return Ok(false);
        }

        tracing::info!("Found {} {} files", files.len(), language);

        // Parse files in parallel using rayon
        use rayon::prelude::*;
        let results: Vec<_> = files
            .par_iter()
            .filter_map(|path| match parse_file(path) {
                Ok(result) => Some(result),
                Err(e) => {
                    tracing::warn!("Failed to parse {}: {}", path.display(), e);
                    None
                }
            })
            .collect();

        tracing::info!("Parsed {} {} files successfully", results.len(), language);

        let mut dep_graph = DependencyGraph::new();
        for result in &results {
            dep_graph.add_parse_result(result);
        }
        dep_graph.resolve_aliases();

        tracing::info!(
            "{}: {} nodes, {} edges",
            language,
            dep_graph.node_count(),
            dep_graph.edge_count()
        );

        self.save_language_graph(language, &dep_graph, patterns.to_vec(), files.len())?;

        tracing::info!("Auto-indexing complete for {}", language);
        Ok(true) // Indexing was performed
    }

    /// Auto-index all available languages if needed.
    ///
    /// Uses each language's `default_index_patterns()` to discover source files.
    pub fn auto_index(&mut self) -> Result<usize> {
        let mut indexed_count = 0;

        // Get patterns from each language's LanguageSupport implementation
        let language_patterns: Vec<(String, Vec<String>)> = self
            .registry()
            .all()
            .map(|lang| {
                let patterns = lang
                    .default_index_patterns()
                    .iter()
                    .map(|p| p.to_string())
                    .collect();
                (lang.name().to_string(), patterns)
            })
            .collect();

        for (language, patterns) in language_patterns {
            if self.auto_index_language(&language, &patterns)? {
                indexed_count += 1;
            }
        }

        if indexed_count > 0 {
            tracing::info!("Auto-indexed {} language(s)", indexed_count);
        } else {
            tracing::info!("All indexes are up to date");
        }

        Ok(indexed_count)
    }
}

/// Combined statistics across all languages in a workspace
#[derive(Debug, Default)]
pub struct WorkspaceStats {
    /// Per-language stats
    pub languages: HashMap<String, Stats>,
}

impl WorkspaceStats {
    /// Total module count across all languages
    pub fn total_modules(&self) -> usize {
        self.languages.values().map(|s| s.module_count).sum()
    }

    /// Total function count across all languages
    pub fn total_functions(&self) -> usize {
        self.languages.values().map(|s| s.function_count).sum()
    }

    /// Total edge count across all languages
    pub fn total_edges(&self) -> usize {
        self.languages.values().map(|s| s.edge_count).sum()
    }

    /// Total file count across all languages
    pub fn total_files(&self) -> usize {
        self.languages.values().map(|s| s.file_count).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_manifest_default() {
        let manifest = WorkspaceManifest::default();
        assert_eq!(manifest.version, 1);
        assert!(manifest.languages.is_empty());
    }

    #[test]
    fn test_manifest_update_language() {
        let mut manifest = WorkspaceManifest::default();
        manifest.update_language("elixir", vec!["lib/**/*.ex".to_string()], 10, 100, 50);

        assert!(manifest.languages.contains_key("elixir"));
        let meta = manifest.languages.get("elixir").unwrap();
        assert_eq!(meta.database, "elixir.db");
        assert_eq!(meta.file_count, 10);
        assert_eq!(meta.node_count, 100);
        assert_eq!(meta.edge_count, 50);
    }

    #[test]
    fn test_manifest_save_load() {
        let temp_dir = TempDir::new().unwrap();
        let manifest_path = temp_dir.path().join("manifest.json");

        let mut manifest = WorkspaceManifest::default();
        manifest.update_language("elixir", vec!["lib/**/*.ex".to_string()], 10, 100, 50);
        manifest.save(&manifest_path).unwrap();

        let loaded = WorkspaceManifest::load(&manifest_path).unwrap();
        assert_eq!(loaded.version, 1);
        assert!(loaded.languages.contains_key("elixir"));
    }

    #[test]
    fn test_workspace_paths() {
        let temp_dir = TempDir::new().unwrap();
        let workspace = Workspace::open(temp_dir.path()).unwrap();

        // Use ends_with to handle macOS /private/var vs /var symlink
        assert!(workspace.skelex_dir().ends_with(".skelex"));
        assert!(workspace.manifest_path().ends_with(".skelex/manifest.json"));
        assert!(workspace
            .database_path("elixir")
            .ends_with(".skelex/elixir.db"));
    }

    #[test]
    fn test_workspace_indexed_languages() {
        let temp_dir = TempDir::new().unwrap();
        let mut workspace = Workspace::open(temp_dir.path()).unwrap();

        assert!(workspace.indexed_languages().is_empty());
        assert!(!workspace.is_indexed("elixir"));

        // Create a graph and save it
        let graph = DependencyGraph::new();
        workspace
            .save_language_graph("elixir", &graph, vec!["lib/**/*.ex".to_string()], 0)
            .unwrap();

        assert!(workspace.is_indexed("elixir"));
        assert_eq!(workspace.indexed_languages(), vec!["elixir"]);
    }

    #[test]
    fn test_iso8601_formatting() {
        // Test a known timestamp: 2024-01-15 12:30:45 UTC
        // This is 1705322445 seconds since epoch
        let formatted = chrono_format_iso8601(1705322445);
        // Just verify format is correct (YYYY-MM-DDTHH:MM:SSZ)
        assert!(formatted.starts_with("2024-01-15T"));
        assert!(formatted.ends_with("Z"));
        assert_eq!(formatted.len(), 20);
    }
}
