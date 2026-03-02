use crate::error::{AppError, Result};
use crate::parser::{CallSite, FunctionDecl, ImportDecl, ModuleDecl, ParseResult};
use std::path::Path;
use tracing::debug;
use tree_sitter::{Parser, Query, QueryCursor};

fn get_language() -> tree_sitter::Language {
    tree_sitter_rust::language()
}

pub fn parse_source(source: &str, path: &Path) -> Result<ParseResult> {
    let mut parser = Parser::new();
    let language = get_language();
    parser.set_language(&language)?;

    let tree = parser.parse(source, None).ok_or_else(|| AppError::Parse {
        message: "Failed to parse file".to_string(),
        file: Some(path.display().to_string()),
        line: None,
    })?;

    let mut result = ParseResult {
        file_path: path.to_path_buf(),
        modules: Vec::new(),
        functions: Vec::new(),
        imports: Vec::new(),
        aliases: Vec::new(),
        uses: Vec::new(),
        calls: Vec::new(),
    };

    // Extract the implicit module from file path (e.g., src/foo/bar.rs -> foo::bar)
    let implicit_module = path_to_module(path);
    if !implicit_module.is_empty() {
        result.modules.push(ModuleDecl {
            name: implicit_module.clone(),
            line: 1,
        });
    }

    extract_modules(source, &tree, &mut result.modules, &implicit_module)?;
    extract_structs(source, &tree, &mut result.modules, &implicit_module)?;
    extract_functions(source, &tree, &mut result.functions, &implicit_module)?;
    extract_impl_functions(source, &tree, &mut result.functions, &implicit_module)?;
    extract_uses(source, &tree, &mut result.imports, &implicit_module)?;
    extract_calls(source, &tree, &mut result.calls, &implicit_module)?;

    debug!(
        "Parsed {}: {} modules, {} functions, {} calls",
        path.display(),
        result.modules.len(),
        result.functions.len(),
        result.calls.len()
    );

    Ok(result)
}

/// Convert a file path to a Rust module path
fn path_to_module(path: &Path) -> String {
    let path_str = path.to_string_lossy();

    // Remove common prefixes
    let stripped = path_str
        .trim_start_matches("src/")
        .trim_start_matches("lib/")
        .trim_start_matches("tests/")
        .trim_end_matches(".rs");

    // Handle mod.rs and lib.rs specially
    let stripped = if stripped.ends_with("/mod") {
        stripped.trim_end_matches("/mod")
    } else if stripped == "lib" || stripped == "main" {
        return String::new();
    } else {
        stripped
    };

    // Convert path separators to ::
    stripped.replace('/', "::")
}

fn extract_modules(
    source: &str,
    tree: &tree_sitter::Tree,
    modules: &mut Vec<ModuleDecl>,
    parent_module: &str,
) -> Result<()> {
    let language = get_language();

    // Match mod declarations: `mod foo;` or `mod foo { ... }`
    let query_str = r#"
        (mod_item
          name: (identifier) @mod_name)
    "#;

    let query = Query::new(&language, query_str)?;
    let mut cursor = QueryCursor::new();
    let mod_name_idx = query.capture_index_for_name("mod_name").unwrap();

    for match_ in cursor.matches(&query, tree.root_node(), source.as_bytes()) {
        for capture in match_.captures {
            if capture.index == mod_name_idx {
                let name = node_text(source, &capture.node);
                let line = capture.node.start_position().row + 1;

                let full_name = if parent_module.is_empty() {
                    name
                } else {
                    format!("{}::{}", parent_module, name)
                };

                modules.push(ModuleDecl {
                    name: full_name,
                    line,
                });
            }
        }
    }

    Ok(())
}

fn extract_structs(
    source: &str,
    tree: &tree_sitter::Tree,
    modules: &mut Vec<ModuleDecl>,
    implicit_module: &str,
) -> Result<()> {
    let language = get_language();

    // Match struct definitions
    let query_str = r#"
        (struct_item
          name: (type_identifier) @struct_name)
    "#;

    let query = Query::new(&language, query_str)?;
    let mut cursor = QueryCursor::new();
    let struct_name_idx = query.capture_index_for_name("struct_name").unwrap();

    for match_ in cursor.matches(&query, tree.root_node(), source.as_bytes()) {
        for capture in match_.captures {
            if capture.index == struct_name_idx {
                let name = node_text(source, &capture.node);
                let line = capture.node.start_position().row + 1;
                // We no longer rely on previous structs to determine parent via line mapping.
                // Instead, we compute parent strictly by AST.
                let parent = find_enclosing_module(line, source, tree, implicit_module);

                let full_name = if parent.is_empty() {
                    name
                } else {
                    format!("{}::{}", parent, name)
                };

                modules.push(ModuleDecl {
                    name: full_name,
                    line,
                });
            }
        }
    }

    // Match enum definitions
    let enum_query_str = r#"
        (enum_item
          name: (type_identifier) @enum_name)
    "#;

    let enum_query = Query::new(&language, enum_query_str)?;
    let enum_name_idx = enum_query.capture_index_for_name("enum_name").unwrap();

    for match_ in cursor.matches(&enum_query, tree.root_node(), source.as_bytes()) {
        for capture in match_.captures {
            if capture.index == enum_name_idx {
                let name = node_text(source, &capture.node);
                let line = capture.node.start_position().row + 1;
                let parent = find_enclosing_module(line, source, tree, implicit_module);

                let full_name = if parent.is_empty() {
                    name
                } else {
                    format!("{}::{}", parent, name)
                };

                modules.push(ModuleDecl {
                    name: full_name,
                    line,
                });
            }
        }
    }

    // Match trait definitions
    let trait_query_str = r#"
        (trait_item
          name: (type_identifier) @trait_name)
    "#;

    let trait_query = Query::new(&language, trait_query_str)?;
    let trait_name_idx = trait_query.capture_index_for_name("trait_name").unwrap();

    for match_ in cursor.matches(&trait_query, tree.root_node(), source.as_bytes()) {
        for capture in match_.captures {
            if capture.index == trait_name_idx {
                let name = node_text(source, &capture.node);
                let line = capture.node.start_position().row + 1;
                let parent = find_enclosing_module(line, source, tree, implicit_module);

                let full_name = if parent.is_empty() {
                    name
                } else {
                    format!("{}::{}", parent, name)
                };

                modules.push(ModuleDecl {
                    name: full_name,
                    line,
                });
            }
        }
    }

    Ok(())
}

fn extract_functions(
    source: &str,
    tree: &tree_sitter::Tree,
    functions: &mut Vec<FunctionDecl>,
    implicit_module: &str,
) -> Result<()> {
    let language = get_language();

    // Match function definitions
    let query_str = r#"
        (function_item
          (visibility_modifier)? @visibility
          name: (identifier) @func_name
          parameters: (parameters) @params)
    "#;

    let query = Query::new(&language, query_str)?;
    let mut cursor = QueryCursor::new();

    let visibility_idx = query.capture_index_for_name("visibility");
    let func_name_idx = query.capture_index_for_name("func_name").unwrap();
    let params_idx = query.capture_index_for_name("params").unwrap();

    for match_ in cursor.matches(&query, tree.root_node(), source.as_bytes()) {
        let mut is_public = false;
        let mut func_name = String::new();
        let mut arity = 0;
        let mut line = 0;

        for capture in match_.captures {
            if Some(capture.index) == visibility_idx {
                let vis = node_text(source, &capture.node);
                is_public = vis.starts_with("pub");
            } else if capture.index == func_name_idx {
                func_name = node_text(source, &capture.node);
                line = capture.node.start_position().row + 1;
            } else if capture.index == params_idx {
                arity = count_parameters(&capture.node, source);
            }
        }

        if !func_name.is_empty() {
            let module = find_enclosing_module(line, source, tree, implicit_module);
            functions.push(FunctionDecl {
                module,
                name: func_name,
                arity,
                line,
                is_private: !is_public,
            });
        }
    }

    Ok(())
}

fn extract_impl_functions(
    source: &str,
    tree: &tree_sitter::Tree,
    functions: &mut Vec<FunctionDecl>,
    implicit_module: &str,
) -> Result<()> {
    let language = get_language();

    // Match impl blocks and their methods
    let query_str = r#"
        (impl_item
          type: (type_identifier) @impl_type
          body: (declaration_list
            (function_item
              (visibility_modifier)? @visibility
              name: (identifier) @func_name
              parameters: (parameters) @params)))
    "#;

    let query = Query::new(&language, query_str)?;
    let mut cursor = QueryCursor::new();

    let impl_type_idx = query.capture_index_for_name("impl_type").unwrap();
    let visibility_idx = query.capture_index_for_name("visibility");
    let func_name_idx = query.capture_index_for_name("func_name").unwrap();
    let params_idx = query.capture_index_for_name("params").unwrap();

    for match_ in cursor.matches(&query, tree.root_node(), source.as_bytes()) {
        let mut impl_type = String::new();
        let mut is_public = false;
        let mut func_name = String::new();
        let mut arity = 0;
        let mut line = 0;

        for capture in match_.captures {
            if capture.index == impl_type_idx {
                impl_type = node_text(source, &capture.node);
            } else if Some(capture.index) == visibility_idx {
                let vis = node_text(source, &capture.node);
                is_public = vis.starts_with("pub");
            } else if capture.index == func_name_idx {
                func_name = node_text(source, &capture.node);
                line = capture.node.start_position().row + 1;
            } else if capture.index == params_idx {
                arity = count_parameters(&capture.node, source);
            }
        }

        if !func_name.is_empty() {
            let base_module = find_enclosing_module(line, source, tree, implicit_module);
            let module = if base_module.is_empty() {
                impl_type
            } else if base_module.ends_with(&impl_type) {
                base_module
            } else {
                format!("{}::{}", base_module, impl_type)
            };

            functions.push(FunctionDecl {
                module,
                name: func_name,
                arity,
                line,
                is_private: !is_public,
            });
        }
    }

    Ok(())
}

fn extract_uses(
    source: &str,
    tree: &tree_sitter::Tree,
    imports: &mut Vec<ImportDecl>,
    implicit_module: &str,
) -> Result<()> {
    let language = get_language();

    // Match use declarations
    let query_str = r#"
        (use_declaration
          argument: (_) @use_path)
    "#;

    let query = Query::new(&language, query_str)?;
    let mut cursor = QueryCursor::new();
    let use_path_idx = query.capture_index_for_name("use_path").unwrap();

    for match_ in cursor.matches(&query, tree.root_node(), source.as_bytes()) {
        for capture in match_.captures {
            if capture.index == use_path_idx {
                let target = node_text(source, &capture.node);
                let line = capture.node.start_position().row + 1;
                let module = find_enclosing_module(line, source, tree, implicit_module);

                imports.push(ImportDecl {
                    module,
                    target,
                    line,
                });
            }
        }
    }

    Ok(())
}

fn extract_calls(
    source: &str,
    tree: &tree_sitter::Tree,
    calls: &mut Vec<CallSite>,
    implicit_module: &str,
) -> Result<()> {
    let language = get_language();

    // Match function calls with path (e.g., module::func())
    let query_str = r#"
        (call_expression
          function: (scoped_identifier
            path: (_) @path
            name: (identifier) @func_name)
          arguments: (arguments) @args)
    "#;

    let query = Query::new(&language, query_str)?;
    let mut cursor = QueryCursor::new();

    let path_idx = query.capture_index_for_name("path").unwrap();
    let func_name_idx = query.capture_index_for_name("func_name").unwrap();
    let args_idx = query.capture_index_for_name("args").unwrap();

    for match_ in cursor.matches(&query, tree.root_node(), source.as_bytes()) {
        let mut callee_path = String::new();
        let mut func_name = String::new();
        let mut arity = 0;
        let mut line = 0;

        for capture in match_.captures {
            if capture.index == path_idx {
                callee_path = node_text(source, &capture.node);
                line = capture.node.start_position().row + 1;
            } else if capture.index == func_name_idx {
                func_name = node_text(source, &capture.node);
            } else if capture.index == args_idx {
                arity = count_arguments(&capture.node, source);
            }
        }

        if !func_name.is_empty() {
            let module = find_enclosing_module(line, source, tree, implicit_module);
            let caller_func = find_enclosing_function(line, source, tree)
                .unwrap_or_else(|| "unknown".to_string());

            calls.push(CallSite {
                module: module.clone(),
                function: caller_func,
                callee_module: Some(callee_path),
                callee_function: func_name,
                arity,
                line,
            });
        }
    }

    // Match simple function calls (e.g., func())
    let simple_query_str = r#"
        (call_expression
          function: (identifier) @func_name
          arguments: (arguments) @args)
    "#;

    let simple_query = Query::new(&language, simple_query_str)?;
    let simple_func_idx = simple_query.capture_index_for_name("func_name").unwrap();
    let simple_args_idx = simple_query.capture_index_for_name("args").unwrap();

    for match_ in cursor.matches(&simple_query, tree.root_node(), source.as_bytes()) {
        let mut func_name = String::new();
        let mut arity = 0;
        let mut line = 0;

        for capture in match_.captures {
            if capture.index == simple_func_idx {
                func_name = node_text(source, &capture.node);
                line = capture.node.start_position().row + 1;
            } else if capture.index == simple_args_idx {
                arity = count_arguments(&capture.node, source);
            }
        }

        if !func_name.is_empty() {
            let module = find_enclosing_module(line, source, tree, implicit_module);
            let caller_func = find_enclosing_function(line, source, tree)
                .unwrap_or_else(|| "unknown".to_string());

            calls.push(CallSite {
                module: module.clone(),
                function: caller_func,
                callee_module: None,
                callee_function: func_name,
                arity,
                line,
            });
        }
    }

    // Match method calls (e.g., obj.method())
    let method_query_str = r#"
        (call_expression
          function: (field_expression
            value: (_) @receiver
            field: (field_identifier) @method_name)
          arguments: (arguments) @args)
    "#;

    let method_query = Query::new(&language, method_query_str)?;
    let receiver_idx = method_query.capture_index_for_name("receiver").unwrap();
    let method_name_idx = method_query.capture_index_for_name("method_name").unwrap();
    let method_args_idx = method_query.capture_index_for_name("args").unwrap();

    for match_ in cursor.matches(&method_query, tree.root_node(), source.as_bytes()) {
        let mut receiver = String::new();
        let mut method_name = String::new();
        let mut arity = 0;
        let mut line = 0;

        for capture in match_.captures {
            if capture.index == receiver_idx {
                receiver = node_text(source, &capture.node);
                line = capture.node.start_position().row + 1;
            } else if capture.index == method_name_idx {
                method_name = node_text(source, &capture.node);
            } else if capture.index == method_args_idx {
                arity = count_arguments(&capture.node, source);
            }
        }

        if !method_name.is_empty() {
            let module = find_enclosing_module(line, source, tree, implicit_module);
            let caller_func = find_enclosing_function(line, source, tree)
                .unwrap_or_else(|| "unknown".to_string());

            // For method calls, we use the receiver as a hint but can't always resolve the type
            calls.push(CallSite {
                module: module.clone(),
                function: caller_func,
                callee_module: Some(receiver),
                callee_function: method_name,
                arity,
                line,
            });
        }
    }

    Ok(())
}

fn find_enclosing_module(line: usize, source: &str, tree: &tree_sitter::Tree, implicit_module: &str) -> String {
    let row = line.saturating_sub(1);
    let point = tree_sitter::Point::new(row, 0);
    
    let mut current = tree.root_node().descendant_for_point_range(point, point);
    let mut parts = Vec::new();
    
    while let Some(node) = current {
        let kind = node.kind();
        if kind == "mod_item" {
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if child.kind() == "identifier" {
                    parts.push(node_text(source, &child));
                    break;
                }
            }
        } else if kind == "impl_item" {
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if child.kind() == "type_identifier" {
                    parts.push(node_text(source, &child));
                    break;
                }
            }
        } else if kind == "struct_item" || kind == "enum_item" || kind == "trait_item" {
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if child.kind() == "type_identifier" {
                    parts.push(node_text(source, &child));
                    break;
                }
            }
        }
        current = node.parent();
    }
    
    parts.reverse();
    
    let mut result = implicit_module.to_string();
    for part in parts {
        if result.is_empty() {
            result = part;
        } else {
            result = format!("{}::{}", result, part);
        }
    }
    result
}

fn find_enclosing_function(line: usize, source: &str, tree: &tree_sitter::Tree) -> Option<String> {
    let language = get_language();

    let query_str = r#"
        (function_item
          name: (identifier) @func_name)
    "#;

    let query = Query::new(&language, query_str).ok()?;
    let mut cursor = QueryCursor::new();
    let func_name_idx = query.capture_index_for_name("func_name")?;

    let mut best_match: Option<(usize, usize, String)> = None;

    for match_ in cursor.matches(&query, tree.root_node(), source.as_bytes()) {
        for capture in match_.captures {
            if capture.index == func_name_idx {
                let parent = capture.node.parent()?;
                let start_row = parent.start_position().row + 1;
                let end_row = parent.end_position().row + 1;

                if line >= start_row && line <= end_row {
                    let func_name = node_text(source, &capture.node);
                    if let Some((best_start, best_end, _)) = best_match {
                        if start_row >= best_start && end_row <= best_end {
                            best_match = Some((start_row, end_row, func_name));
                        }
                    } else {
                        best_match = Some((start_row, end_row, func_name));
                    }
                }
            }
        }
    }

    best_match.map(|(_, _, name)| name)
}

fn count_parameters(node: &tree_sitter::Node, source: &str) -> usize {
    let mut count = 0;
    let mut cursor = node.walk();

    for child in node.children(&mut cursor) {
        let kind = child.kind();
        // Count parameter nodes, excluding self parameters for method arity
        if kind == "parameter" || kind == "self_parameter" {
            // Don't count &self, &mut self, self for arity purposes
            let text = node_text(source, &child);
            if !text.contains("self") {
                count += 1;
            }
        }
    }

    count
}

fn count_arguments(node: &tree_sitter::Node, _source: &str) -> usize {
    let mut count = 0;
    let mut cursor = node.walk();

    for child in node.children(&mut cursor) {
        if child.is_named() && child.kind() != "(" && child.kind() != ")" && child.kind() != "," {
            count += 1;
        }
    }

    count
}

fn node_text(source: &str, node: &tree_sitter::Node) -> String {
    source[node.byte_range()].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_parse_simple_module() {
        let source = r#"
pub fn hello(name: &str) {
    println!("Hello, {}!", name);
}

fn private_func() -> i32 {
    42
}
"#;
        let path = PathBuf::from("src/example.rs");
        let result = parse_source(source, &path).unwrap();

        assert!(!result.functions.is_empty());
        assert!(result
            .functions
            .iter()
            .any(|f| f.name == "hello" && !f.is_private));
        assert!(result
            .functions
            .iter()
            .any(|f| f.name == "private_func" && f.is_private));
    }

    #[test]
    fn test_parse_struct_impl() {
        let source = r#"
pub struct User {
    name: String,
}

impl User {
    pub fn new(name: String) -> Self {
        Self { name }
    }

    fn validate(&self) -> bool {
        !self.name.is_empty()
    }
}
"#;
        let path = PathBuf::from("src/user.rs");
        let result = parse_source(source, &path).unwrap();

        assert!(result.modules.iter().any(|m| m.name.contains("User")));
        assert!(result.functions.iter().any(|f| f.name == "new"));
        assert!(result.functions.iter().any(|f| f.name == "validate"));
    }

    #[test]
    fn test_path_to_module() {
        assert_eq!(path_to_module(Path::new("src/foo/bar.rs")), "foo::bar");
        assert_eq!(path_to_module(Path::new("src/lib.rs")), "");
        assert_eq!(path_to_module(Path::new("src/main.rs")), "");
        assert_eq!(path_to_module(Path::new("src/foo/mod.rs")), "foo");
    }
}
