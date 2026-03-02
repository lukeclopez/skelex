# Skelex

A high-performance Elixir dependency graph analyzer built in Rust. Uses tree-sitter for parsing, petgraph for graph construction, and SQLite with FTS5 for storage and search.

## Features

- **Fast Parsing**: Parallel parsing of Elixir files using tree-sitter and Rayon
- **Comprehensive Analysis**: Extracts modules, functions, imports, aliases, uses, and call sites
- **Full-Text Search**: FTS5-powered search with centrality ranking
- **Visualization**: Graphviz SVG export with module clustering
- **Dependency Tracking**: Find callers and callees at any depth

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

### Index Elixir Files

Build a dependency graph from your Elixir project:

```bash
# Index a directory
skelex index /path/to/elixir/project

# Index with glob patterns
skelex index "lib/**/*.ex"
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

| Field      | Description                           |
|------------|---------------------------------------|
| id         | Unique identifier                     |
| node_type  | module, function, struct, protocol    |
| module     | Module name (e.g., MyApp.Accounts)    |
| function   | Function name (for function nodes)    |
| arity      | Function arity                        |
| file_path  | Source file path                      |
| line       | Line number in source                 |
| is_private | Whether function is private (defp)    |

### Edges

| Type      | Description                                |
|-----------|--------------------------------------------|
| call      | Function calls another function            |
| use       | Module uses another module                 |
| import    | Module imports another module              |
| alias     | Module aliases another module              |
| implement | Protocol implementation                    |
| contains  | Module contains a function                 |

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

| Component   | Target         | Notes                      |
|-------------|----------------|----------------------------|
| Parsing     | 5k files/sec   | Parallel with Rayon        |
| Graph build | 100k edges/sec | Bulk SQLite inserts        |
| Query       | <100ms P95     | FTS5 + centrality index    |
| Viz export  | 10k nodes <5s  | Graphviz hierarchical      |

## Architecture

```
src/
├── main.rs      # CLI (clap)
├── parser.rs    # tree-sitter Elixir parsing
├── graph.rs     # petgraph operations
├── storage.rs   # SQLite schema + FTS5
└── viz.rs       # Graphviz + JSON export
```

## Extensibility

Skelex is designed to support additional languages. The parser module uses tree-sitter grammars, making it straightforward to add support for:

- Erlang (tree-sitter-erlang)
- Ruby (similar syntax patterns)
- Other BEAM languages

## Troubleshooting

### "Failed to run 'dot' command"

Install Graphviz or use `--format dot` / `--format json` to skip SVG generation.

### "No Elixir files found"

Check your path patterns. Use quotes around globs:
```bash
skelex index "lib/**/*.ex"  # Correct
skelex index lib/**/*.ex    # Shell may expand incorrectly
```

### Slow indexing

Reduce parallelism if memory is constrained:
```bash
skelex index /path -j 2
```

## License

MIT
