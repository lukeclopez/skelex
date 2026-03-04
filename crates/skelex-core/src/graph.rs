use crate::parser::ParseResult;
use petgraph::graph::{DiGraph, NodeIndex};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ============================================================================
// Type-Safe NodeId (Newtype Pattern)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NodeId(String);

impl NodeId {
    pub fn module(name: &str) -> Self {
        Self(format!("module:{}", name))
    }

    pub fn function(module: &str, func: &str, arity: usize) -> Self {
        Self(format!("function:{}:{}/{}", module, func, arity))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_module(&self) -> bool {
        self.0.starts_with("module:")
    }

    pub fn is_function(&self) -> bool {
        self.0.starts_with("function:")
    }
}

impl std::fmt::Display for NodeId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<String> for NodeId {
    fn from(s: String) -> Self {
        Self(s)
    }
}

impl From<&str> for NodeId {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

// ============================================================================
// String-based NodeType (language-agnostic)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct NodeType(String);

impl NodeType {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_module(&self) -> bool {
        self.0 == "module"
    }

    pub fn is_function(&self) -> bool {
        self.0 == "function"
    }
}

impl std::fmt::Display for NodeType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphNode {
    pub id: NodeId,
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
            id: NodeId::module(name),
            node_type: NodeType::new("module"),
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
            id: NodeId::function(module, function, arity),
            node_type: NodeType::new("function"),
            module: module.to_string(),
            function: Some(function.to_string()),
            arity: Some(arity),
            file_path: file_path.map(String::from),
            line,
            is_private,
        }
    }

    pub fn builder(module: impl Into<String>) -> GraphNodeBuilder {
        GraphNodeBuilder::module(module)
    }
}

// ============================================================================
// Builder Pattern for Complex Types
// ============================================================================

pub struct GraphNodeBuilder {
    module: String,
    node_type: Option<NodeType>,
    function: Option<String>,
    arity: Option<usize>,
    file_path: Option<String>,
    line: Option<usize>,
    is_private: bool,
}

impl GraphNodeBuilder {
    pub fn module(name: impl Into<String>) -> Self {
        Self {
            module: name.into(),
            node_type: None,
            function: None,
            arity: None,
            file_path: None,
            line: None,
            is_private: false,
        }
    }

    pub fn function(mut self, name: impl Into<String>) -> Self {
        self.function = Some(name.into());
        self
    }

    pub fn arity(mut self, arity: usize) -> Self {
        self.arity = Some(arity);
        self
    }

    pub fn file(mut self, path: impl Into<String>) -> Self {
        self.file_path = Some(path.into());
        self
    }

    pub fn line(mut self, line: usize) -> Self {
        self.line = Some(line);
        self
    }

    pub fn private(mut self) -> Self {
        self.is_private = true;
        self
    }

    pub fn node_type(mut self, node_type: NodeType) -> Self {
        self.node_type = Some(node_type);
        self
    }

    pub fn build(self) -> GraphNode {
        let (id, default_type) = match (&self.function, self.arity) {
            (Some(f), Some(a)) => (
                NodeId::function(&self.module, f, a),
                NodeType::new("function"),
            ),
            _ => (NodeId::module(&self.module), NodeType::new("module")),
        };

        GraphNode {
            id,
            node_type: self.node_type.unwrap_or(default_type),
            module: self.module,
            function: self.function,
            arity: self.arity,
            file_path: self.file_path,
            line: self.line,
            is_private: self.is_private,
        }
    }
}

// ============================================================================
// String-based EdgeType (language-agnostic)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct EdgeType(String);

impl EdgeType {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for EdgeType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphEdge {
    pub edge_type: EdgeType,
    pub line: Option<usize>,
}

pub struct DependencyGraph {
    graph: DiGraph<GraphNode, GraphEdge>,
    node_index_map: HashMap<NodeId, NodeIndex>,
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

    pub fn add_edge(&mut self, from_id: &NodeId, to_id: &NodeId, edge: GraphEdge) {
        let from_idx = self.node_index_map.get(from_id).copied();
        let to_idx = self.node_index_map.get(to_id).copied();

        if let (Some(from), Some(to)) = (from_idx, to_idx) {
            self.graph.add_edge(from, to, edge);
        }
    }

    pub fn contains_node(&self, id: &NodeId) -> bool {
        self.node_index_map.contains_key(id)
    }

    pub fn add_parse_result(&mut self, result: &ParseResult) {
        let file_path = result.file_path.to_string_lossy().to_string();

        for module in &result.modules {
            let node = GraphNode::module_node(&module.name, Some(&file_path), Some(module.line));
            self.add_node(node);
        }

        for func in &result.functions {
            let module_id = NodeId::module(&func.module);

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
                    edge_type: EdgeType::new("contains"),
                    line: Some(func.line),
                },
            );
        }

        for alias in &result.aliases {
            let short_name = alias.as_name.clone().unwrap_or_else(|| {
                alias
                    .target
                    .split('.')
                    .next_back()
                    .unwrap_or(&alias.target)
                    .to_string()
            });
            self.alias_map
                .insert((alias.module.clone(), short_name), alias.target.clone());

            let target_module_id = NodeId::module(&alias.target);
            if !self.contains_node(&target_module_id) {
                let node = GraphNode::module_node(&alias.target, None, None);
                self.add_node(node);
            }

            let from_module_id = NodeId::module(&alias.module);
            self.add_edge(
                &from_module_id,
                &target_module_id,
                GraphEdge {
                    edge_type: EdgeType::new("alias"),
                    line: Some(alias.line),
                },
            );
        }

        for use_decl in &result.uses {
            let target_module_id = NodeId::module(&use_decl.target);
            if !self.contains_node(&target_module_id) {
                let node = GraphNode::module_node(&use_decl.target, None, None);
                self.add_node(node);
            }

            let from_module_id = NodeId::module(&use_decl.module);
            self.add_edge(
                &from_module_id,
                &target_module_id,
                GraphEdge {
                    edge_type: EdgeType::new("use"),
                    line: Some(use_decl.line),
                },
            );
        }

        for import in &result.imports {
            let target_module_id = NodeId::module(&import.target);
            if !self.contains_node(&target_module_id) {
                let node = GraphNode::module_node(&import.target, None, None);
                self.add_node(node);
            }

            let from_module_id = NodeId::module(&import.module);
            self.add_edge(
                &from_module_id,
                &target_module_id,
                GraphEdge {
                    edge_type: EdgeType::new("import"),
                    line: Some(import.line),
                },
            );
        }

        for call in &result.calls {
            // Determine the callee module: use explicit module if provided,
            // otherwise assume same module as caller (intra-module call)
            let resolved_module = match &call.callee_module {
                Some(callee_module) => self.resolve_alias(&call.module, callee_module),
                None => call.module.clone(), // Intra-module call
            };

            let callee_id = NodeId::function(&resolved_module, &call.callee_function, call.arity);

            if !self.contains_node(&callee_id) {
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
                        edge_type: EdgeType::new("call"),
                        line: Some(call.line),
                    },
                );
            }
        }
    }

    fn resolve_alias(&self, current_module: &str, alias: &str) -> String {
        self.alias_map
            .get(&(current_module.to_string(), alias.to_string()))
            .cloned()
            .unwrap_or_else(|| alias.to_string())
    }

    fn find_caller_function_id(&self, module: &str, function: &str) -> Option<NodeId> {
        let prefix = format!("function:{}:{}/", module, function);
        for id in self.node_index_map.keys() {
            if id.as_str().starts_with(&prefix) {
                return Some(id.clone());
            }
        }
        None
    }

    pub fn resolve_aliases(&mut self) {
        // Additional alias resolution pass if needed
    }

    /// Merge another graph into this one
    pub fn merge(&mut self, other: &DependencyGraph) {
        // Add all nodes from the other graph
        for node in other.nodes() {
            self.add_node(node.clone());
        }

        // Add all edges from the other graph
        for (from, to, edge) in other.edges() {
            self.add_edge(&from.id, &to.id, edge.clone());
        }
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
            &NodeId::module("MyApp"),
            &NodeId::function("MyApp", "hello", 1),
            GraphEdge {
                edge_type: EdgeType::new("contains"),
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

    #[test]
    fn test_node_id_module() {
        let id = NodeId::module("MyApp.Users");
        assert_eq!(id.as_str(), "module:MyApp.Users");
        assert!(id.is_module());
        assert!(!id.is_function());
        assert_eq!(id.to_string(), "module:MyApp.Users");
    }

    #[test]
    fn test_node_id_function() {
        let id = NodeId::function("MyApp.Users", "get_user", 1);
        assert_eq!(id.as_str(), "function:MyApp.Users:get_user/1");
        assert!(id.is_function());
        assert!(!id.is_module());
    }

    #[test]
    fn test_node_id_equality() {
        let id1 = NodeId::module("MyApp");
        let id2 = NodeId::module("MyApp");
        let id3 = NodeId::module("OtherApp");
        assert_eq!(id1, id2);
        assert_ne!(id1, id3);
    }

    #[test]
    fn test_graph_node_builder_module() {
        let node = GraphNode::builder("MyApp.Accounts")
            .file("lib/my_app/accounts.ex")
            .line(1)
            .build();

        assert_eq!(node.module, "MyApp.Accounts");
        assert_eq!(node.node_type, NodeType::new("module"));
        assert!(node.function.is_none());
        assert_eq!(node.file_path, Some("lib/my_app/accounts.ex".to_string()));
        assert_eq!(node.line, Some(1));
        assert!(!node.is_private);
    }

    #[test]
    fn test_graph_node_builder_function() {
        let node = GraphNode::builder("MyApp.Accounts")
            .function("get_user")
            .arity(1)
            .file("lib/my_app/accounts.ex")
            .line(10)
            .build();

        assert_eq!(node.module, "MyApp.Accounts");
        assert_eq!(node.node_type, NodeType::new("function"));
        assert_eq!(node.function, Some("get_user".to_string()));
        assert_eq!(node.arity, Some(1));
        assert_eq!(node.id.as_str(), "function:MyApp.Accounts:get_user/1");
    }

    #[test]
    fn test_graph_node_builder_private_function() {
        let node = GraphNode::builder("MyApp.Internal")
            .function("do_work")
            .arity(2)
            .private()
            .build();

        assert!(node.is_private);
        assert_eq!(node.node_type, NodeType::new("function"));
    }

    #[test]
    fn test_contains_node() {
        let mut graph = DependencyGraph::new();
        let node = GraphNode::module_node("MyApp", None, None);
        let id = node.id.clone();

        assert!(!graph.contains_node(&id));
        graph.add_node(node);
        assert!(graph.contains_node(&id));
    }

    #[test]
    fn test_intra_module_call_tracking() {
        use crate::parser::{CallSite, FunctionDecl, ModuleDecl, ParseResult};
        use std::path::PathBuf;

        let mut graph = DependencyGraph::new();

        // Simulate a file with two functions where one calls the other
        let parse_result = ParseResult {
            file_path: PathBuf::from("src/parser.rs"),
            modules: vec![ModuleDecl {
                name: "parser".to_string(),
                line: 1,
            }],
            functions: vec![
                FunctionDecl {
                    module: "parser".to_string(),
                    name: "parse_source".to_string(),
                    arity: 2,
                    line: 10,
                    is_private: false,
                },
                FunctionDecl {
                    module: "parser".to_string(),
                    name: "parse_source_with_registry".to_string(),
                    arity: 3,
                    line: 20,
                    is_private: false,
                },
            ],
            imports: vec![],
            aliases: vec![],
            uses: vec![],
            calls: vec![
                // Intra-module call: parse_source calls parse_source_with_registry
                CallSite {
                    module: "parser".to_string(),
                    function: "parse_source".to_string(),
                    callee_module: None, // None = intra-module call
                    callee_function: "parse_source_with_registry".to_string(),
                    arity: 3,
                    line: 15,
                },
            ],
        };

        graph.add_parse_result(&parse_result);

        // Verify the call edge was created
        let caller_id = NodeId::function("parser", "parse_source", 2);
        let callee_id = NodeId::function("parser", "parse_source_with_registry", 3);

        assert!(graph.contains_node(&caller_id), "Caller node should exist");
        assert!(graph.contains_node(&callee_id), "Callee node should exist");

        // Count call edges
        let call_edges: Vec<_> = graph
            .edges()
            .filter(|(_, _, e)| e.edge_type == EdgeType::new("call"))
            .collect();

        assert_eq!(call_edges.len(), 1, "Should have exactly one call edge");

        let (from, to, edge) = &call_edges[0];
        assert_eq!(from.function.as_deref(), Some("parse_source"));
        assert_eq!(to.function.as_deref(), Some("parse_source_with_registry"));
        assert_eq!(edge.edge_type, EdgeType::new("call"));
    }
}
