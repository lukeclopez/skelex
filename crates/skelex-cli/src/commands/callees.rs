use skelex_core::{Result, Storage};
use std::path::PathBuf;

pub fn execute(function: &str, database: PathBuf, depth: usize) -> Result<()> {
    let storage = Storage::open(&database)?;
    let callees = storage.find_callees(function, depth)?;

    if callees.is_empty() {
        println!("No callees found for '{}'", function);
        return Ok(());
    }

    println!("Callees of '{}':\n", function);
    for (level, nodes) in callees.iter().enumerate() {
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
