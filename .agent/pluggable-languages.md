# Codebase Architecture Analysis

Since the codebase has changed a bit since this was generated, the first step, before implementing this plan, is to reanalyze the codebase and update this document.

## Current Structure Overview

The codebase has a **moderately coupled** design with clear separation of concerns:

| Layer        | File                                                                                      | Responsibility                                                                                                                                                                                                                                                                                                     |
| ------------ | ----------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| **Parsing**  | [parser.rs](cci:7://file:///Users/lukelopez/Development/skelex/src/parser.rs:0:0-0:0)     | Elixir-specific tree-sitter queries, extracts AST into domain structs                                                                                                                                                                                                                                              |
| **Graph**    | [graph.rs](cci:7://file:///Users/lukelopez/Development/skelex/src/graph.rs:0:0-0:0)       | Language-agnostic graph structures ([GraphNode](cci:2://file:///Users/lukelopez/Development/skelex/src/graph.rs:15:0-24:1), [GraphEdge](cci:2://file:///Users/lukelopez/Development/skelex/src/graph.rs:93:0-96:1), [DependencyGraph](cci:2://file:///Users/lukelopez/Development/skelex/src/graph.rs:98:0-102:1)) |
| **Storage**  | [storage.rs](cci:7://file:///Users/lukelopez/Development/skelex/src/storage.rs:0:0-0:0)   | Language-agnostic SQLite persistence                                                                                                                                                                                                                                                                               |
| **Skeleton** | [skeleton.rs](cci:7://file:///Users/lukelopez/Development/skelex/src/skeleton.rs:0:0-0:0) | Elixir-specific skeleton generation                                                                                                                                                                                                                                                                                |
| **CLI/Main** | [main.rs](cci:7://file:///Users/lukelopez/Development/skelex/src/main.rs:0:0-0:0)         | Orchestration, some Elixir-specific strings                                                                                                                                                                                                                                                                        |

---

## Pluggability Assessment

### ✅ **Already Language-Agnostic**

- **[graph.rs](cci:7://file:///Users/lukelopez/Development/skelex/src/graph.rs:0:0-0:0)** — `NodeType`, `EdgeType`, [GraphNode](cci:2://file:///Users/lukelopez/Development/skelex/src/graph.rs:15:0-24:1), [GraphEdge](cci:2://file:///Users/lukelopez/Development/skelex/src/graph.rs:93:0-96:1), [DependencyGraph](cci:2://file:///Users/lukelopez/Development/skelex/src/graph.rs:98:0-102:1) are completely generic. No Elixir concepts leak in.
- **[storage.rs](cci:7://file:///Users/lukelopez/Development/skelex/src/storage.rs:0:0-0:0)** — Pure persistence layer, works with graph abstractions.
- **MCP/viz modules** — Operate on graph data, not source language.

### ⚠️ **Tightly Coupled to Elixir**

1. **[parser.rs](cci:7://file:///Users/lukelopez/Development/skelex/src/parser.rs:0:0-0:0)** — Hardcoded:
   - `tree_sitter_elixir::language()` (line 10)
   - Elixir file extensions `.ex`/`.exs` (lines 122-124)
   - Elixir-specific queries: `defmodule`, `def/defp`, `alias`, `use`, `import`
   - Elixir ignore dirs: `_build`, `deps`, `.elixir_ls`

2. **[skeleton.rs](cci:7://file:///Users/lukelopez/Development/skelex/src/skeleton.rs:0:0-0:0)** — Entirely Elixir-specific:
   - Same tree-sitter queries for Elixir constructs
   - Output format is valid Elixir syntax

3. **[main.rs](cci:7://file:///Users/lukelopez/Development/skelex/src/main.rs:0:0-0:0)** — Minor coupling:
   - CLI description says "Elixir dependency graph analyzer" (line 16)
   - Log message "Found {} Elixir files" (line 228)

---

## Difficulty Rating: **Moderate** (3-5 days of work)

### What Would Be Needed

```
src/
├── languages/
│   ├── mod.rs           # LanguageSupport trait
│   ├── elixir.rs        # Current parser.rs logic
│   └── rust.rs          # New language
├── parser.rs            # Generic dispatcher
└── skeleton/
    ├── mod.rs           # SkeletonGenerator trait
    ├── elixir.rs        # Current skeleton.rs
    └── rust.rs          # New language
```

### Proposed Trait Interface

```rust
pub trait LanguageSupport {
    fn name(&self) -> &'static str;
    fn file_extensions(&self) -> &[&'static str];
    fn ignored_dirs(&self) -> &[&'static str];
    fn tree_sitter_language(&self) -> tree_sitter::Language;
    fn parse_source(&self, source: &str, path: &Path) -> Result<ParseResult>;
    fn generate_skeleton(&self, source: &str, detail: DetailLevel) -> Result<String>;
}
```

### Key Refactoring Steps

1. **Extract trait** from [parser.rs](cci:7://file:///Users/lukelopez/Development/skelex/src/parser.rs:0:0-0:0) — move Elixir logic to `languages/elixir.rs`
2. **Registry pattern** — detect language by extension or explicit flag
3. **Make [ParseResult](cci:2://file:///Users/lukelopez/Development/skelex/src/parser.rs:13:0-21:1) generic enough** — current structs ([FunctionDecl](cci:2://file:///Users/lukelopez/Development/skelex/src/parser.rs:31:0-37:1), [ModuleDecl](cci:2://file:///Users/lukelopez/Development/skelex/src/parser.rs:24:0-28:1), etc.) map well to most languages
4. **Parameterize CLI** — add `--language` flag or auto-detect

---

## Summary

| Aspect              | Status                                     |
| ------------------- | ------------------------------------------ |
| Core graph model    | ✅ Fully pluggable                         |
| Storage layer       | ✅ Fully pluggable                         |
| Parser layer        | ❌ Needs trait extraction                  |
| Skeleton generation | ❌ Needs trait extraction                  |
| Effort estimate     | ~3-5 days for clean multi-language support |

The **graph and storage layers are already language-agnostic** — this is good design. The main work is refactoring [parser.rs](cci:7://file:///Users/lukelopez/Development/skelex/src/parser.rs:0:0-0:0) and [skeleton.rs](cci:7://file:///Users/lukelopez/Development/skelex/src/skeleton.rs:0:0-0:0) behind a trait interface. The [ParseResult](cci:2://file:///Users/lukelopez/Development/skelex/src/parser.rs:13:0-21:1) struct is reasonably generic (modules, functions, calls, imports) and would work for most languages with minor additions (e.g., `ClassDecl` for OOP languages).
