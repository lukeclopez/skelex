//! CLI Integration Tests for Skelex
//!
//! Tests the CLI interface contracts to ensure all commands work as documented.
//! Uses the test database at tests/data/test_index.db

use assert_cmd::prelude::*;
use predicates::prelude::*;
use std::path::PathBuf;
use std::process::Command;

fn skelex() -> Command {
    Command::new(assert_cmd::cargo::cargo_bin!("skelex"))
}

fn test_db() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/test_index.db")
}

// ============================================================================
// Help Commands - Verify CLI structure
// ============================================================================

#[test]
fn cli_help_shows_usage() {
    skelex()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Multi-language dependency graph analyzer",
        ))
        .stdout(predicate::str::contains("Commands:"));
}

#[test]
fn cli_version_shows_version() {
    skelex()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains("skelex"));
}

#[test]
fn cli_index_help() {
    skelex()
        .args(["index", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Index source files"))
        .stdout(predicate::str::contains("--directory"));
}

#[test]
fn cli_query_help() {
    skelex()
        .args(["query", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Query the dependency graph"))
        .stdout(predicate::str::contains("--mode"));
}

#[test]
fn cli_stats_help() {
    skelex()
        .args(["stats", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("statistics"));
}

#[test]
fn cli_callers_help() {
    skelex()
        .args(["callers", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("callers"))
        .stdout(predicate::str::contains("--depth"));
}

#[test]
fn cli_callees_help() {
    skelex()
        .args(["callees", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("callees"))
        .stdout(predicate::str::contains("--depth"));
}

#[test]
fn cli_viz_help() {
    skelex()
        .args(["viz", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Visualize"))
        .stdout(predicate::str::contains("--format"));
}

#[test]
fn cli_mcp_help() {
    skelex()
        .args(["mcp", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("MCP server"))
        .stdout(predicate::str::contains("--stdio"))
        .stdout(predicate::str::contains("--port"));
}

#[test]
fn cli_setup_help() {
    skelex()
        .args(["setup", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("configuration"));
}

// ============================================================================
// Stats Command
// ============================================================================

#[test]
fn stats_shows_module_count() {
    let db = test_db();
    if !db.exists() {
        eprintln!("Skipping: test database not found");
        return;
    }

    skelex()
        .args(["stats", db.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("Modules:"));
}

#[test]
fn stats_shows_function_count() {
    let db = test_db();
    if !db.exists() {
        return;
    }

    skelex()
        .args(["stats", db.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("Functions:"));
}

#[test]
fn stats_shows_edge_count() {
    let db = test_db();
    if !db.exists() {
        return;
    }

    skelex()
        .args(["stats", db.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("Edges:"));
}

#[test]
fn stats_shows_file_count() {
    let db = test_db();
    if !db.exists() {
        return;
    }

    skelex()
        .args(["stats", db.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("Files:"));
}

#[test]
fn stats_missing_db_fails() {
    skelex()
        .args(["stats", "nonexistent_database.db"])
        .assert()
        .failure();
}

// ============================================================================
// Query Command
// ============================================================================

#[test]
fn query_basic_search() {
    let db = test_db();
    if !db.exists() {
        return;
    }

    skelex()
        .args(["query", "Repo", "--database", db.to_str().unwrap()])
        .assert()
        .success();
}

#[test]
fn query_with_limit() {
    let db = test_db();
    if !db.exists() {
        return;
    }

    skelex()
        .args([
            "query",
            "Repo",
            "--database",
            db.to_str().unwrap(),
            "-n",
            "5",
        ])
        .assert()
        .success();
}

#[test]
fn query_centrality_mode() {
    let db = test_db();
    if !db.exists() {
        return;
    }

    skelex()
        .args([
            "query",
            "Controller",
            "--database",
            db.to_str().unwrap(),
            "--mode",
            "centrality",
        ])
        .assert()
        .success();
}

#[test]
fn query_dependencies_mode() {
    let db = test_db();
    if !db.exists() {
        return;
    }

    skelex()
        .args([
            "query",
            "Repo",
            "--database",
            db.to_str().unwrap(),
            "--mode",
            "dependencies",
        ])
        .assert()
        .success();
}

#[test]
fn query_dependents_mode() {
    let db = test_db();
    if !db.exists() {
        return;
    }

    skelex()
        .args([
            "query",
            "Repo",
            "--database",
            db.to_str().unwrap(),
            "--mode",
            "dependents",
        ])
        .assert()
        .success();
}

#[test]
fn query_no_results_succeeds() {
    let db = test_db();
    if !db.exists() {
        return;
    }

    skelex()
        .args([
            "query",
            "XyzNonExistentThing123",
            "--database",
            db.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("No results"));
}

// ============================================================================
// Callers/Callees Commands
// ============================================================================

#[test]
fn callers_basic() {
    let db = test_db();
    if !db.exists() {
        return;
    }

    skelex()
        .args([
            "callers",
            "QRGoat.Repo.get/2",
            "--database",
            db.to_str().unwrap(),
        ])
        .assert()
        .success();
}

#[test]
fn callers_with_depth() {
    let db = test_db();
    if !db.exists() {
        return;
    }

    skelex()
        .args([
            "callers",
            "QRGoat.Repo.get/2",
            "--database",
            db.to_str().unwrap(),
            "-d",
            "2",
        ])
        .assert()
        .success();
}

#[test]
fn callees_basic() {
    let db = test_db();
    if !db.exists() {
        return;
    }

    skelex()
        .args([
            "callees",
            "QRGoat.Repo.get/2",
            "--database",
            db.to_str().unwrap(),
        ])
        .assert()
        .success();
}

#[test]
fn callees_with_depth() {
    let db = test_db();
    if !db.exists() {
        return;
    }

    skelex()
        .args([
            "callees",
            "QRGoat.Repo.get/2",
            "--database",
            db.to_str().unwrap(),
            "-d",
            "3",
        ])
        .assert()
        .success();
}

// ============================================================================
// Viz Command
// ============================================================================

#[test]
fn viz_dot_format() {
    let db = test_db();
    if !db.exists() {
        return;
    }

    let tmp = tempfile::NamedTempFile::new().unwrap();
    let output = tmp.path();

    skelex()
        .args([
            "viz",
            db.to_str().unwrap(),
            "-o",
            output.to_str().unwrap(),
            "-F",
            "dot",
        ])
        .assert()
        .success();

    let content = std::fs::read_to_string(output).unwrap();
    assert!(content.contains("digraph G"));
}

#[test]
fn viz_json_format() {
    let db = test_db();
    if !db.exists() {
        return;
    }

    let tmp = tempfile::NamedTempFile::new().unwrap();
    let output = tmp.path();

    skelex()
        .args([
            "viz",
            db.to_str().unwrap(),
            "-o",
            output.to_str().unwrap(),
            "-F",
            "json",
        ])
        .assert()
        .success();

    let content = std::fs::read_to_string(output).unwrap();
    assert!(content.contains("\"nodes\""));
    assert!(content.contains("\"edges\""));
}

#[test]
fn viz_with_filter() {
    let db = test_db();
    if !db.exists() {
        return;
    }

    let tmp = tempfile::NamedTempFile::new().unwrap();
    let output = tmp.path();

    skelex()
        .args([
            "viz",
            db.to_str().unwrap(),
            "-o",
            output.to_str().unwrap(),
            "-F",
            "dot",
            "--filter",
            "Repo",
        ])
        .assert()
        .success();

    let content = std::fs::read_to_string(output).unwrap();
    assert!(content.contains("Repo"));
}

// ============================================================================
// Setup Command
// ============================================================================

#[test]
fn setup_creates_windsurf_config() {
    let tmp_dir = tempfile::tempdir().unwrap();

    skelex()
        .args(["setup", "--output", tmp_dir.path().to_str().unwrap()])
        .assert()
        .success();

    let config_path = tmp_dir.path().join(".windsurf/mcp.json");
    assert!(config_path.exists(), "Windsurf config should exist");

    let content = std::fs::read_to_string(&config_path).unwrap();
    assert!(content.contains("mcpServers"));
    assert!(content.contains("skelex"));
}

#[test]
fn setup_creates_cursor_config() {
    let tmp_dir = tempfile::tempdir().unwrap();

    skelex()
        .args(["setup", "--output", tmp_dir.path().to_str().unwrap()])
        .assert()
        .success();

    let config_path = tmp_dir.path().join(".cursor/mcp.json");
    assert!(config_path.exists(), "Cursor config should exist");

    let content = std::fs::read_to_string(&config_path).unwrap();
    assert!(content.contains("mcpServers"));
}

#[test]
fn setup_creates_claude_config() {
    let tmp_dir = tempfile::tempdir().unwrap();

    skelex()
        .args(["setup", "--output", tmp_dir.path().to_str().unwrap()])
        .assert()
        .success();

    let config_path = tmp_dir.path().join(".claude/CLAUDE.md");
    assert!(config_path.exists(), "Claude config should exist");

    let content = std::fs::read_to_string(&config_path).unwrap();
    assert!(content.contains("Skelex MCP Integration"));
}

// ============================================================================
// Error Handling
// ============================================================================

#[test]
fn missing_command_shows_help() {
    skelex()
        .assert()
        .failure()
        .stderr(predicate::str::contains("Usage:"));
}

#[test]
fn invalid_command_fails() {
    skelex().arg("invalid_command_xyz").assert().failure();
}

#[test]
fn query_missing_db_fails() {
    skelex()
        .args(["query", "test", "--database", "nonexistent.db"])
        .assert()
        .failure();
}

#[test]
fn viz_missing_db_fails() {
    skelex().args(["viz", "nonexistent.db"]).assert().failure();
}
