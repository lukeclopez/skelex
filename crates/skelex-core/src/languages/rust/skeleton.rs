use crate::error::{AppError, Result};
use crate::skeleton::DetailLevel;
use tree_sitter::{Parser, Query, QueryCursor};

pub fn generate_skeleton_from_source(source: &str, detail: DetailLevel) -> Result<String> {
    let mut parser = Parser::new();
    let language = tree_sitter_rust::language();
    parser.set_language(&language)?;

    let tree = parser.parse(source, None).ok_or_else(|| AppError::Parse {
        message: "Failed to parse Rust source".to_string(),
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
    items: Vec<Item>,
}

#[derive(Debug)]
enum Item {
    Module(ModuleSkeleton),
    Struct(StructSkeleton),
    Enum(EnumSkeleton),
    Trait(TraitSkeleton),
    Impl(ImplSkeleton),
    Function(FunctionSkeleton),
    Use(String),
}

#[derive(Debug)]
struct ModuleSkeleton {
    name: String,
    is_public: bool,
    line: usize,
}

#[derive(Debug)]
struct StructSkeleton {
    name: String,
    is_public: bool,
    fields: Vec<FieldSkeleton>,
    doc: Option<String>,
    line: usize,
}

#[derive(Debug)]
struct FieldSkeleton {
    name: String,
    ty: String,
    is_public: bool,
}

#[derive(Debug)]
struct EnumSkeleton {
    name: String,
    is_public: bool,
    variants: Vec<String>,
    doc: Option<String>,
    line: usize,
}

#[derive(Debug)]
struct TraitSkeleton {
    name: String,
    is_public: bool,
    methods: Vec<FunctionSkeleton>,
    doc: Option<String>,
    line: usize,
}

#[derive(Debug)]
struct ImplSkeleton {
    target_type: String,
    trait_name: Option<String>,
    methods: Vec<FunctionSkeleton>,
    line: usize,
}

#[derive(Debug)]
struct FunctionSkeleton {
    name: String,
    is_public: bool,
    is_async: bool,
    params: String,
    return_type: Option<String>,
    doc: Option<String>,
    line: usize,
}

impl<'a> SkeletonBuilder<'a> {
    fn new(source: &'a str, detail: DetailLevel) -> Self {
        Self {
            source,
            detail,
            items: Vec::new(),
        }
    }

    fn extract(&mut self, tree: &tree_sitter::Tree) -> Result<()> {
        if self.detail == DetailLevel::Detailed {
            self.extract_uses(tree)?;
        }
        self.extract_modules(tree)?;
        self.extract_structs(tree)?;
        self.extract_enums(tree)?;
        self.extract_traits(tree)?;
        self.extract_impls(tree)?;
        self.extract_functions(tree)?;
        Ok(())
    }

    fn extract_uses(&mut self, tree: &tree_sitter::Tree) -> Result<()> {
        let language = tree_sitter_rust::language();
        let query_str = r#"
            (use_declaration) @use_decl
        "#;

        let query = Query::new(&language, query_str)?;
        let mut cursor = QueryCursor::new();
        let use_idx = query.capture_index_for_name("use_decl").unwrap();

        for match_ in cursor.matches(&query, tree.root_node(), self.source.as_bytes()) {
            for capture in match_.captures {
                if capture.index == use_idx {
                    let text = self.node_text(&capture.node);
                    self.items.push(Item::Use(text));
                }
            }
        }

        Ok(())
    }

    fn extract_modules(&mut self, tree: &tree_sitter::Tree) -> Result<()> {
        let language = tree_sitter_rust::language();
        let query_str = r#"
            (mod_item
              (visibility_modifier)? @visibility
              name: (identifier) @mod_name)
        "#;

        let query = Query::new(&language, query_str)?;
        let mut cursor = QueryCursor::new();
        let visibility_idx = query.capture_index_for_name("visibility");
        let mod_name_idx = query.capture_index_for_name("mod_name").unwrap();

        for match_ in cursor.matches(&query, tree.root_node(), self.source.as_bytes()) {
            let mut is_public = false;
            let mut name = String::new();
            let mut line = 0;

            for capture in match_.captures {
                if Some(capture.index) == visibility_idx {
                    is_public = self.node_text(&capture.node).starts_with("pub");
                } else if capture.index == mod_name_idx {
                    name = self.node_text(&capture.node);
                    line = capture.node.start_position().row + 1;
                }
            }

            if !name.is_empty() {
                self.items.push(Item::Module(ModuleSkeleton {
                    name,
                    is_public,
                    line,
                }));
            }
        }

        Ok(())
    }

    fn extract_structs(&mut self, tree: &tree_sitter::Tree) -> Result<()> {
        let language = tree_sitter_rust::language();
        let query_str = r#"
            (struct_item
              (visibility_modifier)? @visibility
              name: (type_identifier) @struct_name
              body: (field_declaration_list)? @fields)
        "#;

        let query = Query::new(&language, query_str)?;
        let mut cursor = QueryCursor::new();
        let visibility_idx = query.capture_index_for_name("visibility");
        let struct_name_idx = query.capture_index_for_name("struct_name").unwrap();
        let fields_idx = query.capture_index_for_name("fields");

        for match_ in cursor.matches(&query, tree.root_node(), self.source.as_bytes()) {
            let mut is_public = false;
            let mut name = String::new();
            let mut fields = Vec::new();
            let mut line = 0;

            for capture in match_.captures {
                if Some(capture.index) == visibility_idx {
                    is_public = self.node_text(&capture.node).starts_with("pub");
                } else if capture.index == struct_name_idx {
                    name = self.node_text(&capture.node);
                    line = capture.node.start_position().row + 1;
                } else if Some(capture.index) == fields_idx {
                    fields = self.extract_struct_fields(&capture.node);
                }
            }

            if !name.is_empty() {
                let doc = if self.detail != DetailLevel::Minimal {
                    self.find_doc_comment(line)
                } else {
                    None
                };

                self.items.push(Item::Struct(StructSkeleton {
                    name,
                    is_public,
                    fields,
                    doc,
                    line,
                }));
            }
        }

        Ok(())
    }

    fn extract_struct_fields(&self, node: &tree_sitter::Node) -> Vec<FieldSkeleton> {
        let mut fields = Vec::new();
        let mut cursor = node.walk();

        for child in node.children(&mut cursor) {
            if child.kind() == "field_declaration" {
                let mut field_cursor = child.walk();
                let mut name = String::new();
                let mut ty = String::new();
                let mut is_public = false;

                for field_child in child.children(&mut field_cursor) {
                    match field_child.kind() {
                        "visibility_modifier" => {
                            is_public = self.node_text(&field_child).starts_with("pub");
                        }
                        "field_identifier" => {
                            name = self.node_text(&field_child);
                        }
                        "type_identifier" | "generic_type" | "reference_type"
                        | "primitive_type" => {
                            ty = self.node_text(&field_child);
                        }
                        _ => {}
                    }
                }

                if !name.is_empty() {
                    fields.push(FieldSkeleton {
                        name,
                        ty,
                        is_public,
                    });
                }
            }
        }

        fields
    }

    fn extract_enums(&mut self, tree: &tree_sitter::Tree) -> Result<()> {
        let language = tree_sitter_rust::language();
        let query_str = r#"
            (enum_item
              (visibility_modifier)? @visibility
              name: (type_identifier) @enum_name
              body: (enum_variant_list) @variants)
        "#;

        let query = Query::new(&language, query_str)?;
        let mut cursor = QueryCursor::new();
        let visibility_idx = query.capture_index_for_name("visibility");
        let enum_name_idx = query.capture_index_for_name("enum_name").unwrap();
        let variants_idx = query.capture_index_for_name("variants").unwrap();

        for match_ in cursor.matches(&query, tree.root_node(), self.source.as_bytes()) {
            let mut is_public = false;
            let mut name = String::new();
            let mut variants = Vec::new();
            let mut line = 0;

            for capture in match_.captures {
                if Some(capture.index) == visibility_idx {
                    is_public = self.node_text(&capture.node).starts_with("pub");
                } else if capture.index == enum_name_idx {
                    name = self.node_text(&capture.node);
                    line = capture.node.start_position().row + 1;
                } else if capture.index == variants_idx {
                    variants = self.extract_enum_variants(&capture.node);
                }
            }

            if !name.is_empty() {
                let doc = if self.detail != DetailLevel::Minimal {
                    self.find_doc_comment(line)
                } else {
                    None
                };

                self.items.push(Item::Enum(EnumSkeleton {
                    name,
                    is_public,
                    variants,
                    doc,
                    line,
                }));
            }
        }

        Ok(())
    }

    fn extract_enum_variants(&self, node: &tree_sitter::Node) -> Vec<String> {
        let mut variants = Vec::new();
        let mut cursor = node.walk();

        for child in node.children(&mut cursor) {
            if child.kind() == "enum_variant" {
                let mut variant_cursor = child.walk();
                for variant_child in child.children(&mut variant_cursor) {
                    if variant_child.kind() == "identifier" {
                        variants.push(self.node_text(&variant_child));
                        break;
                    }
                }
            }
        }

        variants
    }

    fn extract_traits(&mut self, tree: &tree_sitter::Tree) -> Result<()> {
        let language = tree_sitter_rust::language();
        let query_str = r#"
            (trait_item
              (visibility_modifier)? @visibility
              name: (type_identifier) @trait_name)
        "#;

        let query = Query::new(&language, query_str)?;
        let mut cursor = QueryCursor::new();
        let visibility_idx = query.capture_index_for_name("visibility");
        let trait_name_idx = query.capture_index_for_name("trait_name").unwrap();

        for match_ in cursor.matches(&query, tree.root_node(), self.source.as_bytes()) {
            let mut is_public = false;
            let mut name = String::new();
            let mut line = 0;

            for capture in match_.captures {
                if Some(capture.index) == visibility_idx {
                    is_public = self.node_text(&capture.node).starts_with("pub");
                } else if capture.index == trait_name_idx {
                    name = self.node_text(&capture.node);
                    line = capture.node.start_position().row + 1;
                }
            }

            if !name.is_empty() {
                let doc = if self.detail != DetailLevel::Minimal {
                    self.find_doc_comment(line)
                } else {
                    None
                };

                self.items.push(Item::Trait(TraitSkeleton {
                    name,
                    is_public,
                    methods: Vec::new(), // TODO: extract trait methods
                    doc,
                    line,
                }));
            }
        }

        Ok(())
    }

    fn extract_impls(&mut self, tree: &tree_sitter::Tree) -> Result<()> {
        let language = tree_sitter_rust::language();

        // Simple impl (impl Type { ... })
        let query_str = r#"
            (impl_item
              type: (type_identifier) @impl_type
              body: (declaration_list) @body)
        "#;

        let query = Query::new(&language, query_str)?;
        let mut cursor = QueryCursor::new();
        let impl_type_idx = query.capture_index_for_name("impl_type").unwrap();
        let body_idx = query.capture_index_for_name("body").unwrap();

        for match_ in cursor.matches(&query, tree.root_node(), self.source.as_bytes()) {
            let mut target_type = String::new();
            let mut methods = Vec::new();
            let mut line = 0;

            for capture in match_.captures {
                if capture.index == impl_type_idx {
                    target_type = self.node_text(&capture.node);
                    line = capture.node.start_position().row + 1;
                } else if capture.index == body_idx {
                    methods = self.extract_impl_methods(&capture.node);
                }
            }

            if !target_type.is_empty() {
                self.items.push(Item::Impl(ImplSkeleton {
                    target_type,
                    trait_name: None,
                    methods,
                    line,
                }));
            }
        }

        Ok(())
    }

    fn extract_impl_methods(&self, node: &tree_sitter::Node) -> Vec<FunctionSkeleton> {
        let mut methods = Vec::new();
        let language = tree_sitter_rust::language();

        let query_str = r#"
            (function_item
              (visibility_modifier)? @visibility
              name: (identifier) @func_name
              parameters: (parameters) @params
              return_type: (_)? @return_type)
        "#;

        if let Ok(query) = Query::new(&language, query_str) {
            let mut cursor = QueryCursor::new();
            let visibility_idx = query.capture_index_for_name("visibility");
            let func_name_idx = query.capture_index_for_name("func_name").unwrap();
            let params_idx = query.capture_index_for_name("params").unwrap();
            let return_type_idx = query.capture_index_for_name("return_type");

            for match_ in cursor.matches(&query, *node, self.source.as_bytes()) {
                let mut is_public = false;
                let mut name = String::new();
                let mut params = String::new();
                let mut return_type = None;
                let mut line = 0;

                for capture in match_.captures {
                    if Some(capture.index) == visibility_idx {
                        is_public = self.node_text(&capture.node).starts_with("pub");
                    } else if capture.index == func_name_idx {
                        name = self.node_text(&capture.node);
                        line = capture.node.start_position().row + 1;
                    } else if capture.index == params_idx {
                        params = self.simplify_params(&capture.node);
                    } else if Some(capture.index) == return_type_idx {
                        return_type = Some(self.node_text(&capture.node));
                    }
                }

                if !name.is_empty() {
                    let doc = if self.detail != DetailLevel::Minimal {
                        self.find_doc_comment(line)
                    } else {
                        None
                    };

                    methods.push(FunctionSkeleton {
                        name,
                        is_public,
                        is_async: false,
                        params,
                        return_type,
                        doc,
                        line,
                    });
                }
            }
        }

        methods
    }

    fn extract_functions(&mut self, tree: &tree_sitter::Tree) -> Result<()> {
        let language = tree_sitter_rust::language();
        let query_str = r#"
            (function_item
              (visibility_modifier)? @visibility
              name: (identifier) @func_name
              parameters: (parameters) @params
              return_type: (_)? @return_type) @func
        "#;

        let query = Query::new(&language, query_str)?;
        let mut cursor = QueryCursor::new();
        let func_idx = query.capture_index_for_name("func").unwrap();
        let visibility_idx = query.capture_index_for_name("visibility");
        let func_name_idx = query.capture_index_for_name("func_name").unwrap();
        let params_idx = query.capture_index_for_name("params").unwrap();
        let return_type_idx = query.capture_index_for_name("return_type");

        for match_ in cursor.matches(&query, tree.root_node(), self.source.as_bytes()) {
            // Skip functions inside impl blocks (already handled)
            let func_node = match_.captures.iter().find(|c| c.index == func_idx);
            if let Some(capture) = func_node {
                if let Some(parent) = capture.node.parent() {
                    if parent.kind() == "declaration_list" {
                        continue;
                    }
                }
            }

            let mut is_public = false;
            let mut name = String::new();
            let mut params = String::new();
            let mut return_type = None;
            let mut line = 0;

            for capture in match_.captures {
                if Some(capture.index) == visibility_idx {
                    is_public = self.node_text(&capture.node).starts_with("pub");
                } else if capture.index == func_name_idx {
                    name = self.node_text(&capture.node);
                    line = capture.node.start_position().row + 1;
                } else if capture.index == params_idx {
                    params = self.simplify_params(&capture.node);
                } else if Some(capture.index) == return_type_idx {
                    return_type = Some(self.node_text(&capture.node));
                }
            }

            if !name.is_empty() {
                let doc = if self.detail != DetailLevel::Minimal {
                    self.find_doc_comment(line)
                } else {
                    None
                };

                self.items.push(Item::Function(FunctionSkeleton {
                    name,
                    is_public,
                    is_async: false,
                    params,
                    return_type,
                    doc,
                    line,
                }));
            }
        }

        Ok(())
    }

    fn simplify_params(&self, node: &tree_sitter::Node) -> String {
        let full_params = self.node_text(node);

        // For minimal detail, just show parameter count
        if self.detail == DetailLevel::Minimal {
            let mut count = 0;
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if child.kind() == "parameter" || child.kind() == "self_parameter" {
                    count += 1;
                }
            }
            if count == 0 {
                return "()".to_string();
            }
            let params: Vec<String> = (0..count).map(|_| "_".to_string()).collect();
            return format!("({})", params.join(", "));
        }

        full_params
    }

    fn find_doc_comment(&self, line: usize) -> Option<String> {
        // Look for /// comments above the item
        let lines: Vec<&str> = self.source.lines().collect();
        if line < 2 || line > lines.len() {
            return None;
        }

        let mut doc_lines = Vec::new();
        let mut check_line = line - 2; // 0-indexed, so line-1 is the item, line-2 is above

        while check_line < lines.len() {
            let content = lines[check_line].trim();
            if content.starts_with("///") {
                doc_lines.push(content.trim_start_matches("///").trim());
                if check_line == 0 {
                    break;
                }
                check_line -= 1;
            } else if content.is_empty() {
                if check_line == 0 {
                    break;
                }
                check_line -= 1;
            } else {
                break;
            }
        }

        if doc_lines.is_empty() {
            None
        } else {
            doc_lines.reverse();
            Some(doc_lines.join(" ").chars().take(100).collect())
        }
    }

    fn build(&self) -> String {
        let mut output = String::new();

        for item in &self.items {
            match item {
                Item::Use(text) => {
                    output.push_str(text);
                    output.push('\n');
                }
                Item::Module(m) => {
                    let vis = if m.is_public { "pub " } else { "" };
                    output.push_str(&format!("{}mod {};\n", vis, m.name));
                }
                Item::Struct(s) => {
                    if let Some(ref doc) = s.doc {
                        output.push_str(&format!("/// {}\n", doc));
                    }
                    let vis = if s.is_public { "pub " } else { "" };
                    if s.fields.is_empty() {
                        output.push_str(&format!("{}struct {};\n", vis, s.name));
                    } else {
                        output.push_str(&format!("{}struct {} {{\n", vis, s.name));
                        for field in &s.fields {
                            let field_vis = if field.is_public { "pub " } else { "" };
                            output.push_str(&format!(
                                "    {}{}: {},\n",
                                field_vis, field.name, field.ty
                            ));
                        }
                        output.push_str("}\n");
                    }
                }
                Item::Enum(e) => {
                    if let Some(ref doc) = e.doc {
                        output.push_str(&format!("/// {}\n", doc));
                    }
                    let vis = if e.is_public { "pub " } else { "" };
                    output.push_str(&format!("{}enum {} {{\n", vis, e.name));
                    for variant in &e.variants {
                        output.push_str(&format!("    {},\n", variant));
                    }
                    output.push_str("}\n");
                }
                Item::Trait(t) => {
                    if let Some(ref doc) = t.doc {
                        output.push_str(&format!("/// {}\n", doc));
                    }
                    let vis = if t.is_public { "pub " } else { "" };
                    output.push_str(&format!("{}trait {} {{ ... }}\n", vis, t.name));
                }
                Item::Impl(i) => {
                    if let Some(ref trait_name) = i.trait_name {
                        output.push_str(&format!("impl {} for {} {{\n", trait_name, i.target_type));
                    } else {
                        output.push_str(&format!("impl {} {{\n", i.target_type));
                    }
                    for method in &i.methods {
                        self.write_function(&mut output, method, "    ");
                    }
                    output.push_str("}\n");
                }
                Item::Function(f) => {
                    self.write_function(&mut output, f, "");
                }
            }
            output.push('\n');
        }

        output
    }

    fn write_function(&self, output: &mut String, f: &FunctionSkeleton, indent: &str) {
        if let Some(ref doc) = f.doc {
            output.push_str(&format!("{}/// {}\n", indent, doc));
        }
        let vis = if f.is_public { "pub " } else { "" };
        let async_kw = if f.is_async { "async " } else { "" };
        let ret = f
            .return_type
            .as_ref()
            .map(|t| format!(" -> {}", t))
            .unwrap_or_default();
        output.push_str(&format!(
            "{}{}{}fn {}{}{}\n",
            indent, vis, async_kw, f.name, f.params, ret
        ));
    }

    fn node_text(&self, node: &tree_sitter::Node) -> String {
        self.source[node.byte_range()].to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_minimal_skeleton() {
        let source = r#"
/// A user in the system
pub struct User {
    pub name: String,
    age: u32,
}

impl User {
    /// Create a new user
    pub fn new(name: String) -> Self {
        Self { name, age: 0 }
    }

    fn validate(&self) -> bool {
        !self.name.is_empty()
    }
}

pub fn hello(name: &str) {
    println!("Hello, {}!", name);
}
"#;
        let skeleton = generate_skeleton_from_source(source, DetailLevel::Minimal).unwrap();
        assert!(skeleton.contains("pub struct User"));
        assert!(skeleton.contains("impl User"));
        assert!(skeleton.contains("pub fn new"));
        assert!(skeleton.contains("fn validate"));
        assert!(skeleton.contains("pub fn hello"));
        // Minimal should not have doc comments
        assert!(!skeleton.contains("/// A user"));
    }

    #[test]
    fn test_standard_skeleton() {
        let source = r#"
/// A user in the system
pub struct User {
    pub name: String,
}

impl User {
    /// Create a new user
    pub fn new(name: String) -> Self {
        Self { name }
    }
}
"#;
        let skeleton = generate_skeleton_from_source(source, DetailLevel::Standard).unwrap();
        assert!(skeleton.contains("pub struct User"));
        assert!(skeleton.contains("/// A user"));
        assert!(skeleton.contains("/// Create a new user"));
    }
}
