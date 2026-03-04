use crate::error::{AppError, Result};
use crate::parser::{
    AliasDecl, CallSite, FunctionDecl, ImportDecl, ModuleDecl, ParseResult, UseDecl,
};
use std::collections::HashMap;
use std::path::Path;
use tracing::debug;
use tree_sitter::{Parser, Query, QueryCursor};

fn get_language() -> tree_sitter::Language {
    tree_sitter_elixir::language()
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

    let mut alias_map: HashMap<String, String> = HashMap::new();

    extract_modules(source, &tree, &mut result.modules)?;
    extract_functions(source, &tree, &mut result.functions, &result.modules)?;
    extract_imports(source, &tree, &mut result.imports, &result.modules)?;
    extract_aliases(
        source,
        &tree,
        &mut result.aliases,
        &mut alias_map,
        &result.modules,
    )?;
    extract_uses(source, &tree, &mut result.uses, &result.modules)?;
    extract_calls(
        source,
        &tree,
        &mut result.calls,
        &result.modules,
        &alias_map,
    )?;

    debug!(
        "Parsed {}: {} modules, {} functions, {} calls",
        path.display(),
        result.modules.len(),
        result.functions.len(),
        result.calls.len()
    );

    Ok(result)
}

fn extract_modules(
    source: &str,
    tree: &tree_sitter::Tree,
    modules: &mut Vec<ModuleDecl>,
) -> Result<()> {
    let language = get_language();
    let query_str = r#"
        (call
          target: (identifier) @keyword
          (arguments
            (alias) @module_name)
          (#eq? @keyword "defmodule"))
    "#;

    let query = Query::new(&language, query_str)?;
    let mut cursor = QueryCursor::new();

    let module_name_idx = query.capture_index_for_name("module_name").unwrap();

    for match_ in cursor.matches(&query, tree.root_node(), source.as_bytes()) {
        for capture in match_.captures {
            if capture.index == module_name_idx {
                let node = capture.node;
                let name = node_text(source, &node);
                let line = node.start_position().row + 1;

                modules.push(ModuleDecl { name, line });
            }
        }
    }

    Ok(())
}

fn extract_functions(
    source: &str,
    tree: &tree_sitter::Tree,
    functions: &mut Vec<FunctionDecl>,
    modules: &[ModuleDecl],
) -> Result<()> {
    let language = get_language();

    let query_str = r#"
        [
          (call
            target: (identifier) @keyword
            (arguments
              (call
                target: (identifier) @func_name
                (arguments)? @args))
            (#match? @keyword "^(def|defp|defdelegate)$"))

          (call
            target: (identifier) @keyword
            (arguments
              (binary_operator
                left: (call
                  target: (identifier) @func_name
                  (arguments)? @args)))
            (#match? @keyword "^(def|defp|defdelegate)$"))

          (call
            target: (identifier) @keyword
            (arguments
              (identifier) @func_name)
            (#match? @keyword "^(def|defp|defdelegate)$"))

          (call
            target: (identifier) @keyword
            (arguments
              (binary_operator
                left: (identifier) @func_name))
            (#match? @keyword "^(def|defp|defdelegate)$"))
        ]
    "#;

    let query = Query::new(&language, query_str)?;
    let mut cursor = QueryCursor::new();

    let keyword_idx = query.capture_index_for_name("keyword").unwrap();
    let func_name_idx = query.capture_index_for_name("func_name").unwrap();
    let args_idx = query.capture_index_for_name("args");

    for match_ in cursor.matches(&query, tree.root_node(), source.as_bytes()) {
        let mut keyword = "";
        let mut func_name = "";
        let mut arity = 0;
        let mut line = 0;

        for capture in match_.captures {
            if capture.index == keyword_idx {
                keyword = node_text_ref(source, &capture.node);
                line = capture.node.start_position().row + 1;
            } else if capture.index == func_name_idx {
                func_name = node_text_ref(source, &capture.node);
            } else if Some(capture.index) == args_idx {
                arity = count_arguments(&capture.node, source);
            }
        }

        if !func_name.is_empty() {
            let module = find_enclosing_module(line, modules);
            functions.push(FunctionDecl {
                module,
                name: func_name.to_string(),
                arity,
                line,
                is_private: keyword == "defp",
            });
        }
    }

    // Special handling for defdelegate which often has a bit more complex arguments
    // but extract_functions covers the basic func_name and arity already.

    Ok(())
}

fn extract_imports(
    source: &str,
    tree: &tree_sitter::Tree,
    imports: &mut Vec<ImportDecl>,
    modules: &[ModuleDecl],
) -> Result<()> {
    let language = get_language();

    let query_str = r#"
        (call
          target: (identifier) @keyword
          (arguments
            (alias) @target)
          (#eq? @keyword "import"))
    "#;

    let query = Query::new(&language, query_str)?;
    let mut cursor = QueryCursor::new();

    let target_idx = query.capture_index_for_name("target").unwrap();

    for match_ in cursor.matches(&query, tree.root_node(), source.as_bytes()) {
        for capture in match_.captures {
            if capture.index == target_idx {
                let node = capture.node;
                let target = node_text(source, &node);
                let line = node.start_position().row + 1;
                let module = find_enclosing_module(line, modules);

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

fn extract_aliases(
    source: &str,
    tree: &tree_sitter::Tree,
    aliases: &mut Vec<AliasDecl>,
    alias_map: &mut HashMap<String, String>,
    modules: &[ModuleDecl],
) -> Result<()> {
    let language = get_language();

    let query_str = r#"
        (call
          target: (identifier) @keyword
          (arguments
            (alias) @target)
          (#eq? @keyword "alias"))
    "#;

    let query = Query::new(&language, query_str)?;
    let mut cursor = QueryCursor::new();

    let target_idx = query.capture_index_for_name("target").unwrap();

    for match_ in cursor.matches(&query, tree.root_node(), source.as_bytes()) {
        for capture in match_.captures {
            if capture.index == target_idx {
                let node = capture.node;
                let target = node_text(source, &node);
                let line = node.start_position().row + 1;
                let module = find_enclosing_module(line, modules);

                let as_name = extract_alias_as_name(source, &node);
                let short_name = as_name.clone().unwrap_or_else(|| {
                    target.split('.').next_back().unwrap_or(&target).to_string()
                });

                alias_map.insert(short_name, target.clone());

                aliases.push(AliasDecl {
                    module,
                    target,
                    as_name,
                    line,
                });
            }
        }
    }

    Ok(())
}

fn extract_alias_as_name(source: &str, node: &tree_sitter::Node) -> Option<String> {
    if let Some(parent) = node.parent() {
        if let Some(sibling) = parent.next_sibling() {
            let text = node_text(source, &sibling);
            if text.contains("as:") {
                return text.split("as:").nth(1).map(|s| s.trim().to_string());
            }
        }
    }
    None
}

fn extract_uses(
    source: &str,
    tree: &tree_sitter::Tree,
    uses: &mut Vec<UseDecl>,
    modules: &[ModuleDecl],
) -> Result<()> {
    let language = get_language();

    let query_str = r#"
        (call
          target: (identifier) @keyword
          (arguments
            (alias) @target)
          (#match? @keyword "^(use|require)$"))
    "#;

    let query = Query::new(&language, query_str)?;
    let mut cursor = QueryCursor::new();

    let target_idx = query.capture_index_for_name("target").unwrap();

    for match_ in cursor.matches(&query, tree.root_node(), source.as_bytes()) {
        for capture in match_.captures {
            if capture.index == target_idx {
                let node = capture.node;
                let target = node_text(source, &node);
                let line = node.start_position().row + 1;
                let module = find_enclosing_module(line, modules);

                uses.push(UseDecl {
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
    modules: &[ModuleDecl],
    alias_map: &HashMap<String, String>,
) -> Result<()> {
    let language = get_language();

    let query_str = r#"
        (call
          target: (dot
            left: (_) @receiver
            right: (identifier) @method)
          (arguments)? @args)
    "#;

    let query = Query::new(&language, query_str)?;
    let mut cursor = QueryCursor::new();

    let receiver_idx = query.capture_index_for_name("receiver").unwrap();
    let method_idx = query.capture_index_for_name("method").unwrap();
    let args_idx = query.capture_index_for_name("args");

    for match_ in cursor.matches(&query, tree.root_node(), source.as_bytes()) {
        let mut receiver = "";
        let mut method = "";
        let mut arity = 0;
        let mut line = 0;

        for capture in match_.captures {
            if capture.index == receiver_idx {
                receiver = node_text_ref(source, &capture.node);
                line = capture.node.start_position().row + 1;
            } else if capture.index == method_idx {
                method = node_text_ref(source, &capture.node);
            } else if Some(capture.index) == args_idx {
                arity = count_arguments(&capture.node, source);
            }
        }

        if !method.is_empty() && looks_like_module(receiver) {
            let module = find_enclosing_module(line, modules);
            let resolved_receiver = alias_map
                .get(receiver)
                .cloned()
                .unwrap_or_else(|| receiver.to_string());

            calls.push(CallSite {
                module: module.clone(),
                function: find_enclosing_function(line, source, tree)
                    .unwrap_or_else(|| "unknown".to_string()),
                callee_module: Some(resolved_receiver),
                callee_function: method.to_string(),
                arity,
                line,
            });
        }
    }

    let local_query_str = r#"
        (call
          target: (identifier) @func_name
          (arguments)? @args)
    "#;

    let local_query = Query::new(&language, local_query_str)?;
    let func_name_idx = local_query.capture_index_for_name("func_name").unwrap();
    let local_args_idx = local_query.capture_index_for_name("args");

    let keywords = [
        "def",
        "defp",
        "defdelegate",
        "defmodule",
        "defmacro",
        "defmacrop",
        "defstruct",
        "defprotocol",
        "defimpl",
        "import",
        "alias",
        "use",
        "require",
        "if",
        "unless",
        "case",
        "cond",
        "with",
        "for",
        "try",
        "receive",
        "raise",
        "throw",
        "quote",
        "unquote",
    ];

    for match_ in cursor.matches(&local_query, tree.root_node(), source.as_bytes()) {
        let mut func_name = "";
        let mut arity = 0;
        let mut line = 0;
        let mut func_node: Option<tree_sitter::Node> = None;

        for capture in match_.captures {
            if capture.index == func_name_idx {
                func_name = node_text_ref(source, &capture.node);
                line = capture.node.start_position().row + 1;
                func_node = Some(capture.node);
            } else if Some(capture.index) == local_args_idx {
                arity = count_arguments(&capture.node, source);
            }
        }

        if !func_name.is_empty() && !keywords.contains(&func_name) {
            let module = find_enclosing_module(line, modules);

            // Skip if this call is actually part of a defdelegate/def/defp definition
            let mut is_def = false;
            let mut parent = func_node.and_then(|n| n.parent());
            while let Some(p) = parent {
                if p.kind() == "call" {
                    if let Some(target) = p.child_by_field_name("target") {
                        let target_text = node_text_ref(source, &target);
                        if keywords.contains(&target_text) {
                            is_def = true;
                            break;
                        }
                    }
                }
                parent = p.parent();
            }

            if !is_def {
                calls.push(CallSite {
                    module: module.clone(),
                    function: find_enclosing_function(line, source, tree)
                        .unwrap_or_else(|| "unknown".to_string()),
                    callee_module: None,
                    callee_function: func_name.to_string(),
                    arity,
                    line,
                });
            }
        }
    }

    // Now extract the actual delegation call for defdelegate
    let delegate_query_str = r#"
        (call
          target: (identifier) @keyword
          (arguments
            [
              (call target: (identifier) @func_name (arguments)? @args)
              (identifier) @func_name
            ]
            (keywords) @kv)
          (#eq? @keyword "defdelegate"))
    "#;

    let delegate_query = Query::new(&language, delegate_query_str)?;
    let mut cursor = QueryCursor::new();
    let func_name_idx = delegate_query.capture_index_for_name("func_name").unwrap();
    let kv_idx = delegate_query.capture_index_for_name("kv").unwrap();

    for match_ in cursor.matches(&delegate_query, tree.root_node(), source.as_bytes()) {
        let mut func_name = String::new();
        let mut kv_node: Option<tree_sitter::Node> = None;
        let mut line = 0;

        for capture in match_.captures {
            if capture.index == func_name_idx {
                func_name = node_text(source, &capture.node);
                line = capture.node.start_position().row + 1;
            } else if capture.index == kv_idx {
                kv_node = Some(capture.node);
            }
        }

        if let Some(kv) = kv_node {
            let mut to_module = String::new();
            let mut as_func = func_name.clone();

            let mut kv_cursor = kv.walk();
            for pair in kv.children(&mut kv_cursor) {
                if pair.kind() == "pair" {
                    let mut key = String::new();
                    let mut value = String::new();
                    let mut pair_cursor = pair.walk();
                    for child in pair.children(&mut pair_cursor) {
                        match child.kind() {
                            "keyword" => {
                                key = node_text(source, &child)
                                    .trim()
                                    .trim_end_matches(':')
                                    .to_string();
                            }
                            _ if child.is_named() => {
                                value = node_text(source, &child);
                            }
                            _ => {}
                        }
                    }

                    if key == "to" {
                        to_module = value;
                    } else if key == "as" {
                        as_func = value.trim_start_matches(':').to_string();
                    }
                }
            }

            if !to_module.is_empty() {
                let module = find_enclosing_module(line, modules);
                let resolved_to = alias_map
                    .get(&to_module)
                    .cloned()
                    .unwrap_or_else(|| to_module.to_string());

                calls.push(CallSite {
                    module: module.clone(),
                    function: func_name.clone(),
                    callee_module: Some(resolved_to),
                    callee_function: as_func,
                    arity: 0,
                    line,
                });
            }
        }
    }

    Ok(())
}

fn looks_like_module(name: &str) -> bool {
    name.chars()
        .next()
        .map(|c| c.is_uppercase())
        .unwrap_or(false)
}

fn find_enclosing_module(line: usize, modules: &[ModuleDecl]) -> String {
    for module in modules.iter().rev() {
        if module.line <= line {
            return module.name.clone();
        }
    }
    "".to_string()
}

fn find_enclosing_function(line: usize, source: &str, tree: &tree_sitter::Tree) -> Option<String> {
    let language = get_language();

    let query_str = r#"
        [
          (call
            target: (identifier) @keyword
            (arguments
              (call
                target: (identifier) @func_name))
            (#match? @keyword "^(def|defp)$"))

          (call
            target: (identifier) @keyword
            (arguments
              (binary_operator
                left: (call
                  target: (identifier) @func_name)))
            (#match? @keyword "^(def|defp)$"))

          (call
            target: (identifier) @keyword
            (arguments
              (identifier) @func_name)
            (#match? @keyword "^(def|defp)$"))

          (call
            target: (identifier) @keyword
            (arguments
              (binary_operator
                left: (identifier) @func_name))
            (#match? @keyword "^(def|defp)$"))
        ]
    "#;

    let query = Query::new(&language, query_str).ok()?;
    let mut cursor = QueryCursor::new();

    let func_name_idx = query.capture_index_for_name("func_name")?;

    let mut best_match: Option<(usize, String)> = None;

    for match_ in cursor.matches(&query, tree.root_node(), source.as_bytes()) {
        for capture in match_.captures {
            if capture.index == func_name_idx {
                let func_line = capture.node.start_position().row + 1;
                if func_line <= line {
                    let func_name = node_text(source, &capture.node);
                    if best_match
                        .as_ref()
                        .map(|(l, _)| func_line > *l)
                        .unwrap_or(true)
                    {
                        best_match = Some((func_line, func_name));
                    }
                }
            }
        }
    }

    best_match.map(|(_, name)| name)
}

fn count_arguments(node: &tree_sitter::Node, _source: &str) -> usize {
    let mut count = 0;
    let mut cursor = node.walk();

    for child in node.children(&mut cursor) {
        if child.is_named() && child.kind() != "keywords" {
            count += 1;
        }
    }

    count
}

fn node_text(source: &str, node: &tree_sitter::Node) -> String {
    source[node.byte_range()].to_string()
}

fn node_text_ref<'a>(source: &'a str, node: &tree_sitter::Node) -> &'a str {
    &source[node.byte_range()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_parse_simple_module() {
        let source = r#"
defmodule MyApp.Example do
  def hello(name) do
    IO.puts("Hello, #{name}!")
  end

  defp private_func do
    :ok
  end
end
"#;
        let path = PathBuf::from("test.ex");
        let result = parse_source(source, &path).unwrap();

        assert_eq!(result.modules.len(), 1);
        assert_eq!(result.modules[0].name, "MyApp.Example");
        assert!(!result.functions.is_empty());
        assert!(!result.calls.is_empty());
    }

    #[test]
    fn test_parse_guards() {
        let source = r#"
defmodule MyApp.Example do
  def start do
    :ok
  end
  def handle(conn, params) when is_binary(params) do
    normalize_url(params)
  end
  def do_thing when true do
    :ok
  end
  defp private_func do
    :ok
  end
end
"#;
        let mut parser = Parser::new();
        let language = get_language();
        parser.set_language(&language).unwrap();

        let path = PathBuf::from("test.ex");
        let result = parse_source(source, &path).unwrap();
        assert_eq!(result.functions.len(), 4);
    }

    #[test]
    fn test_parse_defdelegate() {
        let source = r#"
defmodule MyApp.MyModule do
  alias Other.Target
  defdelegate my_func(a, b), to: Target, as: :target_func
  defdelegate standard_func(a), to: Target
end
"#;
        let path = PathBuf::from("test.ex");
        let result = parse_source(source, &path).unwrap();

        // 2 defdelegates = 2 functions
        assert_eq!(result.functions.len(), 2);
        assert_eq!(result.functions[0].name, "my_func");
        assert_eq!(result.functions[1].name, "standard_func");

        // Should have 2 calls representing the delegation
        assert_eq!(result.calls.len(), 2);

        let call1 = result
            .calls
            .iter()
            .find(|c| c.function == "my_func")
            .unwrap();
        assert_eq!(call1.callee_module.as_deref(), Some("Other.Target"));
        assert_eq!(call1.callee_function, "target_func");

        let call2 = result
            .calls
            .iter()
            .find(|c| c.function == "standard_func")
            .unwrap();
        assert_eq!(call2.callee_module.as_deref(), Some("Other.Target"));
        assert_eq!(call2.callee_function, "standard_func");
    }
}
