High-level plan to build an Elixir dependency graph tool using Rust for performance, parsing with tree-sitter-elixir, and storing in SQLite. It must be pluggable to support other languages in the future. It should be usable like so:

```
toolname index /path/to/file
toolname index /paths/**/something
toolname index /stuff/*.ex
```

## Architecture Overview

Single binary with three phases: **Parse** (AST traversal → graph extraction), **Store** (SQLite with FTS5), **Visualize** (Graphviz SVG + web UI). Rust CLI handles orchestration; graph lib manages nodes/edges. Target: 10k modules in <30s.[1]

## Tech Stack

- **Parser**: tree-sitter-elixir (official grammar) via Rust `tree-sitter` crate.[1]
- **Graph**: `petgraph` crate for directed graph (modules → functions → calls).
- **Storage**: SQLite (`rusqlite` crate) with nodes/edges tables + FTS5 index.
- **Viz**: Graphviz (`dot` layout) → SVG; Tauri for interactive web viewer.
- **CLI**: `clap` for `build-graph`, `query`, `viz` commands.

## Data Model

```
Nodes: id, module, function, arity, file_path, line, signature
Edges: from_id, to_id, type (call|use|import|alias|implement)
```

- Node types: module, function, struct, protocol.
- Edge types track semantics: `call(MyMod.func/2)`, `use(MyMod)`, `alias(MyMod, as: X)`.[2]

## Phase 1: Parsing Pipeline

Walk project dir → parse `.ex/.exs` files → extract symbols.

```
1. Dir walk (ignore _build, deps)
2. For each file:
   │── tree-sitter parse → CST
   │── Query captures:
   │    ├── module declarations (`defmodule`)
   │    ├── function defs (`def/ defp`)
   │    ├── imports (`import MyMod`)
   │    ├── aliases (`alias MyMod as X`)
   │    ├── use/require (`use MyMod`)
   │    └── call sites (`X.func(args)`)
3. Resolve module prefixes via alias table
4. Emit Node/Edge events
```

Tree-sitter queries (`.scm` files):

```
(module) @module
(function name: (identifier) @func)
(call object: (identifier) @callee)
(alias target: (identifier) @target)
```

## Phase 2: Graph Construction

Process Node/Edge stream → petgraph → SQLite.

```
petgraph::DiGraph<Node, EdgeType>
├── Add nodes with stable IDs (module:function/arity)
├── Add edges with resolution:
│   └── MyAlias.func/2 → resolve(MyAlias) → real_module:function/2
└── Serialize:
    INSERT nodes ...; INSERT edges ...
    CREATE VIRTUAL TABLE search USING fts5(signature, file_path)
```

Parallelize with Rayon: parse N files concurrently, merge graphs.

## Phase 3: Query & Visualization

```
$ cargo run -- build path/to/project
$ cargo run -- viz project.db --open
$ cargo run -- query "Logger.debug" --mode centrality
```

**Graphviz output** (`dot -Tsvg`):

```
digraph G {
  "Elixir/MyApp.Foo.bar/1" → "Elixir/Logger.debug/2";
  "Elixir/MyApp" → "Elixir/MyApp.Foo" [style=dashed];
}
```

**Web UI** (Tauri + vis.js):

- Search bar (FTS5 + centrality ranking)
- Node explorer (expand adjacent)
- File tree sync

## Rust Crate Structure

```
Cargo.toml: [bin "elixir-graph"]
src/
├── main.rs (CLI)
├── parser.rs (tree-sitter queries)
├── graph.rs (petgraph ops)
├── storage.rs (rusqlite schema)
├── viz.rs (Graphviz + Tauri)
└── queries.scm (tree-sitter queries)
```

## Performance Targets

| Component   | Target         | Optimization               |
| ----------- | -------------- | -------------------------- |
| Parsing     | 5k files/sec   | Parallel Rayon workers     |
| Graph build | 100k edges/sec | Bulk SQLite inserts        |
| Query       | <100ms P95     | FTS5 + PageRank centrality |
| Viz export  | 10k nodes <5s  | Graphviz hierarchical      |

## MVP Milestones

1. **Week 1**: Parser POC → extract functions/calls from single file.
2. **Week 2**: Multi-file graph + SQLite.
3. **Week 3**: Graphviz export + alias resolution.
4. **Week 4**: Tauri UI + FTS5 search.

## Tree-sitter Queries Needed

```
(query-defun)  ; function definitions
(call
  object: (identifier) @callee.module
  name: (identifier) @callee.name) @call
(alias
  target: (identifier) @target
  alias: (identifier) @alias)
(use target: (identifier) @use)
```

This gives you vexp-like functionality: local SQLite graph with function-level granularity, aware of Elixir's `use`/alias/import semantics, and interactive visualization.[2][1]

Sources
[1] Elixir grammar for tree-sitter - GitHub https://github.com/elixir-lang/tree-sitter-elixir
[2] tree-sitter-elixir/docs/parser.md at main - GitHub https://github.com/elixir-lang/tree-sitter-elixir/blob/main/docs/parser.md
