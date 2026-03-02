# Skelex Standards Compliance Plan

This document outlines the implementation plan to align skelex with the Rust Hard Constraints Guide.

## Current State Analysis

### Current Structure
```
skelex/
├── Cargo.toml          # single package
├── src/
│   ├── main.rs         # 515 lines - CLI + all cmd_* handlers
│   ├── graph.rs        # DependencyGraph, GraphNode, GraphEdge
│   ├── parser.rs       # tree-sitter parsing
│   ├── skeleton.rs     # code skeleton generation
│   ├── storage.rs      # SQLite persistence
│   ├── viz.rs          # visualization output
│   └── mcp/
│       ├── mod.rs
│       ├── capsule.rs
│       ├── protocol.rs
│       ├── server.rs
│       └── tools.rs
└── tests/
    ├── cli_tests.rs
    ├── mcp_protocol_tests.rs
    └── mcp_tools_tests.rs
```

### Key Gaps

| Standard | Current State | Gap |
|----------|--------------|-----|
| Workspace structure | Single package | Need `crates/` layout |
| Module boundaries | Flat files in `src/` | Need `modules/` with `actions/`, `repo/` |
| Action pattern | `cmd_*` functions in main.rs | Need `execute(ctx) -> Result<T, AppError>` |
| Architecture tests | None | Need structural validation tests |
| Error handling | `anyhow::Result` everywhere | Need `thiserror` + `AppError` |
| Tracing | Basic subscriber | Need structured spans per operation |
| lib.rs boundaries | None | Need re-export-only lib.rs per module |
| CI guardrails | None | Need justfile + cargo-deny |

---

## Phase 1: Foundation (Workspace + Error Types)

### 1.1 Convert to Workspace Structure

**Target layout:**
```
skelex/
├── Cargo.toml                    # [workspace]
├── crates/
│   ├── skelex-core/              # domain logic
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs            # re-exports only
│   │       ├── error.rs          # AppError with thiserror
│   │       ├── graph/
│   │       │   ├── mod.rs
│   │       │   ├── node.rs
│   │       │   └── edge.rs
│   │       ├── parser/
│   │       │   ├── mod.rs
│   │       │   ├── elixir.rs
│   │       │   └── types.rs
│   │       ├── skeleton/
│   │       │   ├── mod.rs
│   │       │   └── builder.rs
│   │       └── storage/
│   │           ├── mod.rs
│   │           └── sqlite.rs
│   ├── skelex-mcp/               # MCP server
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── capsule.rs
│   │       ├── protocol.rs
│   │       ├── server.rs
│   │       └── tools.rs
│   └── skelex-cli/               # binary
│       ├── Cargo.toml
│       └── src/
│           ├── main.rs           # CLI entry, dispatch only
│           ├── context.rs        # AppContext
│           └── commands/
│               ├── mod.rs
│               ├── index.rs      # pub async fn execute(ctx) -> Result<IndexResult, AppError>
│               ├── query.rs
│               ├── stats.rs
│               ├── callers.rs
│               ├── callees.rs
│               ├── viz.rs
│               ├── mcp.rs
│               └── setup.rs
└── justfile
```

### 1.2 Implement AppError

```rust
// crates/skelex-core/src/error.rs
use thiserror::Error;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("Parse error: {message}")]
    Parse { message: String, file: Option<String>, line: Option<usize> },

    #[error("Storage error: {0}")]
    Storage(#[from] rusqlite::Error),

    #[error("Database not found: {path}")]
    DatabaseNotFound { path: String },

    #[error("No files found matching pattern: {pattern}")]
    NoFilesFound { pattern: String },

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Graph error: {message}")]
    Graph { message: String },

    #[error("MCP protocol error: {message}")]
    McpProtocol { message: String },

    #[error("Validation error: {message}")]
    Validation { message: String },
}
```

### 1.3 Workspace Cargo.toml

```toml
[workspace]
members = ["crates/skelex-core", "crates/skelex-mcp", "crates/skelex-cli"]
resolver = "2"

[workspace.dependencies]
# Parsing
tree-sitter = "0.22"
tree-sitter-elixir = "0.2"

# Graph
petgraph = "0.6"

# Storage
rusqlite = { version = "0.31", features = ["bundled", "vtab"] }

# Parallelism
rayon = "1.8"

# File walking
walkdir = "2.4"
glob = "0.3"

# Serialization
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"

# Error handling
thiserror = "1.0"

# Logging
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["json", "env-filter"] }

# Async
tokio = { version = "1.0", features = ["full", "io-std"] }
async-trait = "0.1"
futures = "0.3"
axum = "0.7"
tower-http = { version = "0.5", features = ["cors"] }

# CLI
clap = { version = "4.4", features = ["derive"] }
open = "5.0"

[workspace.dev-dependencies]
tempfile = "3.10"
assert_cmd = "2.0"
predicates = "3.1"
assert_fs = "1.1"
```

---

## Phase 2: Action Pattern + Context

### 2.1 AppContext

```rust
// crates/skelex-cli/src/context.rs
use skelex_core::storage::Storage;
use std::sync::Arc;

pub struct AppContext {
    pub storage: Arc<Storage>,
    pub verbose: bool,
}

impl AppContext {
    pub fn new(storage: Storage, verbose: bool) -> Self {
        Self {
            storage: Arc::new(storage),
            verbose,
        }
    }
}
```

### 2.2 Command Action Pattern

Each command becomes:

```rust
// crates/skelex-cli/src/commands/stats.rs
use skelex_core::{error::AppError, storage::Stats};
use crate::context::AppContext;

pub struct StatsInput {
    pub database: std::path::PathBuf,
}

pub struct StatsResult {
    pub stats: Stats,
}

pub fn execute(input: StatsInput) -> Result<StatsResult, AppError> {
    let storage = skelex_core::storage::Storage::open(&input.database)?;
    let stats = storage.get_stats()?;
    Ok(StatsResult { stats })
}
```

### 2.3 Main.rs Becomes Dispatch Only

```rust
// crates/skelex-cli/src/main.rs
mod commands;
mod context;

fn main() -> Result<(), AppError> {
    let cli = Cli::parse();
    setup_tracing(cli.verbose);

    match cli.command {
        Commands::Stats { database } => {
            let result = commands::stats::execute(commands::stats::StatsInput { database })?;
            print_stats(&result.stats);
        }
        // ... other commands
    }
    Ok(())
}
```

---

## Phase 3: Architecture as Tests

### 3.1 Structure Validation Tests

```rust
// crates/skelex-cli/tests/structure.rs
use std::{fs, path::Path};

const COMMANDS: &[&str] = &[
    "index", "query", "stats", "callers", "callees", "viz", "mcp", "setup"
];

#[test]
fn validate_command_structure() {
    let commands_dir = Path::new("src/commands");
    assert!(commands_dir.exists(), "commands/ directory must exist");

    for cmd in COMMANDS {
        let cmd_file = commands_dir.join(format!("{}.rs", cmd));
        assert!(cmd_file.exists(), "Missing command file: {}.rs", cmd);
    }
}

#[test]
fn each_command_has_execute_function() {
    let commands_dir = Path::new("src/commands");

    for cmd in COMMANDS {
        let cmd_file = commands_dir.join(format!("{}.rs", cmd));
        if cmd_file.exists() {
            let src = fs::read_to_string(&cmd_file).unwrap();
            assert!(
                src.contains("pub fn execute") || src.contains("pub async fn execute"),
                "{}.rs must have a `pub fn execute` or `pub async fn execute`",
                cmd
            );
        }
    }
}

#[test]
fn commands_return_result_with_app_error() {
    let commands_dir = Path::new("src/commands");

    for cmd in COMMANDS {
        let cmd_file = commands_dir.join(format!("{}.rs", cmd));
        if cmd_file.exists() {
            let src = fs::read_to_string(&cmd_file).unwrap();
            assert!(
                src.contains("AppError") || src.contains("Result<"),
                "{}.rs execute must return Result<T, AppError>",
                cmd
            );
        }
    }
}

#[test]
fn no_direct_println_in_commands() {
    let commands_dir = Path::new("src/commands");

    for cmd in COMMANDS {
        let cmd_file = commands_dir.join(format!("{}.rs", cmd));
        if cmd_file.exists() {
            let src = fs::read_to_string(&cmd_file).unwrap();
            let println_count = src.matches("println!").count();
            assert_eq!(
                println_count, 0,
                "{}.rs should not use println! - return data to main.rs",
                cmd
            );
        }
    }
}
```

### 3.2 Core Crate Structure Tests

```rust
// crates/skelex-core/tests/structure.rs
use std::path::Path;

const MODULES: &[&str] = &["graph", "parser", "skeleton", "storage"];

#[test]
fn validate_core_modules() {
    for module in MODULES {
        let module_dir = Path::new("src").join(module);
        assert!(module_dir.exists() || Path::new("src").join(format!("{}.rs", module)).exists(),
            "Module {} must exist as dir or file", module);
    }
}

#[test]
fn lib_rs_is_reexports_only() {
    let lib_content = std::fs::read_to_string("src/lib.rs").unwrap();
    
    // Should primarily contain `pub mod` and `pub use`
    let lines: Vec<&str> = lib_content.lines()
        .filter(|l| !l.trim().is_empty() && !l.trim().starts_with("//"))
        .collect();
    
    for line in &lines {
        let trimmed = line.trim();
        assert!(
            trimmed.starts_with("pub mod")
                || trimmed.starts_with("pub use")
                || trimmed.starts_with("mod")
                || trimmed.starts_with("use")
                || trimmed.starts_with("#"),
            "lib.rs should only have module declarations and re-exports, found: {}",
            line
        );
    }
}
```

---

## Phase 4: Idiomatic Rust Patterns

### 4.1 Type-Safe IDs (Newtype Pattern)

```rust
// crates/skelex-core/src/graph/node.rs
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NodeId(String);

impl NodeId {
    pub fn module(name: &str) -> Self {
        Self(format!("module:{}", name))
    }

    pub fn function(module: &str, func: &str, arity: usize) -> Self {
        Self(format!("function:{}:{}/{}", module, func, arity))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for NodeId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
```

### 4.2 Builder Pattern for Complex Types

```rust
// crates/skelex-core/src/graph/node.rs
pub struct GraphNodeBuilder {
    module: String,
    function: Option<String>,
    arity: Option<usize>,
    file_path: Option<String>,
    line: Option<usize>,
    is_private: bool,
}

impl GraphNodeBuilder {
    pub fn module(name: impl Into<String>) -> Self {
        Self {
            module: name.into(),
            function: None,
            arity: None,
            file_path: None,
            line: None,
            is_private: false,
        }
    }

    pub fn function(mut self, name: impl Into<String>) -> Self {
        self.function = Some(name.into());
        self
    }

    pub fn arity(mut self, arity: usize) -> Self {
        self.arity = Some(arity);
        self
    }

    pub fn file(mut self, path: impl Into<String>) -> Self {
        self.file_path = Some(path.into());
        self
    }

    pub fn line(mut self, line: usize) -> Self {
        self.line = Some(line);
        self
    }

    pub fn private(mut self) -> Self {
        self.is_private = true;
        self
    }

    pub fn build(self) -> GraphNode {
        GraphNode {
            id: match (&self.function, self.arity) {
                (Some(f), Some(a)) => NodeId::function(&self.module, f, a),
                _ => NodeId::module(&self.module),
            },
            node_type: if self.function.is_some() { NodeType::Function } else { NodeType::Module },
            module: self.module,
            function: self.function,
            arity: self.arity,
            file_path: self.file_path,
            line: self.line,
            is_private: self.is_private,
        }
    }
}
```

### 4.3 NonZero Types for Validated Input

```rust
// crates/skelex-cli/src/commands/query.rs
use std::num::NonZeroUsize;

pub struct QueryInput {
    pub query: String,
    pub database: std::path::PathBuf,
    pub mode: QueryMode,
    pub limit: NonZeroUsize,  // Cannot be 0
}
```

### 4.4 Structured Tracing

```rust
// crates/skelex-cli/src/commands/index.rs
use tracing::{info_span, Instrument};

pub async fn execute(input: IndexInput) -> Result<IndexResult, AppError> {
    let span = info_span!(
        "cmd.index",
        patterns = ?input.patterns,
        output = %input.output.display(),
        "file_count" = tracing::field::Empty,
        "duration_ms" = tracing::field::Empty,
    );

    async move {
        let start = std::time::Instant::now();
        let files = parser::collect_files(&input.patterns)?;
        
        tracing::Span::current().record("file_count", files.len());
        
        // ... indexing logic ...
        
        tracing::Span::current().record("duration_ms", start.elapsed().as_millis() as u64);
        
        Ok(IndexResult { /* ... */ })
    }
    .instrument(span)
    .await
}
```

---

## Phase 5: CI/CD Guardrails

### 5.1 Justfile

```makefile
# justfile

default:
    @just --list

# Run all checks
check:
    cargo fmt --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace --doc
    cargo nextest run --workspace

# Run structure tests
structure:
    cargo test -p skelex-cli structure -- --nocapture
    cargo test -p skelex-core structure -- --nocapture

# Format code
fmt:
    cargo fmt --all

# Full CI run
ci: check structure
    cargo tarpaulin --workspace --out Html

# Build release
build:
    cargo build --release

# Run with verbose logging
run *args:
    RUST_LOG=debug cargo run -- {{args}}
```

### 5.2 Cargo Deny Config

```toml
# deny.toml
[advisories]
db-path = "~/.cargo/advisory-db"
db-urls = ["https://github.com/rustsec/advisory-db"]
vulnerability = "deny"
unmaintained = "warn"
yanked = "warn"
notice = "warn"

[licenses]
unlicensed = "deny"
allow = ["MIT", "Apache-2.0", "BSD-3-Clause", "ISC", "Zlib"]

[bans]
multiple-versions = "warn"
wildcards = "deny"
```

---

## Implementation Order

### Sprint 1: Foundation (Est. 4-6 hours)
1. Create workspace `Cargo.toml`
2. Create `crates/skelex-core/` with error.rs
3. Move graph.rs, parser.rs, skeleton.rs, storage.rs → core
4. Update imports, ensure `cargo check` passes

### Sprint 2: CLI Restructure (Est. 4-6 hours)
1. Create `crates/skelex-cli/` 
2. Extract commands from main.rs to `commands/*.rs`
3. Implement `execute(input) -> Result<Output, AppError>` pattern
4. Create AppContext (even if minimal initially)

### Sprint 3: MCP Crate (Est. 2-3 hours)
1. Create `crates/skelex-mcp/`
2. Move mcp/* files
3. Update server to use skelex-core types

### Sprint 4: Architecture Tests (Est. 2-3 hours)
1. Create `crates/skelex-cli/tests/structure.rs`
2. Create `crates/skelex-core/tests/structure.rs`
3. Ensure tests pass with new structure

### Sprint 5: Idiomatic Patterns (Est. 3-4 hours)
1. Introduce `NodeId` newtype
2. Add builder pattern for GraphNode
3. Convert limit args to NonZeroUsize
4. Add structured tracing spans

### Sprint 6: CI/CD (Est. 1-2 hours)
1. Create `justfile`
2. Add `deny.toml`
3. Update any existing CI config

---

## Migration Strategy

**Incremental, not big-bang:**

1. Keep the binary working at all times
2. Use `#[path = "..."]` temporarily if needed during transition
3. Run existing tests after each step
4. Commit after each working state

**Backwards compatibility:**
- CLI interface stays identical
- Database format unchanged
- MCP protocol unchanged

---

## Success Criteria

- [ ] `cargo check --workspace` passes
- [ ] All existing tests pass
- [ ] `just structure` passes (architecture tests)
- [ ] `just check` passes (clippy, fmt, tests)
- [ ] No `anyhow::Result` in core crate (only `Result<T, AppError>`)
- [ ] Each command file has exactly one `execute` function
- [ ] `lib.rs` files contain only `pub mod` and `pub use`
- [ ] No `println!` in command implementations
