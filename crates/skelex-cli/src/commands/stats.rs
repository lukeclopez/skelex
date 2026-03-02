use skelex_core::{Result, Storage};
use std::path::PathBuf;

pub fn execute(database: PathBuf) -> Result<()> {
    let storage = Storage::open(&database)?;
    let stats = storage.get_stats()?;

    println!("=== Skelex Statistics ===\n");
    println!("Modules:   {}", stats.module_count);
    println!("Functions: {}", stats.function_count);
    println!("Edges:     {}", stats.edge_count);
    println!("Files:     {}", stats.file_count);
    println!();

    if !stats.top_modules.is_empty() {
        println!("Top modules by connections:");
        for (i, (name, count)) in stats.top_modules.iter().enumerate() {
            println!("  {}. {} ({} connections)", i + 1, name, count);
        }
    }

    Ok(())
}
