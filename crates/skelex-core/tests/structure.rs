// crates/skelex-core/tests/structure.rs
use std::path::Path;

const MODULES: &[&str] = &["graph", "parser", "skeleton", "storage"];

#[test]
fn validate_core_modules() {
    for module in MODULES {
        let module_dir = Path::new("src").join(module);
        assert!(module_dir.exists() || Path::new("src").join(format!("{}.rs", module)).exists(),
            "Module {} must exist as dir or file", module);
    }
}

#[test]
fn lib_rs_is_reexports_only() {
    let lib_content = std::fs::read_to_string("src/lib.rs").unwrap();
    
    // Should primarily contain `pub mod` and `pub use`
    // We check that each statement (not line) starts with allowed keywords
    let lines: Vec<&str> = lib_content.lines()
        .filter(|l| !l.trim().is_empty() && !l.trim().starts_with("//"))
        .collect();
    
    let mut in_multiline = false;
    for line in &lines {
        let trimmed = line.trim();
        
        // Track multi-line statements (e.g., pub use { ... })
        if in_multiline {
            if trimmed.contains(';') {
                in_multiline = false;
            }
            continue;
        }
        
        let is_valid_start = trimmed.starts_with("pub mod")
            || trimmed.starts_with("pub use")
            || trimmed.starts_with("mod")
            || trimmed.starts_with("use")
            || trimmed.starts_with("#");
            
        assert!(
            is_valid_start,
            "lib.rs should only have module declarations and re-exports, found: {}",
            line
        );
        
        // Check if this starts a multi-line statement
        if !trimmed.contains(';') {
            in_multiline = true;
        }
    }
}
