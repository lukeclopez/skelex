use crate::error::{AppError, Result};
use crate::graph::{DependencyGraph, EdgeType, GraphEdge, GraphNode, NodeId, NodeType};
use rusqlite::{params, Connection};
use std::path::Path;

pub struct Storage {
    conn: Connection,
}

#[derive(Debug)]
pub struct Stats {
    pub module_count: usize,
    pub function_count: usize,
    pub edge_count: usize,
    pub file_count: usize,
    pub top_modules: Vec<(String, usize)>,
}

impl Storage {
    pub fn new(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        let storage = Self { conn };
        storage.init_schema()?;
        Ok(storage)
    }

    pub fn open(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Err(AppError::DatabaseNotFound {
                path: path.display().to_string(),
            });
        }
        let conn = Connection::open(path)?;
        Ok(Self { conn })
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS nodes (
                id TEXT PRIMARY KEY,
                node_type TEXT NOT NULL,
                module TEXT NOT NULL,
                function TEXT,
                arity INTEGER,
                file_path TEXT,
                line INTEGER,
                is_private INTEGER DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS edges (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                from_id TEXT NOT NULL,
                to_id TEXT NOT NULL,
                edge_type TEXT NOT NULL,
                line INTEGER,
                FOREIGN KEY (from_id) REFERENCES nodes(id),
                FOREIGN KEY (to_id) REFERENCES nodes(id)
            );

            CREATE INDEX IF NOT EXISTS idx_nodes_module ON nodes(module);
            CREATE INDEX IF NOT EXISTS idx_nodes_function ON nodes(function);
            CREATE INDEX IF NOT EXISTS idx_edges_from ON edges(from_id);
            CREATE INDEX IF NOT EXISTS idx_edges_to ON edges(to_id);
            CREATE INDEX IF NOT EXISTS idx_edges_type ON edges(edge_type);

            CREATE VIRTUAL TABLE IF NOT EXISTS search USING fts5(
                id, signature, module, function, file_path
            );

            CREATE TRIGGER IF NOT EXISTS nodes_ai AFTER INSERT ON nodes BEGIN
                INSERT INTO search(id, signature, module, function, file_path)
                VALUES (
                    new.id,
                    CASE WHEN new.function IS NOT NULL AND new.arity IS NOT NULL
                        THEN new.module || '.' || new.function || '/' || new.arity
                        WHEN new.function IS NOT NULL THEN new.module || '.' || new.function
                        ELSE new.module END,
                    new.module, new.function, new.file_path
                );
            END;

            CREATE TABLE IF NOT EXISTS centrality (
                node_id TEXT PRIMARY KEY,
                in_degree INTEGER DEFAULT 0,
                out_degree INTEGER DEFAULT 0,
                pagerank REAL DEFAULT 0.0,
                FOREIGN KEY (node_id) REFERENCES nodes(id)
            );
            "#,
        )?;
        Ok(())
    }

    pub fn save_graph(&self, graph: &DependencyGraph) -> Result<()> {
        self.conn.execute("DELETE FROM centrality", [])?;
        self.conn.execute("DELETE FROM edges", [])?;
        self.conn.execute("DELETE FROM nodes", [])?;
        self.conn.execute("DELETE FROM search", [])?;

        let tx = self.conn.unchecked_transaction()?;

        {
            let mut stmt = tx.prepare(
                "INSERT OR REPLACE INTO nodes (id, node_type, module, function, arity, file_path, line, is_private)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;

            for node in graph.nodes() {
                let node_type = match node.node_type {
                    NodeType::Module => "module",
                    NodeType::Function => "function",
                    NodeType::Struct => "struct",
                    NodeType::Protocol => "protocol",
                };
                stmt.execute(params![
                    node.id.as_str(),
                    node_type,
                    node.module,
                    node.function,
                    node.arity,
                    node.file_path,
                    node.line,
                    node.is_private as i32,
                ])?;
            }
        }

        {
            let mut stmt = tx.prepare(
                "INSERT INTO edges (from_id, to_id, edge_type, line) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (from, to, edge) in graph.edges() {
                stmt.execute(params![
                    from.id.as_str(),
                    to.id.as_str(),
                    edge.edge_type.to_string(),
                    edge.line
                ])?;
            }
        }

        self.compute_centrality(&tx)?;
        tx.commit()?;
        Ok(())
    }

    fn compute_centrality(&self, conn: &Connection) -> Result<()> {
        conn.execute_batch(
            r#"
            INSERT INTO centrality (node_id, in_degree, out_degree, pagerank)
            SELECT n.id, COALESCE(i.in_deg, 0), COALESCE(o.out_deg, 0), 0.0
            FROM nodes n
            LEFT JOIN (SELECT to_id, COUNT(*) as in_deg FROM edges GROUP BY to_id) i ON n.id = i.to_id
            LEFT JOIN (SELECT from_id, COUNT(*) as out_deg FROM edges GROUP BY from_id) o ON n.id = o.from_id;
            "#,
        )?;
        Ok(())
    }

    pub fn load_graph(&self) -> Result<DependencyGraph> {
        let mut graph = DependencyGraph::new();

        let mut stmt = self.conn.prepare(
            "SELECT id, node_type, module, function, arity, file_path, line, is_private FROM nodes",
        )?;

        let nodes = stmt.query_map([], |row| {
            let id_str: String = row.get(0)?;
            let node_type_str: String = row.get(1)?;
            let node_type = match node_type_str.as_str() {
                "function" => NodeType::Function,
                "struct" => NodeType::Struct,
                "protocol" => NodeType::Protocol,
                _ => NodeType::Module,
            };
            Ok(GraphNode {
                id: NodeId::from(id_str),
                node_type,
                module: row.get(2)?,
                function: row.get(3)?,
                arity: row.get(4)?,
                file_path: row.get(5)?,
                line: row.get(6)?,
                is_private: row.get::<_, i32>(7)? != 0,
            })
        })?;

        for node in nodes {
            graph.add_node(node?);
        }

        let mut stmt = self
            .conn
            .prepare("SELECT from_id, to_id, edge_type, line FROM edges")?;
        let edges = stmt.query_map([], |row| {
            let from_id: String = row.get(0)?;
            let to_id: String = row.get(1)?;
            let edge_type_str: String = row.get(2)?;
            let line: Option<usize> = row.get(3)?;
            let edge_type = match edge_type_str.as_str() {
                "call" => EdgeType::Call,
                "use" => EdgeType::Use,
                "import" => EdgeType::Import,
                "alias" => EdgeType::Alias,
                "implement" => EdgeType::Implement,
                _ => EdgeType::Contains,
            };
            Ok((from_id, to_id, GraphEdge { edge_type, line }))
        })?;

        for edge in edges {
            let (from_id, to_id, edge_data) = edge?;
            graph.add_edge(&NodeId::from(from_id), &NodeId::from(to_id), edge_data);
        }

        Ok(graph)
    }

    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<GraphNode>> {
        let mut stmt = self.conn.prepare(
            r#"SELECT n.id, n.node_type, n.module, n.function, n.arity, n.file_path, n.line, n.is_private
               FROM search s JOIN nodes n ON s.id = n.id
               WHERE search MATCH ?1 ORDER BY rank LIMIT ?2"#,
        )?;
        self.query_nodes(&mut stmt, params![query, limit])
    }

    pub fn query_by_centrality(&self, query: &str, limit: usize) -> Result<Vec<GraphNode>> {
        let mut stmt = self.conn.prepare(
            r#"SELECT n.id, n.node_type, n.module, n.function, n.arity, n.file_path, n.line, n.is_private
               FROM nodes n JOIN centrality c ON n.id = c.node_id
               WHERE n.module LIKE ?1 OR n.function LIKE ?1
               ORDER BY c.in_degree DESC LIMIT ?2"#,
        )?;
        let pattern = format!("%{}%", query);
        self.query_nodes(&mut stmt, params![pattern, limit])
    }

    pub fn query_dependencies(&self, query: &str, limit: usize) -> Result<Vec<GraphNode>> {
        let mut stmt = self.conn.prepare(
            r#"SELECT DISTINCT n2.id, n2.node_type, n2.module, n2.function, n2.arity, n2.file_path, n2.line, n2.is_private
               FROM nodes n1 JOIN edges e ON n1.id = e.from_id JOIN nodes n2 ON e.to_id = n2.id
               WHERE n1.module LIKE ?1 OR n1.function LIKE ?1 LIMIT ?2"#,
        )?;
        let pattern = format!("%{}%", query);
        self.query_nodes(&mut stmt, params![pattern, limit])
    }

    pub fn query_dependents(&self, query: &str, limit: usize) -> Result<Vec<GraphNode>> {
        let mut stmt = self.conn.prepare(
            r#"SELECT DISTINCT n2.id, n2.node_type, n2.module, n2.function, n2.arity, n2.file_path, n2.line, n2.is_private
               FROM nodes n1 JOIN edges e ON n1.id = e.to_id JOIN nodes n2 ON e.from_id = n2.id
               WHERE n1.module LIKE ?1 OR n1.function LIKE ?1 LIMIT ?2"#,
        )?;
        let pattern = format!("%{}%", query);
        self.query_nodes(&mut stmt, params![pattern, limit])
    }

    fn query_nodes(
        &self,
        stmt: &mut rusqlite::Statement,
        params: impl rusqlite::Params,
    ) -> Result<Vec<GraphNode>> {
        let nodes = stmt.query_map(params, |row| {
            let id_str: String = row.get(0)?;
            let node_type_str: String = row.get(1)?;
            let node_type = match node_type_str.as_str() {
                "function" => NodeType::Function,
                "struct" => NodeType::Struct,
                "protocol" => NodeType::Protocol,
                _ => NodeType::Module,
            };
            Ok(GraphNode {
                id: NodeId::from(id_str),
                node_type,
                module: row.get(2)?,
                function: row.get(3)?,
                arity: row.get(4)?,
                file_path: row.get(5)?,
                line: row.get(6)?,
                is_private: row.get::<_, i32>(7)? != 0,
            })
        })?;
        nodes
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(Into::into)
    }

    pub fn get_stats(&self) -> Result<Stats> {
        let module_count: usize = self.conn.query_row(
            "SELECT COUNT(*) FROM nodes WHERE node_type = 'module'",
            [],
            |r| r.get(0),
        )?;
        let function_count: usize = self.conn.query_row(
            "SELECT COUNT(*) FROM nodes WHERE node_type = 'function'",
            [],
            |r| r.get(0),
        )?;
        let edge_count: usize = self
            .conn
            .query_row("SELECT COUNT(*) FROM edges", [], |r| r.get(0))?;
        let file_count: usize = self.conn.query_row(
            "SELECT COUNT(DISTINCT file_path) FROM nodes WHERE file_path IS NOT NULL",
            [],
            |r| r.get(0),
        )?;

        let mut stmt = self.conn.prepare(
            r#"SELECT n.module, c.in_degree + c.out_degree as total
               FROM nodes n JOIN centrality c ON n.id = c.node_id
               WHERE n.node_type = 'module' ORDER BY total DESC LIMIT 10"#,
        )?;
        let top_modules: Vec<(String, usize)> = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .filter_map(|r| r.ok())
            .collect();

        Ok(Stats {
            module_count,
            function_count,
            edge_count,
            file_count,
            top_modules,
        })
    }

    pub fn find_callers(&self, function: &str, depth: usize) -> Result<Vec<Vec<GraphNode>>> {
        self.find_neighbors(function, depth, true, Some(&["call"]))
    }

    pub fn find_callees(&self, function: &str, depth: usize) -> Result<Vec<Vec<GraphNode>>> {
        self.find_neighbors(function, depth, false, Some(&["call"]))
    }

    pub fn find_importers(&self, module: &str, depth: usize) -> Result<Vec<Vec<GraphNode>>> {
        self.find_neighbors(module, depth, true, Some(&["use", "import"]))
    }

    pub fn find_importees(&self, module: &str, depth: usize) -> Result<Vec<Vec<GraphNode>>> {
        self.find_neighbors(module, depth, false, Some(&["use", "import"]))
    }

    pub fn find_impacts(&self, symbol: &str, depth: usize) -> Result<Vec<Vec<GraphNode>>> {
        self.find_neighbors(
            symbol,
            depth,
            true,
            Some(&["call", "use", "import", "implement", "alias"]),
        )
    }

    fn find_neighbors(
        &self,
        function: &str,
        depth: usize,
        incoming: bool,
        edge_types: Option<&[&str]>,
    ) -> Result<Vec<Vec<GraphNode>>> {
        let mut results = Vec::new();

        let mut current_ids: Vec<String> = Vec::new();

        // 1. Try to find nodes where function name matches exactly or id matches exactly
        let mut stmt = self
            .conn
            .prepare("SELECT id FROM nodes WHERE function = ?1 OR id = ?1")?;
        let mut nodes_by_func: Vec<String> = stmt
            .query_map(params![function], |row| row.get(0))?
            .filter_map(|r| r.ok())
            .collect();

        // 2. If no exact match and it contains a module prefix, try to match module + function
        if nodes_by_func.is_empty() && function.contains('.') {
            if let Some(last_dot) = function.rfind('.') {
                let module = &function[..last_dot];
                let func_with_arity = &function[last_dot + 1..];

                let (func_name, arity) = if let Some(slash) = func_with_arity.find('/') {
                    (
                        func_with_arity[..slash].to_string(),
                        Some(func_with_arity[slash + 1..].to_string()),
                    )
                } else {
                    (func_with_arity.to_string(), None)
                };

                let sql = if arity.is_some() {
                    "SELECT id FROM nodes WHERE module = ?1 AND function = ?2 AND arity = ?3"
                } else {
                    "SELECT id FROM nodes WHERE module = ?1 AND function = ?2"
                };

                let mut stmt = self.conn.prepare(sql)?;
                if let Some(a_str) = arity {
                    if let Ok(a_num) = a_str.parse::<usize>() {
                        nodes_by_func = stmt
                            .query_map(params![module, func_name, a_num], |row| row.get(0))?
                            .filter_map(|r| r.ok())
                            .collect();
                    }
                } else {
                    nodes_by_func = stmt
                        .query_map(params![module, func_name], |row| row.get(0))?
                        .filter_map(|r| r.ok())
                        .collect();
                }
            }
        }

        if !nodes_by_func.is_empty() {
            current_ids = nodes_by_func;
        } else {
            // Fallback to signature parsing logic
            if function.contains('/') || function.chars().next().unwrap_or('a').is_lowercase() {
                let function_id = if let Some(last_dot) = function.rfind('.') {
                    let module = &function[..last_dot];
                    let func_with_arity = &function[last_dot + 1..];
                    format!("function:{}:{}", module, func_with_arity)
                } else {
                    format!("function:{}", function)
                };
                current_ids.push(function_id);
            } else {
                current_ids.push(format!("module:{}", function));
            }
        }

        let (from_col, to_col) = if incoming {
            ("from_id", "to_id")
        } else {
            ("to_id", "from_id")
        };

        for _ in 0..depth {
            if current_ids.is_empty() {
                break;
            }

            let placeholders: String = current_ids
                .iter()
                .map(|_| "?")
                .collect::<Vec<_>>()
                .join(",");

            let edge_filter = match edge_types {
                Some(types) => {
                    let in_clause = types
                        .iter()
                        .map(|t| format!("'{}'", t))
                        .collect::<Vec<_>>()
                        .join(",");
                    format!(" AND e.edge_type IN ({})", in_clause)
                }
                None => String::new(),
            };

            let sql = format!(
                r#"SELECT DISTINCT n.id, n.node_type, n.module, n.function, n.arity, n.file_path, n.line, n.is_private
                   FROM edges e JOIN nodes n ON e.{} = n.id WHERE e.{} IN ({}){}"#,
                from_col, to_col, placeholders, edge_filter
            );

            let mut stmt = self.conn.prepare(&sql)?;
            let mut level_nodes = Vec::new();
            let mut next_ids = Vec::new();

            let mut rows = stmt.query(rusqlite::params_from_iter(&current_ids))?;
            while let Some(row) = rows.next()? {
                let node_type_str: String = row.get(1)?;
                let node_type = match node_type_str.as_str() {
                    "function" => NodeType::Function,
                    "struct" => NodeType::Struct,
                    "protocol" => NodeType::Protocol,
                    _ => NodeType::Module,
                };
                let id_str: String = row.get(0)?;
                next_ids.push(id_str.clone());
                level_nodes.push(GraphNode {
                    id: NodeId::from(id_str),
                    node_type,
                    module: row.get(2)?,
                    function: row.get(3)?,
                    arity: row.get(4)?,
                    file_path: row.get(5)?,
                    line: row.get(6)?,
                    is_private: row.get::<_, i32>(7)? != 0,
                });
            }

            results.push(level_nodes);
            current_ids = next_ids;
        }

        Ok(results)
    }
}
