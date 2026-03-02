use skelex_core::{Result, Storage};
use std::path::PathBuf;

pub fn execute(function: &str, database: PathBuf, depth: usize) -> Result<()> {
    let storage = Storage::open(&database)?;
    let callers = storage.find_callers(function, depth)?;

    if callers.is_empty() {
        println!("No callers found for '{}'", function);
        return Ok(());
    }

    println!("Callers of '{}':\n", function);
    for (level, nodes) in callers.iter().enumerate() {
        if !nodes.is_empty() {
            println!("Level {}:", level + 1);
            for node in nodes {
                println!(
                    "  - {} ({}:{})",
                    node.signature(),
                    node.file_path.as_deref().unwrap_or("unknown"),
                    node.line.unwrap_or(0)
                );
            }
        }
    }

    Ok(())
}
