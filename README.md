# Skelex

A high-performance, multi-language dependency graph analyzer built in Rust. Uses tree-sitter for parsing, petgraph for graph construction, and SQLite with FTS5 for storage and search. Languages are pluggable — add support for new languages by implementing the `LanguageSupport` trait.

## Features

- **Multi-Language**: Pluggable language support with auto-detection by file extension
- **Fast Parsing**: Parallel parsing of files using tree-sitter and Rayon
- **Comprehensive Analysis**: Extracts modules, functions, imports, aliases, uses, and call sites
- **Full-Text Search**: FTS5-powered search with centrality ranking
- **Visualization**: Graphviz SVG export with module clustering
- **Dependency Tracking**: Find callers and callees at any depth
- **MCP Server**: AI agent integration via Model Context Protocol

## Installation

### Prerequisites

- **Rust** (1.70+): Install via [rustup](https://rustup.rs/)
- **Graphviz** (optional, for SVG output):

  ```bash
  # macOS
  brew install graphviz

  # Ubuntu/Debian
  sudo apt install graphviz

  # Arch Linux
  sudo pacman -S graphviz
  ```

### Build from Source

```bash
git clone https://github.com/yourusername/skelex.git
cd skelex
cargo build --release
```

The binary will be at `target/release/skelex`.

## Usage

### Index Source Files

Build a dependency graph from your project. Skelex auto-detects the language from file extensions:

```bash
# Index a directory (auto-detects all supported languages)
skelex index /path/to/project

# Index with glob patterns
skelex index "lib/**/*.ex"
skelex index "src/**/*.rs"
skelex index lib/my_app/*.ex test/**/*.exs

# Specify output database
skelex index /path/to/project -o myproject.db

# Control parallelism
skelex index /path/to/project -j 4
```

### Query the Graph

Search for modules, functions, or patterns:

```bash
# Full-text search (FTS5 syntax)
skelex query "Logger"
skelex query "GenServer.call"

# Search by centrality (most connected)
skelex query "Controller" --mode centrality

# Find dependencies of a module
skelex query "MyApp.Repo" --mode dependencies

# Find dependents (what uses this)
skelex query "MyApp.Repo" --mode dependents

# Limit results
skelex query "handle_" -n 50
```

### Find Callers/Callees

Trace function call chains:

```bash
# Find what calls a function
skelex callers "MyApp.Repo.get/2"
skelex callers "MyApp.Repo.get/2" -d 3  # 3 levels deep

# Find what a function calls
skelex callees "MyApp.Web.Controller.index/2"
skelex callees "MyApp.Web.Controller.index/2" -d 2
```

### Visualize

Generate graph visualizations:

```bash
# Generate SVG (requires Graphviz)
skelex viz skelex.db -o graph.svg

# Generate DOT format (no Graphviz needed)
skelex viz skelex.db -o graph.dot -F dot

# Generate JSON for custom visualization
skelex viz skelex.db -o graph.json -F json

# Filter to specific modules
skelex viz skelex.db --filter "MyApp.Web" -o web.svg

# Open in default viewer after generation
skelex viz skelex.db --open
```

### Statistics

View codebase statistics:

```bash
skelex stats skelex.db
```

Output:

```
=== Skelex Statistics ===

Modules:   45
Functions: 312
Edges:     1847
Files:     23

Top modules by connections:
  1. MyApp.Repo (156 connections)
  2. MyApp.Web.Router (89 connections)
  3. MyApp.Accounts (67 connections)
```

## Data Model

### Nodes

| Field      | Description                        |
| ---------- | ---------------------------------- |
| id         | Unique identifier                  |
| node_type  | module, function, struct, protocol |
| module     | Module name (e.g., MyApp.Accounts) |
| function   | Function name (for function nodes) |
| arity      | Function arity                     |
| file_path  | Source file path                   |
| line       | Line number in source              |
| is_private | Whether function is private (defp) |

### Edges

| Type      | Description                     |
| --------- | ------------------------------- |
| call      | Function calls another function |
| use       | Module uses another module      |
| import    | Module imports another module   |
| alias     | Module aliases another module   |
| implement | Protocol implementation         |
| contains  | Module contains a function      |

## Search Syntax

Skelex uses SQLite FTS5 for search. Supported syntax:

```bash
# Simple term
skelex query "Logger"

# Phrase search
skelex query '"handle_call"'

# Prefix search
skelex query "MyApp*"

# Boolean operators
skelex query "Logger OR IO"
skelex query "GenServer AND call"
skelex query "NOT private"

# Column-specific search
skelex query "module:MyApp.Accounts"
skelex query "function:handle_*"
```

## Output Formats

### SVG (Default)

Colored graph with:

- **Blue boxes**: Modules
- **Green ellipses**: Public functions
- **Gray ellipses**: Private functions
- **Orange hexagons**: Structs
- **Purple diamonds**: Protocols

Edge styles indicate relationship type.

### DOT

Raw Graphviz DOT format for custom processing:

```bash
skelex viz db.sqlite -F dot -o graph.dot
dot -Tpng graph.dot -o graph.png  # Convert to PNG
```

### JSON

Machine-readable format for custom visualization tools:

```json
{
  "nodes": [
    {
      "id": "module:MyApp.Accounts",
      "label": "MyApp.Accounts",
      "node_type": "module",
      "module": "MyApp.Accounts",
      "file_path": "lib/my_app/accounts.ex",
      "line": 1
    }
  ],
  "edges": [
    {
      "from": "function:MyApp.Accounts:get_user/1",
      "to": "function:MyApp.Repo:get/2",
      "edge_type": "call",
      "line": 15
    }
  ]
}
```

## Performance

| Component   | Target         | Notes                   |
| ----------- | -------------- | ----------------------- |
| Parsing     | 5k files/sec   | Parallel with Rayon     |
| Graph build | 100k edges/sec | Bulk SQLite inserts     |
| Query       | <100ms P95     | FTS5 + centrality index |
| Viz export  | 10k nodes <5s  | Graphviz hierarchical   |

## MCP Server (AI Agent Integration)

Skelex includes an MCP (Model Context Protocol) server that allows AI coding agents like Claude Code, Cursor, Windsurf, and others to efficiently explore your codebase.

### Starting the MCP Server

```bash
# Start in stdio mode (for direct agent integration)
skelex mcp --stdio

# Start HTTP server on port 7821
skelex mcp --port 7821

# With custom database
skelex mcp --database myproject.db --stdio
```

### Quick Setup

Generate agent configuration files automatically:

```bash
skelex setup
```

This creates:

- `.windsurf/mcp.json` - Windsurf configuration
- `.cursor/mcp.json` - Cursor configuration
- `.claude/CLAUDE.md` - Claude instructions

### Agent Configuration

Or add manually to your agent's MCP configuration:

**Windsurf** (`.windsurf/mcp.json`):

```json
{
  "mcpServers": {
    "skelex": {
      "command": "skelex",
      "args": ["mcp", "--stdio"],
      "alwaysAllow": [
        "search_code",
        "index_status",
        "find_callers",
        "find_callees",
        "get_impact_graph",
        "get_skeleton"
      ]
    }
  }
}
```

**Cursor** (`.cursor/mcp.json`):

```json
{
  "mcpServers": {
    "skelex": {
      "command": "skelex",
      "args": ["mcp", "--stdio"]
    }
  }
}
```

### Available MCP Tools

| Tool                  | Description                                                                               |
| --------------------- | ----------------------------------------------------------------------------------------- |
| `search_code`         | Full-text search with FTS5 syntax, centrality ranking, dependency/dependent modes         |
| `index_status`        | Get codebase statistics: modules, functions, edges, files, top connected modules          |
| `find_callers`        | Find all functions that call a given function (multi-level)                               |
| `find_callees`        | Find all functions a given function calls (multi-level)                                   |
| `get_impact_graph`    | Show blast radius of changes with tree/list/mermaid output                                |
| `get_skeleton`        | Token-efficient file skeletons (70-96% reduction)                                         |
| `get_context_capsule` | **Smart context** - pivot files in full, supporting files as skeletons (65-90% reduction) |

### Example Tool Usage

**Impact Analysis** (before refactoring):

```
get_impact_graph(symbol: "MyApp.Repo.get/2", depth: 3, format: "tree")
```

**Token-Efficient Skeletons**:

```
get_skeleton(files: ["lib/my_app/accounts.ex"], detail: "standard")
```

Output includes token reduction stats:

```
// Token reduction: ~85% (500 -> 75 tokens)

defmodule MyApp.Accounts do
  @doc "Gets a user by ID"
  @spec get_user(integer()) :: User.t() | nil
  def get_user(arg1)

  defp validate_email(arg1)
end
```

**Context Capsules** (smart context for tasks):

```
get_context_capsule(query: "add rate limiting to auth", max_tokens: 8000)
```

Returns pivot files (most relevant) in full and supporting files as skeletons:

```
=== Context Capsule for 'add rate limiting to auth' ===
Tokens: 2100 used, 6100 saved (74% reduction)

## Pivot Files (full content)
### lib/my_app/auth.ex (800 tokens)
// Reason: Direct match for 'auth' (3 functions)
defmodule MyApp.Auth do
  # Full file content...
end

## Supporting Files (skeletons)
### lib/my_app/rate_limiter.ex (120 tokens, standard detail)
defmodule MyApp.RateLimiter do
  def check_rate(arg1, arg2)
  def reset_bucket(arg1)
end
```

## Architecture

```
src/
├── main.rs      # CLI (clap)
├── parser.rs    # tree-sitter language dispatch
├── graph.rs     # petgraph operations
├── storage.rs   # SQLite schema + FTS5
├── skeleton.rs  # Token-efficient skeleton generation
├── viz.rs       # Graphviz + JSON export
└── mcp/
    ├── mod.rs       # MCP module root
    ├── protocol.rs  # JSON-RPC 2.0 types
    ├── server.rs    # stdio transport
    ├── tools.rs     # Tool implementations
    └── capsule.rs   # Context capsule generation
```

## Pluggable Languages

Skelex uses a trait-based system for language support. Each language implements the `LanguageSupport` trait, providing:

- File extension matching
- Tree-sitter grammar
- Source code parsing into `ParseResult`
- Skeleton generation at various detail levels

### Currently Supported

| Language | Extensions    | Status          |
| -------- | ------------- | --------------- |
| Elixir   | `.ex`, `.exs` | ✅ Full support |
| Rust     | `.rs`         | ✅ Full support |

### Adding a New Language

1. Create a new module under `crates/skelex-core/src/languages/<language>/`
2. Implement the `LanguageSupport` trait
3. Register it in `LanguageRegistry::new()`

See `crates/skelex-core/src/languages/` for examples.

## Troubleshooting

### "Failed to run 'dot' command"

Install Graphviz or use `--format dot` / `--format json` to skip SVG generation.

### "No supported files found"

Check your path patterns and that the file extensions match a supported language. Use quotes around globs:

```bash
skelex index "lib/**/*.ex"   # Correct
skelex index "src/**/*.rs"   # Correct
skelex index lib/**/*.ex     # Shell may expand incorrectly
```

### Slow indexing

Reduce parallelism if memory is constrained:

```bash
skelex index /path -j 2
```

## License

MIT
