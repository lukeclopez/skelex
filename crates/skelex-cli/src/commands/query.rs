use skelex_core::{Result, Storage};
use std::path::PathBuf;

pub fn execute(query: &str, database: PathBuf, mode: &str, limit: usize) -> Result<()> {
    let storage = Storage::open(&database)?;

    let results = match mode {
        "search" => storage.search(query, limit)?,
        "centrality" => storage.query_by_centrality(query, limit)?,
        "dependencies" => storage.query_dependencies(query, limit)?,
        "dependents" => storage.query_dependents(query, limit)?,
        _ => storage.search(query, limit)?,
    };

    if results.is_empty() {
        println!("No results found for '{}'", query);
        return Ok(());
    }

    println!("Results for '{}':\n", query);
    for (i, node) in results.iter().enumerate() {
        println!(
            "{}. {} ({}:{})",
            i + 1,
            node.signature(),
            node.file_path.as_deref().unwrap_or("unknown"),
            node.line.unwrap_or(0)
        );
    }

    Ok(())
}
