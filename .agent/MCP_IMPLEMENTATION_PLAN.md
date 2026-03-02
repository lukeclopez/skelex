# Skelex MCP Implementation Plan

## Overview

Transform Skelex from a CLI-only Elixir dependency graph analyzer into an MCP (Model Context Protocol) server that AI coding agents can use to efficiently explore codebases with reduced token consumption.

**Goal**: Help AI agents use tokens more efficiently by providing:
1. Relevant code context based on natural language queries
2. Skeleton views of files (signatures only, no implementation bodies)
3. Impact analysis before refactoring
4. Dependency/caller/callee traversal

---

## Phase 1: Core MCP Server Infrastructure

### 1.1 Add MCP Dependencies

Update `Cargo.toml`:
```toml
# MCP Server
tokio = { version = "1.0", features = ["full"] }
axum = "0.7"
tower-http = { version = "0.5", features = ["cors"] }
async-trait = "0.1"

# SSE support for MCP
tokio-stream = "0.1"
futures = "0.3"

# JSON-RPC for MCP protocol
jsonrpsee = { version = "0.22", features = ["server"] }
```

### 1.2 Create MCP Server Module

New file: `src/mcp/mod.rs`
- MCP protocol types (JSON-RPC 2.0)
- Tool definitions
- Server lifecycle management

New file: `src/mcp/server.rs`
- HTTP + SSE transport (port 7821 default, configurable)
- stdio transport for direct integration
- Connection handling

New file: `src/mcp/tools.rs`
- Tool implementations mapping to existing skelex functionality

### 1.3 MCP Protocol Implementation

Implement the MCP JSON-RPC methods:
- `initialize` - Handshake with capabilities
- `tools/list` - Return available tools
- `tools/call` - Execute a tool and return results

---

## Phase 2: MCP Tools (Mapped from vexp)

### 2.1 Primary Tool: `get_context_capsule`

**Purpose**: Return the most relevant code for a given task - pivot files in full, supporting files as skeletons.

**Parameters**:
| Name | Type | Default | Description |
|------|------|---------|-------------|
| `query` | string | required | Natural-language task description |
| `max_tokens` | number | 8000 | Token budget for the capsule |
| `pivot_depth` | number | 2 | Graph traversal depth from pivot nodes |
| `include_tests` | boolean | false | Include test files |
| `skeleton_detail` | "minimal"\|"standard"\|"detailed" | "standard" | Detail level for skeletons |

**Implementation**:
1. Use FTS5 search to find relevant nodes matching query
2. Traverse dependency graph to find connected nodes (pivot_depth levels)
3. Rank by centrality score
4. Return pivot files in full, supporting files as skeletons
5. Fit within token budget

**Maps to existing**: `storage.search()`, `storage.query_by_centrality()`, `graph.neighbors_directed()`

### 2.2 `get_impact_graph`

**Purpose**: Show all code affected if a symbol changes. Use before refactoring.

**Parameters**:
| Name | Type | Default | Description |
|------|------|---------|-------------|
| `symbol_fqn` | string | required | Fully qualified name (e.g., `MyApp.Repo.get/2`) |
| `depth` | number | 5 | Maximum traversal depth |
| `format` | "list"\|"tree"\|"mermaid" | "tree" | Output format |

**Implementation**:
1. Parse FQN to node ID
2. Use `find_callers()` with specified depth
3. Format output as tree/list/mermaid diagram

**Maps to existing**: `storage.find_callers()`

### 2.3 `get_skeleton`

**Purpose**: Return token-efficient skeletons of files (70-90% token reduction).

**Parameters**:
| Name | Type | Default | Description |
|------|------|---------|-------------|
| `files` | string[] | required | File paths to skeletonize |
| `detail` | "minimal"\|"standard"\|"detailed" | "standard" | Skeleton detail level |

**Implementation**:
1. Query nodes by file_path
2. For each file, extract:
   - **minimal**: Module names, function signatures (name/arity)
   - **standard**: + @doc strings, @spec types
   - **detailed**: + @moduledoc, struct definitions, type definitions

**New functionality**: Requires skeleton generation from AST

### 2.4 `search_code`

**Purpose**: Full-text search with centrality ranking.

**Parameters**:
| Name | Type | Default | Description |
|------|------|---------|-------------|
| `query` | string | required | Search query (FTS5 syntax) |
| `mode` | "search"\|"centrality"\|"dependencies"\|"dependents" | "search" | Search mode |
| `limit` | number | 20 | Max results |

**Maps to existing**: `storage.search()`, `storage.query_by_centrality()`, etc.

### 2.5 `find_callers` / `find_callees`

**Purpose**: Trace function call chains.

**Parameters**:
| Name | Type | Default | Description |
|------|------|---------|-------------|
| `function` | string | required | Function FQN |
| `depth` | number | 3 | Traversal depth |

**Maps to existing**: `storage.find_callers()`, `storage.find_callees()`

### 2.6 `index_status`

**Purpose**: Return current index statistics.

**Maps to existing**: `storage.get_stats()`

---

## Phase 3: Skeleton Generation

### 3.1 Extend Parser for Skeleton Extraction

New file: `src/skeleton.rs`

Extract from tree-sitter AST:
- Module definitions with @moduledoc
- Function signatures with @doc and @spec
- Struct definitions
- Type definitions (@type, @typep, @opaque)
- Protocol definitions
- Behaviour callbacks

### 3.2 Skeleton Detail Levels

| Level | Includes | ~Token Reduction |
|-------|----------|------------------|
| minimal | Module name, function name/arity | ~95% |
| standard | + @doc, @spec, struct fields | ~85% |
| detailed | + @moduledoc, full type defs | ~70% |

### 3.3 Token Estimation

Add simple token counter (whitespace-split approximation or tiktoken-rs for accuracy).

---

## Phase 4: Context Capsule Generation

### 4.1 Pivot Node Selection

Algorithm:
1. FTS5 search for query terms
2. Score by: `0.6 * relevance + 0.4 * centrality`
3. Select top N as pivot nodes

### 4.2 Supporting Node Selection

1. BFS from pivot nodes up to `pivot_depth`
2. Include nodes with edge types: `call`, `use`, `import`
3. Exclude nodes already selected as pivots

### 4.3 Token Budget Allocation

```
Total Budget: max_tokens
├── Pivot Files (full): 60%
├── Supporting Files (skeleton): 30%
└── Metadata/Structure: 10%
```

### 4.4 Output Format

```json
{
  "query": "add rate limiting to auth",
  "tokens_used": 2100,
  "tokens_saved": 6100,
  "reduction_percent": 74,
  "pivots": [
    {
      "path": "lib/my_app/auth.ex",
      "module": "MyApp.Auth",
      "content": "defmodule MyApp.Auth do\n  ...",
      "reason": "Direct match for 'auth'"
    }
  ],
  "supporting": [
    {
      "path": "lib/my_app/rate_limiter.ex",
      "module": "MyApp.RateLimiter",
      "skeleton": "defmodule MyApp.RateLimiter do\n  @doc \"...\"\n  def check_rate(user_id, action)\n  ...",
      "detail": "standard"
    }
  ]
}
```

---

## Phase 5: CLI Integration

### 5.1 New CLI Command: `mcp`

```bash
# Start MCP server (HTTP + SSE)
skelex mcp --port 7821

# Start MCP server (stdio mode for direct integration)
skelex mcp --stdio

# Start with specific database
skelex mcp --database myproject.db --port 7821
```

### 5.2 Update Main CLI

Add to `Commands` enum:
```rust
Mcp {
    #[arg(short, long, default_value = "skelex.db")]
    database: PathBuf,
    
    #[arg(short, long, default_value = "7821")]
    port: u16,
    
    #[arg(long)]
    stdio: bool,
}
```

---

## Phase 6: Agent Configuration

### 6.1 Setup Command

```bash
skelex setup
```

Generates agent-specific config files:
- `.windsurf/mcp.json`
- `.cursor/mcp.json`
- `.vscode/mcp.json`
- `.claude/CLAUDE.md` (instructions)

### 6.2 Example Windsurf Config

`.windsurf/mcp.json`:
```json
{
  "mcpServers": {
    "skelex": {
      "command": "skelex",
      "args": ["mcp", "--stdio"],
      "alwaysAllow": [
        "get_context_capsule",
        "get_impact_graph",
        "get_skeleton",
        "search_code",
        "find_callers",
        "find_callees",
        "index_status"
      ]
    }
  }
}
```

---

## Implementation Order

### Milestone 1: Basic MCP Server (Week 1)
1. [ ] Add dependencies to Cargo.toml
2. [ ] Create `src/mcp/mod.rs` with protocol types
3. [ ] Implement stdio transport
4. [ ] Implement `tools/list` returning tool definitions
5. [ ] Implement `search_code` tool (wraps existing search)
6. [ ] Implement `index_status` tool (wraps existing stats)
7. [ ] Add `skelex mcp --stdio` command

### Milestone 2: Core Tools (Week 2)
1. [ ] Implement `find_callers` / `find_callees` tools
2. [ ] Implement `get_impact_graph` with tree/list/mermaid output
3. [ ] Create `src/skeleton.rs` for skeleton generation
4. [ ] Implement `get_skeleton` tool

### Milestone 3: Context Capsule (Week 3)
1. [ ] Implement pivot node selection algorithm
2. [ ] Implement supporting node selection with BFS
3. [ ] Add token estimation
4. [ ] Implement `get_context_capsule` tool
5. [ ] Add token budget allocation logic

### Milestone 4: HTTP Transport & Polish (Week 4)
1. [ ] Add HTTP + SSE transport (axum)
2. [ ] Implement `skelex setup` command
3. [ ] Generate agent config files
4. [ ] Add comprehensive error handling
5. [ ] Write documentation

---

## File Structure After Implementation

```
src/
├── main.rs           # CLI (existing + mcp command)
├── parser.rs         # tree-sitter parsing (existing)
├── graph.rs          # petgraph operations (existing)
├── storage.rs        # SQLite + FTS5 (existing)
├── viz.rs            # Graphviz export (existing)
├── skeleton.rs       # NEW: Skeleton generation
└── mcp/
    ├── mod.rs        # NEW: MCP module root
    ├── protocol.rs   # NEW: JSON-RPC types
    ├── server.rs     # NEW: HTTP + stdio server
    ├── tools.rs      # NEW: Tool implementations
    └── capsule.rs    # NEW: Context capsule generation
```

---

## Testing Strategy

### Unit Tests
- Skeleton generation accuracy
- Token estimation
- Pivot selection algorithm

### Integration Tests
- MCP protocol compliance
- Tool execution end-to-end
- Agent config generation

### Manual Testing
- Test with Windsurf/Cursor/Claude Code
- Verify token reduction claims
- Measure latency

---

## Success Metrics

| Metric | Target |
|--------|--------|
| Token reduction | 65-75% vs full file content |
| Query latency | <100ms P95 |
| Capsule generation | <500ms for 10k node graph |
| MCP compliance | Pass all protocol tests |

---

## References

- [MCP Specification](https://modelcontextprotocol.io/)
- [vexp Documentation](https://vexp.dev/docs) - Reference implementation
- [JSON-RPC 2.0](https://www.jsonrpc.org/specification)
