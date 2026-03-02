use crate::parser::ParseResult;
use petgraph::graph::{DiGraph, NodeIndex};
use petgraph::Direction;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum NodeType {
    Module,
    Function,
    Struct,
    Protocol,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphNode {
    pub id: String,
    pub node_type: NodeType,
    pub module: String,
    pub function: Option<String>,
    pub arity: Option<usize>,
    pub file_path: Option<String>,
    pub line: Option<usize>,
    pub is_private: bool,
}

impl GraphNode {
    pub fn signature(&self) -> String {
        match (&self.function, self.arity) {
            (Some(func), Some(arity)) => format!("{}.{}/{}", self.module, func, arity),
            (Some(func), None) => format!("{}.{}", self.module, func),
            _ => self.module.clone(),
        }
    }

    pub fn module_node(name: &str, file_path: Option<&str>, line: Option<usize>) -> Self {
        Self {
            id: format!("module:{}", name),
            node_type: NodeType::Module,
            module: name.to_string(),
            function: None,
            arity: None,
            file_path: file_path.map(String::from),
            line,
            is_private: false,
        }
    }

    pub fn function_node(
        module: &str,
        function: &str,
        arity: usize,
        file_path: Option<&str>,
        line: Option<usize>,
        is_private: bool,
    ) -> Self {
        Self {
            id: format!("function:{}:{}/{}", module, function, arity),
            node_type: NodeType::Function,
            module: module.to_string(),
            function: Some(function.to_string()),
            arity: Some(arity),
            file_path: file_path.map(String::from),
            line,
            is_private,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum EdgeType {
    Call,
    Use,
    Import,
    Alias,
    Implement,
    Contains,
}

impl std::fmt::Display for EdgeType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EdgeType::Call => write!(f, "call"),
            EdgeType::Use => write!(f, "use"),
            EdgeType::Import => write!(f, "import"),
            EdgeType::Alias => write!(f, "alias"),
            EdgeType::Implement => write!(f, "implement"),
            EdgeType::Contains => write!(f, "contains"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphEdge {
    pub edge_type: EdgeType,
    pub line: Option<usize>,
}

pub struct DependencyGraph {
    graph: DiGraph<GraphNode, GraphEdge>,
    node_index_map: HashMap<String, NodeIndex>,
    alias_map: HashMap<(String, String), String>,
}

impl DependencyGraph {
    pub fn new() -> Self {
        Self {
            graph: DiGraph::new(),
            node_index_map: HashMap::new(),
            alias_map: HashMap::new(),
        }
    }

    pub fn node_count(&self) -> usize {
        self.graph.node_count()
    }

    pub fn edge_count(&self) -> usize {
        self.graph.edge_count()
    }

    pub fn add_node(&mut self, node: GraphNode) -> NodeIndex {
        if let Some(&idx) = self.node_index_map.get(&node.id) {
            return idx;
        }

        let id = node.id.clone();
        let idx = self.graph.add_node(node);
        self.node_index_map.insert(id, idx);
        idx
    }

    pub fn add_edge(&mut self, from_id: &str, to_id: &str, edge: GraphEdge) {
        let from_idx = self.node_index_map.get(from_id).copied();
        let to_idx = self.node_index_map.get(to_id).copied();

        if let (Some(from), Some(to)) = (from_idx, to_idx) {
            self.graph.add_edge(from, to, edge);
        }
    }

    pub fn get_node(&self, id: &str) -> Option<&GraphNode> {
        self.node_index_map
            .get(id)
            .and_then(|&idx| self.graph.node_weight(idx))
    }

    pub fn add_parse_result(&mut self, result: &ParseResult) {
        let file_path = result.file_path.to_string_lossy().to_string();

        for module in &result.modules {
            let node = GraphNode::module_node(&module.name, Some(&file_path), Some(module.line));
            self.add_node(node);
        }

        for func in &result.functions {
            let module_id = format!("module:{}", func.module);

            let func_node = GraphNode::function_node(
                &func.module,
                &func.name,
                func.arity,
                Some(&file_path),
                Some(func.line),
                func.is_private,
            );
            let func_id = func_node.id.clone();
            self.add_node(func_node);

            self.add_edge(
                &module_id,
                &func_id,
                GraphEdge {
                    edge_type: EdgeType::Contains,
                    line: Some(func.line),
                },
            );
        }

        for alias in &result.aliases {
            let short_name = alias
                .as_name
                .clone()
                .unwrap_or_else(|| {
                    alias.target.split('.').last().unwrap_or(&alias.target).to_string()
                });
            self.alias_map
                .insert((alias.module.clone(), short_name), alias.target.clone());

            let target_module_id = format!("module:{}", alias.target);
            if !self.node_index_map.contains_key(&target_module_id) {
                let node = GraphNode::module_node(&alias.target, None, None);
                self.add_node(node);
            }

            let from_module_id = format!("module:{}", alias.module);
            self.add_edge(
                &from_module_id,
                &target_module_id,
                GraphEdge {
                    edge_type: EdgeType::Alias,
                    line: Some(alias.line),
                },
            );
        }

        for use_decl in &result.uses {
            let target_module_id = format!("module:{}", use_decl.target);
            if !self.node_index_map.contains_key(&target_module_id) {
                let node = GraphNode::module_node(&use_decl.target, None, None);
                self.add_node(node);
            }

            let from_module_id = format!("module:{}", use_decl.module);
            self.add_edge(
                &from_module_id,
                &target_module_id,
                GraphEdge {
                    edge_type: EdgeType::Use,
                    line: Some(use_decl.line),
                },
            );
        }

        for import in &result.imports {
            let target_module_id = format!("module:{}", import.target);
            if !self.node_index_map.contains_key(&target_module_id) {
                let node = GraphNode::module_node(&import.target, None, None);
                self.add_node(node);
            }

            let from_module_id = format!("module:{}", import.module);
            self.add_edge(
                &from_module_id,
                &target_module_id,
                GraphEdge {
                    edge_type: EdgeType::Import,
                    line: Some(import.line),
                },
            );
        }

        for call in &result.calls {
            if let Some(callee_module) = &call.callee_module {
                let resolved_module = self.resolve_alias(&call.module, callee_module);
                let callee_id =
                    format!("function:{}:{}/{}", resolved_module, call.callee_function, call.arity);

                if !self.node_index_map.contains_key(&callee_id) {
                    let node = GraphNode::function_node(
                        &resolved_module,
                        &call.callee_function,
                        call.arity,
                        None,
                        None,
                        false,
                    );
                    self.add_node(node);
                }

                let caller_id = self.find_caller_function_id(&call.module, &call.function);
                if let Some(caller_id) = caller_id {
                    self.add_edge(
                        &caller_id,
                        &callee_id,
                        GraphEdge {
                            edge_type: EdgeType::Call,
                            line: Some(call.line),
                        },
                    );
                }
            }
        }
    }

    fn resolve_alias(&self, current_module: &str, alias: &str) -> String {
        self.alias_map
            .get(&(current_module.to_string(), alias.to_string()))
            .cloned()
            .unwrap_or_else(|| alias.to_string())
    }

    fn find_caller_function_id(&self, module: &str, function: &str) -> Option<String> {
        for (id, _) in &self.node_index_map {
            if id.starts_with(&format!("function:{}:{}/", module, function)) {
                return Some(id.clone());
            }
        }
        None
    }

    pub fn resolve_aliases(&mut self) {
        // Additional alias resolution pass if needed
    }

    pub fn nodes(&self) -> impl Iterator<Item = &GraphNode> {
        self.graph.node_weights()
    }

    pub fn edges(&self) -> impl Iterator<Item = (&GraphNode, &GraphNode, &GraphEdge)> {
        self.graph.edge_indices().filter_map(move |edge_idx| {
            let (from, to) = self.graph.edge_endpoints(edge_idx)?;
            let from_node = self.graph.node_weight(from)?;
            let to_node = self.graph.node_weight(to)?;
            let edge = self.graph.edge_weight(edge_idx)?;
            Some((from_node, to_node, edge))
        })
    }

    pub fn neighbors_directed(
        &self,
        node_id: &str,
        direction: Direction,
    ) -> Vec<&GraphNode> {
        let Some(&idx) = self.node_index_map.get(node_id) else {
            return vec![];
        };

        self.graph
            .neighbors_directed(idx, direction)
            .filter_map(|neighbor_idx| self.graph.node_weight(neighbor_idx))
            .collect()
    }

    pub fn incoming(&self, node_id: &str) -> Vec<&GraphNode> {
        self.neighbors_directed(node_id, Direction::Incoming)
    }

    pub fn outgoing(&self, node_id: &str) -> Vec<&GraphNode> {
        self.neighbors_directed(node_id, Direction::Outgoing)
    }

    pub fn to_petgraph(&self) -> &DiGraph<GraphNode, GraphEdge> {
        &self.graph
    }
}

impl Default for DependencyGraph {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_node() {
        let mut graph = DependencyGraph::new();
        let node = GraphNode::module_node("MyApp.Example", Some("lib/example.ex"), Some(1));
        graph.add_node(node);

        assert_eq!(graph.node_count(), 1);
    }

    #[test]
    fn test_add_edge() {
        let mut graph = DependencyGraph::new();

        let module = GraphNode::module_node("MyApp", None, None);
        let func = GraphNode::function_node("MyApp", "hello", 1, None, None, false);

        graph.add_node(module);
        graph.add_node(func);

        graph.add_edge(
            "module:MyApp",
            "function:MyApp:hello/1",
            GraphEdge {
                edge_type: EdgeType::Contains,
                line: None,
            },
        );

        assert_eq!(graph.edge_count(), 1);
    }

    #[test]
    fn test_node_signature() {
        let module = GraphNode::module_node("MyApp", None, None);
        assert_eq!(module.signature(), "MyApp");

        let func = GraphNode::function_node("MyApp", "hello", 2, None, None, false);
        assert_eq!(func.signature(), "MyApp.hello/2");
    }
}
