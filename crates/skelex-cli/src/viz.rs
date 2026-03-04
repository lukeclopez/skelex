use serde::Serialize;
use skelex_core::{AppError, DependencyGraph, Result};
use std::io::Write;
use std::process::{Command, Stdio};

pub fn to_dot(graph: &DependencyGraph, filter: Option<&str>) -> Result<String> {
    let mut dot = String::from("digraph G {\n");
    dot.push_str("  rankdir=LR;\n");
    dot.push_str("  node [shape=box, fontname=\"Helvetica\", fontsize=10];\n");
    dot.push_str("  edge [fontname=\"Helvetica\", fontsize=8];\n\n");

    let mut module_subgraphs: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();

    for node in graph.nodes() {
        if let Some(f) = filter {
            if !node.module.contains(f) && !node.signature().contains(f) {
                continue;
            }
        }

        let node_id = escape_dot_id(node.id.as_str());
        let label = escape_dot_label(&node.signature());

        let (shape, color) = match node.node_type.as_str() {
            "module" => ("box", "#4A90D9"),
            "function" if node.is_private => ("ellipse", "#95A5A6"),
            "function" => ("ellipse", "#27AE60"),
            "struct" => ("hexagon", "#E67E22"),
            "protocol" => ("diamond", "#9B59B6"),
            "trait" => ("diamond", "#9B59B6"),
            _ => ("box", "#7F8C8D"),
        };

        let node_def = format!(
            "  \"{}\" [label=\"{}\", shape={}, style=filled, fillcolor=\"{}\"];\n",
            node_id, label, shape, color
        );

        let module_key = node
            .module
            .split('.')
            .next()
            .unwrap_or(&node.module)
            .to_string();
        module_subgraphs
            .entry(module_key)
            .or_default()
            .push(node_def);
    }

    for (module, nodes) in &module_subgraphs {
        dot.push_str(&format!(
            "  subgraph cluster_{} {{\n",
            escape_dot_id(module)
        ));
        dot.push_str(&format!("    label=\"{}\";\n", module));
        dot.push_str("    style=rounded;\n");
        dot.push_str("    color=\"#BDC3C7\";\n");
        for node_def in nodes {
            dot.push_str(&format!("  {}", node_def));
        }
        dot.push_str("  }\n\n");
    }

    for (from, to, edge) in graph.edges() {
        if let Some(f) = filter {
            if !from.module.contains(f) && !to.module.contains(f) {
                continue;
            }
        }

        let from_id = escape_dot_id(from.id.as_str());
        let to_id = escape_dot_id(to.id.as_str());

        let (style, color) = match edge.edge_type.as_str() {
            "call" => ("solid", "#2C3E50"),
            "use" => ("dashed", "#8E44AD"),
            "import" => ("dotted", "#16A085"),
            "alias" => ("dashed", "#7F8C8D"),
            "implement" => ("bold", "#C0392B"),
            "contains" => ("solid", "#BDC3C7"),
            _ => ("solid", "#95A5A6"),
        };

        dot.push_str(&format!(
            "  \"{}\" -> \"{}\" [style={}, color=\"{}\", label=\"{}\"];\n",
            from_id, to_id, style, color, edge.edge_type
        ));
    }

    dot.push_str("}\n");
    Ok(dot)
}

pub fn to_svg(graph: &DependencyGraph, filter: Option<&str>) -> Result<String> {
    let dot = to_dot(graph, filter)?;

    let mut child = Command::new("dot")
        .args(["-Tsvg"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| AppError::Graph {
            message: format!(
                "Failed to run 'dot' command. Make sure Graphviz is installed: {}",
                e
            ),
        })?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(dot.as_bytes())?;
    }

    let output = child.wait_with_output()?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::Graph {
            message: format!("Graphviz error: {}", stderr),
        });
    }

    String::from_utf8(output.stdout).map_err(|e| AppError::Graph {
        message: format!("Invalid UTF-8 in SVG output: {}", e),
    })
}

#[derive(Serialize)]
struct JsonGraph {
    nodes: Vec<JsonNode>,
    edges: Vec<JsonEdge>,
}

#[derive(Serialize)]
struct JsonNode {
    id: String,
    label: String,
    node_type: String,
    module: String,
    function: Option<String>,
    arity: Option<usize>,
    file_path: Option<String>,
    line: Option<usize>,
    is_private: bool,
}

#[derive(Serialize)]
struct JsonEdge {
    from: String,
    to: String,
    edge_type: String,
    line: Option<usize>,
}

pub fn to_json(graph: &DependencyGraph, filter: Option<&str>) -> Result<String> {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();

    for node in graph.nodes() {
        if let Some(f) = filter {
            if !node.module.contains(f) && !node.signature().contains(f) {
                continue;
            }
        }

        nodes.push(JsonNode {
            id: node.id.to_string(),
            label: node.signature(),
            node_type: node.node_type.to_string(),
            module: node.module.clone(),
            function: node.function.clone(),
            arity: node.arity,
            file_path: node.file_path.clone(),
            line: node.line,
            is_private: node.is_private,
        });
    }

    for (from, to, edge) in graph.edges() {
        if let Some(f) = filter {
            if !from.module.contains(f) && !to.module.contains(f) {
                continue;
            }
        }

        edges.push(JsonEdge {
            from: from.id.to_string(),
            to: to.id.to_string(),
            edge_type: edge.edge_type.to_string(),
            line: edge.line,
        });
    }

    let json_graph = JsonGraph { nodes, edges };
    serde_json::to_string_pretty(&json_graph).map_err(Into::into)
}

fn escape_dot_id(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '_' => c,
            _ => '_',
        })
        .collect()
}

fn escape_dot_label(s: &str) -> String {
    s.replace('\"', "\\\"").replace('\n', "\\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_dot_id() {
        assert_eq!(escape_dot_id("module:MyApp.Foo/2"), "module_MyApp_Foo_2");
    }

    #[test]
    fn test_to_dot_empty_graph() {
        let graph = DependencyGraph::new();
        let dot = to_dot(&graph, None).unwrap();
        assert!(dot.contains("digraph G"));
    }
}
