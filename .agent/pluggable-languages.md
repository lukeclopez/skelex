# Pluggable Language Support Analysis

**Updated:** March 2, 2026  
**Status:** Analysis complete, ready for implementation

---

## Current Architecture (Post-Refactor)

The codebase is now organized as a Cargo workspace with three crates:

| Crate           | Path                  | Responsibility                                         |
| --------------- | --------------------- | ------------------------------------------------------ |
| **skelex-core** | `crates/skelex-core/` | Parsing, graph, storage, skeleton — all business logic |
| **skelex-cli**  | `crates/skelex-cli/`  | CLI commands, visualization, MCP server orchestration  |
| **skelex-mcp**  | `crates/skelex-mcp/`  | MCP protocol implementation for AI agent integration   |

### Core Module Breakdown

| Module          | File                                 | Coupling Status              |
| --------------- | ------------------------------------ | ---------------------------- |
| **parser.rs**   | `crates/skelex-core/src/parser.rs`   | ❌ Tightly coupled to Elixir |
| **skeleton.rs** | `crates/skelex-core/src/skeleton.rs` | ❌ Tightly coupled to Elixir |
| **graph.rs**    | `crates/skelex-core/src/graph.rs`    | ✅ Language-agnostic         |
| **storage.rs**  | `crates/skelex-core/src/storage.rs`  | ✅ Language-agnostic         |
| **error.rs**    | `crates/skelex-core/src/error.rs`    | ✅ Language-agnostic         |

---

## Pluggability Assessment

### ✅ Already Language-Agnostic

- **`graph.rs`** — `NodeType`, `EdgeType`, `GraphNode`, `GraphEdge`, `DependencyGraph` are completely generic. Node types include `Module`, `Function`, `Struct`, `Protocol` — these map well across languages.

- **`storage.rs`** — Pure SQLite persistence layer. Schema stores abstract nodes/edges. No language concepts in the DB schema.

- **CLI commands** — `query`, `stats`, `callers`, `callees`, `viz` all operate on graph abstractions.

- **MCP tools** — Work with storage queries, not source parsing.

### ❌ Tightly Coupled to Elixir

**1. `parser.rs`** (672 lines) — Hardcoded Elixir:

```rust
fn get_language() -> tree_sitter::Language {
    tree_sitter_elixir::language()  // Line 10
}

fn is_elixir_file(path: &Path) -> bool {
    path.extension().map(|ext| ext == "ex" || ext == "exs")  // Lines 119-122
}

fn is_ignored_dir(path: &Path) -> bool {
    // _build, deps, .elixir_ls  (Lines 125-136)
}
```

- All tree-sitter queries use Elixir-specific patterns: `defmodule`, `def/defp`, `alias`, `use`, `import`
- `extract_modules`, `extract_functions`, `extract_calls`, etc. all use Elixir AST patterns

**2. `skeleton.rs`** (613 lines) — Entirely Elixir-specific:

```rust
let language = tree_sitter_elixir::language();  // Line 20
```

- Extracts Elixir `@spec`, `@doc`, `@moduledoc`, `@type`, `defstruct`
- Output generates valid Elixir syntax

**3. CLI strings** — Minor coupling:

- `"Elixir dependency graph analyzer"` in help text (line 13)
- `"Index Elixir files"` in command description (line 25)

---

## ParseResult Genericity Analysis

Current `ParseResult` struct:

```rust
pub struct ParseResult {
    pub file_path: PathBuf,
    pub modules: Vec<ModuleDecl>,     // Maps to: namespace, class, module
    pub functions: Vec<FunctionDecl>, // Maps to: fn, method, def
    pub imports: Vec<ImportDecl>,     // Maps to: use, require, import
    pub aliases: Vec<AliasDecl>,      // Elixir-specific, but could be "type alias"
    pub uses: Vec<UseDecl>,           // Elixir-specific macro injection
    pub calls: Vec<CallSite>,         // Universal
}
```

**Language Mapping:**

| Elixir Concept | Rust Equivalent      | Python Equivalent    | TypeScript Equivalent |
| -------------- | -------------------- | -------------------- | --------------------- |
| `defmodule`    | `mod` / `struct`     | `class` / module     | `class` / `namespace` |
| `def/defp`     | `fn` / `pub fn`      | `def` / method       | `function` / method   |
| `alias`        | `use` / `type alias` | N/A (implicit)       | `import { X as Y }`   |
| `use`          | N/A (macros)         | decorators (partial) | N/A                   |
| `import`       | `use`                | `import` / `from`    | `import`              |

**Recommendation:** Keep `ParseResult` as-is but make `aliases` and `uses` optional/empty for languages that don't have these concepts.

---

## Multi-Language Repository Support

### The Challenge

A single repository may contain:

- `lib/**/*.ex` — Elixir backend
- `assets/**/*.ts` — TypeScript frontend
- `scripts/**/*.py` — Python tooling
- `native/**/*.rs` — Rust NIFs

### Proposed Solution: Per-Language Database Files

```
project/
├── .skelex/
│   ├── elixir.db      # Elixir dependency graph
│   ├── typescript.db  # TypeScript dependency graph
│   ├── python.db      # Python dependency graph
│   └── manifest.json  # Language → DB mapping + metadata
├── lib/
├── assets/
└── scripts/
```

**`manifest.json` schema:**

```json
{
  "version": 1,
  "languages": {
    "elixir": {
      "database": "elixir.db",
      "paths": ["lib/**/*.ex", "lib/**/*.exs", "test/**/*.exs"],
      "indexed_at": "2026-03-02T16:00:00Z",
      "file_count": 142,
      "node_count": 1203
    },
    "typescript": {
      "database": "typescript.db",
      "paths": ["assets/**/*.ts", "assets/**/*.tsx"],
      "indexed_at": "2026-03-02T16:00:00Z",
      "file_count": 87,
      "node_count": 456
    }
  }
}
```

### Benefits of Separate DBs

1. **Independent indexing** — Re-index Elixir without touching TypeScript
2. **Cleaner queries** — No cross-language noise in search results
3. **Smaller DB sizes** — Faster FTS5 searches
4. **Parallel indexing** — Index all languages concurrently
5. **Selective loading** — MCP can load only relevant language DBs

### Cross-Language Dependencies (Future)

For projects with cross-language calls (e.g., Elixir calling Rust NIFs):

```json
{
  "cross_references": [
    {
      "from": { "language": "elixir", "node": "module:MyApp.Native" },
      "to": { "language": "rust", "node": "function:my_nif:add/2" },
      "type": "nif_call"
    }
  ]
}
```

This is a **future enhancement** — not required for initial implementation.

---

## Proposed Architecture

### Directory Structure

```
crates/skelex-core/src/
├── languages/
│   ├── mod.rs              # LanguageSupport trait + registry
│   ├── elixir/
│   │   ├── mod.rs          # ElixirLanguage impl
│   │   ├── parser.rs       # Current parser.rs logic
│   │   └── skeleton.rs     # Current skeleton.rs logic
│   ├── rust/
│   │   ├── mod.rs          # RustLanguage impl
│   │   ├── parser.rs       # Rust-specific parsing
│   │   └── skeleton.rs     # Rust-specific skeletons
│   └── typescript/
│       └── ...
├── parser.rs               # Generic dispatcher (thin layer)
├── skeleton.rs             # Generic dispatcher (thin layer)
├── graph.rs                # Unchanged
├── storage.rs              # Unchanged (maybe add language field)
└── workspace.rs            # NEW: Multi-language workspace manager
```

### Core Trait Interface

```rust
pub trait LanguageSupport: Send + Sync {
    /// Language identifier (e.g., "elixir", "rust", "typescript")
    fn name(&self) -> &'static str;

    /// Display name (e.g., "Elixir", "Rust", "TypeScript")
    fn display_name(&self) -> &'static str;

    /// File extensions this language handles (without dot)
    fn file_extensions(&self) -> &[&'static str];

    /// Directories to ignore during file collection
    fn ignored_dirs(&self) -> &[&'static str];

    /// Get the tree-sitter language grammar
    fn tree_sitter_language(&self) -> tree_sitter::Language;

    /// Parse source code into a ParseResult
    fn parse_source(&self, source: &str, path: &Path) -> Result<ParseResult>;

    /// Generate a code skeleton at the given detail level
    fn generate_skeleton(&self, source: &str, detail: DetailLevel) -> Result<String>;

    /// Detect if a file belongs to this language (by extension or content)
    fn matches_file(&self, path: &Path) -> bool {
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| self.file_extensions().contains(&ext))
            .unwrap_or(false)
    }
}
```

### Language Registry

```rust
pub struct LanguageRegistry {
    languages: Vec<Box<dyn LanguageSupport>>,
}

impl LanguageRegistry {
    pub fn new() -> Self {
        let mut registry = Self { languages: vec![] };
        registry.register(Box::new(ElixirLanguage));
        // Future: registry.register(Box::new(RustLanguage));
        registry
    }

    pub fn detect_language(&self, path: &Path) -> Option<&dyn LanguageSupport> {
        self.languages.iter()
            .map(|l| l.as_ref())
            .find(|l| l.matches_file(path))
    }

    pub fn get_by_name(&self, name: &str) -> Option<&dyn LanguageSupport> {
        self.languages.iter()
            .map(|l| l.as_ref())
            .find(|l| l.name() == name)
    }

    pub fn all(&self) -> impl Iterator<Item = &dyn LanguageSupport> {
        self.languages.iter().map(|l| l.as_ref())
    }
}
```

### Workspace Manager (Multi-Language Support)

```rust
pub struct Workspace {
    root: PathBuf,
    manifest: WorkspaceManifest,
    storages: HashMap<String, Storage>,  // language_name -> Storage
}

impl Workspace {
    pub fn open(root: &Path) -> Result<Self> {
        let skelex_dir = root.join(".skelex");
        let manifest_path = skelex_dir.join("manifest.json");
        // Load or create manifest
        // Open all language DBs
    }

    pub fn index_language(&mut self, language: &str, patterns: &[String]) -> Result<()> {
        let lang = registry.get_by_name(language)?;
        let db_path = self.skelex_dir().join(format!("{}.db", language));
        let storage = Storage::new(&db_path)?;
        // Collect and parse files
        // Save to language-specific DB
    }

    pub fn query(&self, language: Option<&str>, query: &str) -> Result<Vec<GraphNode>> {
        match language {
            Some(lang) => self.storages.get(lang)?.search(query, limit),
            None => {
                // Search across all languages, merge results
            }
        }
    }
}
```

---

## CLI Changes

### Updated Index Command

```bash
# Index specific language (explicit)
skelex index lib/ --language elixir

# Auto-detect languages and index all
skelex index .

# Index multiple languages explicitly
skelex index lib/ --language elixir
skelex index assets/ --language typescript
```

### Updated Query Command

```bash
# Query specific language
skelex query "User" --language elixir

# Query all languages (default)
skelex query "User"
```

### New Workspace Command

```bash
# Show workspace status
skelex workspace status

# Output:
# Workspace: /path/to/project
# Languages indexed:
#   elixir:     142 files, 1203 nodes (indexed 2h ago)
#   typescript: 87 files, 456 nodes (indexed 5m ago)
```

---

## Implementation Plan

### Phase 1: Extract Trait (2 days)

1. Create `languages/mod.rs` with `LanguageSupport` trait
2. Move Elixir code to `languages/elixir/` (parser + skeleton)
3. Implement `ElixirLanguage` as first `LanguageSupport` impl
4. Update `lib.rs` exports to use new module structure
5. Update CLI to use registry for language detection

### Phase 2: Multi-DB Support (1 day)

1. Add `workspace.rs` with `Workspace` struct
2. Create `.skelex/` directory structure
3. Implement `manifest.json` read/write
4. Update `index` command to write per-language DBs
5. Update `query`/`stats` commands to work with workspace

### Phase 3: Add Second Language (2-3 days)

1. Add `tree-sitter-rust` dependency
2. Implement `RustLanguage` in `languages/rust/`
3. Map Rust concepts: `mod`, `fn`, `struct`, `impl`, `use`
4. Generate Rust skeleton output
5. Test with real Rust codebases

### Phase 4: CLI Polish (1 day)

1. Add `--language` flag to relevant commands
2. Add `workspace status` command
3. Update help text to be language-agnostic
4. Add language auto-detection logging

---

## Summary

| Aspect               | Current Status       | After Refactor               |
| -------------------- | -------------------- | ---------------------------- |
| Core graph model     | ✅ Language-agnostic | ✅ Unchanged                 |
| Storage layer        | ✅ Language-agnostic | ✅ Per-language DBs          |
| Parser layer         | ❌ Elixir-only       | ✅ Pluggable via trait       |
| Skeleton generation  | ❌ Elixir-only       | ✅ Pluggable via trait       |
| Multi-language repos | ❌ Not supported     | ✅ Separate DBs per language |
| Cross-language refs  | ❌ Not supported     | 🔮 Future enhancement        |
| **Total effort**     |                      | **~6-8 days**                |

### Key Design Decisions

1. **Separate DBs per language** — Cleaner than a single DB with language columns
2. **Trait-based pluggability** — Compile-time language support, no runtime plugins
3. **Workspace concept** — Single entry point for multi-language projects
4. **Backward compatible** — Single `skelex.db` still works for single-language projects
