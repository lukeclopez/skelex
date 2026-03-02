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
