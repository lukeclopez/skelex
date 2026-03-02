# Rust Hard Constraints Guide

Enforce predictable architecture in Rust workspaces. Tests are your compiler for structure.

## 1. Locked-Down Dependency Stack

Rust crates enforce consistency better than JS frameworks. Pin everything.

**Workspace `Cargo.toml`:**

```toml
[workspace]
members = ["crates/app", "crates/libs/*"]

[workspace.dependencies]
axum = "0.7.5"
sea-orm = { version = "0.12.6", features = ["sqlx-postgres", "runtime-tokio-rustls", "macros"] }
thiserror = "1.0"
anyhow = "1.0"
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["json", "env-filter"] }
```

**Enforcement:**

```toml
# crates/app/Cargo.toml
[dependencies]
axum = { workspace = true }
sea-orm.workspace = true
```

`cargo-deny` + `cargo-audit` in CI. `build.rs` validates module structure at compile time.

## 2. Mandatory Directory Layout

**Workspace structure:**

```
my-app/
├── Cargo.toml                    # workspace
├── crates/
│   └── app/
│       ├── src/
│       │   ├── modules/
│       │   │   ├── auth/
│       │   │   │   ├── actions/
│       │   │   │   │   └── login.rs      # `pub async fn execute(ctx) -> Result`
│       │   │   │   ├── entities/         # SeaORM entities
│       │   │   │   ├── repo/             # `impl UserRepo`
│       │   │   │   └── lib.rs            # `pub use actions::*`
│       │   │   └── billing/
│       │   │       ├── actions/
│       │   │       └── lib.rs
│       │   ├── lib.rs                    # Re-exports only
│       │   └── main.rs
│       └── Cargo.toml
└── justfile
```

**Rules carved in stone:**

- One `pub async fn execute(ctx: AppContext) -> Result<T, AppError>` per action
- `lib.rs` is the _only_ public boundary per module
- `entities/` = SeaORM models only. `repo/` = `impl RepoTrait`
- Zero cross-module `use` statements outside `lib.rs`

## 3. Architecture as Tests

`crates/app/tests/integration/structure.rs`:

```rust
use std::{fs, path::Path};

#[test]
fn validate_module_structure() {
    let modules = ["auth", "billing"];
    for module in modules {
        let actions_dir = Path::new("src").join(module).join("actions");
        assert!(actions_dir.exists(), "Missing {}/actions/", module);

        let actions = fs::read_dir(&actions_dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("rs"))
            .collect::<Vec<_>>();

        assert!(!actions.is_empty(), "{} has no actions", module);
    }
}

#[test]
fn single_entrypoint_per_action() {
    let actions = walkdir::WalkDir::new("src/modules")
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.path().ends_with(".rs") && e.path().ancestors().any(|a| a.ends_with("actions")))
        .map(|e| e.path().to_path_buf())
        .collect::<Vec<_>>();

    for action in actions {
        let src = fs::read_to_string(&action).unwrap();
        let entrypoints = src.matches("pub async fn execute").count();
        assert_eq!(entrypoints, 1, "{} has {} entrypoints", action.display(), entrypoints);
    }
}
```

## 4. Fail, Don't Defend

**Explicit is better than defensive:**

```rust
// ❌ Wrong
pub async fn charge(amount: Option<u64>) -> Result<()> {
    let amount = amount.unwrap_or(100); // Hides bugs
    // ...
}

// ✅ Correct
pub async fn charge(amount: NonZeroU64) -> Result<ChargeReceipt, AppError> {
    let repo = ctx.repo.charge()?;
    repo.create_charge(amount.get()).await?;
    Ok(ChargeReceipt::new(amount))
}
```

`thiserror` + custom `AppError`. Parse failures at boundaries only.

## 5. Structured Tracing

One span per request. JSON by default.

```rust
use tracing::{info_span, Instrument};

pub async fn login(ctx: AppContext) -> Result<Session, AppError> {
    let span = info_span!(
        "auth.login",
        user_id = ctx.session.user_id().map(|id| id.to_string()),
        client.ip = %ctx.client_ip,
        "outcome" = tracing::field::Empty,
    );

    async move {
        let user = ctx.users.find_by_email(&ctx.input.email).await?;
        user.verify_password(&ctx.input.password)?;
        ctx.sessions.create(&user).await
    }
    .instrument(span)
    .await
}
```

**`.env`:**

```
RUST_LOG=info,my_app=trace
```

## 6. CI/CD Guardrails

**`justfile`:**

```rust
check:
    cargo fmt --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace --doc
    cargo nextest run --profile ci

structure:
    cargo test structure -- --nocapture
```

**Pre-commit hooks:** `cargo check`, `cargo fmt`, structural tests.

## Verification Commands

```bash
# Local
just check
just structure

# CI must pass all
cargo test --workspace
cargo tarpaulin --all-features --workspace
```

This compiles only correct architecture. Divergence = non-zero exit.
