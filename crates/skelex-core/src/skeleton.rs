use crate::error::{AppError, Result};
use std::path::Path;
use tree_sitter::{Parser, Query, QueryCursor};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailLevel {
    Minimal,
    Standard,
    Detailed,
}

pub fn generate_skeleton(file_path: &str, detail: DetailLevel) -> Result<String> {
    let path = Path::new(file_path);
    let source = std::fs::read_to_string(path)?;
    generate_skeleton_from_source(&source, detail)
}

pub fn generate_skeleton_from_source(source: &str, detail: DetailLevel) -> Result<String> {
    let mut parser = Parser::new();
    let language = tree_sitter_elixir::language();
    parser.set_language(&language)?;

    let tree = parser.parse(source, None).ok_or_else(|| AppError::Parse {
        message: "Failed to parse Elixir source".to_string(),
        file: None,
        line: None,
    })?;

    let mut skeleton = SkeletonBuilder::new(source, detail);
    skeleton.extract(&tree)?;

    Ok(skeleton.build())
}

struct SkeletonBuilder<'a> {
    source: &'a str,
    detail: DetailLevel,
    modules: Vec<ModuleSkeleton>,
}

struct ModuleSkeleton {
    name: String,
    line: usize,
    moduledoc: Option<String>,
    uses: Vec<String>,
    aliases: Vec<String>,
    imports: Vec<String>,
    structs: Vec<StructSkeleton>,
    types: Vec<TypeSkeleton>,
    functions: Vec<FunctionSkeleton>,
}

struct StructSkeleton {
    fields: Vec<String>,
}

struct TypeSkeleton {
    definition: String,
}

struct FunctionSkeleton {
    name: String,
    arity: usize,
    is_private: bool,
    spec: Option<String>,
    doc: Option<String>,
    line: usize,
}

impl<'a> SkeletonBuilder<'a> {
    fn new(source: &'a str, detail: DetailLevel) -> Self {
        Self {
            source,
            detail,
            modules: Vec::new(),
        }
    }

    fn extract(&mut self, tree: &tree_sitter::Tree) -> Result<()> {
        self.extract_modules(tree)?;
        self.extract_module_contents(tree)?;
        Ok(())
    }

    fn extract_modules(&mut self, tree: &tree_sitter::Tree) -> Result<()> {
        let language = tree_sitter_elixir::language();
        let query_str = r#"
            (call
              target: (identifier) @keyword
              (arguments (alias) @module_name)
              (#eq? @keyword "defmodule"))
        "#;

        let query = Query::new(&language, query_str)?;
        let mut cursor = QueryCursor::new();
        let module_name_idx = query.capture_index_for_name("module_name").unwrap();

        for match_ in cursor.matches(&query, tree.root_node(), self.source.as_bytes()) {
            for capture in match_.captures {
                if capture.index == module_name_idx {
                    let name = self.node_text(&capture.node);
                    let line = capture.node.start_position().row + 1;

                    self.modules.push(ModuleSkeleton {
                        name,
                        line,
                        moduledoc: None,
                        uses: Vec::new(),
                        aliases: Vec::new(),
                        imports: Vec::new(),
                        structs: Vec::new(),
                        types: Vec::new(),
                        functions: Vec::new(),
                    });
                }
            }
        }

        Ok(())
    }

    fn extract_module_contents(&mut self, tree: &tree_sitter::Tree) -> Result<()> {
        self.extract_functions(tree)?;

        if self.detail != DetailLevel::Minimal {
            self.extract_specs(tree)?;
            self.extract_docs(tree)?;
            self.extract_structs(tree)?;
        }

        if self.detail == DetailLevel::Detailed {
            self.extract_moduledocs(tree)?;
            self.extract_types(tree)?;
            self.extract_uses_aliases_imports(tree)?;
        }

        Ok(())
    }

    fn extract_functions(&mut self, tree: &tree_sitter::Tree) -> Result<()> {
        let language = tree_sitter_elixir::language();
        let query_str = r#"
            (call
              target: (identifier) @keyword
              (arguments
                [
                  (call
                    target: (identifier) @func_name
                    (arguments) @args)
                  (identifier) @func_name
                ])
              (#match? @keyword "^(def|defp)$"))
        "#;

        let query = Query::new(&language, query_str)?;
        let mut cursor = QueryCursor::new();

        let keyword_idx = query.capture_index_for_name("keyword").unwrap();
        let func_name_idx = query.capture_index_for_name("func_name").unwrap();
        let args_idx = query.capture_index_for_name("args");

        for match_ in cursor.matches(&query, tree.root_node(), self.source.as_bytes()) {
            let mut keyword = String::new();
            let mut func_name = String::new();
            let mut arity = 0;
            let mut line = 0;

            for capture in match_.captures {
                if capture.index == keyword_idx {
                    keyword = self.node_text(&capture.node);
                    line = capture.node.start_position().row + 1;
                } else if capture.index == func_name_idx {
                    func_name = self.node_text(&capture.node);
                } else if Some(capture.index) == args_idx {
                    arity = self.count_arguments(&capture.node);
                }
            }

            if !func_name.is_empty() {
                if let Some(module) = self.find_module_for_line(line) {
                    let existing = module
                        .functions
                        .iter_mut()
                        .find(|f| f.name == func_name && f.arity == arity);
                    if existing.is_none() {
                        module.functions.push(FunctionSkeleton {
                            name: func_name,
                            arity,
                            is_private: keyword == "defp",
                            spec: None,
                            doc: None,
                            line,
                        });
                    }
                }
            }
        }

        Ok(())
    }

    fn extract_specs(&mut self, tree: &tree_sitter::Tree) -> Result<()> {
        let language = tree_sitter_elixir::language();
        let query_str = r#"
            (unary_operator
              operator: "@"
              operand: (call
                target: (identifier) @attr_name
                (arguments) @spec_content)
              (#eq? @attr_name "spec"))
        "#;

        let query = Query::new(&language, query_str)?;
        let mut cursor = QueryCursor::new();
        let spec_content_idx = query.capture_index_for_name("spec_content").unwrap();

        for match_ in cursor.matches(&query, tree.root_node(), self.source.as_bytes()) {
            for capture in match_.captures {
                if capture.index == spec_content_idx {
                    let line = capture.node.start_position().row + 1;
                    let spec_text = self.node_text(&capture.node);

                    if let Some((func_name, _arity)) = self.parse_spec_function_name(&spec_text) {
                        if let Some(module) = self.find_module_for_line(line) {
                            if let Some(func) =
                                module.functions.iter_mut().find(|f| f.name == func_name)
                            {
                                func.spec = Some(format!("@spec {}", spec_text));
                            }
                        }
                    }
                }
            }
        }

        Ok(())
    }

    fn extract_docs(&mut self, tree: &tree_sitter::Tree) -> Result<()> {
        let language = tree_sitter_elixir::language();
        let query_str = r#"
            (unary_operator
              operator: "@"
              operand: (call
                target: (identifier) @attr_name
                (arguments
                  (string) @doc_content))
              (#eq? @attr_name "doc"))
        "#;

        let query = Query::new(&language, query_str)?;
        let mut cursor = QueryCursor::new();
        let doc_content_idx = query.capture_index_for_name("doc_content").unwrap();

        for match_ in cursor.matches(&query, tree.root_node(), self.source.as_bytes()) {
            for capture in match_.captures {
                if capture.index == doc_content_idx {
                    let line = capture.node.start_position().row + 1;
                    let doc_text = self.extract_doc_string(&capture.node);

                    if let Some(module) = self.find_module_for_line(line) {
                        if let Some(func) = module.functions.iter_mut().find(|f| f.line > line) {
                            func.doc = Some(doc_text);
                        }
                    }
                }
            }
        }

        Ok(())
    }

    fn extract_moduledocs(&mut self, tree: &tree_sitter::Tree) -> Result<()> {
        let language = tree_sitter_elixir::language();
        let query_str = r#"
            (unary_operator
              operator: "@"
              operand: (call
                target: (identifier) @attr_name
                (arguments
                  (string) @doc_content))
              (#eq? @attr_name "moduledoc"))
        "#;

        let query = Query::new(&language, query_str)?;
        let mut cursor = QueryCursor::new();
        let doc_content_idx = query.capture_index_for_name("doc_content").unwrap();

        for match_ in cursor.matches(&query, tree.root_node(), self.source.as_bytes()) {
            for capture in match_.captures {
                if capture.index == doc_content_idx {
                    let line = capture.node.start_position().row + 1;
                    let doc_text = self.extract_doc_string(&capture.node);

                    if let Some(module) = self.find_module_for_line(line) {
                        module.moduledoc = Some(doc_text);
                    }
                }
            }
        }

        Ok(())
    }

    fn extract_structs(&mut self, tree: &tree_sitter::Tree) -> Result<()> {
        let language = tree_sitter_elixir::language();
        let query_str = r#"
            (call
              target: (identifier) @keyword
              (arguments) @struct_fields
              (#eq? @keyword "defstruct"))
        "#;

        let query = Query::new(&language, query_str)?;
        let mut cursor = QueryCursor::new();
        let struct_fields_idx = query.capture_index_for_name("struct_fields").unwrap();

        for match_ in cursor.matches(&query, tree.root_node(), self.source.as_bytes()) {
            for capture in match_.captures {
                if capture.index == struct_fields_idx {
                    let line = capture.node.start_position().row + 1;
                    let fields_text = self.node_text(&capture.node);
                    let fields = self.parse_struct_fields(&fields_text);

                    if let Some(module) = self.find_module_for_line(line) {
                        module.structs.push(StructSkeleton { fields });
                    }
                }
            }
        }

        Ok(())
    }

    fn extract_types(&mut self, tree: &tree_sitter::Tree) -> Result<()> {
        let language = tree_sitter_elixir::language();
        let query_str = r#"
            (unary_operator
              operator: "@"
              operand: (call
                target: (identifier) @attr_name
                (arguments) @type_def)
              (#match? @attr_name "^(type|typep|opaque)$"))
        "#;

        let query = Query::new(&language, query_str)?;
        let mut cursor = QueryCursor::new();
        let attr_name_idx = query.capture_index_for_name("attr_name").unwrap();
        let type_def_idx = query.capture_index_for_name("type_def").unwrap();

        for match_ in cursor.matches(&query, tree.root_node(), self.source.as_bytes()) {
            let mut attr_name = String::new();
            let mut type_def = String::new();
            let mut line = 0;

            for capture in match_.captures {
                if capture.index == attr_name_idx {
                    attr_name = self.node_text(&capture.node);
                    line = capture.node.start_position().row + 1;
                } else if capture.index == type_def_idx {
                    type_def = self.node_text(&capture.node);
                }
            }

            if !type_def.is_empty() {
                if let Some(module) = self.find_module_for_line(line) {
                    module.types.push(TypeSkeleton {
                        definition: format!("@{} {}", attr_name, type_def),
                    });
                }
            }
        }

        Ok(())
    }

    fn extract_uses_aliases_imports(&mut self, tree: &tree_sitter::Tree) -> Result<()> {
        let language = tree_sitter_elixir::language();

        for (keyword, collector) in [("use", "uses"), ("alias", "aliases"), ("import", "imports")] {
            let query_str = format!(
                r#"
                (call
                  target: (identifier) @keyword
                  (arguments (alias) @target)
                  (#eq? @keyword "{}"))
                "#,
                keyword
            );

            let query = Query::new(&language, &query_str)?;
            let mut cursor = QueryCursor::new();
            let target_idx = query.capture_index_for_name("target").unwrap();

            for match_ in cursor.matches(&query, tree.root_node(), self.source.as_bytes()) {
                for capture in match_.captures {
                    if capture.index == target_idx {
                        let target = self.node_text(&capture.node);
                        let line = capture.node.start_position().row + 1;

                        if let Some(module) = self.find_module_for_line(line) {
                            match collector {
                                "uses" => module.uses.push(target),
                                "aliases" => module.aliases.push(target),
                                "imports" => module.imports.push(target),
                                _ => {}
                            }
                        }
                    }
                }
            }
        }

        Ok(())
    }

    fn find_module_for_line(&mut self, line: usize) -> Option<&mut ModuleSkeleton> {
        self.modules.iter_mut().rev().find(|m| m.line <= line)
    }

    fn build(&self) -> String {
        let mut output = String::new();

        for module in &self.modules {
            output.push_str(&format!("defmodule {} do\n", module.name));

            if self.detail == DetailLevel::Detailed {
                if let Some(ref moduledoc) = module.moduledoc {
                    output.push_str(&format!(
                        "  @moduledoc \"\"\"\n  {}\n  \"\"\"\n\n",
                        moduledoc
                    ));
                }

                for use_stmt in &module.uses {
                    output.push_str(&format!("  use {}\n", use_stmt));
                }
                for alias_stmt in &module.aliases {
                    output.push_str(&format!("  alias {}\n", alias_stmt));
                }
                for import_stmt in &module.imports {
                    output.push_str(&format!("  import {}\n", import_stmt));
                }
                if !module.uses.is_empty()
                    || !module.aliases.is_empty()
                    || !module.imports.is_empty()
                {
                    output.push('\n');
                }

                for type_skel in &module.types {
                    output.push_str(&format!("  {}\n", type_skel.definition));
                }
                if !module.types.is_empty() {
                    output.push('\n');
                }
            }

            for struct_skel in &module.structs {
                if struct_skel.fields.is_empty() {
                    output.push_str("  defstruct []\n\n");
                } else {
                    output.push_str(&format!(
                        "  defstruct [{}]\n\n",
                        struct_skel.fields.join(", ")
                    ));
                }
            }

            for func in &module.functions {
                if self.detail != DetailLevel::Minimal {
                    if let Some(ref doc) = func.doc {
                        let doc_preview = if doc.len() > 80 {
                            format!("{}...", &doc[..77])
                        } else {
                            doc.clone()
                        };
                        output.push_str(&format!("  @doc \"{}\"\n", doc_preview));
                    }
                    if let Some(ref spec) = func.spec {
                        output.push_str(&format!("  {}\n", spec));
                    }
                }

                let visibility = if func.is_private { "defp" } else { "def" };
                let args = if func.arity == 0 {
                    String::new()
                } else {
                    format!(
                        "({})",
                        (0..func.arity)
                            .map(|i| format!("arg{}", i + 1))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
                output.push_str(&format!("  {} {}{}\n", visibility, func.name, args));
            }

            output.push_str("end\n");
        }

        output
    }

    fn node_text(&self, node: &tree_sitter::Node) -> String {
        self.source[node.byte_range()].to_string()
    }

    fn count_arguments(&self, node: &tree_sitter::Node) -> usize {
        let mut count = 0;
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.is_named() && child.kind() != "keywords" {
                count += 1;
            }
        }
        count
    }

    fn parse_spec_function_name(&self, spec_text: &str) -> Option<(String, usize)> {
        let spec = spec_text.trim_start_matches('(').trim_end_matches(')');
        let parts: Vec<&str> = spec.split("::").collect();
        if let Some(sig) = parts.first() {
            let sig = sig.trim();
            if let Some(paren_pos) = sig.find('(') {
                let name = &sig[..paren_pos];
                return Some((name.to_string(), 0));
            } else {
                return Some((sig.to_string(), 0));
            }
        }
        None
    }

    fn extract_doc_string(&self, node: &tree_sitter::Node) -> String {
        let text = self.node_text(node);
        text.trim_matches('"')
            .trim_start_matches("\"\"\"")
            .trim_end_matches("\"\"\"")
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string()
    }

    fn parse_struct_fields(&self, fields_text: &str) -> Vec<String> {
        let content = fields_text.trim_start_matches('(').trim_end_matches(')');
        if content.starts_with('[') {
            content
                .trim_start_matches('[')
                .trim_end_matches(']')
                .split(',')
                .map(|s| s.trim().trim_start_matches(':').to_string())
                .filter(|s| !s.is_empty())
                .collect()
        } else {
            content
                .split(',')
                .map(|s| s.trim().trim_start_matches(':').to_string())
                .filter(|s| !s.is_empty())
                .collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_minimal_skeleton() {
        let source = r#"
defmodule MyApp.Example do
  @moduledoc "Example module"

  @doc "Says hello"
  @spec hello(String.t()) :: :ok
  def hello(name) do
    IO.puts("Hello, #{name}!")
  end

  defp private_func do
    :ok
  end
end
"#;
        let skeleton = generate_skeleton_from_source(source, DetailLevel::Minimal).unwrap();
        assert!(skeleton.contains("defmodule MyApp.Example do"));
        assert!(skeleton.contains("def hello"));
        assert!(skeleton.contains("defp private_func"));
        assert!(!skeleton.contains("@doc"));
        assert!(!skeleton.contains("@spec"));
    }

    #[test]
    fn test_standard_skeleton() {
        let source = r#"
defmodule MyApp.Example do
  @doc "Says hello"
  @spec hello(String.t()) :: :ok
  def hello(name) do
    IO.puts("Hello, #{name}!")
  end
end
"#;
        let skeleton = generate_skeleton_from_source(source, DetailLevel::Standard).unwrap();
        assert!(skeleton.contains("defmodule MyApp.Example do"));
        assert!(skeleton.contains("def hello"));
    }
}
