// crates/skelex-cli/tests/structure.rs
use std::{fs, path::Path};

const COMMANDS: &[&str] = &[
    "index", "query", "stats", "callers", "callees", "viz", "mcp", "setup",
];

#[test]
fn validate_command_structure() {
    let commands_dir = Path::new("src/commands");
    assert!(commands_dir.exists(), "commands/ directory must exist");

    for cmd in COMMANDS {
        let cmd_file = commands_dir.join(format!("{}.rs", cmd));
        assert!(cmd_file.exists(), "Missing command file: {}.rs", cmd);
    }
}

#[test]
fn each_command_has_execute_function() {
    let commands_dir = Path::new("src/commands");

    for cmd in COMMANDS {
        let cmd_file = commands_dir.join(format!("{}.rs", cmd));
        if cmd_file.exists() {
            let src = fs::read_to_string(&cmd_file).unwrap();
            assert!(
                src.contains("pub fn execute") || src.contains("pub async fn execute"),
                "{}.rs must have a `pub fn execute` or `pub async fn execute`",
                cmd
            );
        }
    }
}

#[test]
fn commands_return_result_with_app_error() {
    let commands_dir = Path::new("src/commands");

    for cmd in COMMANDS {
        let cmd_file = commands_dir.join(format!("{}.rs", cmd));
        if cmd_file.exists() {
            let src = fs::read_to_string(&cmd_file).unwrap();
            assert!(
                src.contains("AppError") || src.contains("Result<"),
                "{}.rs execute must return Result<T, AppError>",
                cmd
            );
        }
    }
}

#[test]
fn no_direct_println_in_commands() {
    let commands_dir = Path::new("src/commands");

    for cmd in COMMANDS {
        let cmd_file = commands_dir.join(format!("{}.rs", cmd));
        if cmd_file.exists() {
            let src = fs::read_to_string(&cmd_file).unwrap();
            let println_count = src.matches("println!").count();
            assert_eq!(
                println_count, 0,
                "{}.rs should not use println! - return data to main.rs",
                cmd
            );
        }
    }
}
