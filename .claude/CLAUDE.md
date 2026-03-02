# Skelex MCP Integration

This project uses Skelex for Elixir dependency graph analysis.

## Available Tools

- `get_context_capsule` - Get smart context for a task (pivot files + skeletons)
- `get_impact_graph` - Show blast radius before refactoring
- `get_skeleton` - Token-efficient file skeletons (70-96% reduction)
- `search_code` - Full-text search with centrality ranking
- `find_callers` / `find_callees` - Trace function call chains
- `index_status` - Codebase statistics

## Usage Tips

1. Before making changes, use `get_impact_graph` to understand affected code
2. Use `get_context_capsule` to get focused context for your task
3. Use `get_skeleton` for token-efficient file views
