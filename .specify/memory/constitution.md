<!--
Sync Impact Report
==================
Version change: (initial template) → 1.0.0
Rationale: First ratified constitution; MAJOR bump from unfilled template.

Modified principles:
  - [PRINCIPLE_1_NAME] → I. Performance-First
  - [PRINCIPLE_2_NAME] → II. CLI + MCP Parity
  - [PRINCIPLE_3_NAME] → III. Test-First (NON-NEGOTIABLE)
  - [PRINCIPLE_4_NAME] → IV. Determinism & Schema Stability
  - [PRINCIPLE_5_NAME] → V. Token Efficiency

Added sections:
  - Additional Constraints (replaces [SECTION_2_NAME])
  - Development Workflow & Quality Gates (replaces [SECTION_3_NAME])

Removed sections: none

Templates requiring updates:
  - ✅ .specify/templates/plan-template.md (Constitution Check gate references generic
       "Gates determined based on constitution file" — compatible, no change required)
  - ✅ .specify/templates/spec-template.md (no constitution-specific placeholders)
  - ✅ .specify/templates/tasks-template.md (verify task categories cover testing,
       performance, schema-change gates — see review below)
  - ✅ .specify/templates/commands/*.md (no agent-specific names requiring updates)
  - ✅ README.md (principles align with documented performance/CLI/MCP behavior)

Deferred TODOs:
  - TODO(RATIFICATION_DATE): Original adoption date not recorded; using first
    amendment date 2026-05-25 as ratification date pending project owner confirmation.
-->

# Skelex Constitution

## Core Principles

### I. Performance-First

Skelex exists to make large codebases tractable; performance is a feature, not an
optimization. The published targets in `README.md` are binding floors, not aspirations:
parsing MUST sustain 5k files/sec on a modern laptop, graph build MUST sustain 100k
edges/sec, query P95 MUST stay under 100ms, and viz export MUST handle 10k nodes in
under 5s. Any change that regresses a target on its dedicated benchmark MUST be
rejected or accompanied by an explicit, justified update to the target in this
constitution and the README.

**Rationale**: The project's value proposition collapses if it becomes "yet another slow
indexer." Treating performance as a contract — measurable, versioned, and gated —
prevents silent drift.

### II. CLI + MCP Parity

Every capability that the CLI exposes MUST also be reachable through an MCP tool, and
every MCP tool MUST be exercisable from the CLI (directly or via a documented escape
hatch). New analysis capabilities MUST land in both surfaces in the same release; a
feature is not "done" until parity holds. Output formats MUST include at least one
machine-readable form (JSON) alongside any human-readable form.

**Rationale**: Humans and AI agents are co-equal users. Diverging surfaces fragment
documentation, testing, and trust; parity keeps the contract auditable.

### III. Test-First (NON-NEGOTIABLE)

All new functionality MUST be developed test-first: write a failing test, confirm it
fails for the right reason, then implement. Bug fixes MUST add a regression test that
fails before the fix and passes after. Parsing, graph construction, storage/FTS5
queries, and MCP tool handlers MUST each have unit coverage; cross-component behavior
MUST have an integration test. Tests MUST NOT be deleted or weakened to make a change
pass — only updated when the underlying contract changes intentionally.

**Rationale**: Skelex's outputs feed both human decisions and autonomous agents.
Silent correctness regressions are the highest-cost failure mode this project can
have; TDD is the cheapest defense.

### IV. Determinism & Schema Stability

Given the same inputs (file set, flags, database state), every command MUST produce
byte-identical outputs across runs and platforms — no wall-clock timestamps, no
non-deterministic ordering, no nondeterministic IDs in user-visible output. The SQLite
schema, FTS5 search syntax, JSON viz schema, and MCP tool input/output contracts are
public interfaces: breaking changes require a MAJOR version bump of Skelex, a
migration path, and an entry in the changelog. Additive changes require a MINOR bump.

**Rationale**: Agents and CI pipelines diff Skelex output. Nondeterminism turns
useful diffs into noise, and silent schema drift breaks downstream tooling without
warning.

### V. Token Efficiency

For every MCP tool that returns code or graph content, the implementation MUST
measure and report token cost, and MUST offer at least one mode whose token budget
is meaningfully smaller (target: ≥50% reduction) than returning raw file contents.
Skeleton, capsule, and impact-graph tools MUST emit their reduction ratio in
output. Defaults MUST favor the smaller representation; full content is opt-in.

**Rationale**: The MCP server's purpose is to make agents _cheaper and faster_, not
just _connected_. Token cost is a first-class correctness property for this product.

## Additional Constraints

- **Language & toolchain**: Rust (stable, MSRV declared in `Cargo.toml`). No nightly-only
  features without a documented justification in the affected crate's README.
- **Dependencies**: Prefer crates already in the dependency tree (`tree-sitter`,
  `petgraph`, `rusqlite`, `rayon`, `clap`). Adding a new top-level dependency requires
  PR-level justification covering: purpose, maintenance status, license, and binary-size
  impact.
- **Database**: SQLite is the only supported store. FTS5 MUST be available; builds
  without FTS5 are unsupported.
- **Optional system tools**: Graphviz is optional; the SVG path MUST degrade gracefully
  to DOT/JSON with a clear error message when `dot` is missing.
- **Cross-platform**: macOS, Linux, and Windows are first-class targets. Path handling
  MUST use platform-correct separators; tests MUST NOT assume POSIX-only behavior.
- **Licensing**: MIT. All contributed code MUST be MIT-compatible.

## Development Workflow & Quality Gates

- **Branching**: Feature work happens on `###-feature-name` branches per `/speckit.*`
  conventions. Direct commits to `main` are reserved for documentation and constitution
  amendments.
- **Pre-merge gates** (all MUST pass):
  1. `cargo build --release` succeeds with no new warnings.
  2. `cargo test --workspace` passes; new code includes the tests required by
     Principle III.
  3. `cargo clippy --workspace --all-targets -- -D warnings` is clean.
  4. `cargo fmt --check` is clean.
  5. If a performance-relevant path changed, the relevant benchmark MUST be re-run
     and the result attached to the PR (Principle I).
  6. If the SQLite schema, JSON viz schema, or MCP tool I/O changed, the PR MUST
     declare the version-bump category and update the changelog (Principle IV).
- **Code review**: At least one reviewer MUST verify constitution compliance and call
  out any unjustified Complexity Tracking entries in the plan.
- **Runtime guidance**: `README.md` is the canonical user-facing reference; agent
  guidance lives under `.windsurf/`, `.cursor/`, and `.claude/` and MUST stay
  consistent with the principles above.

## Governance

This constitution supersedes ad-hoc conventions, prior READMEs, and individual
preferences when in conflict. Amendments MUST:

1. Be proposed via PR that edits `.specify/memory/constitution.md` and includes a Sync
   Impact Report comment block at the top of the file.
2. Declare the version bump using semantic versioning:
   - **MAJOR**: Backward-incompatible removal or redefinition of a principle, or a
     change to a publicly-visible contract (CLI flags, schema, MCP tool I/O).
   - **MINOR**: New principle, new section, or materially expanded guidance.
   - **PATCH**: Clarifications, wording, typo fixes, non-semantic refinements.
3. Update `LAST_AMENDED_DATE` to the merge date (ISO YYYY-MM-DD).
4. Propagate any consequent changes to `.specify/templates/*` in the same PR.

All PR reviewers MUST verify compliance with the principles above. Violations that
ship MUST be tracked as follow-up issues with a remediation deadline; recurring
violations of the same principle are grounds for promoting that principle's checks
into CI.

**Version**: 1.0.0 | **Ratified**: 2026-05-25 | **Last Amended**: 2026-05-25
