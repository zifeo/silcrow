use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::LazyLock;
use tree_sitter::{Language, Node, Parser, Query, QueryCursor, StreamingIterator, Tree};

pub struct LangSpec {
    pub id: &'static str,
    pub extensions: &'static [&'static str],
    pub skip_kind: fn(&str) -> bool,
    pub span_kind: fn(&str) -> bool,
    set_language: fn(&mut Parser) -> bool,
    scoping: Scoping,
    /// Markdown read as MDX, where a comment is also `{/* */}`.
    pub mdx: bool,
    /// YAML read as a Helm template, whose Go template actions `{{ }}` read as text.
    pub template: bool,
}

impl LangSpec {
    /// Whether the walk skips `kind` as a comment, and not as an attribute.
    fn is_comment(&self, kind: &str) -> bool {
        (self.skip_kind)(kind) && kind.contains("comment")
    }
}

/// How the shape walk finds the local bindings of a span.
#[derive(Clone, Copy)]
enum Scoping {
    /// No name is local: every name keeps its text.
    Free,
    /// The grammar's `locals.scm`: a definition is visible throughout the innermost
    /// `@local.scope` that holds it.
    Query(&'static LazyLock<Query>),
    Rust,
    Python,
}

macro_rules! lang {
    (
        $id:ident,
        id: $name:literal,
        exts: [$($ext:literal),+ $(,)?],
        skip: [$($skip:literal),* $(,)?],
        span: [$($span:literal),+ $(,)?],
        scoping: $scoping:expr,
        language: $lang:expr
        $(, mdx: $mdx:literal)?
        $(, template: $template:literal)?
    ) => {
        pub static $id: LangSpec = LangSpec {
            id: $name,
            extensions: &[$($ext),+],
            skip_kind: |k| [$($skip),*].contains(&k),
            span_kind: |k| matches!(k, $($span)|+),
            set_language: |parser| parser.set_language(&$lang.into()).is_ok(),
            scoping: $scoping,
            mdx: false $(|| $mdx)?,
            template: false $(|| $template)?,
        };
    };
}

// § k6rfj5k37.b@rvh26
lang! {
    RUST,
    id: "rust",
    exts: ["rs"],
    skip: [
        "line_comment",
        "block_comment",
        "attribute_item",
        "inner_attribute_item"
    ],
    span: [
        "function_item",
        "impl_item",
        "const_item",
        "static_item",
        "mod_item",
        "enum_item",
        "struct_item",
        "trait_item",
        "macro_definition",
        "closure_expression",
        "block",
        // § rr512n5e2.o@665kw
        "field_initializer",
        "match_arm"
        // § end rr512n5e2.o
    ],
    scoping: Scoping::Rust,
    language: tree_sitter_rust::LANGUAGE
}
// § end k6rfj5k37.b

// § k6rfj5k37.b@z161v
lang! {
    PYTHON,
    id: "python",
    exts: ["py"],
    skip: ["comment"],
    span: ["function_definition", "class_definition", "decorated_definition", "block"],
    scoping: Scoping::Python,
    language: tree_sitter_python::LANGUAGE
}
// § end k6rfj5k37.b

// § k6rfj5k37.b@1mm8q
lang! {
    JAVASCRIPT,
    id: "javascript",
    exts: ["js", "jsx", "mjs", "cjs"],
    skip: [
        "comment",
        "html_comment"
    ],
    span: [
        "function_declaration",
        "generator_function_declaration",
        "class_declaration",
        "method_definition",
        "arrow_function",
        "statement_block",
        "export_statement",
        "lexical_declaration"
    ],
    scoping: Scoping::Query(&JS_LOCALS),
    language: tree_sitter_javascript::LANGUAGE
}

lang! {
    TYPESCRIPT,
    id: "typescript",
    exts: ["ts", "mts", "cts"],
    skip: [
        "comment",
        "html_comment"
    ],
    span: [
        "function_declaration",
        "generator_function_declaration",
        "class_declaration",
        "method_definition",
        "arrow_function",
        "statement_block",
        "interface_declaration",
        "type_alias_declaration",
        "enum_declaration",
        "export_statement",
        "lexical_declaration"
    ],
    scoping: Scoping::Query(&TS_LOCALS),
    language: tree_sitter_typescript::LANGUAGE_TYPESCRIPT
}

lang! {
    TSX,
    id: "tsx",
    exts: ["tsx"],
    skip: [
        "comment",
        "html_comment"
    ],
    span: [
        "function_declaration",
        "generator_function_declaration",
        "class_declaration",
        "method_definition",
        "arrow_function",
        "statement_block",
        "interface_declaration",
        "type_alias_declaration",
        "enum_declaration",
        "export_statement",
        "lexical_declaration"
    ],
    scoping: Scoping::Query(&TSX_LOCALS),
    language: tree_sitter_typescript::LANGUAGE_TSX
}
// § end k6rfj5k37.b

lang! {
    HTML,
    id: "html",
    exts: ["html", "htm"],
    skip: ["comment"],
    span: ["element", "script_element", "style_element"],
    scoping: Scoping::Free,
    language: tree_sitter_html::LANGUAGE
}

lang! {
    CSS,
    id: "css",
    exts: ["css"],
    skip: ["comment"],
    span: ["rule_set", "media_statement", "stylesheet"],
    scoping: Scoping::Free,
    language: tree_sitter_css::LANGUAGE
}

lang! {
    HCL,
    id: "hcl",
    exts: ["hcl", "tf", "tfvars"],
    skip: ["comment"],
    span: ["block", "attribute"],
    scoping: Scoping::Free,
    language: tree_sitter_hcl::LANGUAGE
}

lang! {
    BASH,
    id: "bash",
    exts: ["sh", "bash"],
    skip: ["comment"],
    span: [
        "function_definition",
        "compound_statement",
        "subshell",
        "if_statement",
        "do_group",
        "case_item"
    ],
    scoping: Scoping::Free,
    language: tree_sitter_bash::LANGUAGE
}

// § k6rfj5k37.g@7z89y
lang! {
    YAML,
    id: "yaml",
    exts: ["yaml", "yml"],
    skip: ["comment"],
    span: ["block_mapping_pair", "block_sequence_item"],
    scoping: Scoping::Free,
    language: tree_sitter_yaml::LANGUAGE
}

lang! {
    CEDAR,
    id: "cedar",
    exts: ["cedar"],
    skip: ["comment"],
    span: ["policy", "condition"],
    scoping: Scoping::Free,
    language: arborium_cedar::language()
}

lang! {
    DOCKERFILE,
    id: "dockerfile",
    exts: ["dockerfile", "containerfile"],
    skip: ["comment"],
    span: ["source_file"],
    scoping: Scoping::Free,
    language: tree_sitter_containerfile::LANGUAGE
}

lang! {
    PRISMA,
    id: "prisma",
    exts: ["prisma"],
    skip: ["comment", "developer_comment", "block_comment"],
    span: [
        "model_declaration",
        "enum_declaration",
        "view_declaration",
        "type_declaration",
        "datasource_declaration",
        "generator_declaration"
    ],
    scoping: Scoping::Free,
    language: tree_sitter_prisma::LANGUAGE
}

lang! {
    JSONC,
    id: "jsonc",
    exts: ["jsonc"],
    skip: ["comment"],
    span: ["object", "array"],
    scoping: Scoping::Free,
    language: tree_sitter_json::LANGUAGE
}

lang! {
    TOML,
    id: "toml",
    exts: ["toml"],
    skip: ["comment"],
    span: ["table", "table_array_element", "pair"],
    scoping: Scoping::Free,
    language: tree_sitter_toml_ng::LANGUAGE
}

lang! {
    INI,
    id: "ini",
    exts: ["service", "mount", "socket", "timer", "path", "target"],
    skip: ["comment"],
    span: ["section", "setting"],
    scoping: Scoping::Free,
    language: tree_sitter_ini::LANGUAGE
}

/// The KCL grammar vendored under `vendor/tree-sitter-kcl`, which `build.rs` compiles, exposed as
/// its upstream binding exposes it.
mod kcl {
    use tree_sitter_language::LanguageFn;

    extern "C" {
        fn tree_sitter_kcl() -> *const ();
    }

    pub const LANGUAGE: LanguageFn = unsafe { LanguageFn::from_raw(tree_sitter_kcl) };
}

lang! {
    KCL,
    id: "kcl",
    exts: ["k"],
    skip: ["comment"],
    span: [
        "schema_stmt",
        "rule_stmt",
        "mixin_stmt",
        "protocol_stmt",
        "decorators",
        "lambda_expr",
        "block"
    ],
    scoping: Scoping::Free,
    language: kcl::LANGUAGE
}

lang! {
    LUA,
    id: "lua",
    exts: ["lua"],
    skip: ["comment"],
    span: ["function_declaration", "function_definition", "block"],
    // § one k6rfj5k37.j@cd6vd
    scoping: Scoping::Free,
    language: tree_sitter_lua::LANGUAGE
}

lang! {
    PROTOBUF,
    id: "protobuf",
    exts: ["proto"],
    skip: ["comment"],
    span: ["source_file", "message", "enum", "oneof", "service", "extend"],
    scoping: Scoping::Free,
    language: tree_sitter_proto::LANGUAGE
}

/// The WIT grammar vendored under `vendor/tree-sitter-wit`, which `build.rs` compiles, exposed as
/// its upstream binding exposes it.
mod wit {
    use tree_sitter_language::LanguageFn;

    extern "C" {
        fn tree_sitter_wit() -> *const ();
    }

    pub const LANGUAGE: LanguageFn = unsafe { LanguageFn::from_raw(tree_sitter_wit) };
}

lang! {
    WIT,
    id: "wit",
    exts: ["wit"],
    // § one k6rfj5k37.aa@487dv
    skip: ["line_comment", "block_comment"],
    span: [
        "source_file",
        "nested_package_definition",
        "interface_item",
        "world_item",
        "resource_item",
        "record_item",
        "variant_items",
        "enum_items",
        "flags_items"
    ],
    scoping: Scoping::Free,
    language: wit::LANGUAGE
}

/// The SQL grammar under `vendor/tree-sitter-sql`, which `build.rs` compiles.
mod sql {
    use tree_sitter_language::LanguageFn;

    extern "C" {
        fn tree_sitter_sql() -> *const ();
    }

    pub const LANGUAGE: LanguageFn = unsafe { LanguageFn::from_raw(tree_sitter_sql) };
}

lang! {
    SQL,
    id: "sql",
    exts: ["sql"],
    // § one k6rfj5k37.l@ffm5b
    skip: ["line_comment", "block_comment"],
    span: ["statement"],
    scoping: Scoping::Free,
    language: sql::LANGUAGE
}

// A Helm template reads as YAML, its own entry so the parse blanks its actions. It stays out
// of `PINNED`, which lists its extensions under YAML.
lang! {
    HELM,
    id: "yaml",
    exts: ["yaml", "yml"],
    skip: ["comment"],
    span: ["block_mapping_pair", "block_sequence_item"],
    scoping: Scoping::Free,
    language: tree_sitter_yaml::LANGUAGE,
    template: true
}
// § end k6rfj5k37.g

// § rr512n5e2.a@b77c1
lang! {
    MARKDOWN,
    id: "markdown",
    exts: ["md", "markdown", "mdx"],
    skip: [],
    span: ["section", "fenced_code_block", "document"],
    scoping: Scoping::Free,
    language: tree_sitter_md::LANGUAGE
}
// § end rr512n5e2.a

// § xs2e8kj86.i@wsahx
// MDX reads as Markdown, its own entry so the walk reads `{/* */}` as a comment. It stays out
// of `PINNED`, which lists `.mdx` under Markdown.
lang! {
    MDX,
    id: "markdown",
    exts: ["mdx"],
    skip: [],
    span: ["section", "fenced_code_block", "document"],
    scoping: Scoping::Free,
    language: tree_sitter_md::LANGUAGE,
    mdx: true
}
// § end xs2e8kj86.i

pub static PINNED: &[&LangSpec] = &[
    // § d1bc2zca5.f@7b1h3
    &RUST,
    &PYTHON,
    &JAVASCRIPT,
    &TYPESCRIPT,
    &TSX,
    &HTML,
    &CSS,
    &HCL,
    &BASH,
    &YAML,
    &CEDAR,
    &DOCKERFILE,
    &PRISMA,
    &JSONC,
    &TOML,
    &INI,
    &KCL,
    &LUA,
    &PROTOBUF,
    &WIT,
    &SQL,
    &MARKDOWN,
];

pub fn lang_for_extension(ext: &str) -> Option<&'static LangSpec> {
    std::iter::once(&MDX)
        .chain(PINNED.iter().copied())
        .find(|lang| lang.extensions.contains(&ext))
}

/// The grammar that reads a file at `path` holding `text`, `None` where the fallback does.
pub fn lang_of(path: &Path, text: &str) -> Option<&'static LangSpec> {
    lang_for_path(path).filter(|lang| lang.id != "lua" || !crate::luau::holds(text))
}

/// Whether the Lua grammar finds an error in `text`, a file that nests too deep to read aside.
pub fn lua_errs(text: &str) -> bool {
    parse(&LUA, text).is_some_and(|tree| tree.root_node().has_error())
}

/// The grammar a path picks. Where the text is at hand, `lang_of` answers instead: a `.lua` file
/// may hold Luau.
pub fn lang_for_path(path: &Path) -> Option<&'static LangSpec> {
    // § k6rfj5k37.g@8dv8m
    let name = path.file_name()?.to_string_lossy().to_ascii_lowercase();
    if let Some(lang) = lang_for_name(&name) {
        return Some(lang);
    }
    let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
    // § k6rfj5k37.h@ncr6c
    let templates = path
        .parent()
        .is_some_and(|dir| dir.components().any(|c| c.as_os_str() == "templates"));
    if ext == "tpl" {
        return templates.then_some(&HELM);
    }
    let lang = lang_for_extension(&ext)?;
    Some(if templates && lang.id == "yaml" {
        &HELM
    } else {
        lang
    })
    // § end k6rfj5k37.h
}

/// The grammar a file name picks whatever its extension: a Dockerfile, and the JSON configs
/// whose readers accept comments, read as JSONC.
fn lang_for_name(name: &str) -> Option<&'static LangSpec> {
    let docker = ["dockerfile", "containerfile"]
        .iter()
        .any(|base| name == *base || name.starts_with(&format!("{base}.")))
        && !name.ends_with(".dockerignore");
    let config = |base: &str| {
        name == format!("{base}.json")
            || (name.starts_with(&format!("{base}.")) && name.ends_with(".json"))
    };
    if docker {
        Some(&DOCKERFILE)
    } else if config("tsconfig") || config("jsconfig") || name == "deno.json" {
        Some(&JSONC)
    } else {
        None
    }
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpanDigests {
    pub complete: String,
    pub shape: String,
}

#[derive(Clone, Copy)]
enum WalkMode {
    Complete,
    Shape,
    /// The shape of a followed callee, without the visibility of what it declares: a Rust
    /// `pub` or `pub(..)` and the `export` around a JavaScript or TypeScript declaration.
    Callee,
}

#[cfg(test)]
pub fn mint_span_digests(
    lang: &LangSpec,
    source: &str,
    marker_line: usize,
    punch_ranges: &[(usize, usize)],
) -> Option<SpanDigests> {
    let tree = parse(lang, source)?;
    let (start, end) = span_range(lang, source, &tree, marker_line)?;
    if hiding_error_line(source, &tree, start, end).is_some() {
        return None;
    }
    let complete = serialize_range(
        lang,
        source,
        &tree,
        (start, end),
        (punch_ranges, true),
        WalkMode::Complete,
        &HashMap::new(),
    );
    let shape = pin_shape(lang, source, &tree, (start, end), punch_ranges, &|_| None);
    Some(SpanDigests {
        complete: encode_digest(&complete),
        shape: encode_digest(&shape),
    })
}

pub(crate) fn parse_source(lang: &LangSpec, source: &str) -> Option<Tree> {
    parse(lang, source)
}

#[cfg(test)]
pub fn mint_span_digest(
    lang: &LangSpec,
    source: &str,
    marker_line: usize,
    punch_ranges: &[(usize, usize)],
) -> Option<String> {
    mint_span_digests(lang, source, marker_line, punch_ranges).map(|d| d.complete)
}

/// Span byte extent of every marker in `source`, keyed by 0-based line, from the
/// file's one parse.
pub fn marker_extents(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    ends: &crate::marker::Ends,
    unmarked: &[bool],
) -> std::collections::BTreeMap<usize, (usize, usize)> {
    let mut out = std::collections::BTreeMap::new();
    for (idx, line) in source.lines().enumerate() {
        if unmarked[idx] || crate::marker::markers_in_line(line).is_empty() {
            continue;
        }
        if let Some(&end_idx) = ends.pairs.get(&idx) {
            // § rr512n5e2@40wr0
            out.insert(idx, explicit_span(source, idx, end_idx));
            continue;
        }
        if let Some(span) = span_range(lang, source, tree, idx + 1) {
            out.insert(idx, within_stretch(source, ends, idx, span));
        }
    }
    out
}

/// The 0-based lines of `source` that open inside a string, a heredoc or a template rather
/// than in a comment: a `§` there is a value the program holds, not a marker.
pub fn literal_lines(lang: &LangSpec, source: &str, tree: &Tree) -> Vec<bool> {
    let mut out = Vec::new();
    let mut at = 0;
    for line in source.split_inclusive('\n') {
        let indent = line.len() - line.trim_start().len();
        let opens = at + indent;
        out.push(line.contains('§') && in_literal(lang, tree, opens));
        at += line.len();
    }
    out
}

/// The 0-based lines of a markdown text inside an indented code block, as CommonMark reads it:
/// a line indented four columns is code only where no paragraph or list item continues.
pub fn indented_code_lines(source: &str) -> Vec<usize> {
    // § xs2e8kj86.a@bde0c
    if !source.contains("    ") && !source.contains('\t') {
        return Vec::new();
    }
    let Some(tree) = parse(&MARKDOWN, source) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        if node.kind() == "indented_code_block" {
            let (first, end) = (node.start_position(), node.end_position());
            let last = if end.column == 0 && end.row > first.row {
                end.row - 1
            } else {
                end.row
            };
            out.extend(first.row..=last);
            continue;
        }
        stack.extend(node.named_children(&mut node.walk()));
    }
    out
}

/// The byte ranges of `tree` inside a string, a heredoc or a template, outermost first, as
/// `in_literal` reads them.
pub fn literal_ranges(lang: &LangSpec, tree: &Tree) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        let kind = node.kind();
        if lang.is_comment(kind) {
            continue;
        }
        if is_literal_kind(lang, kind) {
            out.push((node.start_byte(), node.end_byte()));
            continue;
        }
        stack.extend(node.children(&mut node.walk()));
    }
    out.sort();
    out
}

/// The byte ranges of the comments of `tree`, the ones a pin's shape skips, outermost first.
pub fn comment_ranges(lang: &LangSpec, tree: &Tree) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        let kind = node.kind();
        if lang.is_comment(kind) {
            out.push((node.start_byte(), node.end_byte()));
            continue;
        }
        stack.extend(node.children(&mut node.walk()));
    }
    out.sort();
    out
}

/// A string, a heredoc or a template. A quoted or block YAML scalar is one though its kind does
/// not say so, and a Cedar policy template is code.
fn is_literal_kind(lang: &LangSpec, kind: &str) -> bool {
    let named = ["string", "heredoc", "template"]
        .iter()
        .any(|k| kind.contains(k));
    match lang.id {
        "yaml" => {
            named
                || matches!(
                    kind,
                    "double_quote_scalar" | "single_quote_scalar" | "block_scalar"
                )
        }
        "cedar" => kind == "string",
        _ => named,
    }
}

fn in_literal(lang: &LangSpec, tree: &Tree, at: usize) -> bool {
    let Some(mut node) = tree.root_node().descendant_for_byte_range(at, at + 1) else {
        return false;
    };
    loop {
        let kind = node.kind();
        if lang.is_comment(kind) {
            return false;
        }
        if is_literal_kind(lang, kind) {
            return true;
        }
        match node.parent() {
            Some(parent) => node = parent,
            None => return false,
        }
    }
}

/// Shape stream of one span given by its byte extent, explicit or found from the construct.
/// `names` gives what a name leaf writes in place of its text, by the byte it starts at: the
/// follow index names a followed callee by the hash it enters by.
#[cfg(test)]
pub fn shape_in_span(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    start: usize,
    end: usize,
    punch_ranges: &[(usize, usize)],
    names: &dyn Fn(usize) -> Option<String>,
) -> String {
    pin_shape(lang, source, tree, (start, end), punch_ranges, names)
}

/// The shape a pin hashes, as `shape_in_span` writes it: the span and its prefix.
pub fn pin_shape(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    extent: (usize, usize),
    punch_ranges: &[(usize, usize)],
    names: &dyn Fn(usize) -> Option<String>,
) -> String {
    shape_with(lang, source, tree, extent, punch_ranges, names, false).text
}

/// The tokens `pin_shape` writes from beyond the span, by the walk that writes them: each with
/// how the pin reads it, `None` for the definition of a Markdown reference the span uses.
pub fn pin_reads(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    extent: (usize, usize),
    punch_ranges: &[(usize, usize)],
) -> Vec<(Option<Read>, (usize, usize))> {
    shape_with(lang, source, tree, extent, punch_ranges, &|_| None, false).around
}

/// The tokens `callee_shape` writes.
pub fn callee_reads(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    extent: (usize, usize),
) -> Vec<(usize, usize)> {
    let shape = shape_with(lang, source, tree, extent, &[], &|_| None, true);
    let around = shape.around.into_iter().map(|(_, token)| token);
    around.chain(shape.span).collect()
}

/// The shape of the followed function or constant at `start..end`, as `shape_in_span` writes
/// it without the visibility of what it declares, which does not change what a call runs.
pub fn callee_shape(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    start: usize,
    end: usize,
    names: &dyn Fn(usize) -> Option<String>,
) -> String {
    shape_with(lang, source, tree, (start, end), &[], names, true).text
}

/// The stream a pin hashes of one span, with the byte range of each token of the source it
/// writes: those of the `span`, and those `around` it, as `pin_reads` gives them.
struct Shaped {
    text: String,
    span: Vec<(usize, usize)>,
    around: Vec<(Option<Read>, (usize, usize))>,
}

fn shape_with(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    (start, end): (usize, usize),
    punch_ranges: &[(usize, usize)],
    names: &dyn Fn(usize) -> Option<String>,
    callee: bool,
) -> Shaped {
    // § jncrstyg1.f@wm80s
    // Bash has no type syntax, and its variables are dynamically scoped, so a rename
    // reaches every callee: no leaf of a Bash span is a local name.
    // § k6rfj5k37.j@jq6d0
    let mode = if lang.id == "bash" {
        WalkMode::Complete
    } else if callee {
        WalkMode::Callee
    } else {
        WalkMode::Shape
    };
    // § end k6rfj5k37.j
    let around = if callee {
        callee_prefix(source, tree, (start, end))
    } else {
        prefix(lang, source, tree, (start, end))
    };
    let mut ranges: Vec<Range<'_>> = around
        .before
        .iter()
        .chain(&around.after)
        .map(|(s, e, punch)| (*s, *e, punch.as_slice()))
        .collect();
    ranges.push((start, end, punch_ranges));
    let locals = match mode {
        WalkMode::Complete => HashMap::new(),
        WalkMode::Shape | WalkMode::Callee => {
            // § kv22y3ap6.g@qsd8p
            let binders: Vec<Range<'_>> = around
                .unit
                .map(|(s, e)| (s, e, &[][..]))
                .into_iter()
                .collect();
            let mut locals = local_numbers(lang, source, tree, &ranges, &binders);
            // Follow names only what it follows: a constant the prefix or the span names, a
            // call of the span, and the decorators of a followed callee.
            let extent = Extent { ranges: &ranges };
            visit(tree.root_node(), None, None, &extent, &mut |node, _, _| {
                if node.child_count() == 0 && extent.holds(node) {
                    if let Some(name) = names(node.start_byte()) {
                        locals.insert(node.id(), name);
                    }
                }
                true
            });
            locals
        }
    };
    let mut read_around: Vec<(Option<Read>, (usize, usize))> = Vec::new();
    let mut write = |how: Read, (s, e, punch): &Stretch, mode, locals: &_| {
        let (text, tokens) = walk_range(lang, source, tree, (*s, *e), (punch, false), mode, locals);
        read_around.extend(tokens.into_iter().map(|token| (Some(how), token)));
        text
    };
    let whole = HashMap::new();
    let mut out = String::new();
    // § one kv22y3ap6.j@xjz0n
    if lang.id == "yaml" {
        for step in yaml_path(lang, source, tree, (start, end)) {
            out.push_str(&step);
            out.push('\n');
        }
    }
    // § one kv22y3ap6.jc@vc9s7
    if let Some((s, e)) = section_header(lang, tree, (start, end)) {
        let header = (s, e, Vec::new());
        let header = write(Read::Above, &header, WalkMode::Complete, &whole);
        out.push_str(&format!("header:{header:?}\n"));
    }
    for part in &around.before {
        out.push_str(&write(Read::Prefix, part, mode, &locals));
        out.push('\n');
    }
    for (a, b) in outer_attributes(lang, source, tree, (start, end), &around) {
        let attr = (a, b, Vec::new());
        out.push_str(&write(Read::Attribute, &attr, WalkMode::Complete, &whole));
        out.push('\n');
    }
    let (text, span) = walk_range(
        lang,
        source,
        tree,
        (start, end),
        (punch_ranges, true),
        mode,
        &locals,
    );
    out.push_str(&text);
    // The code after the span in a loop runs before it on the next pass: written after it, so
    // a statement moved across the span moves the stream.
    for part in &around.after {
        out.push('\n');
        out.push_str(&write(Read::Prefix, part, mode, &locals));
    }
    if lang.id == "yaml" {
        let above = yaml_tokens(lang, source, tree, (start, end));
        read_around.extend(above.into_iter().map(|token| (Some(Read::Above), token)));
    }
    if lang.id == "markdown" {
        for (resolved, definition) in
            reference_resolutions(source, tree, (start, end), punch_ranges)
        {
            out.push('\n');
            out.push_str(&resolved);
            read_around.extend(definition.into_iter().map(|token| (None, token)));
        }
    }
    Shaped {
        text: out,
        span,
        around: read_around,
    }
}

/// Each key of a YAML mapping that holds or encloses one of `extents` and that an earlier key
/// of the same mapping repeats, read as keys read: the 1-based lines of the first and of the
/// repeat, and the repeat as written.
pub fn yaml_duplicate_keys(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    extents: impl Iterator<Item = (usize, usize)>,
) -> Vec<(usize, usize, String)> {
    // § d1bc2zca5.g@4w4f3
    let mapping = |n: &Node<'_>| matches!(n.kind(), "block_mapping" | "flow_mapping");
    let mut mappings: Vec<Node<'_>> = Vec::new();
    for (start, end) in extents {
        let around = tree.root_node().descendant_for_byte_range(start, end);
        mappings.extend(std::iter::successors(around, |n| n.parent()).filter(mapping));
        let mut stack: Vec<Node<'_>> = around.into_iter().collect();
        while let Some(node) = stack.pop() {
            if (start..end).contains(&node.start_byte()) && mapping(&node) {
                mappings.push(node);
            }
            let mut cursor = node.walk();
            stack.extend(
                node.named_children(&mut cursor)
                    .filter(|c| c.start_byte() < end && c.end_byte() > start),
            );
        }
    }
    mappings.sort_by_key(|n| (n.start_byte(), n.id()));
    mappings.dedup_by_key(|n| n.id());
    let mut out = Vec::new();
    for map in mappings {
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut cursor = map.walk();
        for key in map
            .named_children(&mut cursor)
            .filter_map(|pair| pair.child_by_field_name("key"))
        {
            let read = serialize_range(
                lang,
                source,
                tree,
                (key.start_byte(), key.end_byte()),
                (&[], false),
                WalkMode::Complete,
                &HashMap::new(),
            );
            let line = key.start_position().row + 1;
            if let Some(&first) = seen.get(&read) {
                let text = key.utf8_text(source.as_bytes()).unwrap_or_default();
                out.push((first, line, text.to_string()));
            } else {
                seen.insert(read, line);
            }
        }
    }
    out
}

/// A YAML mapping entry whose value is a scalar, an alias or nothing, not a nested collection.
fn is_scalar_entry(pair: Node<'_>) -> bool {
    let Some(value) = pair.child_by_field_name("value") else {
        return true;
    };
    let mut cursor = value.walk();
    let scalar = value.named_children(&mut cursor).any(|n| {
        matches!(
            n.kind(),
            "plain_scalar"
                | "double_quote_scalar"
                | "single_quote_scalar"
                | "block_scalar"
                | "alias"
        )
    });
    scalar
}

/// Where a YAML span sits in its document, root first: the key of each mapping entry around
/// it, read as its keys read, the scalar entries of each mapping around it, which name the item
/// that mapping is, and the position of each sequence item around it. The node a key sits under
/// decides what it configures.
fn yaml_path(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    (start, end): (usize, usize),
) -> Vec<String> {
    // § kv22y3ap6.j@1ppff
    let read = |node: Node<'_>| {
        serialize_range(
            lang,
            source,
            tree,
            (node.start_byte(), node.end_byte()),
            (&[], false),
            WalkMode::Complete,
            &HashMap::new(),
        )
    };
    yaml_above(lang, source, tree, (start, end))
        .into_iter()
        .map(|step| match step {
            Above::Key(key) => format!("key:{:?}", read(key)),
            Above::Entries(entries) => {
                let entries: Vec<String> = entries.into_iter().map(read).collect();
                format!("entries:{entries:?}")
            }
            Above::Item { before, .. } => format!("item:{}", before.len()),
        })
        .collect()
}

/// The tokens `yaml_path` reads: each key and scalar entry whole, and what separates each
/// sequence item before the one around the span, which counts it.
fn yaml_tokens(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    extent: (usize, usize),
) -> Vec<(usize, usize)> {
    let range = |n: Node<'_>| (n.start_byte(), n.end_byte());
    let mut out = Vec::new();
    for step in yaml_above(lang, source, tree, extent) {
        match step {
            Above::Key(key) => out.push(range(key)),
            Above::Entries(entries) => out.extend(entries.into_iter().map(range)),
            Above::Item { before, .. } => out.extend(before.into_iter().filter_map(|n| {
                match n.kind() {
                    "block_sequence_item" => n.child(0),
                    _ => n.next_sibling(),
                }
                .map(range)
            })),
        }
    }
    out
}

/// A step of where a YAML span sits, as `yaml_above` reads it.
enum Above<'a> {
    /// The key of a mapping entry around the span.
    Key(Node<'a>),
    /// The scalar entries of a mapping around the span, the span's own entry left out.
    Entries(Vec<Node<'a>>),
    /// A sequence item around the span, after the items `before` it in `sequence`.
    Item {
        sequence: Node<'a>,
        item: Node<'a>,
        before: Vec<Node<'a>>,
    },
}

/// Where a YAML span sits in its document, root first. A `define` of a Helm template sits in
/// none: its actions hang in whatever mapping they follow.
fn yaml_above<'t>(
    lang: &LangSpec,
    source: &str,
    tree: &'t Tree,
    (start, end): (usize, usize),
) -> Vec<Above<'t>> {
    let mut out = Vec::new();
    if lang.template
        && template_actions(source)
            .into_iter()
            .find(|&(at, _)| at == start)
            .is_some_and(|action| action_keyword(source, action) == "define")
    {
        return out;
    }
    let mut node = tree.root_node().descendant_for_byte_range(start, end);
    let mut below: Option<Node<'_>> = None;
    while let Some(current) = node {
        node = current.parent();
        let inner = below.replace(current);
        if (current.start_byte(), current.end_byte()) == (start, end) {
            continue;
        }
        let members = |kinds: &[&str]| {
            let mut cursor = current.walk();
            current
                .named_children(&mut cursor)
                .filter(|n| kinds.contains(&n.kind()))
                .collect::<Vec<_>>()
        };
        match current.kind() {
            "block_mapping_pair" | "flow_pair" => {
                if let Some(key) = current
                    .child_by_field_name("key")
                    .filter(|key| key.end_byte() <= start)
                {
                    out.push(Above::Key(key));
                }
            }
            "block_mapping" | "flow_mapping" => {
                let entries = members(&["block_mapping_pair", "flow_pair"])
                    .into_iter()
                    .filter(|n| n.end_byte() <= start || n.start_byte() >= end)
                    .filter(|n| is_scalar_entry(*n))
                    .collect();
                out.push(Above::Entries(entries));
            }
            "block_sequence" | "flow_sequence" => {
                let kind = if current.kind() == "flow_sequence" {
                    "flow_node"
                } else {
                    "block_sequence_item"
                };
                let Some(item) = inner
                    .filter(|n| n.kind() == kind)
                    .filter(|n| (n.start_byte(), n.end_byte()) != (start, end))
                else {
                    continue;
                };
                let before = members(&[kind])
                    .into_iter()
                    .take_while(|n| n.end_byte() <= item.start_byte())
                    .collect();
                out.push(Above::Item {
                    sequence: current,
                    item,
                    before,
                });
            }
            _ => {}
        }
    }
    out.reverse();
    out
}

/// The header of the TOML table or array table, or of the systemd section, that holds the span
/// `start..end` and is not the span itself: from its opening bracket to its closing one.
fn section_header(
    lang: &LangSpec,
    tree: &Tree,
    (start, end): (usize, usize),
) -> Option<(usize, usize)> {
    // § kv22y3ap6.jc@anjxz
    let (kinds, close): (&[&str], &[&str]) = match lang.id {
        "toml" => (&["table", "table_array_element"], &["]", "]]"]),
        "ini" => (&["section"], &["section_name"]),
        _ => return None,
    };
    let mut node = tree.root_node().descendant_for_byte_range(start, end)?;
    while !(kinds.contains(&node.kind()) && (node.start_byte(), node.end_byte()) != (start, end)) {
        node = node.parent()?;
    }
    let mut cursor = node.walk();
    let header_end = node
        .children(&mut cursor)
        .find(|n| close.contains(&n.kind()))?
        .end_byte();
    Some((node.start_byte(), header_end))
}

/// The stretches a YAML span reads above itself, as `diff` and `list --path` show them: each
/// key and scalar entry, and for each sequence item the dashes or separators before it, which
/// are its position.
fn yaml_stretches(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    extent: (usize, usize),
) -> Vec<Stretch> {
    let whole = |n: Node<'_>| (n.start_byte(), n.end_byte(), Vec::new());
    let mut out = Vec::new();
    for step in yaml_above(lang, source, tree, extent) {
        match step {
            Above::Key(key) => out.push(whole(key)),
            Above::Entries(entries) => out.extend(entries.into_iter().map(whole)),
            Above::Item {
                sequence,
                item,
                before,
            } => {
                let body = |n: Node<'_>| match n.kind() {
                    "block_sequence_item" => (
                        n.child(0).map_or(n.start_byte(), |d| d.end_byte()),
                        n.end_byte(),
                    ),
                    _ => (n.start_byte(), n.end_byte()),
                };
                let punch = before.into_iter().map(body).collect();
                if sequence.start_byte() < item.start_byte() {
                    out.push((sequence.start_byte(), item.start_byte(), punch));
                }
            }
        }
    }
    out
}

/// 1-based line of the first `ERROR` or `MISSING` node that touches the extent, which tests
/// read to place an error outside a span.
#[cfg(test)]
pub fn parse_error_line(tree: &Tree, start: usize, end: usize) -> Option<usize> {
    fn find(node: Node<'_>, start: usize, end: usize) -> Option<usize> {
        let (s, e) = (node.start_byte(), node.end_byte());
        let touches = if s == e {
            start <= s && s <= end
        } else {
            s < end && e > start
        };
        if !touches || !node.has_error() {
            return None;
        }
        if node.is_error() || node.is_missing() {
            return Some(node.start_position().row + 1);
        }
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();
        children
            .into_iter()
            .find_map(|child| find(child, start, end))
    }
    find(tree.root_node(), start, end)
}

/// 1-based line of the first `ERROR` or `MISSING` node that can hide a declaration the extent
/// reads: one in a top-level item the extent overlaps, or one error recovery may have let
/// swallow the code after it, which then reads as text. An error closed inside another item
/// hides nothing the extent reads, so a grammar gap there leaves it hashable.
pub fn hiding_error_line(source: &str, tree: &Tree, start: usize, end: usize) -> Option<usize> {
    // § d1bc2zca5.c@0e7hd
    let root = tree.root_node();
    if !root.has_error() {
        return None;
    }
    let line = |node: Node<'_>| node.start_position().row + 1;
    if root.is_error() || root.is_missing() {
        return Some(line(root));
    }
    let mut cursor = root.walk();
    let items: Vec<Node<'_>> = root.children(&mut cursor).collect();
    items.into_iter().find_map(|item| {
        if item.is_error() || item.is_missing() {
            return Some(line(item));
        }
        let overlaps = item.start_byte() < end && start < item.end_byte();
        first_error(item, &|node| overlaps || swallows(source, item, node)).map(line)
    })
}

/// Each top-level item of the file whose parse error may have swallowed the code after it, as
/// its byte range and the 1-based line of that error: a declaration there may read as no
/// declaration. The whole item is kept, since a missing token holds no byte of what it swallowed.
pub fn swallowing_items(source: &str, tree: &Tree) -> Vec<(usize, usize, usize)> {
    // § d1bc2zca5.c@amf7w
    let root = tree.root_node();
    if !root.has_error() {
        return Vec::new();
    }
    let line = |node: Node<'_>| node.start_position().row + 1;
    if root.is_error() || root.is_missing() {
        return vec![(root.start_byte(), root.end_byte(), line(root))];
    }
    let mut cursor = root.walk();
    let items: Vec<Node<'_>> = root.children(&mut cursor).collect();
    items
        .into_iter()
        .filter_map(|item| {
            let at = match item.is_error() || item.is_missing() {
                true => item,
                false => first_error(item, &|node| swallows(source, item, node))?,
            };
            Some((item.start_byte(), item.end_byte(), line(at)))
        })
        .collect()
}

/// The first `ERROR` or `MISSING` node under `node` that `keep` accepts. The nodes inside an
/// error are not read: they lie within it, so none swallows more than it does.
fn first_error<'a>(node: Node<'a>, keep: &dyn Fn(Node<'a>) -> bool) -> Option<Node<'a>> {
    if !node.has_error() {
        return None;
    }
    if node.is_error() || node.is_missing() {
        return keep(node).then_some(node);
    }
    let mut cursor = node.walk();
    let children: Vec<Node<'a>> = node.children(&mut cursor).collect();
    children
        .into_iter()
        .find_map(|child| first_error(child, keep))
}

/// Whether the error `node` inside the top-level `item` may have swallowed code after it: it is
/// a missing token at the end of the item, which then never closed, or it holds the start of a
/// line indented less than the line it starts on, or no deeper than the item. An error that
/// merely ends the item is not one: a Python function ends with its last statement.
fn swallows(source: &str, item: Node<'_>, node: Node<'_>) -> bool {
    if node.is_missing() && node.end_byte() >= item.end_byte() {
        return true;
    }
    let bytes = source.as_bytes();
    let indent = |from: usize| {
        bytes[from..]
            .iter()
            .take_while(|b| matches!(b, b' ' | b'\t'))
            .count()
    };
    let (start, end) = (node.start_byte(), node.end_byte().min(bytes.len()));
    let own = indent(
        bytes[..start]
            .iter()
            .rposition(|b| *b == b'\n')
            .map_or(0, |i| i + 1),
    );
    let top = item.start_position().column;
    (start..end)
        .filter(|&i| bytes[i] == b'\n')
        .map(|i| i + 1)
        .any(|from| {
            let depth = indent(from);
            from + depth < end
                && !matches!(bytes[from + depth], b'\n' | b'\r')
                && (depth < own || depth <= top)
                && !is_conflict_marker(&source[from..])
        })
}

/// Whether the line `text` opens is a git merge conflict marker, which starts no declaration:
/// seven `<`, `|` or `>` then a space or its end, or seven `=` alone.
pub fn is_conflict_marker(text: &str) -> bool {
    // § fcknw57x1.e@ade16
    let line = text.split('\n').next().unwrap_or_default();
    let line = line.strip_suffix('\r').unwrap_or(line);
    let labelled = |marker: &str| {
        line.strip_prefix(marker)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    };
    line == "=======" || ["<<<<<<<", "|||||||", ">>>>>>>"].into_iter().any(labelled)
}

/// Whether a span holds no named node of its own once comments, the other skipped kinds and
/// the spans nested in it, `punch`, are set aside: the delimiters of an empty block are not a
/// statement, and neither is the hole a nested span leaves, since its pin guards it. In
/// markdown a heading, a section around its content and an HTML comment are not a statement
/// either, so a section that is only its heading is empty.
pub fn span_is_empty(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    (start, end): (usize, usize),
    punch: &[(usize, usize)],
) -> bool {
    // § rr512n5e2.d@2bnw8
    fn holds(
        lang: &LangSpec,
        source: &str,
        node: Node<'_>,
        (start, end): (usize, usize),
        punch: &[(usize, usize)],
    ) -> bool {
        if node.end_byte() <= start || node.start_byte() >= end || punched_out(node, punch) {
            return false;
        }
        // A Helm action, which the parse reads as a comment, is code.
        if (lang.skip_kind)(node.kind()) {
            return lang.template
                && !source[node.start_byte()..].starts_with('#')
                && node.start_byte() >= start
                && node.end_byte() <= end;
        }
        let markdown = lang.id == "markdown";
        if markdown && matches!(node.kind(), "atx_heading" | "setext_heading") {
            return false;
        }
        if markdown && node.kind() == "html_block" {
            let text = source[node.start_byte()..node.end_byte()].trim();
            if text.starts_with("<!--") && text.ends_with("-->") {
                return false;
            }
        }
        if lang.mdx && is_mdx_comment(source, node) {
            return false;
        }
        // A leaf a `§ one` marker spans whole, an argument or a variant, is its statement.
        let leaf = node.named_child_count() == 0 && !(lang.span_kind)(node.kind());
        let own = node.start_byte() >= start
            && node.end_byte() <= end
            && ((node.start_byte(), node.end_byte()) != (start, end) || leaf)
            && !(markdown && node.kind() == "section");
        if own && node.is_named() {
            return true;
        }
        let mut cursor = node.walk();
        let found = node
            .children(&mut cursor)
            .any(|child| holds(lang, source, child, (start, end), punch));
        found
    }
    !holds(lang, source, tree.root_node(), (start, end), punch)
}

/// When, in Rust, Python, JavaScript or TypeScript, the span `start..end` holds at least one
/// statement, a child of a block, outside `punch`, the spans nested in it, and every such
/// statement is a call, discarded, returned, awaited or followed by `?`, a Rust tail expression
/// included, whose receivers and arguments are names or fields of names: the callee name of
/// each. When the project declares every one, the code that acts lies in those declarations,
/// and no value of the span decides anything the pin hashes. A call to a name the project does
/// not declare acts through its name and its arguments, which the pin hashes.
pub fn only_called_names(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    (start, end): (usize, usize),
    punch: &[(usize, usize)],
) -> Option<Vec<String>> {
    // § rr512n5e2.g@skyva
    fn statements<'t>(
        lang: &LangSpec,
        node: Node<'t>,
        (start, end): (usize, usize),
        punch: &[(usize, usize)],
        out: &mut Vec<Node<'t>>,
    ) {
        let block = matches!(
            node.kind(),
            "block"
                | "source_file"
                | "declaration_list"
                | "module"
                | "statement_block"
                | "program"
                | "class_body"
                | "switch_case"
                | "switch_default"
        );
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            let (s, e) = (child.start_byte(), child.end_byte());
            if e <= start || s >= end || (lang.skip_kind)(child.kind()) || punched_out(child, punch)
            {
                continue;
            }
            let holds_span = s <= start && e >= end && (s, e) != (start, end);
            if block && !holds_span {
                out.push(child);
            } else {
                statements(lang, child, (start, end), punch, out);
            }
        }
    }
    fn named<'t>(node: Node<'t>) -> Vec<Node<'t>> {
        let mut cursor = node.walk();
        node.named_children(&mut cursor)
            .filter(|child| !child.kind().contains("comment"))
            .collect()
    }
    /// The call a statement or an expression is, through `return`, `await`, `?` and parentheses.
    fn call_of(node: Node<'_>) -> Option<Node<'_>> {
        match node.kind() {
            "call_expression" | "call" => Some(node),
            "expression_statement"
            | "return_statement"
            | "return_expression"
            | "try_expression"
            | "await_expression"
            | "await"
            | "parenthesized_expression" => match named(node).as_slice() {
                [only] => call_of(*only),
                _ => None,
            },
            _ => None,
        }
    }
    /// Whether an expression holds a value the pin hashes as a decision: anything but a name, a
    /// field of names, a reference or spread of one, or a call of such names.
    fn decides(node: Node<'_>) -> bool {
        match node.kind() {
            "identifier"
            | "self"
            | "this"
            | "super"
            | "field_identifier"
            | "property_identifier"
            | "private_property_identifier"
            | "scoped_identifier"
            | "shorthand_property_identifier"
            | "nested_identifier" => false,
            "call_expression"
            | "call"
            | "arguments"
            | "argument_list"
            | "field_expression"
            | "member_expression"
            | "attribute"
            | "reference_expression"
            | "spread_element"
            | "list_splat"
            | "dictionary_splat"
            | "keyword_argument"
            | "non_null_expression"
            | "parenthesized_expression"
            | "await_expression"
            | "await"
            | "try_expression" => named(node).into_iter().any(decides),
            _ => true,
        }
    }
    if !matches!(
        lang.id,
        "rust" | "python" | "javascript" | "typescript" | "tsx"
    ) {
        return None;
    }
    let mut found = Vec::new();
    statements(lang, tree.root_node(), (start, end), punch, &mut found);
    if found.is_empty() {
        return None;
    }
    found
        .iter()
        .map(|node| {
            let call = call_of(*node).filter(|call| !decides(*call))?;
            let (name, _) = called_node(source, call)?;
            Some(name.utf8_text(source.as_bytes()).ok()?.to_string())
        })
        .collect()
}

pub fn span_bytes(
    lang: &LangSpec,
    path: &Path,
    source: &str,
    marker_line: usize,
) -> Option<(usize, usize)> {
    let idx = marker_line.checked_sub(1)?;
    let tree = parse(lang, source);
    let unmarked = crate::span::unmarked_lines(path, source, tree.as_ref());
    let ends = crate::marker::explicit_ends_in(&unmarked, source);
    if let Some(&end_idx) = ends.pairs.get(&idx) {
        return Some(explicit_span(source, idx, end_idx));
    }
    let span = span_range(lang, source, &tree?, marker_line)?;
    Some(within_stretch(source, &ends, idx, span))
}

/// The span of the marker on 0-based line `idx`, `span` its grouping construct: a `§ end`
/// stretch of another address that holds the marker is a grouping construct too, so a construct
/// that reaches past the innermost such stretch gives way to it.
fn within_stretch(
    source: &str,
    ends: &crate::marker::Ends,
    idx: usize,
    span: (usize, usize),
) -> (usize, usize) {
    // § rr512n5e2.s@8bbvw
    let stretch = ends
        .pairs
        .iter()
        .filter(|&(&from, &to)| from < idx && idx < to)
        .max_by_key(|&(&from, _)| from)
        .map(|(&from, &to)| explicit_span(source, from, to));
    match stretch {
        Some(stretch) if span.0 < stretch.0 || span.1 > stretch.1 => stretch,
        _ => span,
    }
}

/// How many statements or members of the construct that holds the marker on 1-based
/// `marker_line` sit above it, when its span is that whole construct, that its pin reads only
/// because the span holds them: the prefix of a `§ one` span on the code right below the marker
/// holds none of them, no `cut` range, a pinned span nested in it, holds them, and none is the
/// docstring that opens a Python construct.
pub fn code_above(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    marker_line: usize,
    cut: &[(usize, usize)],
) -> usize {
    // § rr512n5e2.p@pmrmy
    let line = source.lines().nth(marker_line - 1).unwrap_or_default();
    if crate::marker::is_one(line)
        || line.trim_start().starts_with("{/*")
        || spans_below(lang)
        || lang.id == "markdown"
        || macro_entry(lang, source, tree, marker_line).is_some()
        || file_item(lang, source, tree, marker_line).is_some()
        || span_node(lang, source, tree, marker_line).is_none()
    {
        return 0;
    }
    let Some(comment) = node_on_line(lang, source, tree, marker_line) else {
        return 0;
    };
    let Some(construct) = python_leading_block(lang, comment).or_else(|| comment.parent()) else {
        return 0;
    };
    // Tree-sitter HCL hangs the comments that open a block beside its body, after its labels.
    if lang.id == "hcl" && construct.kind() != "body" {
        return 0;
    }
    let Some(narrow) = one_span(lang, source, tree, marker_line) else {
        return 0;
    };
    let read = prefix(lang, source, tree, narrow).before;
    let mut cursor = construct.walk();
    construct
        .named_children(&mut cursor)
        .filter(|n| n.end_byte() <= comment.start_byte())
        .filter(|n| !(lang.skip_kind)(n.kind()) && n.kind() != "attribute_item")
        .filter(|n| {
            !read
                .iter()
                .map(|&(s, e, _)| (s, e))
                .chain(cut.iter().copied())
                .any(|(s, e)| s <= n.start_byte() && n.end_byte() <= e)
        })
        .filter(|n| !is_docstring(lang, *n))
        .count()
}

/// A Python string statement that opens its module, class or function body.
fn is_docstring(lang: &LangSpec, node: Node<'_>) -> bool {
    // § rr512n5e2.pa@rve9w
    lang.id == "python"
        && node.kind() == "expression_statement"
        && node.named_child_count() == 1
        && node.named_child(0).is_some_and(|c| c.kind() == "string")
        && node
            .prev_named_sibling()
            .is_none_or(|prev| prev.kind() == "comment")
}

/// The construct that follows the marker on 1-based `marker_line`, past comments and
/// attributes, when a marker inside it would pin it or it binds a name: its 1-based first line,
/// and its 1-based last line when it has no body a marker could move into.
pub fn construct_below(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    marker_line: usize,
) -> Option<(usize, Option<usize>)> {
    // § rr512n5e2.e@wqnxw
    let comment = node_on_line(lang, source, tree, marker_line)?;
    let mut next = comment.next_named_sibling();
    while let Some(n) = next.filter(|n| (lang.skip_kind)(n.kind())) {
        next = n.next_named_sibling();
    }
    let mut node = next?;
    // HCL hangs the comments above the first item of a file beside the body that holds it.
    if lang.id == "hcl" && node.kind() == "body" {
        node = node.named_child(0)?;
    }
    let kind = node.kind();
    let bound = match kind {
        "export_statement" => node.child_by_field_name("declaration").unwrap_or(node),
        _ => node,
    };
    let binds = binds_a_name(lang, bound);
    if !((lang.span_kind)(kind)
        || is_function_kind(lang, kind)
        || is_header_kind(lang, kind)
        || binds)
    {
        return None;
    }
    let bodiless = binds && body_of(bound).is_none();
    Some((
        node.start_position().row + 1,
        bodiless.then(|| node.end_position().row + 1),
    ))
}

/// An assignment or a constant outside every span: a statement that binds a name and holds
/// no body of its own.
fn binds_a_name(lang: &LangSpec, node: Node<'_>) -> bool {
    // § rr512n5e2.e@5kk2d
    let first = node.named_child(0).map(|c| c.kind()).unwrap_or("");
    match (lang.id, node.kind()) {
        ("rust", kind) => matches!(kind, "const_item" | "static_item"),
        ("python", "expression_statement") => {
            matches!(first, "assignment" | "augmented_assignment")
        }
        ("python", kind) => kind == "type_alias_statement",
        ("javascript" | "typescript" | "tsx", "expression_statement") => {
            matches!(
                first,
                "assignment_expression" | "augmented_assignment_expression"
            )
        }
        ("javascript" | "typescript" | "tsx", kind) => {
            matches!(kind, "variable_declaration" | "lexical_declaration")
        }
        ("bash", kind) => matches!(kind, "variable_assignment" | "declaration_command"),
        ("hcl", kind) => kind == "attribute",
        _ => false,
    }
}

/// The byte extent of the construct that holds the marker on 1-based `marker_line`.
fn span_range(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    marker_line: usize,
) -> Option<(usize, usize)> {
    let line = source.lines().nth(marker_line.checked_sub(1)?)?;
    if let Some(entry) = macro_entry(lang, source, tree, marker_line) {
        return entry;
    }
    if lang.template {
        if let Some(define) = template_define(source, marker_line) {
            return Some(define);
        }
    }
    if lang.id == "yaml" && !crate::marker::is_one(line) {
        if let Some(document) = yaml_document(lang, source, tree, marker_line) {
            return Some(document);
        }
    }
    // § one rr512n5e2.m@t2w0m
    if crate::marker::is_one(line)
        || spans_below(lang)
        || in_kcl_config(lang, source, tree, marker_line)
    {
        return one_span(lang, source, tree, marker_line);
    }
    // § rr512n5e2.k@aem49
    if matches!(lang.id, "tsx" | "javascript") && line.trim_start().starts_with("{/*") {
        return one_span(lang, source, tree, marker_line);
    }
    // § end rr512n5e2.k
    if lang.id == "markdown" {
        return markdown_section(source, tree, marker_line);
    }
    if let Some(item) = file_item(lang, source, tree, marker_line) {
        return Some(item);
    }
    match span_node(lang, source, tree, marker_line) {
        Some(span) => Some((span.start_byte(), span.end_byte())),
        None => top_function(lang, source, tree, marker_line),
    }
}

/// In protobuf and WIT, whose file is a grouping construct, the top-level item right below a
/// marker the file alone holds: a message, an enum, a service, an `extend`, an interface, a
/// world or a nested package, as a `§ one` marker reads it.
fn file_item(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    marker_line: usize,
) -> Option<(usize, usize)> {
    // § rr512n5e2.la@gstbd
    let items: &[&str] = match lang.id {
        "protobuf" => &["message", "enum", "service", "extend"],
        "wit" => &["interface_item", "world_item", "nested_package_definition"],
        _ => return None,
    };
    span_node(lang, source, tree, marker_line).filter(|n| n.parent().is_none())?;
    let (start, end) = one_span(lang, source, tree, marker_line)?;
    let root = tree.root_node();
    let mut cursor = root.walk();
    let item = root
        .named_children(&mut cursor)
        .find(|n| (n.start_byte(), n.end_byte()) == (start, end))?;
    items.contains(&item.kind()).then_some((start, end))
}

/// The entry of a Rust macro below the marker on 1-based `marker_line`, when the token tree of
/// a macro holds the marker: its tokens up to the next `,` or `;` of that tree, or through a
/// `{ }` group after `=>`, an arm of `tokio::select!`. `None` when no token tree holds the
/// marker, and `Some(None)` when no token follows it in its tree.
fn macro_entry(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    marker_line: usize,
) -> Option<Option<(usize, usize)>> {
    // § rr512n5e2.n@w6e2q
    if lang.id != "rust" {
        return None;
    }
    let comment = node_on_line(lang, source, tree, marker_line)?;
    if !(lang.skip_kind)(comment.kind()) || comment.parent()?.kind() != "token_tree" {
        return None;
    }
    let (mut first, mut last, mut arrow) = (None, None, false);
    let mut next = comment.next_sibling();
    while let Some(token) = next {
        next = token.next_sibling();
        if (lang.skip_kind)(token.kind()) {
            continue;
        }
        if next.is_none() || matches!(token.kind(), "," | ";") {
            break;
        }
        first.get_or_insert(token.start_byte());
        last = Some(token.end_byte());
        let group = token.kind() == "token_tree" && source[token.start_byte()..].starts_with('{');
        if arrow && group {
            break;
        }
        arrow = token.kind() == "=>";
    }
    Some(first.zip(last))
}

/// The mapping of a YAML document when the marker on 1-based `marker_line` sits above its first
/// key: a marker at the top of a document governs the document, as a manifest is written.
fn yaml_document(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    marker_line: usize,
) -> Option<(usize, usize)> {
    // § rr512n5e2.q@etbv9
    let (start, _) = one_span(lang, source, tree, marker_line)?;
    let mut pair = tree.root_node().descendant_for_byte_range(start, start)?;
    while pair.kind() != "block_mapping_pair" || pair.start_byte() != start {
        pair = pair.parent()?;
    }
    let mapping = pair.parent().filter(|m| m.kind() == "block_mapping")?;
    let top = mapping
        .parent()
        .filter(|n| n.kind() == "block_node")
        .and_then(|n| n.parent())
        .is_some_and(|n| n.kind() == "document");
    let mut cursor = mapping.walk();
    let first = mapping
        .named_children(&mut cursor)
        .find(|n| n.kind() != "comment")
        .is_some_and(|n| n.id() == pair.id());
    let (from, to) = (mapping.start_byte(), mapping.end_byte());
    (top && first).then(|| {
        let end = from + source[from..to].trim_end().len();
        (from, trailing_actions(lang, source, mapping, end))
    })
}

/// The bodies of the `define` actions of a Helm template, each from the end of its `define`
/// action to the start of its matching `end`, up to the first `end` that closes nothing.
fn define_bodies(source: &str) -> Vec<(usize, usize)> {
    let mut open = Vec::new();
    let mut out = Vec::new();
    for action in template_actions(source) {
        match action_keyword(source, action) {
            "if" | "range" | "with" | "define" | "block" => open.push(action),
            "end" => {
                let Some(opened) = open.pop() else {
                    break;
                };
                if action_keyword(source, opened) == "define" {
                    out.push((opened.1, action.0));
                }
            }
            _ => {}
        }
    }
    out
}

/// The `define` action right below the marker on 1-based `marker_line` of a Helm template,
/// through its matching `end`, the `if`, `range`, `with`, `define` and `block` actions between
/// them nesting as Go templates nest them.
fn template_define(source: &str, marker_line: usize) -> Option<(usize, usize)> {
    // § rr512n5e2.r@7542y
    let below = line_to_byte(source, marker_line + 1)?;
    let actions = template_actions(source);
    let first = actions.partition_point(|&(start, _)| start < below);
    let &(start, _) = actions.get(first)?;
    if !source[below..start].trim().is_empty() || action_keyword(source, actions[first]) != "define"
    {
        return None;
    }
    let mut depth = 0usize;
    for &action in &actions[first..] {
        match action_keyword(source, action) {
            "if" | "range" | "with" | "define" | "block" => depth += 1,
            "end" => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some((start, action.1));
        }
    }
    None
}

/// The word a Go template action opens with, past its delimiter and a trim marker: `define`
/// for `{{- define "x" }}`, empty for a comment or a pipeline that opens with no word.
fn action_keyword(source: &str, (start, end): (usize, usize)) -> &str {
    let inner = &source[start + 2..end - 2];
    let inner = match inner.strip_prefix('-') {
        Some(rest) if rest.starts_with([' ', '\t', '\n', '\r']) => rest,
        _ => inner,
    };
    let inner = inner.trim_start();
    let word = inner
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(inner.len());
    &inner[..word]
}

/// Whether the marker on 1-based `marker_line` sits among the entries of a KCL config literal,
/// `{...}` or `Form {...}`, whose entries are their own grouping constructs.
fn in_kcl_config(lang: &LangSpec, source: &str, tree: &Tree, marker_line: usize) -> bool {
    // § rr512n5e2.m@8qym6
    if lang.id != "kcl" {
        return false;
    }
    let comment = line_to_byte(source, marker_line).and_then(|at| {
        let at = at + (source[at..].len() - source[at..].trim_start().len());
        tree.root_node().descendant_for_byte_range(at, at + 1)
    });
    comment
        .filter(|n| n.kind() == "comment")
        .and_then(|n| n.parent())
        .is_some_and(|p| matches!(p.kind(), "config_expr" | "config_entries"))
}

/// Whether every marker of `lang` spans the member below it, as a `§ one` marker does: a
/// language whose grouping constructs are the members themselves.
fn spans_below(lang: &LangSpec) -> bool {
    matches!(lang.id, "yaml" | "dockerfile" | "toml" | "ini")
}

/// The span of a marker that no construct holds, on the line above a module-level function:
/// that function, as a `§ one` marker reads it, its attributes and decorators included.
fn top_function(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    marker_line: usize,
) -> Option<(usize, usize)> {
    // § rr512n5e2.l@4njma
    let (start, end) = one_span(lang, source, tree, marker_line)?;
    let mut node = tree
        .root_node()
        .descendant_for_byte_range(end.saturating_sub(1), end.saturating_sub(1))?;
    while let Some(parent) = node
        .parent()
        .filter(|p| p.end_byte() == end && p.start_byte() >= start)
    {
        node = parent;
    }
    let function = |n: Node<'_>| {
        matches!(
            n.kind(),
            "function_item"
                | "function_definition"
                | "function_declaration"
                | "generator_function_declaration"
        )
    };
    let named = |n: Node<'_>, field: &str| n.child_by_field_name(field).is_some_and(function);
    let kcl = |n: Node<'_>| {
        matches!(
            n.kind(),
            "schema_stmt"
                | "rule_stmt"
                | "mixin_stmt"
                | "protocol_stmt"
                | "decorators"
                | "assign_stmt"
                | "unification_stmt"
        )
    };
    // § one rr512n5e2.v@34hwv
    let sql = |n: Node<'_>| lang.id == "sql" && n.kind() == "statement";
    let holds = function(node)
        || (lang.id == "cedar" && node.kind() == "policy")
        || (lang.id == "kcl" && kcl(node))
        || sql(node)
        || (node.kind() == "decorated_definition" && named(node, "definition"))
        || (node.kind() == "export_statement" && named(node, "declaration"));
    holds.then_some((start, end))
}

/// Whether a child of a node of this kind is a statement or a member, read from syntax alone:
/// a statement of a body, a field, an argument, a match arm or case clause, an enum variant,
/// an object or dict entry, a class member, an element of a document.
fn holds_members(lang: &LangSpec, kind: &str) -> bool {
    // § rr512n5e2.i@kcvxz
    match lang.id {
        "rust" => matches!(
            kind,
            "source_file"
                | "block"
                | "declaration_list"
                | "field_declaration_list"
                | "ordered_field_declaration_list"
                | "enum_variant_list"
                | "match_block"
                | "arguments"
                | "field_initializer_list"
                | "array_expression"
        ),
        "python" => matches!(
            kind,
            "module" | "block" | "argument_list" | "dictionary" | "list" | "set"
        ),
        "javascript" | "typescript" | "tsx" => matches!(
            kind,
            "program"
                | "statement_block"
                | "class_body"
                | "switch_body"
                | "switch_case"
                | "switch_default"
                | "object"
                | "arguments"
                | "array"
                | "object_type"
                | "interface_body"
                | "enum_body"
                | "jsx_element"
        ),
        "html" => matches!(kind, "document" | "element"),
        "css" => matches!(kind, "stylesheet" | "block"),
        "hcl" => matches!(kind, "body"),
        "yaml" => matches!(
            kind,
            "block_mapping" | "block_sequence" | "flow_mapping" | "flow_sequence"
        ),
        "cedar" => matches!(kind, "policy_set" | "condition"),
        "dockerfile" => kind == "source_file",
        "prisma" => matches!(kind, "program" | "statement_block" | "enum_block"),
        "jsonc" => matches!(kind, "object" | "array"),
        // § one rr512n5e2.ia@e3zmg
        "toml" => matches!(kind, "document" | "table" | "table_array_element"),
        "ini" => matches!(kind, "document" | "section"),
        "kcl" => matches!(kind, "module" | "block" | "check_stmt" | "config_entries"),
        "lua" => matches!(kind, "chunk" | "block" | "arguments" | "table_constructor"),
        "protobuf" => matches!(
            kind,
            "source_file" | "message_body" | "enum_body" | "oneof" | "service" | "extend" | "rpc"
        ),
        "wit" => matches!(kind, "source_file" | "body" | "nested_package_definition"),
        // § one rr512n5e2.u@w4ksz
        "sql" => matches!(kind, "source_file" | "group"),
        "bash" => matches!(
            kind,
            "program" | "compound_statement" | "do_group" | "case_statement"
        ),
        "markdown" => matches!(kind, "document" | "section"),
        _ => false,
    }
    // § end rr512n5e2.i
}

/// The span of the `§ one` marker on 1-based `marker_line`: the statement or member below it
/// in its construct, its attributes and nested blocks included, or in Markdown the block
/// element below it. `None` when its construct holds nothing after it.
fn one_span(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    marker_line: usize,
) -> Option<(usize, usize)> {
    // § rr512n5e2.h@22gj2
    let at = line_to_byte(source, marker_line)?;
    let at = at + (source[at..].len() - source[at..].trim_start().len());
    let mut comment = tree.root_node().descendant_for_byte_range(at, at + 1)?;
    let is_comment = |n: Node<'_>| {
        if lang.id == "markdown" {
            (n.kind() == "html_block" && source[n.start_byte()..].trim_start().starts_with("<!--"))
                || (lang.mdx && is_mdx_comment(source, n))
        } else {
            (n.kind() != "attribute_item" && (lang.skip_kind)(n.kind())) || is_jsx_comment(lang, n)
        }
    };
    while !is_comment(comment) {
        comment = comment.parent()?;
    }
    if comment.start_position().row + 1 != marker_line {
        return None;
    }
    if lang.id == "yaml" {
        let member = yaml_member_below(tree, comment.end_byte())?;
        let end = yaml_member_end(source, member);
        return Some((
            member.start_byte(),
            trailing_actions(lang, source, member, end),
        ));
    }
    if matches!(lang.id, "toml" | "ini") {
        if lang.id == "ini" && continued(source, marker_line) {
            return None;
        }
        let member = member_below(lang, tree, comment)?;
        let mut end = member_end(lang, source, member);
        // A systemd directive runs through the lines its backslashes continue, which the
        // parse reads as comments after it.
        let mut next = member.next_sibling().filter(|_| member.kind() == "setting");
        while let Some(line) = next.filter(|n| n.kind() == "comment") {
            if is_continuation(lang, source, line) {
                end = member_end(lang, source, line);
            }
            next = line.next_sibling();
        }
        return Some((member.start_byte(), end));
    }
    let mut next = comment.next_named_sibling();
    let mut first = None;
    // § rr512n5e2.k@xb47k
    let blank_text = |n: Node<'_>| {
        n.kind() == "jsx_text"
            && n.utf8_text(source.as_bytes())
                .is_ok_and(|t| t.trim().is_empty())
    };
    // § end rr512n5e2.k
    // A WIT gate or external id is a sibling of the item it annotates.
    let annotation = |n: Node<'_>| {
        n.kind() == "attribute_item"
            || (lang.id == "wit"
                && matches!(
                    n.kind(),
                    "since_gate" | "unstable_gate" | "deprecated_gate" | "external_id"
                ))
    };
    while let Some(n) = next.filter(|n| {
        (lang.skip_kind)(n.kind()) || is_comment(*n) || blank_text(*n) || annotation(*n)
    }) {
        if annotation(n) {
            first.get_or_insert(n.start_byte());
        }
        next = n.next_named_sibling();
    }
    let mut node = next?;
    let mut parent = comment.parent()?;
    // Tree-sitter Python and Lua hang the comments that open a body beside it, HCL those above
    // the first item of a file beside the body that holds it, and KCL those above the first
    // entry of a config literal beside its entries.
    if matches!(
        (lang.id, node.kind()),
        ("python" | "kcl" | "lua", "block") | ("hcl", "body") | ("kcl", "config_entries")
    ) && first.is_none()
    {
        parent = node;
        node = node.named_child(0)?;
    }
    let ends_construct = match lang.id {
        "markdown" => matches!(node.kind(), "section" | "atx_heading" | "setext_heading"),
        "html" => node.kind() == "end_tag",
        // § rr512n5e2.k@abypa
        "tsx" | "javascript" if parent.kind() == "jsx_element" => !matches!(
            node.kind(),
            "jsx_element" | "jsx_self_closing_element" | "jsx_expression"
        ),
        // § end rr512n5e2.k
        _ => false,
    };
    if ends_construct || !holds_members(lang, parent.kind()) {
        return None;
    }
    let mut end = node.end_byte();
    // § one rr512n5e2.ia@40bw2
    // The first check expression of a KCL `check:` block and its message are two children.
    if lang.id == "kcl" && parent.kind() == "check_stmt" {
        let message = node.next_named_sibling().filter(|m| {
            m.kind() == "string" && source[node.end_byte()..m.start_byte()].trim() == ","
        });
        end = message.map_or(end, |m| m.end_byte());
    }
    Some((first.unwrap_or(node.start_byte()), end))
}

/// The YAML member right below a comment that ends at `after`: the first mapping entry or
/// sequence item that opens after it, at any depth, the outermost of those that open on one
/// byte. YAML hangs a comment inside whatever node it follows, the nested block of the item
/// above or the node before an entry, so the tree around the comment does not place it.
fn yaml_member_below(tree: &Tree, after: usize) -> Option<Node<'_>> {
    let member = |n: Node<'_>| match n.kind() {
        "block_mapping_pair" | "block_sequence_item" => true,
        "flow_pair" => n.parent().is_some_and(|p| p.kind() == "flow_mapping"),
        "flow_node" => n.parent().is_some_and(|p| p.kind() == "flow_sequence"),
        _ => false,
    };
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        if node.end_byte() <= after {
            continue;
        }
        if node.start_byte() >= after && member(node) {
            return Some(node);
        }
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node.named_children(&mut cursor).collect();
        stack.extend(children.into_iter().rev());
    }
    None
}

/// A line of a systemd unit that a backslash continues, which the parse reads as a comment.
fn is_continuation(lang: &LangSpec, source: &str, node: Node<'_>) -> bool {
    lang.id == "ini"
        && node.kind() == "comment"
        && !source[node.start_byte()..].starts_with(['#', ';'])
}

/// Whether the 1-based `line` of a systemd unit lies among the lines a backslash continues:
/// the last line above it that is not a comment ends with one.
fn continued(source: &str, line: usize) -> bool {
    // § k6rfj5k37.i@rx38w
    let above: Vec<&str> = source.lines().take(line - 1).map(str::trim).collect();
    above
        .into_iter()
        .rev()
        .find(|text| !text.starts_with(['#', ';']))
        .is_some_and(|text| text.ends_with('\\'))
}

/// The member right below `comment` in a language whose members nest, a TOML table and its
/// pairs: the first node of a span kind that opens after it, at any depth, the outermost of
/// those that open on one byte, since a comment between two tables hangs inside the first.
/// `None` inside a value, a multi-line TOML array, which holds no member.
fn member_below<'t>(lang: &LangSpec, tree: &'t Tree, comment: Node<'t>) -> Option<Node<'t>> {
    let mut up = comment.parent();
    while let Some(node) = up {
        if (lang.span_kind)(node.kind()) && !holds_members(lang, node.kind()) {
            return None;
        }
        up = node.parent();
    }
    let after = comment.end_byte();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        if node.end_byte() <= after {
            continue;
        }
        if node.start_byte() >= after && (lang.span_kind)(node.kind()) {
            return Some(node);
        }
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node.named_children(&mut cursor).collect();
        stack.extend(children.into_iter().rev());
    }
    None
}

/// The end of the last code of a member, past the comments, blank lines and line breaks a
/// grammar hangs inside it.
fn member_end(lang: &LangSpec, source: &str, member: Node<'_>) -> usize {
    let mut end = member.start_byte();
    let mut stack = vec![member];
    while let Some(node) = stack.pop() {
        if (lang.skip_kind)(node.kind()) && !is_continuation(lang, source, node) {
            continue;
        }
        if node.child_count() == 0 {
            if !source[node.start_byte()..node.end_byte()].trim().is_empty() {
                end = end.max(node.end_byte());
            }
            continue;
        }
        let mut cursor = node.walk();
        stack.extend(node.children(&mut cursor));
    }
    end
}

/// The end of the last code of a YAML member: a comment below it may hang inside it. A Helm
/// action, which the parse reads as a comment, is code.
fn yaml_member_end(source: &str, member: Node<'_>) -> usize {
    let comment = |n: &Node<'_>| n.kind() == "comment" && source[n.start_byte()..].starts_with('#');
    let mut end = member.start_byte();
    let mut stack = vec![member];
    while let Some(node) = stack.pop() {
        if comment(&node) {
            continue;
        }
        let mut cursor = node.walk();
        let inner: Vec<Node<'_>> = node.children(&mut cursor).filter(|n| !comment(n)).collect();
        let scalar = matches!(
            node.kind(),
            "plain_scalar" | "double_quote_scalar" | "single_quote_scalar" | "block_scalar"
        );
        if inner.is_empty() || scalar {
            end = end.max(node.end_byte());
        } else {
            stack.extend(inner);
        }
    }
    end
}

/// The end of a YAML member of a Helm template that ends at `end`, past the actions below it
/// that stand deeper than it, `{{- toYaml .Values.resources | nindent 4 }}` under `resources:`:
/// they render its value, and the parse, which reads them as comments, hangs them after it.
// § rr512n5e2.t@kj6ca
fn trailing_actions(lang: &LangSpec, source: &str, member: Node<'_>, end: usize) -> usize {
    if !lang.template {
        return end;
    }
    let column = member.start_position().column;
    let mut end = end;
    for (from, to) in template_actions(source) {
        if from < end {
            continue;
        }
        let line = source[..from].rfind('\n').map_or(0, |at| at + 1);
        let own_line = source[line..from].trim().is_empty();
        let between = source[end..from].lines().map(str::trim);
        if (own_line && from - line <= column)
            || !between
                .into_iter()
                .all(|l| l.is_empty() || l.starts_with('#'))
        {
            break;
        }
        end = to;
    }
    end
}

/// The section that holds the marker: from the last heading above it to the next heading of
/// the same or a higher level, or the whole file under no heading. Tree-sitter opens a
/// `section` for an ATX heading only, so a setext heading is read here as well.
fn markdown_section(source: &str, tree: &Tree, marker_line: usize) -> Option<(usize, usize)> {
    // § rr512n5e2.a@xded8
    fn headings(node: Node<'_>, out: &mut Vec<(usize, usize)>) {
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            match child.kind() {
                "section" => headings(child, out),
                "atx_heading" | "setext_heading" => {
                    let mut cursor = child.walk();
                    let level = child.named_children(&mut cursor).find_map(|m| {
                        let kind = m.kind();
                        kind.strip_prefix("atx_h")
                            .or_else(|| kind.strip_prefix("setext_h"))
                            .and_then(|rest| rest.chars().next()?.to_digit(10))
                    });
                    if let Some(level) = level {
                        out.push((child.start_byte(), level as usize));
                    }
                }
                _ => {}
            }
        }
    }
    let root = tree.root_node();
    let at = line_to_byte(source, marker_line)?;
    let mut all = Vec::new();
    headings(root, &mut all);
    let Some(owner) = all.iter().rposition(|&(start, _)| start <= at) else {
        return Some((root.start_byte(), root.end_byte()));
    };
    let (start, level) = all[owner];
    let end = all[owner + 1..]
        .iter()
        .find(|&&(_, next)| next <= level)
        .map_or(root.end_byte(), |&(next, _)| next);
    Some((start, end))
}

/// From the start of the marker line to the end of its `end` line.
fn explicit_span(source: &str, idx: usize, end_idx: usize) -> (usize, usize) {
    let start = line_to_byte(source, idx + 1).unwrap_or(source.len());
    let end = line_to_byte(source, end_idx + 2).unwrap_or(source.len());
    (start, end)
}

/// The deepest syntax tree read. The walks recurse once per level, so a deeper file has no tree
/// and fails with a clear error rather than overflow the stack.
pub const MAX_DEPTH: usize = 10_000;

/// No tree for a file nested deeper than `MAX_DEPTH`.
fn parse(lang: &LangSpec, source: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    if !(lang.set_language)(&mut parser) {
        return None;
    }
    let shadow = match lang.id {
        "rust" => unraw(source),
        "typescript" | "tsx" => untype_tags(source),
        "yaml" if lang.template => untemplate(source),
        "jsonc" => untrail(source),
        "ini" => uncontinue(source),
        _ => None,
    };
    let mut tree = parser.parse(shadow.as_deref().unwrap_or(source), None)?;
    if lang.id == "bash" && tree.root_node().has_error() {
        if let Some(shadow) = unbase(source, &tree) {
            tree = parser.parse(&shadow, None)?;
        }
    }
    (depth(&tree) <= MAX_DEPTH).then_some(tree)
}

/// The grammar knows an arithmetic number with a base, `10#ff` or `10#${x}`, but not one whose
/// digits are a plain expansion, `10#$x`, and fails there. The tree is parsed again from a copy
/// where the `$` after each such failed base reads `0`, so the number is one token of the same
/// bytes, which the walk reads from the source as written.
fn unbase(source: &str, tree: &Tree) -> Option<String> {
    // § d1bc2zca5.c@5mwv8
    let bytes = source.as_bytes();
    let mut shadow: Option<String> = None;
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        if !node.has_error() {
            continue;
        }
        let text = &source[node.start_byte()..node.end_byte()];
        let base = text
            .strip_suffix('#')
            .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()));
        let at = node.end_byte();
        let named = bytes
            .get(at + 1)
            .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_');
        if node.is_error() && base && bytes.get(at) == Some(&b'$') && named {
            shadow
                .get_or_insert_with(|| source.to_string())
                .replace_range(at..at + 1, "0");
        }
        stack.extend(node.children(&mut node.walk()));
    }
    shadow
}

fn depth(tree: &Tree) -> usize {
    let mut cursor = tree.walk();
    let (mut at, mut deepest) = (0, 0);
    loop {
        deepest = deepest.max(at);
        if cursor.goto_first_child() {
            at += 1;
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return deepest;
            }
            at -= 1;
        }
    }
}

static RAW_BORROW: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"&\s*(raw)\b(\s*(?:const|mut)\b)?").expect("raw borrow"));

/// The grammar reads `&raw` as the start of a raw borrow `&raw const x` even when `raw` is a
/// plain name, `Path::new(&raw)`, and fails. The tree is parsed from a copy where such a name
/// reads `rAw`, the same length, so every node keeps its bytes and the walk reads `raw` from
/// the source as written.
fn unraw(source: &str) -> Option<String> {
    // § d1bc2zca5.c@0azj0
    let mut shadow: Option<String> = None;
    for caps in RAW_BORROW.captures_iter(source) {
        if caps.get(2).is_some() {
            continue;
        }
        let name = caps.get(1).expect("raw");
        shadow
            .get_or_insert_with(|| source.to_string())
            .replace_range(name.range(), "rAw");
    }
    shadow
}

/// The byte ranges of the Go template actions of `source`, `{{` to `}}`, a `}}` inside a quoted
/// string or a comment of the action left in it. Scanning stops at an action that never closes.
fn template_actions(source: &str) -> Vec<(usize, usize)> {
    let bytes = source.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    'actions: while let Some(rel) = source[at..].find("{{") {
        let start = at + rel;
        let mut i = start + 2;
        while i < bytes.len() {
            match bytes[i] {
                b'}' if bytes.get(i + 1) == Some(&b'}') => {
                    out.push((start, i + 2));
                    at = i + 2;
                    continue 'actions;
                }
                quote @ (b'"' | b'\'' | b'`') => {
                    i += 1;
                    while i < bytes.len() && bytes[i] != quote {
                        i += if bytes[i] == b'\\' && quote != b'`' {
                            2
                        } else {
                            1
                        };
                    }
                }
                b'/' if bytes.get(i + 1) == Some(&b'*') => {
                    let Some(close) = source[i + 2..].find("*/") else {
                        break 'actions;
                    };
                    i += close + 3;
                }
                _ => {}
            }
            i += 1;
        }
        break;
    }
    out
}

/// A Helm template as YAML reads it, each action blanked to the same length, so every node
/// keeps its bytes: a line that holds only actions opens with `#`, a comment, and an action
/// beside other text is a run of `x`, a plain scalar. The walk reads each from the source. A
/// line that opens with a `define` action or the `end` that closes one opens with `--- #`
/// instead, so each `define` body parses as a document of its own.
fn untemplate(source: &str) -> Option<String> {
    // § k6rfj5k37.h@rmkfg
    let actions = template_actions(source);
    if actions.is_empty() {
        return None;
    }
    // § kv22y3ap6.jb@2gzey
    let opens_document = |at: usize| {
        (at == 0 || source.as_bytes()[at - 1] == b'\n')
            && source.is_char_boundary(at + 5)
            && !source[at..at + 5].contains('\n')
    };
    let separators: HashSet<usize> = define_bodies(source)
        .into_iter()
        .flat_map(|(from, to)| {
            let define = actions.iter().find(|&&(_, end)| end == from).map(|a| a.0);
            define.into_iter().chain([to])
        })
        .filter(|&at| opens_document(at))
        .collect();
    // § end kv22y3ap6.jb
    let in_action = |at: usize| {
        let next = actions.partition_point(|&(_, end)| end <= at);
        actions.get(next).is_some_and(|&(start, _)| start <= at)
    };
    let mut shadow = String::with_capacity(source.len());
    for line in source.split_inclusive('\n') {
        let at = shadow.len();
        if separators.contains(&at) {
            shadow.push_str("--- #");
            shadow.push_str(&line[5..]);
            continue;
        }
        let text = line.trim_end_matches(['\n', '\r']);
        let mut code = text
            .char_indices()
            .filter(|(_, c)| !c.is_whitespace())
            .map(|(i, _)| at + i)
            .peekable();
        let first = code.peek().copied();
        let alone = first.is_some() && code.all(in_action);
        for (i, c) in text.char_indices() {
            if alone && Some(at + i) == first {
                shadow.push('#');
                shadow.push_str(&" ".repeat(c.len_utf8() - 1));
            } else if !alone && in_action(at + i) {
                shadow.push_str(&"x".repeat(c.len_utf8()));
            } else {
                shadow.push(c);
            }
        }
        shadow.push_str(&line[text.len()..]);
    }
    Some(shadow)
}

/// The grammar reads a directive as one line, and a line a backslash continues as a directive
/// of its own or an error. The tree is parsed from a copy where each such line opens with `#`,
/// a comment of the same length, so every node keeps its bytes, and the walk reads it from the
/// source as text of its directive. A comment line among them stays a comment, as systemd
/// reads it.
fn uncontinue(source: &str) -> Option<String> {
    // § k6rfj5k37.i@fdkgv
    let mut shadow: Option<String> = None;
    let (mut at, mut continues) = (0, false);
    for line in source.split_inclusive('\n') {
        let text = line.trim_end_matches(['\n', '\r']).trim();
        let comment = text.starts_with(['#', ';']);
        if continues && !comment && !text.is_empty() {
            let first = line.chars().next().map_or(1, char::len_utf8);
            let copy = shadow.get_or_insert_with(|| source.to_string());
            copy.replace_range(at..at + first, &format!("#{}", " ".repeat(first - 1)));
        }
        if !comment {
            continues = text.ends_with('\\');
        }
        at += line.len();
    }
    shadow
}

/// The grammar knows JSON with comments but no trailing comma, which JSONC readers accept, and
/// fails the file. The tree is parsed from a copy where each comma that only whitespace and
/// comments separate from a closing `}` or `]` is a blank, so every node keeps its bytes.
fn untrail(source: &str) -> Option<String> {
    // § k6rfj5k37.a@3923d
    let bytes = source.as_bytes();
    let mut trailing = Vec::new();
    let mut comma = None;
    let mut i = 0;
    while i < bytes.len() {
        let rest = &bytes[i..];
        let skip = if rest.starts_with(b"//") {
            rest.iter().position(|&b| b == b'\n').unwrap_or(rest.len())
        } else if rest.starts_with(b"/*") {
            rest[2..]
                .windows(2)
                .position(|w| w == b"*/")
                .map_or(rest.len(), |end| end + 4)
        } else if rest[0] == b'"' {
            let mut end = 1;
            while end < rest.len() && rest[end] != b'"' {
                end += if rest[end] == b'\\' { 2 } else { 1 };
            }
            comma = None;
            end + 1
        } else {
            match bytes[i] {
                b',' => comma = Some(i),
                b'}' | b']' => trailing.extend(comma.take()),
                b if b.is_ascii_whitespace() => {}
                _ => comma = None,
            }
            1
        };
        i += skip;
    }
    if trailing.is_empty() {
        return None;
    }
    let mut shadow = source.to_string();
    for at in trailing {
        shadow.replace_range(at..at + 1, " ");
    }
    Some(shadow)
}

static TYPED_TAG: LazyLock<regex::Regex> = LazyLock::new(|| {
    // An object type, braces two deep at most, may hold the `;`, quotes, parentheses and angle
    // brackets that end the type arguments outside it.
    let braced = r#"\{(?:[^{}`]|\{[^{}`]*\})*\}"#;
    let arg = format!(r#"(?:[^<>()`'"=;{{}}]|{braced})"#);
    regex::Regex::new(&format!(
        r"[\w$)\]](<{arg}*(?:<{arg}*(?:<{arg}*>{arg}*)*>{arg}*)*>)\s*`"
    ))
    .expect("typed tag")
});

/// The grammar knows a tagged template, `sql`...``, but not one with type arguments,
/// `sql<User>`...``, and fails the file. The tree is parsed from a copy where those type
/// arguments are blanks of the same length, which the shape erases as it erases every type, so
/// every node keeps its bytes.
fn untype_tags(source: &str) -> Option<String> {
    // § d1bc2zca5.c@dpvb4
    let mut shadow: Option<String> = None;
    for caps in TYPED_TAG.captures_iter(source) {
        let args = caps.get(1).expect("type arguments");
        let blank: String = args
            .as_str()
            .chars()
            .map(|c| match c {
                '\n' | '\r' => c.to_string(),
                _ => " ".repeat(c.len_utf8()),
            })
            .collect();
        shadow
            .get_or_insert_with(|| source.to_string())
            .replace_range(args.range(), &blank);
    }
    shadow
}

/// The type arguments of a tagged template that lie in `from..to`, the bytes `untype_tags`
/// blanks, which no node holds and the shape erases as a type.
fn typed_tag_args(lang: &LangSpec, source: &str, from: usize, to: usize) -> Option<(usize, usize)> {
    if !matches!(lang.id, "typescript" | "tsx") || !source[from..to].contains('<') {
        return None;
    }
    let before = source[..from]
        .char_indices()
        .next_back()
        .map_or(0, |(at, _)| at);
    let args = TYPED_TAG.captures_at(source, before)?.get(1)?;
    (args.start() >= from && args.end() <= to).then(|| (args.start(), args.end()))
}

fn span_node<'a>(
    lang: &LangSpec,
    source: &str,
    tree: &'a Tree,
    marker_line: usize,
) -> Option<Node<'a>> {
    // § d1bc2zca5.f@pe032
    let mut node = node_on_line(lang, source, tree, marker_line)?;
    if let Some(block) = python_leading_block(lang, node) {
        return Some(block);
    }
    loop {
        if (lang.span_kind)(node.kind()) {
            return Some(node);
        }
        node = node.parent()?;
    }
}

/// Tree-sitter Python and Lua hang the comments that open a body on the statement that owns
/// the body, before its `block`. A marker there sits inside that body, so its construct is the
/// block, as it is for a marker further down the same body.
fn python_leading_block<'a>(lang: &LangSpec, node: Node<'a>) -> Option<Node<'a>> {
    if !matches!(lang.id, "python" | "lua") || node.kind() != "comment" {
        return None;
    }
    let mut next = node.next_sibling();
    while let Some(sibling) = next {
        match sibling.kind() {
            "comment" => next = sibling.next_sibling(),
            "block" => return Some(sibling),
            _ => return None,
        }
    }
    None
}

fn node_on_line<'a>(
    lang: &LangSpec,
    source: &str,
    tree: &'a Tree,
    marker_line: usize,
) -> Option<Node<'a>> {
    let start = line_to_byte(source, marker_line)?;
    let end = line_to_byte(source, marker_line + 1)
        .unwrap_or(source.len())
        .max(start + 1);
    let end = end.min(source.len());
    let root = tree.root_node();
    let mut node = root.descendant_for_byte_range(start, end)?;
    loop {
        if (lang.skip_kind)(node.kind()) {
            break;
        }
        let mut cursor = node.walk();
        let child = node
            .children(&mut cursor)
            .find(|c| c.start_position().row + 1 == marker_line);
        match child {
            Some(c) if c.id() != node.id() => node = c,
            _ => break,
        }
    }
    Some(node)
}

fn serialize_range(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    (start, end): (usize, usize),
    (punch, holes): (&[(usize, usize)], bool),
    mode: WalkMode,
    locals: &HashMap<usize, String>,
) -> String {
    walk_range(
        lang,
        source,
        tree,
        (start, end),
        (punch, holes),
        mode,
        locals,
    )
    .0
}

/// The stream of `serialize_range`, with the byte range of each token of the source it writes.
fn walk_range(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    (start, end): (usize, usize),
    (punch, holes): (&[(usize, usize)], bool),
    mode: WalkMode,
    locals: &HashMap<usize, String>,
) -> (String, Vec<(usize, usize)>) {
    // § k6rfj5k37.g@n3x18
    let mut parts = Vec::new();
    let mut read = Vec::new();
    let mut walk = Walk {
        lang,
        source,
        start,
        end,
        punch,
        mode,
        locals,
        literal: false,
        // A stretch that is not the span punches out its name and body, not a nested span.
        holes: vec![!holes; punch.len()],
        out: &mut parts,
        read: &mut read,
    };
    walk_node(&mut walk, tree.root_node(), None);
    drop_trailing_holes(&mut parts);
    (parts.join("\n"), read)
}

/// Drops each hole that nothing of the span follows but the close of what holds it: no code
/// can be moved across it, so a nested span stacked at the end of the outer one writes nothing.
fn drop_trailing_holes(parts: &mut Vec<String>) {
    let closes = |part: &str| matches!(part, CLOSE | "}:}" | "):)" | "]:]" | "gap:");
    let mut at = parts.len();
    while at > 0 {
        at -= 1;
        if parts[at] == "hole" {
            parts.remove(at);
        } else if !closes(&parts[at]) {
            break;
        }
    }
}

const TYPE_FIELDS: &[&str] = &[
    "type",
    "return_type",
    "type_parameters",
    "type_arguments",
    "type_annotation",
];

/// Whether the shape drops the type syntax of `lang`, which only TypeScript erases before it
/// runs, its grammar shared by JavaScript here. Rust types drive inference, layout and
/// trait dispatch, so a Rust shape keeps every type and drops only its lifetimes. Python
/// libraries read annotations at run time, so a Python shape keeps them too.
fn erases_types(lang: &LangSpec) -> bool {
    // § k6rfj5k37.b@hffxe
    matches!(lang.id, "javascript" | "typescript" | "tsx")
}

struct Walk<'a> {
    lang: &'a LangSpec,
    source: &'a str,
    start: usize,
    end: usize,
    punch: &'a [(usize, usize)],
    mode: WalkMode,
    /// What each local name leaf writes in place of its text, keyed by node id. Empty in
    /// complete mode.
    locals: &'a HashMap<usize, String>,
    /// Inside a literal: every byte is written as it stands.
    literal: bool,
    /// Which punched span already wrote its hole.
    holes: Vec<bool>,
    out: &'a mut Vec<String>,
    /// The bytes of the source each part of `out` writes, none for one that only opens or
    /// closes a node.
    read: &'a mut Vec<(usize, usize)>,
}

impl Walk<'_> {
    /// Writes `part` for the bytes `start..end` of the source.
    fn write(&mut self, (start, end): (usize, usize), part: String) {
        self.out.push(part);
        self.reads((start, end));
    }

    /// Whitespace around a token is formatting, so the lines it touches are not read.
    fn reads(&mut self, (start, end): (usize, usize)) {
        let text = &self.source[start..end];
        let kept = text.trim_matches(SPACE);
        if kept.is_empty() {
            return;
        }
        let from = start + (text.len() - text.trim_start_matches(SPACE).len());
        let to = from + kept.len();
        // Two tokens apart by spaces alone are one stretch, so a body is few of them.
        if let Some(last) = self.read.last_mut().filter(|last| last.1 <= from) {
            if self.source[last.1..from].bytes().all(|b| b == b' ') {
                last.1 = to;
                return;
            }
        }
        self.read.push((from, to));
    }
}

/// A node and the field it fills in its parent.
type Step<'a> = (Node<'a>, Option<&'a str>);

/// Closes the children of a node in the stream, so two trees never write one stream.
const CLOSE: &str = ".";

fn walk_node<'a>(walk: &mut Walk<'a>, node: Node<'a>, field: Option<&'a str>) {
    // § k6rfj5k37.a@4brk9
    if node.end_byte() <= walk.start || node.start_byte() >= walk.end {
        return;
    }
    if let Some(at) = punch_holding(node, walk.punch) {
        hole(walk, at);
        return;
    }
    let kind = node.kind();
    let whole = (node.start_byte(), node.end_byte());
    if node.is_missing() {
        walk.out.push(format!("MISSING:{kind}"));
        return;
    }
    if node.is_error() {
        let text = node.utf8_text(walk.source.as_bytes()).unwrap_or("");
        walk.write(whole, format!("ERROR:{:?}", lf(text)));
        return;
    }
    // § one k6rfj5k37.i@dfyg4
    if is_continuation(walk.lang, walk.source, node) {
        let text = node.utf8_text(walk.source.as_bytes()).unwrap_or("");
        walk.write(whole, format!("continued:{:?}", lf(text)));
        return;
    }
    // § k6rfj5k37.h@86adm
    if walk.lang.template && kind == "comment" && !walk.source[node.start_byte()..].starts_with('#')
    {
        // On a line that opens a document, the comment starts past the `--- ` of its action.
        let line = walk.source[..node.start_byte()]
            .rfind('\n')
            .map_or(0, |at| at + 1);
        let from = match walk.source[line..].starts_with("{{") {
            true => line,
            false => node.start_byte(),
        };
        let text = &walk.source[from..node.end_byte()];
        walk.write((from, node.end_byte()), format!("action:{:?}", lf(text)));
        return;
    }
    if walk.lang.template && kind == "---" && !walk.source[node.start_byte()..].starts_with("---") {
        return;
    }
    // § end k6rfj5k37.h
    if (walk.lang.skip_kind)(kind) && !is_kept_attribute(walk.source, node) {
        return;
    }
    if walk.lang.mdx && is_mdx_comment(walk.source, node) {
        return;
    }
    if is_jsx_comment(walk.lang, node) {
        return;
    }
    if matches!(walk.mode, WalkMode::Callee) {
        if kind == "visibility_modifier" {
            return;
        }
        if kind == "export_statement" {
            walk_children(walk, node);
            return;
        }
    }
    let shape = matches!(walk.mode, WalkMode::Shape | WalkMode::Callee);
    let erase_types = shape && erases_types(walk.lang);
    if erase_types && is_type_wrapper(kind) {
        walk_children(walk, node);
        return;
    }
    if erase_types && matches!(kind, "as" | "satisfies") {
        return;
    }
    if erase_types && (is_type_syntax(kind) || is_type_field(field)) && !names_a_class(node, field)
    {
        return;
    }
    if shape && walk.lang.id == "rust" && matches!(kind, "lifetime" | "lifetime_parameter") {
        return;
    }
    if shape && is_formatting(walk.lang, node) {
        return;
    }
    if shape {
        if let Some(inner) = transparent_child(walk.lang, node) {
            walk_node(walk, inner, field);
            return;
        }
    }
    if walk.lang.id == "markdown" && kind == "section" {
        // The grammar opens a section at an ATX heading only. Its bounds follow from the
        // levels of the headings, which the stream keeps.
        walk_children(walk, node);
        return;
    }
    if walk.lang.id == "markdown" {
        if let Some((level, inline)) = heading_parts(node) {
            walk.write(whole, format!("heading:{level}"));
            if let Some(inline) = inline {
                walk_node(walk, inline, None);
            }
            walk.out.push(CLOSE.to_string());
            return;
        }
        if let Some(form) = markdown_form(walk.source, node) {
            walk.write(whole, form);
            return;
        }
    }
    if walk.lang.id == "markdown" && matches!(kind, "inline" | "html_block") {
        // The block grammar leaves prose and raw HTML outside every leaf, so the node
        // itself is the leaf. An HTML comment is a comment, as in code.
        let text = &without_continuations(walk.source, node);
        let text = &if walk.lang.mdx && kind == "inline" {
            strip_mdx_comments(text)
        } else {
            text.to_string()
        };
        let heading = node.parent().is_some_and(|p| p.kind() == "atx_heading");
        let read = if kind == "html_block" {
            html_block_text(text)
        } else if heading {
            prose_text(without_closing_sequence(text))
        } else {
            prose_text(text)
        };
        if !read.is_empty() {
            walk.write(whole, format!("{kind}:{read}"));
        }
        return;
    }
    if let Some(value) = plain_string(walk.lang, walk.source, node)
        .or_else(|| joined_string(walk.lang, walk.source, node))
    {
        walk.write(whole, format!("string:{value:?}"));
        return;
    }
    if walk.lang.id == "yaml" {
        if let Some(value) = yaml_scalar(walk.lang, walk.source, node) {
            walk.write(whole, value);
            return;
        }
    }
    if walk.lang.id == "css" && kind == "color_value" {
        // A hex color is read the same in either case.
        let text = node.utf8_text(walk.source.as_bytes()).unwrap_or("");
        walk.write(whole, format!("{kind}:{}", text.to_ascii_lowercase()));
        return;
    }
    let was_literal = walk.literal;
    if let Some(on) = literal_effect(walk.lang, walk.source, node) {
        walk.literal = on;
    }
    if node.child_count() == 0 {
        let leaf = leaf_token(walk, node);
        walk.write(whole, leaf);
    } else {
        walk.out.push(kind.to_string());
        walk_children(walk, node);
        walk.out.push(CLOSE.to_string());
    }
    walk.literal = was_literal;
}

/// What a leaf writes: its kind, then the number of the local it names, its bytes inside a
/// literal, or its text with each run of whitespace collapsed.
fn leaf_token(walk: &Walk<'_>, node: Node<'_>) -> String {
    // § k6rfj5k37.a@e1awc
    let kind = node.kind();
    let text = node.utf8_text(walk.source.as_bytes()).unwrap_or("");
    if is_string_quote(walk.lang, node) {
        // Both quotes delimit one value: the content between them is what differs.
        return "quote".to_string();
    }
    // A systemd value runs to its line break, the `\r` of a CRLF one included.
    let text = match walk.lang.id {
        "ini" => text.strip_suffix('\r').unwrap_or(text),
        _ => text,
    };
    // A name a literal writes out, as `f"{x=}"` does, is a byte of the value.
    if walk.literal {
        return format!("{kind}:{:?}", lf(text));
    }
    if let Some(local) = walk.locals.get(&node.id()) {
        return format!("{kind}:{local}");
    }
    let text = match (walk.lang.id, kind) {
        // A Dockerfile keyword reads the same in any case.
        ("dockerfile", _) if !node.is_named() && kind.eq_ignore_ascii_case(text) => String::new(),
        ("python", "string_start") => {
            let prefix = text.trim_end_matches(['\'', '"']).to_ascii_lowercase();
            prefix.replace('u', "")
        }
        ("python", "string_end") => String::new(),
        (_, "jsx_text") => jsx_text(text),
        _ if is_number_kind(walk.lang, kind) => decimal(walk.lang, &text.to_ascii_lowercase()),
        _ => collapse(text),
    };
    if text.is_empty() {
        kind.to_string()
    } else {
        format!("{kind}:{text}")
    }
}

/// The whitespace a run of which reads as one space: ASCII only, as HTML and CommonMark read
/// it, so a no-break or an ideographic space stays a byte.
const SPACE: [char; 5] = [' ', '\t', '\n', '\r', '\x0c'];

fn collapse(text: &str) -> String {
    text.split(SPACE)
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `text` with each CRLF read as LF, as git commits a file under `text` and `eol`, so the line
/// endings of a checkout never move a pin, in every grammar.
fn lf(text: &str) -> std::borrow::Cow<'_, str> {
    // § k6rfj5k37.a@h3v1t
    if !text.contains("\r\n") {
        return text.into();
    }
    text.replace("\r\n", "\n").into()
}

/// Markdown prose with each run of whitespace collapsed and its HTML comments dropped, outside
/// its inline code: a comment written in a code span is text the reader sees. A raw HTML tag
/// keeps the bytes of its quoted attribute values, and an inline element that keeps its
/// whitespace keeps the bytes of its text, as the HTML grammar reads them.
fn prose_text(text: &str) -> String {
    // § k6rfj5k37.a@41q21
    let text = &with_titles_quoted(text);
    let mut parts = Vec::new();
    let mut prose = String::new();
    for (code, part) in crate::hash::code_spans(text) {
        if code {
            prose.push('`');
            prose.push_str(part);
            prose.push('`');
            continue;
        }
        for (raw, piece) in raw_html(&strip_html_comments(part)) {
            if raw {
                parts.push(collapse(&std::mem::take(&mut prose)));
                parts.push(format!("{piece:?}"));
            } else {
                prose.push_str(&piece);
            }
        }
    }
    parts.push(collapse(&prose));
    parts.retain(|part| !part.is_empty());
    parts.join(" ")
}

/// An HTML open tag as CommonMark reads raw HTML: a name, then attributes whose values are
/// unquoted, between `'` or between `"`.
static OPEN_TAG: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(
        r#"^<([A-Za-z][A-Za-z0-9-]*)(?:[ \t\r\n]+[A-Za-z_:][A-Za-z0-9_.:-]*(?:[ \t\r\n]*=[ \t\r\n]*(?:[^ \t\r\n"'=<>`]+|'[^']*'|"[^"]*"))?)*[ \t\r\n]*(/?)>"#,
    )
    .expect("open tag regex")
});

/// The elements whose text the browser keeps as written, script and style read as code.
const KEEPS_TEXT: &[&str] = &[
    "pre",
    "textarea",
    "listing",
    "plaintext",
    "xmp",
    "script",
    "style",
];

/// Markdown prose cut into prose and raw stretches, in order: the value of each quoted
/// attribute of a raw open tag, and the text of an element of `KEEPS_TEXT` up to its close,
/// are raw. A tag after a backslash is text.
fn raw_html(text: &str) -> Vec<(bool, String)> {
    // § k6rfj5k37.a@c5nvy
    let mut out = Vec::new();
    let (mut prose, mut at) = (0, 0);
    while let Some(rel) = text[at..].find('<') {
        let open = at + rel;
        at = open + 1;
        if escaped(text, open) {
            continue;
        }
        let Some(tag) = OPEN_TAG.captures(&text[open..]) else {
            continue;
        };
        let end = open + tag[0].len();
        out.push((false, text[prose..open].to_string()));
        let mut inside = open;
        let bytes = text.as_bytes();
        let mut quote = None;
        for i in open..end {
            match (quote, bytes[i]) {
                (None, q @ (b'"' | b'\'')) => {
                    out.push((false, text[inside..i].to_string()));
                    quote = Some((q, i + 1));
                }
                (Some((q, from)), b) if b == q => {
                    out.push((true, text[from..i].to_string()));
                    inside = i + 1;
                    quote = None;
                }
                _ => {}
            }
        }
        out.push((false, text[inside..end].to_string()));
        (prose, at) = (end, end);
        let name = tag[1].to_ascii_lowercase();
        if tag[2].is_empty() && KEEPS_TEXT.contains(&name.as_str()) {
            let lower = text[end..].to_ascii_lowercase();
            let close = lower
                .match_indices(&format!("</{name}"))
                .map(|(rel, _)| end + rel)
                .find(|&c| {
                    let after = text[c + 2 + name.len()..].chars().next();
                    after.is_none_or(|ch| ch == '>' || SPACE.contains(&ch))
                })
                .unwrap_or(text.len());
            out.push((true, text[end..close].to_string()));
            (prose, at) = (close, close);
        }
    }
    out.push((false, text[prose..].to_string()));
    out.retain(|(raw, piece)| *raw || !piece.is_empty());
    out
}

/// Whether the byte at `at` follows an odd run of backslashes, which escapes it in Markdown.
fn escaped(text: &str, at: usize) -> bool {
    text[..at].bytes().rev().take_while(|&b| b == b'\\').count() % 2 == 1
}

fn inline_tree(text: &str) -> Tree {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_md::INLINE_LANGUAGE.into())
        .expect("the inline markdown grammar matches the tree-sitter of the binary");
    parser
        .parse(text, None)
        .expect("a parser with a language and no timeout returns a tree")
}

/// A link label as CommonMark matches it: brackets dropped, whitespace collapsed, case folded.
fn link_label(text: &str) -> String {
    let inner = text.strip_prefix('[').unwrap_or(text);
    let inner = inner.strip_suffix(']').unwrap_or(inner);
    collapse(inner).to_lowercase()
}

/// What each reference link or image of a markdown span resolves to, in the order they stand:
/// the destination and title of the first definition of its label anywhere in the file, or
/// `none`. The definition decides where the span's link points, wherever it sits.
fn reference_resolutions(
    source: &str,
    tree: &Tree,
    (start, end): (usize, usize),
    punch: &[(usize, usize)],
) -> Vec<(String, Option<(usize, usize)>)> {
    // § kv22y3ap6.i@9n4ms
    let mut found = Vec::new();
    let mut inlines = Vec::new();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        if node.kind() == "inline" {
            if node.start_byte() >= start && node.end_byte() <= end && !punched_out(node, punch) {
                inlines.push(node);
            }
            continue;
        }
        if node.kind() == "link_reference_definition" {
            let part = |kind: &str| {
                let mut cursor = node.walk();
                let found = node.named_children(&mut cursor).find(|c| c.kind() == kind);
                found.and_then(|c| c.utf8_text(source.as_bytes()).ok())
            };
            if let Some(label) = part("link_label") {
                let destination = part("link_destination").unwrap_or("");
                let destination = destination
                    .strip_prefix('<')
                    .and_then(|d| d.strip_suffix('>'))
                    .unwrap_or(destination);
                let title = part("link_title")
                    .and_then(|t| t.get(1..t.len().saturating_sub(1)))
                    .unwrap_or("");
                found.push((
                    node.start_byte(),
                    link_label(label),
                    format!("{destination:?}:{:?}", collapse(title)),
                    node.start_byte()
                        + node
                            .utf8_text(source.as_bytes())
                            .unwrap_or("")
                            .trim_end()
                            .len(),
                ));
            }
            continue;
        }
        if node.kind() == "paragraph" {
            let text = node.utf8_text(source.as_bytes()).unwrap_or("");
            if let Some((label, content)) = footnote_definition(text) {
                // An indented block after the definition continues it, as GFM reads it.
                let mut read = vec![prose_text(content)];
                let mut to = node.start_byte() + text.trim_end().len();
                let mut next = node.next_named_sibling();
                while let Some(block) = next.filter(|b| b.kind() == "indented_code_block") {
                    let text = block.utf8_text(source.as_bytes()).unwrap_or("");
                    read.push(prose_text(text));
                    to = block.start_byte() + text.trim_end().len();
                    next = block.next_named_sibling();
                }
                found.push((
                    node.start_byte(),
                    link_label(label),
                    format!("footnote:{:?}", read.join(" ")),
                    to,
                ));
            }
        }
        stack.extend(node.named_children(&mut node.walk()));
    }
    found.sort();
    let mut definitions: HashMap<String, (String, (usize, usize))> = HashMap::new();
    for (at, label, target, to) in found {
        definitions.entry(label).or_insert((target, (at, to)));
    }
    inlines.sort_by_key(|n| n.start_byte());
    let mut out = Vec::new();
    for node in inlines {
        let text = node.utf8_text(source.as_bytes()).unwrap_or("");
        if !text.contains('[') {
            continue;
        }
        let inline = inline_tree(text);
        let mut labels = Vec::new();
        let mut stack = vec![inline.root_node()];
        while let Some(n) = stack.pop() {
            stack.extend(n.named_children(&mut n.walk()));
            let child = |kind: &str| {
                let mut cursor = n.walk();
                let first = n.named_children(&mut cursor).find(|c| c.kind() == kind);
                first
            };
            let label = match n.kind() {
                "full_reference_link" => child("link_label"),
                "collapsed_reference_link" | "shortcut_link" => child("link_text"),
                "image" if child("link_destination").is_none() => {
                    child("link_label").or_else(|| child("image_description"))
                }
                _ => None,
            };
            if let Some(label) = label {
                labels.push((
                    n.start_byte(),
                    label.utf8_text(text.as_bytes()).unwrap_or(""),
                ));
            }
        }
        labels.sort_by_key(|(at, _)| *at);
        for (_, label) in labels {
            let label = link_label(label);
            let found = definitions.get(&label);
            let target = found.map_or("none", |(target, _)| target.as_str());
            out.push((format!("ref:{label:?}:{target}"), found.map(|(_, at)| *at)));
        }
    }
    out
}

/// The label, brackets included, and the text of a GFM footnote definition, `[^label]: text`,
/// that opens a paragraph. The grammar reads it as prose.
fn footnote_definition(text: &str) -> Option<(&str, &str)> {
    let close = text.strip_prefix("[^")?.find(']')? + 2;
    let label = &text[..=close];
    let content = text[close + 1..].strip_prefix(':')?;
    (close > 2 && !label[1..].contains('[')).then_some((label, content))
}

/// Markdown prose with the title of each inline link or image written between `"`, as it
/// renders the same between `'` or `( )`, when the title holds no `"`: a title that does keeps
/// its delimiters, so no two texts that render apart read alike. The whitespace just inside the
/// parentheses of a link or image renders nothing and goes. Each delimiter of an emphasis is
/// one control character and of a strong emphasis another, as `*` and `_` render alike there,
/// and no prose holds either character.
fn with_titles_quoted(text: &str) -> std::borrow::Cow<'_, str> {
    // § k6rfj5k37.a@52th9
    if !text.contains("](") && !text.contains(['*', '_']) {
        return text.into();
    }
    let tree = inline_tree(text);
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        let mut cursor = node.walk();
        stack.extend(node.children(&mut cursor));
        let parent = node.parent();
        let in_link = parent.is_some_and(|p| matches!(p.kind(), "inline_link" | "image"));
        let (start, end) = (node.start_byte(), node.end_byte());
        match node.kind() {
            "link_title" if in_link && !node.has_error() => {
                let inner = &text[start + 1..end - 1];
                if !text[start..end].starts_with('"') && !inner.contains('"') {
                    edits.push((start, end, format!("\"{inner}\"")));
                }
            }
            "(" if in_link && !parent.is_some_and(|p| p.has_error()) => {
                let next = node.next_sibling().map_or(end, |n| n.start_byte());
                edits.push((end, next, String::new()));
            }
            ")" if in_link && !parent.is_some_and(|p| p.has_error()) => {
                let prev = node.prev_sibling().map_or(start, |n| n.end_byte());
                edits.push((prev, start, String::new()));
            }
            "emphasis_delimiter" => {
                let strong = parent.is_some_and(|p| p.kind() == "strong_emphasis");
                let mark = if strong { '\u{3}' } else { '\u{2}' };
                edits.push((start, end, mark.to_string()));
            }
            _ => {}
        }
    }
    edits.retain(|(start, end, with)| start < end && text[*start..*end] != **with);
    if edits.is_empty() {
        return text.into();
    }
    edits.sort();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (start, end, with) in edits {
        if start < at {
            continue;
        }
        out.push_str(&text[at..start]);
        out.push_str(&with);
        at = end;
    }
    out.push_str(&text[at..]);
    out.into()
}

/// A markdown HTML block as the HTML grammar reads it: its attribute values and the text of a
/// `<pre>`, a `<script>` or a `<style>` keep their bytes, comments go and the rest of its
/// whitespace collapses. Empty when it holds nothing but comments, as a marker's block does.
fn html_block_text(text: &str) -> String {
    // § k6rfj5k37.a@d2ftp
    let text = lf(text);
    let Some(tree) = parse(&HTML, &text) else {
        return format!("{text:?}");
    };
    let locals = HashMap::new();
    let mut parts = Vec::new();
    let mut walk = Walk {
        lang: &HTML,
        source: &text,
        start: 0,
        end: text.len(),
        punch: &[],
        mode: WalkMode::Complete,
        locals: &locals,
        literal: false,
        holes: Vec::new(),
        out: &mut parts,
        read: &mut Vec::new(),
    };
    walk_children(&mut walk, tree.root_node());
    if parts.is_empty() {
        return String::new();
    }
    format!("{:?}", parts.join("\n"))
}

/// Whether a JSX expression container holds comments alone, `{/* */}`, which renders nothing:
/// the comment of JSX children.
fn is_jsx_comment(lang: &LangSpec, node: Node<'_>) -> bool {
    let mut cursor = node.walk();
    matches!(lang.id, "tsx" | "javascript")
        && node.kind() == "jsx_expression"
        && node.named_child_count() > 0
        && node
            .named_children(&mut cursor)
            .all(|n| (lang.skip_kind)(n.kind()))
}

/// Whether an MDX block is a paragraph of `{/* */}` comments alone, which renders nothing, as
/// an HTML comment block in Markdown.
fn is_mdx_comment(source: &str, node: Node<'_>) -> bool {
    let text = &source[node.start_byte()..node.end_byte()];
    node.kind() == "paragraph"
        && text.trim_start().starts_with("{/*")
        && strip_mdx_comments(text).trim().is_empty()
}

/// MDX prose with each `{/* */}` comment outside inline code read as a space, as a comment in
/// code is. One that does not close is kept, since the MDX compiler fails it.
fn strip_mdx_comments(text: &str) -> String {
    let masked = crate::parse::mask_inline_code(text);
    let mut out = String::with_capacity(text.len());
    let (mut kept, mut at) = (0, 0);
    while let Some(rel) = masked[at..].find("{/*") {
        let open = at + rel;
        at = open + 1;
        let Some(body) = masked[open + 3..].find("*/").map(|rel| open + 3 + rel + 2) else {
            break;
        };
        let rest = &masked[body..];
        let gap = rest.len() - rest.trim_start().len();
        if !rest[gap..].starts_with('}') {
            continue;
        }
        out.push_str(&text[kept..open]);
        out.push(' ');
        kept = body + gap + 1;
        at = kept;
    }
    out.push_str(&text[kept..]);
    out
}

/// Markdown prose with each HTML comment read as a space: only one that closes, and that no
/// backslash escapes, since CommonMark renders any other as text.
fn strip_html_comments(text: &str) -> String {
    // § k6rfj5k37.a@qwc8v
    let mut out = String::with_capacity(text.len());
    let (mut kept, mut at) = (0, 0);
    while let Some(rel) = text[at..].find("<!--") {
        let open = at + rel;
        at = open + 1;
        if escaped(text, open) {
            continue;
        }
        let body = &text[open + 4..];
        let close = if body.starts_with('>') {
            Some(1)
        } else if body.starts_with("->") {
            Some(2)
        } else {
            body.find("-->").map(|rel| rel + 3)
        };
        let Some(close) = close else {
            break;
        };
        out.push_str(&text[kept..open]);
        out.push(' ');
        kept = open + 4 + close;
        at = kept;
    }
    out.push_str(&text[kept..]);
    out
}

/// Whether whitespace at this byte is data. An interpolation can put code inside a
/// template, and another string can occur inside that code, so the nearest effect wins.
pub fn literal_whitespace(lang: &LangSpec, source: &str, tree: &Tree, at: usize) -> bool {
    let node = tree.root_node().descendant_for_byte_range(at, at + 1);
    std::iter::successors(node, |n| n.parent())
        .find_map(|n| literal_effect(lang, source, n))
        .unwrap_or(false)
}

/// Whether entering `node` opens a literal, where every byte is written as it stands, or
/// closes one, for code inside a literal. `None` keeps the state of the parent.
fn literal_effect(lang: &LangSpec, source: &str, node: Node<'_>) -> Option<bool> {
    let kind = node.kind();
    let opens = match lang.id {
        "rust" => matches!(
            kind,
            "string_literal" | "raw_string_literal" | "char_literal"
        ),
        "python" => matches!(kind, "string_content" | "format_specifier"),
        "kcl" => matches!(kind, "string_content" | "raw_string_content"),
        "javascript" | "typescript" | "tsx" => {
            matches!(kind, "string" | "template_string" | "regex")
        }
        "css" => kind == "string_value",
        "html" => {
            matches!(
                kind,
                "quoted_attribute_value" | "attribute_value" | "raw_text"
            ) || (kind == "element" && keeps_whitespace(source, node))
        }
        "hcl" => matches!(
            kind,
            "quoted_template" | "heredoc_template" | "template_literal"
        ),
        "yaml" => matches!(
            kind,
            "double_quote_scalar" | "single_quote_scalar" | "block_scalar"
        ),
        "cedar" | "prisma" | "jsonc" | "toml" | "lua" => kind == "string",
        // The keyword of the `string` type is a token of the same kind.
        "protobuf" => kind == "string" && node.is_named(),
        "wit" => kind == "string_literal",
        "sql" => matches!(kind, "string" | "quoted_name" | "dollar_string" | "hint"),
        // § one k6rfj5k37.i@d46nd
        "ini" => kind == "setting_value",
        "dockerfile" => matches!(
            kind,
            "double_quoted_string"
                | "single_quoted_string"
                | "json_string"
                | "shell_command"
                | "heredoc_block"
        ),
        "bash" => matches!(
            kind,
            "string"
                | "raw_string"
                | "ansi_c_string"
                | "translated_string"
                | "expansion"
                | "heredoc_redirect"
                | "heredoc_body"
        ),
        "markdown" => matches!(kind, "code_fence_content" | "indented_code_block"),
        _ => false,
    };
    if opens {
        return Some(true);
    }
    let code = match lang.id {
        // `f"{x = }"` writes the expression as it stands, whitespace included.
        "python" if kind == "interpolation" => return Some(self_documenting(node)),
        "python" => kind == "format_expression",
        "kcl" => kind == "interpolation",
        "javascript" | "typescript" | "tsx" => kind == "template_substitution",
        "hcl" => matches!(kind, "template_interpolation" | "template_directive"),
        "bash" => matches!(
            kind,
            "command_substitution" | "process_substitution" | "arithmetic_expansion"
        ),
        "html" => matches!(kind, "start_tag" | "end_tag"),
        _ => false,
    };
    code.then_some(false)
}

/// A Python interpolation that ends its expression with `=`, `f"{x=}"`.
fn self_documenting(node: Node<'_>) -> bool {
    // § k6rfj5k37@5h6yz
    let mut cursor = node.walk();
    let found = node
        .children(&mut cursor)
        .any(|c| c.kind() == "=" && !c.is_named());
    found
}

/// The text between the quotes of a JavaScript or Python string with no interpolation, an
/// escaped quote read as the quote, so `'it\'s'` and `"it's"` are one value. A raw Python
/// string keeps its backslashes.
fn plain_string(lang: &LangSpec, source: &str, node: Node<'_>) -> Option<String> {
    // § k6rfj5k37.a@6374f
    if node.kind() != "string" {
        return None;
    }
    let mut cursor = node.walk();
    let children: Vec<_> = node.children(&mut cursor).collect();
    let (first, last) = (children.first()?, children.last()?);
    let body = match lang.id {
        "javascript" | "typescript" | "tsx" => {
            if !matches!(first.kind(), "\"" | "'") || children.len() < 2 {
                return None;
            }
            &source[first.end_byte()..last.start_byte()]
        }
        "python" => {
            let prefix = first.utf8_text(source.as_bytes()).ok()?;
            let raw = prefix.contains(['r', 'R']);
            let interpolated = children.iter().any(|c| {
                let mut cursor = c.walk();
                let found = c.children(&mut cursor).any(|g| g.kind() == "interpolation");
                c.kind() == "interpolation" || found
            });
            if raw || interpolated || first.kind() != "string_start" || last.kind() != "string_end"
            {
                return None;
            }
            let quotes = prefix.trim_start_matches(|c: char| c.is_ascii_alphabetic());
            let prefix = prefix[..prefix.len() - quotes.len()].to_ascii_lowercase();
            let body = &source[first.end_byte()..last.start_byte()];
            return Some(format!(
                "{}:{}",
                prefix.replace('u', ""),
                unescape_quotes(&lf(body))
            ));
        }
        _ => return None,
    };
    Some(unescape_quotes(&lf(body)))
}

/// The one string Python reads an implicit concatenation of plain strings as, `"a " "b"` being
/// `"a b"`, when every part has the same prefix and no backslash: an escape cut at a part's
/// end, `"\1" "2"`, reads otherwise than joined, `"\12"`.
fn joined_string(lang: &LangSpec, source: &str, node: Node<'_>) -> Option<String> {
    // § k6rfj5k37.a@qhanp
    if lang.id != "python" || node.kind() != "concatenated_string" {
        return None;
    }
    let mut cursor = node.walk();
    let mut prefix = None;
    let mut joined = String::new();
    for part in node.named_children(&mut cursor) {
        if (lang.skip_kind)(part.kind()) {
            continue;
        }
        let value = plain_string(lang, source, part)?;
        let (head, body) = value.split_once(':')?;
        if body.contains('\\') || prefix.get_or_insert(head.to_string()) != head {
            return None;
        }
        joined.push_str(body);
    }
    Some(format!("{}:{joined}", prefix?))
}

/// `body` with each backslash before a quote dropped, every other escape kept as written.
fn unescape_quotes(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some(q @ ('\'' | '"')) => out.push(q),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// The plain scalars YAML 1.1 reads as a boolean or a null though they open with a letter.
const YAML_1_1_WORDS: &[&str] = &["y", "yes", "n", "no", "true", "false", "on", "off", "null"];

/// What a YAML scalar writes when its spelling is formatting, or `None` to keep its bytes. A
/// plain scalar that every YAML version reads as a string, and a quoted one with no escape and
/// no line break, write their value: `"web"`, `'web'` and `web` are one string. Any other plain
/// scalar keeps its type apart, its lines folded as YAML folds them. A block scalar with no
/// indentation indicator writes its lines without the indentation they share.
fn yaml_scalar(lang: &LangSpec, source: &str, node: Node<'_>) -> Option<String> {
    // § k6rfj5k37.a@319p5
    let text = lf(node.utf8_text(source.as_bytes()).ok()?);
    let quoted = || {
        // What an action renders may hold an escape, which only double quotes read.
        text.get(1..text.len().checked_sub(1)?)
            .filter(|body| !body.contains('\n') && !(lang.template && body.contains("{{")))
    };
    match node.kind() {
        "plain_scalar" => {
            let value = folded(&text);
            // A template action may render any text, so a scalar that holds one keeps its type.
            let string = node
                .named_child(0)
                .is_some_and(|c| c.kind() == "string_scalar")
                && value.starts_with(|c: char| c.is_ascii_alphabetic())
                && !value.contains("{{")
                && !YAML_1_1_WORDS.contains(&value.to_ascii_lowercase().as_str());
            let kind = if string { "string" } else { "plain" };
            Some(format!("{kind}:{value:?}"))
        }
        "single_quote_scalar" => Some(format!("string:{:?}", quoted()?.replace("''", "'"))),
        "double_quote_scalar" => {
            let body = quoted().filter(|body| !body.contains('\\'))?;
            Some(format!("string:{body:?}"))
        }
        "block_scalar" => block_scalar(source, node, &text),
        _ => None,
    }
}

/// A plain YAML scalar as YAML folds it: each line trimmed, a line break between two lines read
/// as a space, and each empty line as a line break.
fn folded(text: &str) -> String {
    let mut out = String::new();
    let mut breaks = 0;
    for (i, line) in text
        .split('\n')
        .map(|l| l.trim_matches([' ', '\t']))
        .enumerate()
    {
        if i > 0 && line.is_empty() {
            breaks += 1;
            continue;
        }
        if i > 0 {
            out.push_str(if breaks == 0 { " " } else { "" });
            out.push_str(&"\n".repeat(breaks));
        }
        breaks = 0;
        out.push_str(line);
    }
    out
}

/// A YAML block scalar as its header and its lines without the indentation of its first line
/// that is not blank, and under `+`, which keeps them, the count of the line breaks after it.
/// `None` under an indentation indicator, which reads the indentation of the node around it.
fn block_scalar(source: &str, node: Node<'_>, text: &str) -> Option<String> {
    let header = node.child(0)?.utf8_text(source.as_bytes()).ok()?;
    if header.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    let (_, body) = text.split_once('\n')?;
    let lines: Vec<&str> = body.split('\n').collect();
    let indent = lines
        .iter()
        .find(|line| !line.trim().is_empty())
        .map_or(0, |line| line.len() - line.trim_start_matches(' ').len());
    let mut value = Vec::new();
    for line in lines {
        match line.get(indent..) {
            Some(rest) if line[..indent].bytes().all(|b| b == b' ') => value.push(rest),
            _ if line.trim().is_empty() => value.push(""),
            _ => return None,
        }
    }
    let kept = match header.contains('+') {
        true => source[node.end_byte()..]
            .chars()
            .take_while(|c| c.is_whitespace())
            .filter(|&c| c == '\n')
            .count(),
        false => 0,
    };
    Some(format!(
        "block_scalar:{header}:{:?}:{kept}",
        value.join("\n")
    ))
}

fn html_tag<'a>(source: &'a str, element: Node<'_>) -> &'a str {
    element
        .named_child(0)
        .filter(|t| t.kind() == "start_tag")
        .and_then(|t| t.named_child(0))
        .and_then(|n| n.utf8_text(source.as_bytes()).ok())
        .unwrap_or("")
}

/// The whole value of each textarea is data, even where the grammar sees a comment.
pub fn textarea_ranges(source: &str, tree: &Tree) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        if node.kind() == "element" && html_tag(source, node).eq_ignore_ascii_case("textarea") {
            let start = node
                .named_child(0)
                .expect("textarea opening tag")
                .end_byte();
            let end = node
                .named_children(&mut node.walk())
                .last()
                .filter(|tag| tag.kind() == "end_tag")
                .map_or(node.end_byte(), |tag| tag.start_byte());
            ranges.push((start, end));
        } else {
            stack.extend(node.named_children(&mut node.walk()));
        }
    }
    ranges
}

/// An HTML element whose text keeps its whitespace as written.
fn keeps_whitespace(source: &str, element: Node<'_>) -> bool {
    let tag = html_tag(source, element);
    KEEPS_TEXT.iter().any(|t| t.eq_ignore_ascii_case(tag))
}

/// A quote that opens or closes a string whose value does not depend on which quote it is.
fn is_string_quote(lang: &LangSpec, node: Node<'_>) -> bool {
    // Finding a parent walks down from the root, so it is asked only of a quote.
    let parent = || node.parent().map(|p| p.kind());
    if lang.id == "markdown" {
        // The delimiters of a link title, `"`, `'` or `( )`, render nothing.
        return matches!(node.kind(), "\"" | "'" | "(" | ")") && parent() == Some("link_title");
    }
    let quote = matches!(node.kind(), "\"" | "'") && !node.is_named();
    quote
        && match lang.id {
            "javascript" | "typescript" | "tsx" => parent() == Some("string"),
            "css" => parent() == Some("string_value"),
            "html" => parent() == Some("quoted_attribute_value"),
            _ => false,
        }
}

/// What a markdown node renders when its spelling is formatting: a table delimiter cell is its
/// alignment, however many dashes it holds, and the number of an ordered list item after the
/// first is nothing, since only the first number renders, as the list's start. A bullet `*`,
/// `-` or `+` is one bullet, and the delimiter `.` or `)` of an ordered item is formatting: a
/// list that changes its marker in one item only is two lists, which the tree reads apart.
fn markdown_form(source: &str, node: Node<'_>) -> Option<String> {
    // § k6rfj5k37.a@kf1w2
    let kind = node.kind();
    match kind {
        "list_marker_star" | "list_marker_minus" | "list_marker_plus" => {
            Some("list_marker_bullet".to_string())
        }
        "pipe_table_delimiter_cell" => {
            let mut cursor = node.walk();
            let kinds: Vec<_> = node.children(&mut cursor).map(|c| c.kind()).collect();
            let left = kinds.contains(&"pipe_table_align_left");
            let right = kinds.contains(&"pipe_table_align_right");
            Some(format!("{kind}:{left}:{right}"))
        }
        "list_marker_dot" | "list_marker_parenthesis" => {
            let item = node.parent().filter(|p| p.kind() == "list_item")?;
            let first = item
                .prev_named_sibling()
                .is_none_or(|s| s.kind() != "list_item");
            let text = node.utf8_text(source.as_bytes()).ok()?.trim();
            let digits = text.trim_end_matches(['.', ')']);
            if first {
                let start: u64 = digits.parse().ok()?;
                Some(format!("list_marker_ordered:{start}"))
            } else {
                Some("list_marker_ordered".to_string())
            }
        }
        _ => None,
    }
}

/// The text of a Markdown node with the `>` or indentation that continues a quote or a list
/// item on each of its lines read as a space, so prose wrapped inside a quote reads as wrapped
/// prose.
fn without_continuations(source: &str, node: Node<'_>) -> String {
    // § k6rfj5k37.a@h9zzq
    let mut out = String::new();
    let mut at = node.start_byte();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "block_continuation" {
            out.push_str(&source[at..child.start_byte()]);
            out.push(' ');
            at = child.end_byte();
        }
    }
    out.push_str(&source[at..node.end_byte()]);
    out
}

/// The level and the text of a Markdown heading, which render the same whether it is written
/// ATX, `## Title`, or setext, `Title` above a line of `-`.
fn heading_parts(node: Node<'_>) -> Option<(u32, Option<Node<'_>>)> {
    // § k6rfj5k37.a@ebpda
    if !matches!(node.kind(), "atx_heading" | "setext_heading") {
        return None;
    }
    let mut cursor = node.walk();
    let parts: Vec<Node<'_>> = node.named_children(&mut cursor).collect();
    let level = parts.iter().find_map(|m| {
        let kind = m.kind();
        kind.strip_prefix("atx_h")
            .or_else(|| kind.strip_prefix("setext_h"))
            .and_then(|rest| rest.chars().next()?.to_digit(10))
    })?;
    let inline = parts.iter().find_map(|p| match p.kind() {
        "inline" => Some(*p),
        "paragraph" => {
            let mut cursor = p.walk();
            let found = p.named_children(&mut cursor).find(|c| c.kind() == "inline");
            found
        }
        _ => None,
    });
    Some((level, inline))
}

/// The text of an ATX heading without its closing sequence, a run of `#` after a space or
/// tab, or alone, with only spaces or tabs after it: it renders nothing.
fn without_closing_sequence(text: &str) -> &str {
    let trimmed = text.trim_end_matches([' ', '\t']);
    let body = trimmed.trim_end_matches('#');
    if body.len() == trimmed.len() {
        return text;
    }
    if body.is_empty() {
        return body;
    }
    match body.strip_suffix([' ', '\t']) {
        Some(_) => body.trim_end_matches([' ', '\t']),
        None => text,
    }
}

/// A JavaScript or Python decimal fraction as one spelling of its value: `.5`, `0.50` and
/// `0.5` are one number, as are `5.` and `5.0`. An integer keeps its form, which Python reads
/// as another type than a float.
fn decimal(lang: &LangSpec, text: &str) -> String {
    // § k6rfj5k37.a@wgcvc
    if !matches!(lang.id, "javascript" | "typescript" | "tsx" | "python") {
        return text.to_string();
    }
    let (mantissa, exponent) = match text.find('e') {
        Some(at) => text.split_at(at),
        None => (text, ""),
    };
    let Some((whole, fraction)) = mantissa.split_once('.') else {
        return text.to_string();
    };
    if !whole
        .bytes()
        .chain(fraction.bytes())
        .all(|b| b.is_ascii_digit())
    {
        return text.to_string();
    }
    let whole = if whole.is_empty() { "0" } else { whole };
    let fraction = fraction.trim_end_matches('0');
    let fraction = if fraction.is_empty() { "0" } else { fraction };
    format!("{whole}.{fraction}{exponent}")
}

/// A numeric literal, whose letters, a radix prefix, hex digits, an exponent or a suffix,
/// read the same in either case.
fn is_number_kind(lang: &LangSpec, kind: &str) -> bool {
    match lang.id {
        "rust" => matches!(kind, "integer_literal" | "float_literal"),
        "python" => matches!(kind, "integer" | "float"),
        "javascript" | "typescript" | "tsx" => kind == "number",
        _ => false,
    }
}

/// JSX text as JSX reads it: each line trimmed where it meets a line break, a tab read as a
/// space, lines that hold only whitespace dropped, and the rest joined by one space.
fn jsx_text(text: &str) -> String {
    let lines: Vec<&str> = text
        .split(['\n'])
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect();
    let last = lines.len() - 1;
    let mut kept = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let mut line = line.replace('\t', " ");
        if i > 0 {
            line = line.trim_start_matches(' ').to_string();
        }
        if i < last {
            line = line.trim_end_matches(' ').to_string();
        }
        if !line.is_empty() {
            kept.push(line);
        }
    }
    format!("{:?}", kept.join(" "))
}

/// A token the shape drops because the program reads the same without it: a Python backslash
/// continuation, and the `;` that ends a JavaScript or TypeScript statement, which automatic
/// semicolon insertion writes when it is absent, or that stands alone in a class body. The
/// `!` of a TypeScript non-null assertion and the `const` of `as const` do nothing at run time.
fn is_formatting(lang: &LangSpec, node: Node<'_>) -> bool {
    // § k6rfj5k37.a@j0y7j
    let kind = node.kind();
    match lang.id {
        // Python 3.9 reads `with (a as x, b as y):` as `with a as x, b as y:`.
        "python" => {
            kind == "line_continuation"
                || (matches!(kind, "(" | ")")
                    && node.parent().is_some_and(|p| p.kind() == "with_clause"))
        }
        // The comma after the last arm, or after an arm whose value is a block, is optional.
        "rust" if kind == "," => node.parent().is_some_and(|p| p.kind() == "match_arm"),
        "javascript" | "typescript" | "tsx" if !node.is_named() => {
            let Some(parent) = node.parent() else {
                return false;
            };
            match (kind, parent.kind()) {
                (";", "empty_statement") => false,
                (";", "class_body") => true,
                (";", _) => next_token(lang, node).is_none(),
                ("!", "non_null_expression") => true,
                ("const", "as_expression") => true,
                _ => false,
            }
        }
        _ => false,
    }
}

/// The next sibling of `node` that is not a comment.
fn next_token<'a>(lang: &LangSpec, node: Node<'a>) -> Option<Node<'a>> {
    let mut next = node.next_sibling();
    while let Some(n) = next.filter(|n| (lang.skip_kind)(n.kind())) {
        next = n.next_sibling();
    }
    next
}

/// The one child a node stands for when the node only groups it: Python parentheses around
/// one expression, which the Python AST does not keep, a TypeScript non-null assertion, and
/// the parentheses of an arrow function's one plain parameter, `(a) => a` being `a => a`.
fn transparent_child<'a>(lang: &LangSpec, node: Node<'a>) -> Option<Node<'a>> {
    // § k6rfj5k37.a@n62zm
    let named = || {
        let mut cursor = node.walk();
        node.named_children(&mut cursor)
            .filter(|c| !(lang.skip_kind)(c.kind()))
            .collect::<Vec<_>>()
    };
    let only = || match named().as_slice() {
        [one] => Some(*one),
        _ => None,
    };
    match (lang.id, node.kind()) {
        ("rust", "block")
            if node
                .parent()
                .is_some_and(|p| p.kind() == "closure_expression") =>
        {
            tail_only(node)
        }
        // rustfmt wraps a long arm in a block, `X => { f() }`, and it reads as `X => f()`.
        ("rust", "block") if node.parent().is_some_and(|p| p.kind() == "match_arm") => {
            tail_only(node)
        }
        ("rust", "parenthesized_expression") => {
            let inner = only()?;
            rust_redundant_parentheses(node).then_some(inner)
        }
        ("python", "parenthesized_expression") => only(),
        ("javascript" | "typescript" | "tsx", "parenthesized_expression") => {
            let inner = only()?;
            redundant_parentheses(node, inner).then_some(inner)
        }
        ("javascript" | "typescript" | "tsx", "statement_block") => one_statement_body(node),
        ("typescript" | "tsx", "non_null_expression") => only(),
        ("javascript" | "typescript" | "tsx", "formal_parameters")
            if node.parent().is_some_and(|p| p.kind() == "arrow_function") =>
        {
            let param = only()?;
            match param.kind() {
                "identifier" => Some(param),
                "required_parameter" => {
                    let mut cursor = param.walk();
                    let parts: Vec<_> = param.children(&mut cursor).collect();
                    match parts.as_slice() {
                        [name] | [name, _]
                            if name.kind() == "identifier"
                                && parts.get(1).is_none_or(|t| t.kind() == "type_annotation") =>
                        {
                            Some(*name)
                        }
                        _ => None,
                    }
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Whether JavaScript parentheses around `inner` only restate what the grammar reads without
/// them, by a closed list of positions, every other pair being kept: around JSX, as Prettier
/// writes a multi-line element; inside another pair; around an operand of a binary operator
/// that binds tighter, or as tightly on the left, as in `(a && b) || c`; around a primary
/// expression, a name, a literal, a member, an index or a call; and around any other
/// expression where the grammar takes a whole expression between delimiters of its own: an
/// argument, an element, a value of a declarator, pair or assignment, a branch of a ternary,
/// an index, a spread, a template substitution, a `return` and an arrow body that does not
/// open with `{`. Kept everywhere: a sequence, `(a, b)`, an expression holding `in`, which a
/// `for` head reads otherwise, a statement of its own, where `("use strict")` is no directive
/// and `({})` is no block, and the object of a member, call, `new` or template, where they end
/// an optional chain, `(a?.b).c`.
fn redundant_parentheses(parens: Node<'_>, inner: Node<'_>) -> bool {
    // § k6rfj5k37.a@7e90n
    if inner.kind().starts_with("jsx_") {
        return true;
    }
    // The walk drops a `!`, so the pair stands where its non-null assertion does.
    let mut outer = parens;
    let parent = loop {
        match outer.parent() {
            Some(p) if p.kind() == "non_null_expression" => outer = p,
            Some(p) => break p,
            None => return false,
        }
    };
    if parent.kind() == "parenthesized_expression" {
        return true;
    }
    let holds = |field: &str| {
        parent
            .child_by_field_name(field)
            .is_some_and(|n| n.id() == outer.id())
    };
    let ends_chain = match parent.kind() {
        "member_expression" | "subscript_expression" => holds("object"),
        "call_expression" => holds("function"),
        "new_expression" => holds("constructor"),
        _ => false,
    };
    let opens_body =
        parent.kind() == "arrow_function" && holds("body") && first_token(inner).kind() == "{";
    if ends_chain
        || opens_body
        || parent.kind() == "expression_statement"
        || inner.kind() == "sequence_expression"
        || holds_in_operator(inner)
    {
        return false;
    }
    if parent.kind() != "binary_expression" || inner.kind() != "binary_expression" {
        return matches!(
            inner.kind(),
            "identifier"
                | "this"
                | "super"
                | "number"
                | "string"
                | "template_string"
                | "regex"
                | "true"
                | "false"
                | "null"
                | "undefined"
                | "array"
                | "member_expression"
                | "subscript_expression"
                | "call_expression"
        ) || match parent.kind() {
            "arguments"
            | "array"
            | "template_substitution"
            | "spread_element"
            | "return_statement" => true,
            "variable_declarator" | "pair" => holds("value"),
            "assignment_expression" | "augmented_assignment_expression" => holds("right"),
            "ternary_expression" => holds("consequence") || holds("alternative"),
            "subscript_expression" => holds("index"),
            "arrow_function" => holds("body"),
            _ => false,
        };
    }
    let rank = |n: Node<'_>| {
        let op = n.child_by_field_name("operator")?;
        Some(match op.kind() {
            "||" | "??" => 1,
            "&&" => 2,
            "|" => 3,
            "^" => 4,
            "&" => 5,
            "==" | "!=" | "===" | "!==" => 6,
            "<" | ">" | "<=" | ">=" | "instanceof" | "in" => 7,
            "<<" | ">>" | ">>>" => 8,
            "+" | "-" => 9,
            "*" | "/" | "%" => 10,
            "**" => 11,
            _ => return None,
        })
    };
    let (Some(inner_rank), Some(outer_rank)) = (rank(inner), rank(parent)) else {
        return false;
    };
    // `??` beside `||` or `&&` needs its parentheses: without them it does not parse.
    let mixes_nullish = |n: Node<'_>| {
        n.child_by_field_name("operator")
            .is_some_and(|op| op.kind() == "??")
    };
    if mixes_nullish(inner) != mixes_nullish(parent) && (inner_rank <= 2 || outer_rank <= 2) {
        return false;
    }
    inner_rank > outer_rank || (inner_rank == outer_rank && holds("left") && outer_rank != 11)
}

/// Whether a binary `in` stands anywhere in `node`.
fn holds_in_operator(node: Node<'_>) -> bool {
    let mut stack = vec![node];
    while let Some(n) = stack.pop() {
        if n.kind() == "binary_expression"
            && n.child_by_field_name("operator")
                .is_some_and(|op| op.kind() == "in")
        {
            return true;
        }
        let mut cursor = n.walk();
        stack.extend(n.children(&mut cursor));
    }
    false
}

/// The first token of `node`, its leftmost leaf.
fn first_token(node: Node<'_>) -> Node<'_> {
    let mut at = node;
    while let Some(child) = at.child(0) {
        at = child;
    }
    at
}

/// Whether Rust parentheses stand where an expression is a value of its own, so the tree
/// without them differs whenever the program does: not the receiver of a field, a method, a
/// call, an index or `?`, where `(a.f)()` calls a field and `a.f()` a method.
fn rust_redundant_parentheses(parens: Node<'_>) -> bool {
    // § k6rfj5k37.a@eyp7a
    parens.parent().is_some_and(|p| {
        matches!(
            p.kind(),
            "let_declaration"
                | "return_expression"
                | "break_expression"
                | "arguments"
                | "if_expression"
                | "while_expression"
                | "match_expression"
                | "match_arm"
                | "assignment_expression"
                | "compound_assignment_expr"
                | "array_expression"
                | "field_initializer"
                | "unary_expression"
                | "reference_expression"
                | "binary_expression"
                | "parenthesized_expression"
                | "closure_expression"
        )
    })
}

/// The one statement a JavaScript block of an `if`, `else`, loop or `do` holds, when it holds
/// nothing else and declares nothing: `if (a) { f(); }` is `if (a) f();`. A block that
/// declares keeps its braces, since they scope the name, and a dangling `else` still reads
/// apart, since the tree nests it otherwise.
fn one_statement_body(block: Node<'_>) -> Option<Node<'_>> {
    // § k6rfj5k37.a@dzkdd
    let parent = block.parent()?;
    let body = match parent.kind() {
        "if_statement" => parent
            .child_by_field_name("consequence")
            .is_some_and(|n| n.id() == block.id()),
        "else_clause" | "do_statement" => true,
        "for_statement" | "for_in_statement" | "while_statement" => parent
            .child_by_field_name("body")
            .is_some_and(|n| n.id() == block.id()),
        _ => false,
    };
    if !body {
        return None;
    }
    let mut cursor = block.walk();
    let parts: Vec<_> = block
        .children(&mut cursor)
        .filter(|c| c.kind() != "comment")
        .collect();
    match parts.as_slice() {
        [open, one, close]
            if open.kind() == "{"
                && close.kind() == "}"
                && matches!(
                    one.kind(),
                    "expression_statement"
                        | "return_statement"
                        | "throw_statement"
                        | "break_statement"
                        | "continue_statement"
                        | "if_statement"
                        | "for_statement"
                        | "for_in_statement"
                        | "while_statement"
                        | "do_statement"
                ) =>
        {
            Some(*one)
        }
        _ => None,
    }
}

/// The expression a Rust closure's block body holds when it holds nothing else: no statement,
/// no item, no attribute and no label, so `|p| { expr }` is `|p| expr`. The grammar reads a
/// tail `match` or other block-like expression as a statement, and `{ return e; }` leaves the
/// block before its value counts, so both are their expression too.
fn tail_only(block: Node<'_>) -> Option<Node<'_>> {
    let mut cursor = block.walk();
    let parts: Vec<_> = block
        .children(&mut cursor)
        .filter(|c| !matches!(c.kind(), "line_comment" | "block_comment"))
        .collect();
    match parts.as_slice() {
        [open, tail, close]
            if open.kind() == "{"
                && close.kind() == "}"
                && tail.is_named()
                && !tail.kind().ends_with("_item")
                && !matches!(
                    tail.kind(),
                    "expression_statement"
                        | "let_declaration"
                        | "empty_statement"
                        | "label"
                        | "attribute_item"
                        | "inner_attribute_item"
                ) =>
        {
            Some(*tail)
        }
        [open, tail, close]
            if open.kind() == "{"
                && close.kind() == "}"
                && tail.kind() == "expression_statement" =>
        {
            let mut cursor = tail.walk();
            let inner: Vec<_> = tail
                .children(&mut cursor)
                .filter(|c| !matches!(c.kind(), "line_comment" | "block_comment"))
                .collect();
            let leaves = |n: &Node<'_>| {
                matches!(
                    n.kind(),
                    "return_expression" | "break_expression" | "continue_expression"
                )
            };
            let block_like = |n: &Node<'_>| {
                matches!(
                    n.kind(),
                    "match_expression"
                        | "if_expression"
                        | "loop_expression"
                        | "while_expression"
                        | "for_expression"
                        | "block"
                        | "unsafe_block"
                        | "async_block"
                        | "const_block"
                )
            };
            match inner.as_slice() {
                [expr] if leaves(expr) || block_like(expr) => Some(*expr),
                [expr, semi] if semi.kind() == ";" && leaves(expr) => Some(*expr),
                _ => None,
            }
        }
        _ => None,
    }
}

fn walk_children<'a>(walk: &mut Walk<'a>, node: Node<'a>) {
    // § k6rfj5k37.b@fj74w
    let mut cursor = node.walk();
    if !cursor.goto_first_child() {
        return;
    }
    let mut children: Vec<Step<'a>> = Vec::new();
    loop {
        children.push((cursor.node(), cursor.field_name()));
        if !cursor.goto_next_sibling() {
            break;
        }
    }
    let mut at = node.start_byte();
    for (i, &(child, child_field)) in children.iter().enumerate() {
        gap(walk, at, child.start_byte());
        at = at.max(child.end_byte());
        if is_trailing_separator(walk.lang, walk.source, node, &children[..i], &children[i..]) {
            continue;
        }
        walk_node(walk, child, child_field);
    }
    gap(walk, at, node.end_byte());
}

/// The bytes between two children of a node, which no leaf holds: a number before its unit,
/// a format specifier, the text of a code block or a string around its escapes. Outside a
/// literal, whitespace there is formatting.
fn gap(walk: &mut Walk<'_>, from: usize, to: usize) {
    // § k6rfj5k37.a@y5g0e
    let (from, to) = (from.max(walk.start), to.min(walk.end));
    if from >= to {
        return;
    }
    let mut kept = String::new();
    let mut pieces = Vec::new();
    let mut at = from;
    let mut punch: Vec<_> = walk
        .punch
        .iter()
        .copied()
        .filter(|(s, e)| *s < to && *e > from)
        .collect();
    let shape = matches!(walk.mode, WalkMode::Shape | WalkMode::Callee);
    if shape && erases_types(walk.lang) {
        punch.extend(typed_tag_args(walk.lang, walk.source, from, to));
    }
    punch.sort();
    for &(s, e) in &punch {
        if s > at {
            kept.push_str(&walk.source[at..s]);
            pieces.push((at, s));
        }
        at = at.max(e);
    }
    if at < to {
        kept.push_str(&walk.source[at..to]);
        pieces.push((at, to));
    }
    // A grammar may cut a CRLF line break between its two bytes.
    if kept.ends_with('\r') && walk.source.as_bytes().get(to) == Some(&b'\n') {
        kept.pop();
    }
    // The line break that ends a Markdown file renders nothing, inside a code block too.
    if walk.lang.id == "markdown" && to == walk.source.len() && kept.ends_with('\n') {
        kept.pop();
        if kept.ends_with('\r') {
            kept.pop();
        }
    }
    if kept.is_empty() {
        return;
    }
    if walk.literal {
        walk.out.push(format!("gap:{:?}", lf(&kept)));
        pieces.into_iter().for_each(|piece| walk.reads(piece));
        return;
    }
    // A JSONC gap outside a string holds only whitespace and the trailing commas `untrail`
    // blanked, which are formatting.
    if walk.lang.id == "jsonc" {
        return;
    }
    let joined = if walk.lang.id == "bash" {
        // A backslash before a line break joins two lines and is not a byte of the command.
        kept.replace("\\\r\n", "").replace("\\\n", "")
    } else {
        kept.clone()
    };
    let collapsed = collapse(&joined);
    if !collapsed.is_empty() {
        walk.out.push(format!("gap:{collapsed}"));
        pieces.into_iter().for_each(|piece| walk.reads(piece));
    } else if joined.is_empty() {
        walk.out.push("gap:".to_string());
    }
}

/// A `,` with only a closing delimiter (or nothing) after it, and an element before it, is
/// formatting: a formatter adds it when it wraps a list. `(a,)` against `(a)` still differs by
/// node kind. A comma after an opening delimiter or another comma is a JavaScript elision, a
/// hole in an array. The lone comma of a Python subscript makes its key a tuple, as does the
/// one of a nested Rust token tree `( .. )`, where the grammar sees tokens only. `before` is
/// the siblings before `node`, `rest` is `node` and the siblings after it.
fn is_trailing_separator(
    lang: &LangSpec,
    source: &str,
    parent: Node<'_>,
    before: &[Step<'_>],
    rest: &[Step<'_>],
) -> bool {
    // § k6rfj5k37.a@jtp8p
    let node = rest[0].0;
    let lua_field = lang.id == "lua" && node.kind() == ";" && parent.kind() == "table_constructor";
    if node.is_named() || !(node.kind() == "," || lua_field) {
        return false;
    }
    let token = |n: &&Step<'_>| !(lang.skip_kind)(n.0.kind());
    let after_element = before
        .iter()
        .rev()
        .find(token)
        .is_some_and(|(n, _)| n.is_named());
    let next = rest[1..].iter().find(token);
    let trailing = next.is_none_or(|(n, _)| matches!(n.kind(), ")" | "]" | "}" | ">"));
    trailing
        && after_element
        && !is_one_tuple(source, parent)
        && !is_one_key(lang, parent)
        && !in_user_macro(source, parent)
}

/// A token tree of a macro the standard library does not define: its own rules may read a
/// trailing comma, so it is a token there and not formatting.
fn in_user_macro(source: &str, node: Node<'_>) -> bool {
    // § k6rfj5k37.a@yf5s8
    const STD: &[&str] = &[
        "assert",
        "assert_eq",
        "assert_ne",
        "concat",
        "dbg",
        "debug_assert",
        "debug_assert_eq",
        "debug_assert_ne",
        "eprint",
        "eprintln",
        "format",
        "format_args",
        "matches",
        "panic",
        "print",
        "println",
        "todo",
        "unimplemented",
        "unreachable",
        "vec",
        "write",
        "writeln",
    ];
    if node.kind() != "token_tree" {
        return false;
    }
    let mut at = node.parent();
    while let Some(n) = at.filter(|n| n.kind() == "token_tree") {
        at = n.parent();
    }
    let Some(name) = at
        .filter(|n| n.kind() == "macro_invocation")
        .and_then(|n| n.child_by_field_name("macro"))
    else {
        return false;
    };
    let path = name.utf8_text(source.as_bytes()).unwrap_or_default();
    let (root, last) = match path.rsplit_once("::") {
        Some((root, last)) => (Some(root.trim_start_matches("::")), last),
        None => (None, path),
    };
    let std_root = root.is_none_or(|r| matches!(r, "std" | "core" | "alloc"));
    !(std_root && STD.contains(&last))
}

/// A Python subscript with one comma, `d[1,]`, whose key is the tuple `(1,)`.
fn is_one_key(lang: &LangSpec, parent: Node<'_>) -> bool {
    if lang.id != "python" || parent.kind() != "subscript" {
        return false;
    }
    let mut cursor = parent.walk();
    let commas = parent
        .children(&mut cursor)
        .filter(|c| c.kind() == ",")
        .count();
    commas == 1
}

/// The words Rust reserves, which a token tree spells as names: `match (x,)` reads a tuple.
const RUST_KEYWORDS: &[&str] = &[
    "as", "async", "await", "box", "break", "const", "continue", "crate", "do", "dyn", "else",
    "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "macro", "match",
    "mod", "move", "mut", "priv", "pub", "ref", "return", "self", "Self", "static", "struct",
    "super", "trait", "true", "try", "type", "typeof", "union", "unsafe", "unsized", "use",
    "virtual", "where", "while", "yield", "gen",
];

/// A nested Rust token tree `( x , )` with one comma. The token tree of the invocation
/// itself holds arguments, whose trailing comma is formatting, and so does one right after a
/// name that is no keyword, `f(x,)`, a call or a tuple struct.
fn is_one_tuple(source: &str, tree: Node<'_>) -> bool {
    if tree.kind() != "token_tree" || tree.parent().is_none_or(|p| p.kind() != "token_tree") {
        return false;
    }
    let called = tree.prev_sibling().is_some_and(|p| {
        p.kind() == "identifier"
            && !RUST_KEYWORDS.contains(&p.utf8_text(source.as_bytes()).unwrap_or_default())
    });
    if called {
        return false;
    }
    let mut cursor = tree.walk();
    let kinds: Vec<&str> = tree.children(&mut cursor).map(|c| c.kind()).collect();
    kinds.first() == Some(&"(") && kinds.iter().filter(|&&k| k == ",").count() == 1
}

/// The type syntax a TypeScript, JavaScript or TSX shape erases: every type. A Rust or Python
/// shape erases none, as `erases_types` says.
fn is_type_syntax(kind: &str) -> bool {
    // § k6rfj5k37.b@0zn65
    matches!(
        kind,
        "adding_type_annotation"
            | "array_type"
            | "conditional_type"
            | "constrained_type"
            | "constructor_type"
            | "default_type"
            | "existential_type"
            | "extends_type_clause"
            | "flow_maybe_type"
            | "function_type"
            | "generic_type"
            | "index_type_query"
            | "infer_type"
            | "intersection_type"
            | "literal_type"
            | "lookup_type"
            | "mapped_type_clause"
            | "member_type"
            | "nested_type_identifier"
            | "object_type"
            | "omitting_type_annotation"
            | "opting_type_annotation"
            | "optional_type"
            | "parenthesized_type"
            | "predefined_type"
            | "primary_type"
            | "readonly_type"
            | "rest_type"
            | "splat_type"
            | "template_literal_type"
            | "template_type"
            | "this_type"
            | "tuple_type"
            | "type"
            | "type_annotation"
            | "type_arguments"
            | "type_identifier"
            | "type_parameter"
            | "type_parameters"
            | "type_predicate"
            | "type_predicate_annotation"
            | "type_query"
            | "union_type"
    )
}

fn is_type_wrapper(kind: &str) -> bool {
    matches!(
        kind,
        "as_expression" | "satisfies_expression" | "type_assertion"
    )
}

/// The name of a TypeScript class, which the grammar reads as a type though it is a value: an
/// importer, a framework and `instanceof` read it at run time.
fn names_a_class(node: Node<'_>, field: Option<&str>) -> bool {
    node.kind() == "type_identifier"
        && field == Some("name")
        && node.parent().is_some_and(|p| is_class_kind(p.kind()))
}

fn is_class_kind(kind: &str) -> bool {
    matches!(
        kind,
        "class_declaration" | "class" | "abstract_class_declaration"
    )
}

fn is_type_field(field: Option<&str>) -> bool {
    field.is_some_and(|f| TYPE_FIELDS.contains(&f))
}

/// A Rust `cfg` or `cfg_attr` attribute: it decides whether the code it governs exists.
fn is_cfg_attribute(source: &str, node: Node<'_>) -> bool {
    if !matches!(node.kind(), "attribute_item" | "inner_attribute_item") {
        return false;
    }
    let path = node.named_child(0).and_then(|attr| attr.named_child(0));
    path.and_then(|p| p.utf8_text(source.as_bytes()).ok())
        .is_some_and(|name| matches!(name, "cfg" | "cfg_attr"))
}

/// Function kinds whose signature reaches a span in their body.
fn is_function_kind(lang: &LangSpec, kind: &str) -> bool {
    match lang.id {
        "rust" => matches!(kind, "function_item" | "closure_expression"),
        "python" => kind == "function_definition",
        "javascript" | "typescript" | "tsx" => matches!(
            kind,
            "function_declaration"
                | "generator_function_declaration"
                | "function_expression"
                | "function"
                | "generator_function"
                | "method_definition"
                | "arrow_function"
        ),
        "bash" => kind == "function_definition",
        "lua" => matches!(kind, "function_declaration" | "function_definition"),
        _ => false,
    }
}

/// Rust attributes that only document, lint, hint the optimiser or mark a test. Any other
/// attribute on a function, a macro attribute among them, may rewrite what it does.
const INERT_RUST_ATTRIBUTES: &[&str] = &[
    "doc",
    "allow",
    "warn",
    "deny",
    "forbid",
    "expect",
    "must_use",
    "inline",
    "cold",
    "deprecated",
    "test",
    "rustfmt",
    "clippy",
    "diagnostic",
];

fn is_behavioural_rust_attribute(source: &str, node: Node<'_>) -> bool {
    if !matches!(node.kind(), "attribute_item" | "inner_attribute_item")
        || is_cfg_attribute(source, node)
    {
        return false;
    }
    let path = node.named_child(0).and_then(|attr| attr.named_child(0));
    let name = path
        .and_then(|p| p.utf8_text(source.as_bytes()).ok())
        .unwrap_or("");
    let head = name.split("::").next().unwrap_or(name);
    !INERT_RUST_ATTRIBUTES.contains(&head)
}

/// A Rust attribute the shape reads: a `cfg` or `cfg_attr`, or one that is not inert.
fn is_kept_attribute(source: &str, node: Node<'_>) -> bool {
    is_cfg_attribute(source, node) || is_behavioural_rust_attribute(source, node)
}

/// Kinds that hold a body and whose header reaches a span in that body, as a signature does:
/// the bases and decorators of a class, the generics, trait and type of a Rust `impl`, the
/// supertraits of a trait, and the selector or prelude of a CSS rule.
fn is_header_kind(lang: &LangSpec, kind: &str) -> bool {
    // § kv22y3ap6.b@k3p5j
    match lang.id {
        "rust" => matches!(kind, "impl_item" | "trait_item"),
        "python" => kind == "class_definition",
        "javascript" | "typescript" | "tsx" => is_class_kind(kind),
        "css" => matches!(
            kind,
            "rule_set" | "media_statement" | "supports_statement" | "at_rule"
        ),
        _ => false,
    }
}

fn body_of<'a>(node: Node<'a>) -> Option<Node<'a>> {
    node.child_by_field_name("body").or_else(|| {
        let mut cursor = node.walk();
        let last = node.named_children(&mut cursor).last();
        last.filter(|b| b.kind() == "block")
    })
}

/// The named functions a prefix starts at. A closure, an arrow, a function expression or a
/// method of an object literal is none: a span in one reads the call that receives it as code
/// of the function around.
fn is_unit(lang: &LangSpec, node: Node<'_>) -> bool {
    // § kv22y3ap6.b@dd4xe
    let member = || node.parent().is_some_and(|p| p.kind() == "class_body");
    match (lang.id, node.kind()) {
        ("rust", kind) => kind == "function_item",
        ("python" | "bash", kind) => kind == "function_definition",
        ("lua", kind) => kind == "function_declaration",
        ("javascript" | "typescript" | "tsx", kind) => match kind {
            "function_declaration" | "generator_function_declaration" => true,
            "method_definition" | "public_field_definition" | "field_definition" => member(),
            _ => false,
        },
        _ => false,
    }
}

fn is_loop_kind(lang: &LangSpec, kind: &str) -> bool {
    // § kv22y3ap6.c@n2vwc
    match lang.id {
        "rust" => matches!(
            kind,
            "for_expression" | "while_expression" | "loop_expression"
        ),
        "python" => matches!(kind, "for_statement" | "while_statement"),
        "javascript" | "typescript" | "tsx" => matches!(
            kind,
            "for_statement" | "for_in_statement" | "while_statement" | "do_statement"
        ),
        "bash" => matches!(
            kind,
            "for_statement" | "c_style_for_statement" | "while_statement"
        ),
        "lua" => matches!(
            kind,
            "for_statement" | "while_statement" | "repeat_statement"
        ),
        _ => false,
    }
}

/// The first byte of `node` with the decorators and the Rust attributes the walk keeps written
/// before it.
pub(crate) fn first_byte(source: &str, node: Node<'_>) -> usize {
    if let Some(decorated) = node.parent().filter(|p| p.kind() == "decorated_definition") {
        return decorated.start_byte();
    }
    let mut at = node.start_byte();
    let mut sibling = node.prev_sibling();
    while let Some(s) = sibling {
        match s.kind() {
            "decorator" => at = s.start_byte(),
            "attribute_item" if is_kept_attribute(source, s) => at = s.start_byte(),
            "attribute_item" | "line_comment" | "block_comment" | "comment" => {}
            _ => break,
        }
        sibling = s.prev_sibling();
    }
    at
}

/// The name and the visibility of `node`, which do not change what its code does.
fn name_and_visibility(node: Node<'_>) -> Vec<(usize, usize)> {
    let mut cursor = node.walk();
    let visibility = node
        .children(&mut cursor)
        .filter(|c| matches!(c.kind(), "visibility_modifier" | "accessibility_modifier"));
    // A Lua name `t.f` or `t:f` keeps its table and separator: `:` declares an implicit `self`.
    let name = node.child_by_field_name("name").map(|n| match n.kind() {
        "dot_index_expression" => n.child_by_field_name("field").unwrap_or(n),
        "method_index_expression" => n.child_by_field_name("method").unwrap_or(n),
        _ => n,
    });
    name.into_iter()
        .chain(visibility)
        .map(|n| (n.start_byte(), n.end_byte()))
        .collect()
}

/// The name a JavaScript, TypeScript or Python constant or class declares.
fn declared_name(node: Node<'_>) -> Option<Node<'_>> {
    match node.kind() {
        "variable_declarator" | "class_definition" => node.child_by_field_name("name"),
        "assignment" => node.child_by_field_name("left"),
        kind if is_class_kind(kind) => node.child_by_field_name("name"),
        _ => None,
    }
    .filter(|name| matches!(name.kind(), "identifier" | "type_identifier"))
}

/// The bodies of the arms before the one that holds the span starting at `start`, of each Rust or
/// Python `match` and JavaScript or TypeScript `switch` of `chain`, the nodes around the span from
/// the innermost to its unit, that no loop of `chain` holds: those arms never run before the
/// span, so the prefix reads their patterns and guards alone. A `switch` case whose last
/// statement does not leave it, by `break`, `return`, `throw` or `continue`, falls through and
/// is read whole.
fn earlier_arms(lang: &LangSpec, chain: &[Node<'_>], start: usize) -> Vec<(usize, usize)> {
    // § kv22y3ap6.ba@7xd09
    let mut out = Vec::new();
    for (at, node) in chain.iter().enumerate() {
        if chain[at..].iter().any(|n| is_loop_kind(lang, n.kind())) {
            continue;
        }
        let arms = match (lang.id, node.kind()) {
            ("rust", "match_block") | ("python", "block") => node
                .parent()
                .filter(|p| matches!(p.kind(), "match_expression" | "match_statement")),
            ("javascript" | "typescript" | "tsx", "switch_body") => Some(*node),
            _ => None,
        };
        if arms.is_none() {
            continue;
        }
        let mut cursor = node.walk();
        for arm in node.named_children(&mut cursor) {
            if arm.end_byte() > start {
                break;
            }
            let body = match arm.kind() {
                "match_arm" => arm.child_by_field_name("value").map(|v| vec![v]),
                "case_clause" => arm.child_by_field_name("consequence").map(|v| vec![v]),
                "switch_case" | "switch_default" => {
                    let mut c = arm.walk();
                    let body: Vec<Node<'_>> = arm.children_by_field_name("body", &mut c).collect();
                    // A case written as a block leaves it by the last statement of that block.
                    let mut last = body.last().copied();
                    while let Some(block) = last.filter(|n| n.kind() == "statement_block") {
                        let mut c = block.walk();
                        last = block
                            .named_children(&mut c)
                            .filter(|n| !(lang.skip_kind)(n.kind()))
                            .last();
                    }
                    let leaves = last.is_some_and(|last| {
                        matches!(
                            last.kind(),
                            "break_statement"
                                | "return_statement"
                                | "throw_statement"
                                | "continue_statement"
                        )
                    });
                    leaves.then_some(body)
                }
                _ => None,
            };
            let Some(body) = body.filter(|b| !b.is_empty()) else {
                continue;
            };
            out.push((body[0].start_byte(), body[body.len() - 1].end_byte()));
        }
    }
    out
}

/// What a span reads around itself, as text with its locals numbered: `before` the span, then
/// `after` it, and `unit`, the function or top-level statement its locals bind in.
#[derive(Default)]
struct Around {
    before: Vec<Stretch>,
    after: Vec<Stretch>,
    unit: Option<(usize, usize)>,
}

/// The prefix of the span `start..end`: the header of every class, `impl` or trait around its
/// outermost function, outer first, then the code of that function from its first byte to the
/// span, and on past the span to the end of the outermost loop around it in that function. With
/// no function around, the top-level statement around the span stands for it. The names and the
/// visibility of the function and of the headers are punched out.
fn prefix(lang: &LangSpec, source: &str, tree: &Tree, (start, end): (usize, usize)) -> Around {
    // § kv22y3ap6.b@jyg11
    if !matches!(
        lang.id,
        "rust" | "python" | "javascript" | "typescript" | "tsx" | "bash" | "css" | "kcl" | "lua"
    ) {
        return Around::default();
    }
    let (code_start, code_end) = code_extent(lang, tree, start, end);
    let root = tree.root_node();
    let chain: Vec<Node<'_>> =
        std::iter::successors(root.descendant_for_byte_range(code_start, code_end), |n| {
            n.parent()
        })
        .collect();
    let top_level = |n: &&Node<'_>| n.parent().is_some_and(|p| p.id() == root.id());
    // The outermost unit: a nested function reads the locals of every function around it.
    let function = chain.iter().rposition(|n| is_unit(lang, *n));
    // § kv22y3ap6.c@6xarn
    let top = chain.iter().position(|n| top_level(&n));
    let receiver = match function {
        Some(_) => None,
        None => callback_receiver(lang, &chain[..top.unwrap_or(chain.len())]),
    };
    let Some(at) = function.or(receiver).or(top) else {
        return Around::default();
    };
    // § end kv22y3ap6.c
    let unit = chain[at];
    let from = match receiver {
        Some(_) => called_name_start(unit),
        None => first_byte(source, unit),
    };
    let mut out = Around {
        unit: Some((from, unit.end_byte())),
        ..Around::default()
    };
    if function.is_some() {
        for header in chain[at + 1..]
            .iter()
            .rev()
            .filter(|n| is_header_kind(lang, n.kind()))
        {
            let body = body_of(*header).map_or(header.end_byte(), |b| b.start_byte());
            out.before.push((
                first_byte(source, *header),
                body,
                name_and_visibility(*header),
            ));
        }
    }
    if from < start {
        // § k6rfj5k37.k@ntppm
        let mut punch = match function {
            Some(_) => name_and_visibility(unit),
            None if receiver.is_some() => Vec::new(),
            None => chain[..=at]
                .iter()
                .rev()
                .find_map(|n| declared_name(*n))
                .filter(|name| name.end_byte() <= start)
                .map(|name| (name.start_byte(), name.end_byte()))
                .into_iter()
                .collect(),
        };
        // § end k6rfj5k37.k
        punch.extend(earlier_arms(lang, &chain[..=at], start));
        punch.sort_unstable();
        out.before.push((from, start, punch));
    }
    // § kv22y3ap6.c@s1v30
    // The call that receives a closure the span sits in reads whole, its arguments after the
    // closure included: a dependency array or a delay decides when the span runs.
    let closure = chain[..at].iter().position(|n| {
        is_function_kind(lang, n.kind()) || matches!(n.kind(), "async_block" | "gen_block")
    });
    // A Lua call is a statement of its own, so the top-level statement may be the call.
    let lua = lang.id == "lua";
    let receiving = closure
        .into_iter()
        .flat_map(|c| &chain[c + 1..at + usize::from(lua)])
        .filter(|n| {
            is_call_kind(n.kind())
                || (lua && n.kind() == "function_call")
                || matches!(n.kind(), "jsx_opening_element" | "jsx_self_closing_element")
        });
    let looping = chain[..=at].iter().filter(|n| is_loop_kind(lang, n.kind()));
    let own = receiver.map(|_| &unit).filter(|n| is_call_kind(n.kind()));
    let to = receiving
        .chain(looping)
        .chain(own)
        .map(|n| n.end_byte())
        .max();
    if let Some(to) = to.filter(|&to| to > end) {
        out.after.push((end, to, Vec::new()));
    }
    // § end kv22y3ap6.c
    out
}

/// In JavaScript and TypeScript, the index in `chain`, the nodes around a span from the
/// innermost, of the call that receives the outermost closure among them as an argument, or of
/// the object entry that holds it.
fn callback_receiver(lang: &LangSpec, chain: &[Node<'_>]) -> Option<usize> {
    // § kv22y3ap6.ca@sfs4c
    if !matches!(lang.id, "javascript" | "typescript" | "tsx") {
        return None;
    }
    let closure = chain
        .iter()
        .rposition(|n| is_function_kind(lang, n.kind()))?;
    let call = closure + 2;
    let receives = chain
        .get(closure + 1)
        .is_some_and(|n| n.kind() == "arguments")
        && chain.get(call).is_some_and(|n| is_call_kind(n.kind()));
    if receives {
        return Some(call);
    }
    // § end kv22y3ap6.ca
    // § kv22y3ap6.cb@ny2aa
    // A closure an object entry holds reads from its key, which names when it runs.
    let entry = closure + 1;
    chain
        .get(entry)
        .is_some_and(|n| n.kind() == "pair")
        .then_some(entry)
    // § end kv22y3ap6.cb
}

/// Where the name of the function a call calls starts: the property of a method call, so a
/// chain before it is not read, or the callee itself.
fn called_name_start(call: Node<'_>) -> usize {
    let callee = call
        .child_by_field_name("function")
        .or_else(|| call.child_by_field_name("constructor"));
    match callee {
        Some(member) if member.kind() == "member_expression" => member
            .child_by_field_name("property")
            .map_or(member.start_byte(), |p| p.start_byte()),
        Some(callee) => callee.start_byte(),
        None => call.start_byte(),
    }
}

/// The stretches the prefix of the span `extent` reads beyond it, as `pin_shape` reads them,
/// so follow reads the constants they name.
pub fn prefix_stretches(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    extent: (usize, usize),
) -> Vec<Stretch> {
    let around = prefix(lang, source, tree, extent);
    around.before.into_iter().chain(around.after).collect()
}

/// What a followed function or constant reads beyond itself: the decorators and attributes
/// written before it.
fn callee_prefix(source: &str, tree: &Tree, (start, end): (usize, usize)) -> Around {
    let node = tree.root_node().descendant_for_byte_range(start, end);
    let mut out = Around::default();
    if let Some(node) = node.filter(|n| (n.start_byte(), n.end_byte()) == (start, end)) {
        let from = first_byte(source, node);
        if from < start {
            out.before.push((from, start, Vec::new()));
        }
    }
    out
}

/// The tokens of the source that are not comments, in order, as byte ranges.
fn code_leaves(lang: &LangSpec, tree: &Tree, start: usize, end: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        let (s, e) = (node.start_byte(), node.end_byte());
        if e <= start || s >= end || s == e || lang.is_comment(node.kind()) {
            continue;
        }
        if node.child_count() == 0 {
            if start <= s && e <= end {
                out.push((s, e));
            }
            continue;
        }
        let mut cursor = node.walk();
        let children: Vec<_> = node.children(&mut cursor).collect();
        stack.extend(children.into_iter().rev());
    }
    out
}

/// The extent of the code `start..end` holds, from its first token that is no comment to the
/// end of its last. A Python block starts at its first statement and ends with its last, so a
/// stretch whose marker or `end` line stands at the edge of a block is placed by its code.
fn code_extent(lang: &LangSpec, tree: &Tree, start: usize, end: usize) -> (usize, usize) {
    // § kv22y3ap6.b@8jgjc
    let leaves = code_leaves(lang, tree, start, end);
    match (leaves.first(), leaves.last()) {
        (Some(&(s, _)), Some(&(_, e))) => (s, e),
        _ => (start, end),
    }
}

/// A byte range of the source with the ranges punched out of it.
pub type Stretch = (usize, usize, Vec<(usize, usize)>);

/// What a stretch that `shape_in_span` reads beyond a span is, so `diff` can name it.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Read {
    /// The prefix of the span: its function from its first byte, the headers around it, and
    /// the rest of a loop around the span.
    Prefix,
    /// A Rust attribute that governs the span from outside its prefix, as (g) reads it.
    Attribute,
    /// What a YAML span sits under, as kv22y3ap6.j reads it: the keys and scalar entries
    /// around it and the position of each sequence item around it.
    Above,
}

/// Compare a stretch as syntax, keeping names as written for the review. Collapsing
/// whitespace in its source would lose block boundaries and spaces inside literals.
pub fn stretch_shape(lang: &LangSpec, source: &str, tree: &Tree, stretch: &Stretch) -> String {
    let (start, end, punch) = stretch;
    serialize_range(
        lang,
        source,
        tree,
        (*start, *end),
        (punch, false),
        WalkMode::Complete,
        &HashMap::new(),
    )
}

/// Every stretch `shape_in_span` reads for the span `start..end` beyond the span, outer first,
/// with what it is: the prefix, then the governing attributes it does not hold.
pub fn read_stretches(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    start: usize,
    end: usize,
) -> Vec<(Read, Stretch)> {
    let around = prefix(lang, source, tree, (start, end));
    let attributes = outer_attributes(lang, source, tree, (start, end), &around);
    let mut out: Vec<(Read, Stretch)> = around
        .before
        .into_iter()
        .chain(around.after)
        .map(|stretch| (Read::Prefix, stretch))
        .collect();
    out.extend(
        attributes
            .into_iter()
            .map(|(s, e)| (Read::Attribute, (s, e, Vec::new()))),
    );
    let above = above_stretches(lang, source, tree, (start, end));
    out.extend(above.into_iter().map(|stretch| (Read::Above, stretch)));
    out
}

/// The stretches above a span that its pin reads, as `Read::Above` names them: in YAML its path,
/// in TOML and a systemd unit the header of its table or section.
pub fn above_stretches(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    extent: (usize, usize),
) -> Vec<Stretch> {
    let mut out = match lang.id {
        "yaml" => yaml_stretches(lang, source, tree, extent),
        _ => Vec::new(),
    };
    out.extend(section_header(lang, tree, extent).map(|(s, e)| (s, e, Vec::new())));
    out
}

/// The governing attributes of the span `start..end` that no stretch of `around` holds.
fn outer_attributes(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    (start, end): (usize, usize),
    around: &Around,
) -> Vec<(usize, usize)> {
    governing_attributes(lang, source, tree, start, end)
        .into_iter()
        .map(|attr| (attr.start_byte(), attr.end_byte()))
        .filter(|&(a, b)| {
            !around
                .before
                .iter()
                .chain(&around.after)
                .any(|&(s, e, _)| s <= a && b <= e)
        })
        .collect()
}

/// The Rust attributes that govern the extent from outside it, outer first: a `cfg` on the
/// item that holds it or on any item around it, a behavioural attribute on an item around it
/// that is neither a function nor a header the signatures read, and every kept inner
/// attribute, `#![cfg(..)]` at the top of a file among them, of the items that hold it.
fn governing_attributes<'a>(
    lang: &LangSpec,
    source: &str,
    tree: &'a Tree,
    start: usize,
    end: usize,
) -> Vec<Node<'a>> {
    // § k6rfj5k37.b@fpw8e
    if lang.id != "rust" {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut node = tree.root_node().descendant_for_byte_range(start, end);
    while let Some(current) = node {
        let read_by_signature =
            is_function_kind(lang, current.kind()) || is_header_kind(lang, current.kind());
        let mut sibling = current.prev_sibling();
        let mut before = Vec::new();
        while let Some(s) = sibling {
            match s.kind() {
                "attribute_item" if is_cfg_attribute(source, s) => before.push(s),
                "attribute_item"
                    if !read_by_signature && is_behavioural_rust_attribute(source, s) =>
                {
                    before.push(s)
                }
                "attribute_item" | "line_comment" | "block_comment" => {}
                _ => break,
            }
            sibling = s.prev_sibling();
        }
        let mut cursor = current.walk();
        let inner: Vec<_> = current
            .children(&mut cursor)
            .filter(|c| c.kind() == "inner_attribute_item" && is_kept_attribute(source, *c))
            .filter(|c| c.end_byte() <= start || c.start_byte() >= end)
            .collect();
        out.extend(inner.into_iter().rev());
        out.extend(before);
        node = current.parent();
    }
    out.reverse();
    out
}

pub(crate) fn is_call_kind(kind: &str) -> bool {
    matches!(
        kind,
        "call"
            | "call_expression"
            | "macro_invocation"
            | "method_invocation"
            | "new_expression"
            | "command"
            | "object_creation_expression"
            | "explicit_constructor_invocation"
            | "constructor_invocation"
    )
}

/// Bindings the shipped JavaScript `locals.scm` leaves out. Without them a use of a catch,
/// arrow, rest, loop or destructured binding resolves to an outer local of the same name.
const JS_LOCALS_EXTRA: &str = r#"
(catch_clause parameter: (identifier) @local.definition)
(arrow_function parameter: (identifier) @local.definition)
(rest_pattern (identifier) @local.definition)
(for_in_statement left: (identifier) @local.definition)
(shorthand_property_identifier_pattern) @local.definition
(shorthand_property_identifier) @local.reference
"#;

/// A class declaration, which `query_locals` keeps as a site only inside a function: elsewhere
/// it declares a class of the project. TypeScript names a class with a `type_identifier`.
const JS_LOCALS_CLASSES: &str = r#"
(class_declaration name: (identifier) @local.definition)
"#;

static JS_LOCALS: LazyLock<Query> = LazyLock::new(|| {
    locals_query(
        tree_sitter_javascript::LANGUAGE.into(),
        &[
            tree_sitter_javascript::LOCALS_QUERY,
            JS_LOCALS_CLASSES,
            JS_LOCALS_EXTRA,
        ],
    )
});

/// The parameters the shipped TypeScript query adds, by their pattern only: it captures every
/// identifier child of a parameter, so the value of a default `limit = LIMIT` would bind.
const TS_LOCALS_PARAMS: &str = r#"
(required_parameter pattern: (identifier) @local.definition)
(optional_parameter pattern: (identifier) @local.definition)
"#;

const TS_LOCALS_CLASSES: &str = r#"
(class_declaration name: (type_identifier) @local.definition)
(abstract_class_declaration name: (type_identifier) @local.definition)
"#;

// The TypeScript query only adds parameters and classes: it extends the JavaScript one.
static TS_LOCALS: LazyLock<Query> = LazyLock::new(|| {
    locals_query(
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        &[
            tree_sitter_javascript::LOCALS_QUERY,
            TS_LOCALS_PARAMS,
            TS_LOCALS_CLASSES,
            JS_LOCALS_EXTRA,
        ],
    )
});

static TSX_LOCALS: LazyLock<Query> = LazyLock::new(|| {
    locals_query(
        tree_sitter_typescript::LANGUAGE_TSX.into(),
        &[
            tree_sitter_javascript::LOCALS_QUERY,
            TS_LOCALS_PARAMS,
            TS_LOCALS_CLASSES,
            JS_LOCALS_EXTRA,
        ],
    )
});

fn locals_query(language: Language, parts: &[&str]) -> Query {
    Query::new(&language, &parts.concat()).expect("locals query compiles")
}

/// A binding site of a local name and the byte range where it is visible.
struct Site<'a> {
    node: Node<'a>,
    from: usize,
    to: usize,
    /// A binding something may read by its name from outside its scope: it shadows like a local
    /// and keeps its text.
    named: bool,
    /// Ranges inside `from..to` it is not visible in: the function bodies of a Python class,
    /// which do not see the names of the class body.
    gaps: Vec<(usize, usize)>,
}

impl Site<'_> {
    /// Whether a read at byte `at` sees it.
    fn sees(&self, at: usize) -> bool {
        self.from <= at && at < self.to && !self.gaps.iter().any(|&(s, e)| s <= at && at < e)
    }
}

/// The binding sites and the reads of names in `extent`, no site in a language whose names all
/// keep their text. A name is a number only where nothing outside its scope can read it, which
/// only the body of a function proves: every other site is `named`.
// § k6rfj5k37.j@qsd7z
fn find_locals<'a>(
    lang: &LangSpec,
    source: &str,
    tree: &'a Tree,
    extent: &Extent<'_>,
) -> (Vec<Site<'a>>, Vec<Node<'a>>) {
    let (mut sites, refs) = match lang.scoping {
        Scoping::Free => return (Vec::new(), Vec::new()),
        Scoping::Query(query) => query_locals(lang, query, source, tree, extent),
        Scoping::Rust => rust_locals(source, tree, extent),
        Scoping::Python => python_locals(source, tree, extent),
    };
    for site in &mut sites {
        site.named |= !in_function(lang, site);
    }
    (sites, refs)
}

/// Whether the whole scope of `site` lies inside a function: the innermost function or class
/// around it is a function, as a Python lambda and comprehension are.
fn in_function(lang: &LangSpec, site: &Site<'_>) -> bool {
    std::iter::successors(site.node.parent(), |n| n.parent())
        .filter(|n| n.start_byte() <= site.from && site.to <= n.end_byte())
        .find(|n| is_function_kind(lang, n.kind()) || PY_SCOPES.contains(&n.kind()))
        .is_some_and(|n| n.kind() != "class_definition")
}

/// The innermost of `sites` that binds the name `node` reads.
fn resolve<'s, 'a>(sites: &'s [Site<'a>], source: &str, node: Node<'_>) -> Option<&'s Site<'a>> {
    let text = |n: Node<'_>| n.utf8_text(source.as_bytes()).unwrap_or("");
    let name = text(node);
    sites
        .iter()
        .filter(|s| s.sees(node.start_byte()) && text(s.node) == name)
        .max_by_key(|s| (s.from, std::cmp::Reverse(s.to)))
}

/// What each local name leaf of the span and its prefix writes, keyed by node id: `$n`, the
/// number of the binding it reads. A site and every use that resolves to it share one number,
/// counted in the order the sites appear, so a consistent rename keeps the stream and a swap
/// at a use site moves it. Two sites of one name with one visible range are one variable. A
/// site in `binders`, the unit around the span, that a name the extent reads resolves to binds
/// that name, which keeps its text unless a site in the extent binds the same variable. A
/// name with no site in the extent or bound there is free and is absent here.
fn local_numbers(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    ranges: &[Range<'_>],
    binders: &[Range<'_>],
) -> HashMap<usize, String> {
    // § k6rfj5k37.j@2rbgf
    let extent = Extent { ranges };
    // A span nested in the extent is cut out of what it writes, but the locals it binds are
    // still numbered in place, so a read of one in the extent survives a rename and a rebind
    // to another of them still moves.
    let unpunched: Vec<Range<'_>> = ranges.iter().map(|&(s, e, _)| (s, e, &[][..])).collect();
    let whole = Extent { ranges: &unpunched };
    let all: Vec<Range<'_>> = unpunched.iter().chain(binders).copied().collect();
    let wide = Extent { ranges: &all };
    let (sites, refs) = find_locals(lang, source, tree, &wide);
    let text = |n: Node<'_>| n.utf8_text(source.as_bytes()).unwrap_or("");
    let sites: Vec<Site<'_>> = sites.into_iter().filter(|s| wide.holds(s.node)).collect();
    let site_ids: HashSet<usize> = sites.iter().map(|s| s.node.id()).collect();
    let read: HashSet<usize> = refs
        .iter()
        .filter(|n| extent.holds(**n) && !site_ids.contains(&n.id()))
        .filter_map(|n| resolve(&sites, source, *n))
        .map(|s| s.node.id())
        .collect();
    let mut sites: Vec<Site<'_>> = sites
        .into_iter()
        .filter(|s| whole.holds(s.node) || read.contains(&s.node.id()))
        .collect();
    sites.sort_by_key(|s| s.node.start_byte());
    // Numbered among the outer sites the extent reads, a read rebound to another such local
    // would write the same number, so a variable no site of the extent binds keeps its text.
    let inner: HashSet<(&str, usize, usize)> = sites
        .iter()
        .filter(|s| whole.holds(s.node))
        .map(|s| (text(s.node), s.from, s.to))
        .collect();
    let mut variables: HashMap<(&str, usize, usize), usize> = HashMap::new();
    let mut number: HashMap<usize, Option<usize>> = HashMap::new();
    let mut out = HashMap::new();
    for site in &sites {
        let name = text(site.node);
        let key = (name, site.from, site.to);
        let n = inner.contains(&key).then(|| {
            let next = variables.len() + 1;
            *variables.entry(key).or_insert(next)
        });
        number.insert(site.node.id(), n);
        let written = match n {
            Some(n) if !site.named => label(site.node, name, n),
            _ => name.to_string(),
        };
        out.insert(site.node.id(), written);
    }
    for node in refs {
        if !extent.holds(node) || number.contains_key(&node.id()) {
            continue;
        }
        if let Some(site) = resolve(&sites, source, node) {
            let written = match number[&site.node.id()] {
                Some(n) if !site.named => label(node, text(node), n),
                _ => text(node).to_string(),
            };
            out.insert(node.id(), written);
        }
    }
    out
}

/// The names a Rust macro string may capture, `{name}`, `{name:..}` and the `name$` of a
/// width or a precision, in every string of a macro's tokens: such a string keeps its bytes,
/// so a local of one of those names keeps its text and a rebind or a swap there still moves
/// the stream.
fn macro_string_names(source: &str, leaf: Node<'_>) -> Vec<String> {
    let in_macro = leaf
        .parent()
        .filter(|p| matches!(p.kind(), "string_literal" | "raw_string_literal"))
        .and_then(|literal| literal.parent())
        .is_some_and(|group| group.kind() == "token_tree");
    if leaf.kind() != "string_content" || !in_macro {
        return Vec::new();
    }
    let text = leaf.utf8_text(source.as_bytes()).unwrap_or("");
    format_captures(text)
        .into_iter()
        .map(|(s, e)| text[s..e].to_string())
        .collect()
}

/// How the tokens of a macro read the identifier `leaf` among them: a standard macro reads a
/// field, a method or a path segment as code outside a macro does, never as a local.
enum MacroName {
    Local,
    /// The macro may read the name beside its value: any macro but one of the standard library,
    /// and there a field, `P { max }` or `P { max: 1 }`.
    Read,
    Member,
}

fn macro_name<'a>(source: &str, leaf: Node<'a>, group: Node<'_>) -> MacroName {
    if group.kind() != "token_tree" {
        return MacroName::Local;
    }
    if in_user_macro(source, group) {
        return MacroName::Read;
    }
    let token = |step: fn(&Node<'a>) -> Option<Node<'a>>| {
        let mut at = step(&leaf);
        while let Some(n) = at.filter(|n| n.kind().ends_with("_comment")) {
            at = step(&n);
        }
        at.map_or("", |n| n.utf8_text(source.as_bytes()).unwrap_or(""))
    };
    let (before, after) = (token(Node::prev_sibling), token(Node::next_sibling));
    let braced = source[group.start_byte()..].starts_with('{');
    match (before, after) {
        ("." | "::", _) | (_, "::" | "!") => MacroName::Member,
        ("{" | ",", "," | "}" | ":") if braced => MacroName::Read,
        _ => MacroName::Local,
    }
}

/// The byte ranges, in `text`, of the names a Rust format string captures: `{name}`,
/// `{name:spec}`, and each `name$` of a width or a precision in a spec. `{{` is a brace.
fn format_captures(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let ident_end = |from: usize| {
        let mut i = from;
        if bytes
            .get(i)
            .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
        {
            i += 1;
            while bytes
                .get(i)
                .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
            {
                i += 1;
            }
        }
        i
    };
    let name = |s: usize, e: usize| e > s && &text[s..e] != "_";
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'{' {
            i += 1;
            continue;
        }
        if bytes.get(i + 1) == Some(&b'{') {
            i += 2;
            continue;
        }
        let Some(close) = text[i..].find('}').map(|c| i + c) else {
            break;
        };
        let open = i + 1;
        let end = ident_end(open);
        if name(open, end) && matches!(bytes.get(end), Some(b'}' | b':')) {
            out.push((open, end));
        }
        if let Some(colon) = text[open..close].find(':').map(|c| open + c) {
            let mut j = colon + 1;
            while j < close {
                let e = ident_end(j);
                if e == j {
                    j += 1;
                    continue;
                }
                if bytes.get(e) == Some(&b'$') && name(j, e) {
                    out.push((j, e));
                }
                j = e;
            }
        }
        i = close + 1;
    }
    out
}

/// Every identifier a top-level item reads with no binding site in that item, by name and
/// byte range: the names the follow index may resolve to a constant. A binding of the same
/// name in the item shadows the constant, as it does for the shape.
pub fn free_names(lang: &LangSpec, source: &str, tree: &Tree) -> Vec<(String, usize, usize)> {
    // § kv22y3ap6.e@st8fd
    if !matches!(
        lang.id,
        "rust" | "javascript" | "typescript" | "tsx" | "python"
    ) {
        return Vec::new();
    }
    let root = tree.root_node();
    let mut out = Vec::new();
    // A TypeScript namespace is a module: its statements are items of their own.
    let mut items = Vec::new();
    let mut stack: Vec<Node<'_>> = root.named_children(&mut root.walk()).collect();
    stack.reverse();
    while let Some(item) = stack.pop() {
        let mut namespace = item;
        while matches!(
            namespace.kind(),
            "export_statement" | "expression_statement"
        ) {
            match namespace.named_child(0) {
                Some(inner) => namespace = inner,
                None => break,
            }
        }
        let body = (namespace.kind() == "internal_module")
            .then(|| namespace.child_by_field_name("body"))
            .flatten();
        match body {
            Some(body) => {
                let mut inner: Vec<Node<'_>> = body.named_children(&mut body.walk()).collect();
                inner.reverse();
                stack.extend(inner);
            }
            None => items.push(item),
        }
    }
    for item in items {
        let ranges: &[Range<'_>] = &[(item.start_byte(), item.end_byte(), &[])];
        let locals = local_numbers(lang, source, tree, ranges, &[]);
        let extent = Extent { ranges };
        visit(item, None, Some(root), &extent, &mut |node, field, _| {
            // The capitalised tag of a JSX element reads the component it names.
            let tag = jsx_tag(source, node) == Some(true);
            let declared = !tag
                && field.is_some_and(|f| matches!(f, "name" | "macro" | "label" | "attribute"));
            // A JavaScript shorthand `{ MAX }` reads the name it keys.
            let read = matches!(node.kind(), "identifier" | "shorthand_property_identifier");
            // A name a refutable Rust pattern binds may be a constant it matches: read by
            // name, as a constant is.
            let matched = || lang.id == "rust" && refutable(node);
            if read && !declared && (!locals.contains_key(&node.id()) || matched()) {
                if let Ok(name) = node.utf8_text(source.as_bytes()) {
                    out.push((name.to_string(), node.start_byte(), node.end_byte()));
                }
            }
            true
        });
    }
    out
}

/// A shorthand is a field name as well as a local, so it keeps both.
fn label(node: Node<'_>, text: &str, n: usize) -> String {
    let shorthand = node.kind().starts_with("shorthand_")
        || node
            .parent()
            .is_some_and(|p| p.kind().starts_with("shorthand_"));
    if shorthand {
        format!("{text}=${n}")
    } else {
        format!("${n}")
    }
}

/// The byte where each read stands, later in the unit around the span `start..end` and
/// outside the span, of a local the span binds, assigns, or calls a method on in a statement of
/// its own. A language whose locals the shape does not number reads none.
pub fn uses_after(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    (start, end): (usize, usize),
    punch: &[(usize, usize)],
) -> Vec<usize> {
    // § b97mwqfe3.b@64k92
    let Some((from, to)) = prefix(lang, source, tree, (start, end)).unit else {
        return Vec::new();
    };
    if to <= end {
        return Vec::new();
    }
    let ranges = [(from, to, &[][..])];
    let unit = Extent { ranges: &ranges };
    let (sites, refs) = find_locals(lang, source, tree, &unit);
    let span_ranges = [(start, end, punch)];
    let span = Extent {
        ranges: &span_ranges,
    };
    let resolve = |node: Node<'_>| resolve(&sites, source, node).map(|s| s.node.id());
    let site_ids: HashSet<usize> = sites.iter().map(|s| s.node.id()).collect();
    let mut written: HashSet<usize> = sites
        .iter()
        .filter(|s| span.holds(s.node))
        .map(|s| s.node.id())
        .collect();
    written.extend(
        refs.iter()
            .filter(|r| span.holds(**r) && writes(**r))
            .filter_map(|r| resolve(*r)),
    );
    refs.iter()
        .filter(|r| r.start_byte() >= end && r.end_byte() <= to && !span.holds(**r))
        .filter(|r| !site_ids.contains(&r.id()))
        .filter(|r| resolve(**r).is_some_and(|id| written.contains(&id)))
        .map(|r| r.start_byte())
        .collect()
    // § end b97mwqfe3.b
}

/// Whether a read of a local writes it: the target of an assignment, through its fields or
/// not, or the value a method is called on in a statement of its own.
fn writes(node: Node<'_>) -> bool {
    let mut at = node;
    while let Some(parent) = at.parent() {
        let base = match parent.kind() {
            "field_expression" => parent.child_by_field_name("value"),
            "member_expression" | "attribute" => parent.child_by_field_name("object"),
            _ => None,
        };
        if base.is_none_or(|b| b.id() != at.id()) {
            break;
        }
        at = parent;
    }
    let Some(parent) = at.parent() else {
        return false;
    };
    let assigned = matches!(
        parent.kind(),
        "assignment_expression"
            | "compound_assignment_expr"
            | "augmented_assignment_expression"
            | "assignment"
            | "augmented_assignment"
    ) && parent
        .child_by_field_name("left")
        .is_some_and(|left| left.id() == at.id());
    let called = at.id() != node.id()
        && is_call_kind(parent.kind())
        && parent
            .child_by_field_name("function")
            .is_some_and(|f| f.id() == at.id())
        && parent
            .parent()
            .is_some_and(|s| s.kind() == "expression_statement");
    assigned || called
}

/// When the span `start..end` reaches the result of the function around it, by a return, a
/// raise, a throw or a `?` in it, or by holding the last statement of the function's body, the
/// byte where each call of that function by its name stands in the file, outside the function,
/// a member's through a value or a type and any other function's by its bare or module path.
pub fn result_callers(
    lang: &LangSpec,
    source: &str,
    tree: &Tree,
    (start, end): (usize, usize),
    punch: &[(usize, usize)],
) -> Vec<usize> {
    // § b97mwqfe3@8ftcs
    let (code_start, code_end) = code_extent(lang, tree, start, end);
    let root = tree.root_node();
    let Some(function) =
        std::iter::successors(root.descendant_for_byte_range(code_start, code_end), |n| {
            n.parent()
        })
        .find(|n| is_function_kind(lang, n.kind()) && n.child_by_field_name("name").is_some())
    else {
        return Vec::new();
    };
    let Some(name) = function
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(source.as_bytes()).ok())
    else {
        return Vec::new();
    };
    let ranges = [(start, end, punch)];
    let span = Extent { ranges: &ranges };
    let mut exits = false;
    let mut stack = vec![function];
    while let Some(node) = stack.pop() {
        if node.id() != function.id() && is_function_kind(lang, node.kind()) {
            continue;
        }
        if span.holds(node)
            && matches!(
                node.kind(),
                "return_expression"
                    | "return_statement"
                    | "raise_statement"
                    | "throw_statement"
                    | "try_expression"
            )
        {
            exits = true;
            break;
        }
        let mut cursor = node.walk();
        stack.extend(node.children(&mut cursor));
    }
    let last = body_of(function).and_then(|body| {
        let mut cursor = body.walk();
        let last = body
            .named_children(&mut cursor)
            .filter(|c| !(lang.skip_kind)(c.kind()))
            .last();
        last
    });
    if !exits && !last.is_some_and(|n| span.holds(n)) {
        return Vec::new();
    }
    let member = is_member(function);
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.id() == function.id() {
            continue;
        }
        let calls = match lang.id {
            // A Lua function is named by its path, `M.f` or `M:f`, which a call spells whole, and
            // `M:f()` calls `M.f` with `M` as `self`.
            "lua" => {
                node.kind() == "function_call"
                    && node
                        .child_by_field_name("name")
                        .and_then(|callee| callee.utf8_text(source.as_bytes()).ok())
                        .is_some_and(|callee| callee.replace(':', ".") == name.replace(':', "."))
            }
            _ => {
                is_reviewed_call(node.kind())
                    && called_node(source, node).is_some_and(|(n, reach)| {
                        (reach != Reach::Free) == member
                            && n.utf8_text(source.as_bytes()).ok() == Some(name)
                    })
            }
        };
        if calls {
            out.push(node.start_byte());
        }
        let mut cursor = node.walk();
        stack.extend(node.children(&mut cursor));
    }
    out.sort_unstable();
    out
}

/// Whether the review reads a node of `kind` as a call. A Lua `function_call` is one, though
/// `is_call_kind` leaves it out, since a pin reads a Lua call as its tokens.
fn is_reviewed_call(kind: &str) -> bool {
    is_call_kind(kind) || kind == "function_call"
}

/// How a call reaches the function it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reach {
    /// By a bare name or a module path: a function no class, `impl` or trait holds.
    Free,
    /// As a method called on a value: a member of a type the caller does not name.
    Method,
    /// Through a path whose last qualifier names a type, `Gate::f()`: a member of that type, of
    /// the one around the call for `Self`.
    Typed(String),
}

/// The last name of the function a call calls, `f` of `f()`, `m.f()`, `a::f()` and `f::<T>()`,
/// when it is a plain name, and how the call reaches it.
fn called_node<'t>(source: &str, call: Node<'t>) -> Option<(Node<'t>, Reach)> {
    let mut callee = match call.kind() {
        "function_call" => call.child_by_field_name("name")?,
        _ => call.child_by_field_name("function")?,
    };
    if callee.kind() == "generic_function" {
        callee = callee.child_by_field_name("function")?;
    }
    let (name, reach) = match callee.kind() {
        "field_expression" => (callee.child_by_field_name("field")?, Reach::Method),
        "dot_index_expression" => (callee.child_by_field_name("field")?, Reach::Method),
        "method_index_expression" => (callee.child_by_field_name("method")?, Reach::Method),
        "member_expression" => (callee.child_by_field_name("property")?, Reach::Method),
        "attribute" => (callee.child_by_field_name("attribute")?, Reach::Method),
        "scoped_identifier" => {
            let typed = callee
                .child_by_field_name("path")
                .and_then(|p| p.utf8_text(source.as_bytes()).ok())
                .and_then(|p| p.rsplit("::").next())
                .filter(|last| last.starts_with(|c: char| c.is_ascii_uppercase()))
                .map(|last| Reach::Typed(last.to_string()));
            (
                callee.child_by_field_name("name")?,
                typed.unwrap_or(Reach::Free),
            )
        }
        _ => (callee, Reach::Free),
    };
    matches!(
        name.kind(),
        "identifier" | "field_identifier" | "property_identifier" | "private_property_identifier"
    )
    .then_some((name, reach))
}

/// Whether a function sits in a class, an `impl` or a trait, so a call reaches it as a member.
fn is_member(node: Node<'_>) -> bool {
    std::iter::successors(node.parent(), |n| n.parent())
        .take_while(|n| !matches!(n.kind(), "function_item" | "function_definition"))
        .any(|n| {
            matches!(
                n.kind(),
                "impl_item"
                    | "trait_item"
                    | "class_body"
                    | "class_definition"
                    | "class_declaration"
            )
        })
}

/// Each call of the span `start..end`, outside every `punch` range, by the last name of the
/// function it calls, the byte that name starts at and how it reaches it, in order.
pub fn span_calls(
    source: &str,
    tree: &Tree,
    (start, end): (usize, usize),
    punch: &[(usize, usize)],
) -> Vec<(String, usize, Reach)> {
    // § b97mwqfe3@0a3r9
    let ranges = [(start, end, punch)];
    let span = Extent { ranges: &ranges };
    let mut out = Vec::new();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        if node.end_byte() <= start || node.start_byte() >= end {
            continue;
        }
        if span.holds(node) && is_reviewed_call(node.kind()) {
            if let Some((name, reach)) = called_node(source, node) {
                if let Ok(text) = name.utf8_text(source.as_bytes()) {
                    out.push((text.to_string(), name.start_byte(), reach));
                }
            }
        }
        let mut cursor = node.walk();
        stack.extend(node.children(&mut cursor));
    }
    out.sort_by_key(|(_, at, _)| *at);
    out
}

/// A byte range a shape reads, with the nested spans punched out of it.
type Range<'a> = (usize, usize, &'a [(usize, usize)]);

/// The stretches a shape reads.
struct Extent<'a> {
    ranges: &'a [Range<'a>],
}

impl Extent<'_> {
    fn touches(&self, node: Node<'_>) -> bool {
        self.ranges
            .iter()
            .any(|&(start, end, _)| node.end_byte() > start && node.start_byte() < end)
    }

    fn holds(&self, node: Node<'_>) -> bool {
        self.ranges.iter().any(|&(start, end, punch)| {
            node.start_byte() >= start && node.end_byte() <= end && !punched_out(node, punch)
        })
    }

    fn bounds(&self) -> (usize, usize) {
        let start = self.ranges.iter().map(|r| r.0).min().unwrap_or(0);
        let end = self.ranges.iter().map(|r| r.1).max().unwrap_or(0);
        (start, end)
    }
}

/// Visit every node that touches the extent, with its field and parent. `f` returns whether
/// to descend.
fn visit<'a>(
    node: Node<'a>,
    field: Option<&'a str>,
    parent: Option<Node<'a>>,
    extent: &Extent<'_>,
    f: &mut impl FnMut(Node<'a>, Option<&'a str>, Option<Node<'a>>) -> bool,
) {
    if !extent.touches(node) || !f(node, field, parent) {
        return;
    }
    let mut cursor = node.walk();
    if !cursor.goto_first_child() {
        return;
    }
    loop {
        visit(cursor.node(), cursor.field_name(), Some(node), extent, f);
        if !cursor.goto_next_sibling() {
            break;
        }
    }
}

/// Whether `node`, the tag of a JSX element, names a component, a value read by its name, and not an
/// element of the page. `None` for any other node.
fn jsx_tag(source: &str, node: Node<'_>) -> Option<bool> {
    let tag = node.parent().is_some_and(|p| {
        matches!(
            p.kind(),
            "jsx_opening_element" | "jsx_closing_element" | "jsx_self_closing_element"
        )
    });
    tag.then(|| !source[node.start_byte()..].starts_with(|c: char| c.is_ascii_lowercase()))
}

fn query_locals<'a>(
    lang: &LangSpec,
    query: &Query,
    source: &str,
    tree: &'a Tree,
    extent: &Extent<'_>,
) -> (Vec<Site<'a>>, Vec<Node<'a>>) {
    let names = query.capture_names();
    let mut scopes = std::collections::HashSet::new();
    let mut defs: Vec<Node<'a>> = Vec::new();
    let mut refs = Vec::new();
    let mut cursor = QueryCursor::new();
    let (start, end) = extent.bounds();
    cursor.set_byte_range(start..end);
    let mut captures = cursor.captures(query, tree.root_node(), source.as_bytes());
    while let Some((m, i)) = captures.next() {
        let capture = m.captures()[*i];
        match names[capture.index as usize] {
            "local.scope" => {
                scopes.insert(capture.node.id());
            }
            // § one pyw49tg9j.a@s4cjp
            "local.definition"
                if !defs.iter().any(|d| d.id() == capture.node.id()) && !in_type(capture.node) =>
            {
                let class = capture
                    .node
                    .parent()
                    .is_some_and(|p| is_class_kind(p.kind()));
                let in_function = || {
                    let mut at = capture.node.parent();
                    while let Some(n) = at {
                        if is_function_kind(lang, n.kind()) {
                            return true;
                        }
                        at = n.parent();
                    }
                    false
                };
                if !class || in_function() {
                    defs.push(capture.node);
                }
            }
            "local.reference" if jsx_tag(source, capture.node) != Some(false) => {
                refs.push(capture.node)
            }
            _ => {}
        }
    }
    let root = tree.root_node();
    let sites = defs
        .into_iter()
        .map(|node| {
            // A `var` binds for its whole function, not for the block that writes it.
            let hoisted = node
                .parent()
                .filter(|p| p.kind() == "variable_declarator")
                .and_then(|p| p.parent())
                .is_some_and(|p| p.kind() == "variable_declaration");
            let mut scope = node.parent();
            while let Some(s) = scope.filter(|s| {
                if hoisted {
                    !is_function_kind(lang, s.kind())
                } else {
                    !scopes.contains(&s.id())
                }
            }) {
                scope = s.parent();
            }
            let scope = scope.unwrap_or(root);
            Site {
                node,
                from: scope.start_byte(),
                to: scope.end_byte(),
                named: is_parameter_property(node),
                gaps: Vec::new(),
            }
        })
        .collect();
    (sites, refs)
}

/// The name of a TypeScript parameter property, `constructor(private admin: Guard)`, which the
/// whole class reads as `this.admin`.
fn is_parameter_property(node: Node<'_>) -> bool {
    let mut sibling = node.prev_sibling();
    while let Some(s) = sibling {
        if matches!(
            s.kind(),
            "accessibility_modifier" | "override_modifier" | "readonly"
        ) {
            return true;
        }
        sibling = s.prev_sibling();
    }
    false
}

/// A name inside type syntax, a tuple label or a parameter of a function type, which binds
/// nothing the code around it reads.
fn in_type(node: Node<'_>) -> bool {
    std::iter::successors(node.parent(), |n| n.parent()).any(|n| is_type_syntax(n.kind()))
}

fn ancestor<'a>(node: Node<'a>, kinds: &[&str]) -> Option<Node<'a>> {
    let mut current = node.parent();
    while let Some(n) = current {
        if kinds.contains(&n.kind()) {
            return Some(n);
        }
        current = n.parent();
    }
    None
}

fn rust_locals<'a>(
    source: &str,
    tree: &'a Tree,
    extent: &Extent<'_>,
) -> (Vec<Site<'a>>, Vec<Node<'a>>) {
    let mut sites = Vec::new();
    let mut refs = Vec::new();
    let mut captured = HashSet::new();
    visit(
        tree.root_node(),
        None,
        None,
        extent,
        &mut |node, field, parent| {
            let field_of = |name: &str| node.child_by_field_name(name);
            match node.kind() {
                "attribute_item" | "inner_attribute_item" => return false,
                "let_declaration" => {
                    if let (Some(pattern), Some(block)) = (field_of("pattern"), parent) {
                        rust_pattern(
                            source,
                            pattern,
                            node.end_byte(),
                            block.end_byte(),
                            &mut sites,
                        );
                    }
                }
                "parameter" => {
                    let owner = ancestor(node, &["function_item", "closure_expression"]);
                    if let (Some(pattern), Some(owner)) = (field_of("pattern"), owner) {
                        rust_pattern(
                            source,
                            pattern,
                            node.end_byte(),
                            owner.end_byte(),
                            &mut sites,
                        );
                    }
                }
                "closure_parameters" => {
                    let to = parent.map_or(node.end_byte(), |p| p.end_byte());
                    let mut cursor = node.walk();
                    for child in node.named_children(&mut cursor) {
                        if child.kind() != "parameter" {
                            rust_pattern(source, child, node.end_byte(), to, &mut sites);
                        }
                    }
                }
                "for_expression" => {
                    if let (Some(pattern), Some(body)) = (field_of("pattern"), field_of("body")) {
                        rust_pattern(
                            source,
                            pattern,
                            body.start_byte(),
                            body.end_byte(),
                            &mut sites,
                        );
                    }
                }
                "match_pattern" => {
                    let to = parent.map_or(node.end_byte(), |arm| arm.end_byte());
                    let mut cursor = node.walk();
                    let condition = field_of("condition").map(|c| c.id());
                    for child in node.named_children(&mut cursor) {
                        if Some(child.id()) != condition {
                            rust_pattern(source, child, child.end_byte(), to, &mut sites);
                        }
                    }
                }
                "let_condition" => {
                    let owner = ancestor(node, &["if_expression", "while_expression"]);
                    let body = owner.and_then(|o| {
                        o.child_by_field_name("consequence")
                            .or(o.child_by_field_name("body"))
                    });
                    if let (Some(pattern), Some(body)) = (field_of("pattern"), body) {
                        rust_pattern(
                            source,
                            pattern,
                            node.end_byte(),
                            body.end_byte(),
                            &mut sites,
                        );
                    }
                }
                "identifier" if is_rust_reference(field, parent) => {
                    match parent.map_or(MacroName::Local, |p| macro_name(source, node, p)) {
                        MacroName::Member => return true,
                        MacroName::Read => {
                            captured.extend(node.utf8_text(source.as_bytes()).map(str::to_string));
                        }
                        MacroName::Local => {}
                    }
                    refs.push(node)
                }
                "shorthand_field_identifier"
                    if parent.is_some_and(|p| p.kind() == "shorthand_field_initializer") =>
                {
                    refs.push(node)
                }
                "string_content" => captured.extend(macro_string_names(source, node)),
                _ => {}
            }
            true
        },
    );
    for site in &mut sites {
        let name = site.node.utf8_text(source.as_bytes()).unwrap_or("");
        site.named |= captured.contains(name);
    }
    (sites, refs)
}

/// Whether `node` stands in a refutable Rust pattern: a `match` arm, an `if let` or `while
/// let`, or a `let` with an `else`. The guard of an arm is not its pattern.
pub fn refutable(node: Node<'_>) -> bool {
    // § pyw49tg9j.g@nd51p
    let mut child = node;
    while let Some(p) = child.parent() {
        let at = |field: &str| {
            p.child_by_field_name(field)
                .is_some_and(|n| n.id() == child.id())
        };
        let pattern = at("pattern");
        match p.kind() {
            "match_pattern" => return !at("condition"),
            "let_condition" => return pattern,
            "let_declaration" => return pattern && p.child_by_field_name("alternative").is_some(),
            "match_arm" | "block" | "parameter" | "closure_parameters" | "for_expression" => {
                return false
            }
            _ => child = p,
        }
    }
    false
}

fn is_rust_reference(field: Option<&str>, parent: Option<Node<'_>>) -> bool {
    let in_path = parent.is_some_and(|p| {
        matches!(
            p.kind(),
            "scoped_identifier"
                | "scoped_type_identifier"
                | "scoped_use_list"
                | "use_as_clause"
                | "use_list"
                | "use_declaration"
        )
    });
    !in_path && !field.is_some_and(|f| matches!(f, "macro" | "name" | "type" | "label"))
}

/// The names a Rust pattern binds. A path, a variant or struct name, and a name that opens
/// with an uppercase letter name a constant or a variant, not a binding.
fn rust_pattern<'a>(
    source: &str,
    pattern: Node<'a>,
    from: usize,
    to: usize,
    sites: &mut Vec<Site<'a>>,
) {
    match pattern.kind() {
        "identifier" | "shorthand_field_identifier" => {
            let name = pattern.utf8_text(source.as_bytes()).unwrap_or("");
            if name.starts_with(|c: char| c.is_lowercase() || c == '_') {
                sites.push(Site {
                    node: pattern,
                    from,
                    to,
                    named: false,
                    gaps: Vec::new(),
                });
            }
        }
        "scoped_identifier" | "scoped_type_identifier" | "range_pattern" => {}
        _ => {
            let mut cursor = pattern.walk();
            if !cursor.goto_first_child() {
                return;
            }
            loop {
                let binds = !matches!(cursor.field_name(), Some("type" | "name"));
                if binds && cursor.node().is_named() {
                    rust_pattern(source, cursor.node(), from, to, sites);
                }
                if !cursor.goto_next_sibling() {
                    break;
                }
            }
        }
    }
}

const PY_COMPREHENSIONS: &[&str] = &[
    "list_comprehension",
    "set_comprehension",
    "dictionary_comprehension",
    "generator_expression",
];

const PY_SCOPES: &[&str] = &[
    "function_definition",
    "lambda",
    "class_definition",
    "list_comprehension",
    "set_comprehension",
    "dictionary_comprehension",
    "generator_expression",
];

/// Python binds a name for its whole function: every assignment of it is the same
/// variable, and a `global` or `nonlocal` name is not local at all.
fn python_locals<'a>(
    source: &str,
    tree: &'a Tree,
    extent: &Extent<'_>,
) -> (Vec<Site<'a>>, Vec<Node<'a>>) {
    let root = tree.root_node();
    let scope_of = |node: Node<'a>| ancestor(node, PY_SCOPES).unwrap_or(root);
    let mut targets: Vec<Node<'a>> = Vec::new();
    // An assignment expression in a comprehension binds in the scope around the comprehension.
    let mut walrus: Vec<Node<'a>> = Vec::new();
    let mut refs = Vec::new();
    let mut nonlocal = Vec::new();
    let mut keyword = Vec::new();
    visit(root, None, None, extent, &mut |node, field, parent| {
        let field_of = |name: &str| node.child_by_field_name(name);
        match node.kind() {
            "parameters" | "lambda_parameters" => {
                let mut cursor = node.walk();
                let params: Vec<_> = node.named_children(&mut cursor).collect();
                let slash = params
                    .iter()
                    .position(|p| p.kind() == "positional_separator");
                for (at, param) in params.into_iter().enumerate() {
                    // § k6rfj5k37.j@q87n1
                    // A caller may bind a parameter by its name, so the name is part of the
                    // signature: only one before `/`, or a `*args` or `**kwargs`, is numbered.
                    let splat = |n: Node<'_>| {
                        matches!(n.kind(), "list_splat_pattern" | "dictionary_splat_pattern")
                    };
                    let positional = slash.is_some_and(|slash| at < slash)
                        || splat(param)
                        || (param.kind() == "typed_parameter"
                            && param.named_child(0).is_some_and(splat));
                    let name = match param.kind() {
                        "default_parameter" | "typed_default_parameter" => {
                            param.child_by_field_name("name")
                        }
                        "identifier" => Some(param),
                        _ => param.named_child(0),
                    };
                    let bound = name.into_iter().flat_map(|n| py_target(n));
                    if !positional {
                        keyword.extend(bound.clone().map(|n| n.id()));
                    }
                    targets.extend(bound);
                }
            }
            "assignment" | "augmented_assignment" | "for_statement" | "for_in_clause" => {
                targets.extend(field_of("left").into_iter().flat_map(|n| py_target(n)));
            }
            "as_pattern_target" => targets.extend(py_target(node)),
            "named_expression" => walrus.extend(field_of("name")),
            "global_statement" | "nonlocal_statement" => {
                let mut cursor = node.walk();
                for name in node.named_children(&mut cursor) {
                    nonlocal.push((scope_of(node).id(), name.utf8_text(source.as_bytes()).ok()));
                }
                return false;
            }
            "import_statement" | "import_from_statement" => return false,
            "identifier" if is_python_reference(field, parent) => refs.push(node),
            _ => {}
        }
        true
    });
    let walrus_scope = |node: Node<'a>| {
        let mut scope = scope_of(node);
        while PY_COMPREHENSIONS.contains(&scope.kind()) {
            scope = scope_of(scope);
        }
        scope
    };
    let scoped = targets
        .into_iter()
        .map(|n| (n, scope_of(n)))
        .chain(walrus.into_iter().map(|n| (n, walrus_scope(n))));
    let sites = scoped
        .filter(|(n, _)| n.kind() == "identifier")
        .filter_map(|(node, scope)| {
            let name = node.utf8_text(source.as_bytes()).ok();
            if nonlocal.contains(&(scope.id(), name)) {
                return None;
            }
            let class = scope.kind() == "class_definition";
            Some(Site {
                node,
                from: scope.start_byte(),
                to: scope.end_byte(),
                named: keyword.contains(&node.id()),
                gaps: if class { class_gaps(scope) } else { Vec::new() },
            })
        })
        .collect();
    (sites, refs)
}

/// The stretches of a Python class whose code does not see the names its body binds: the
/// bodies of the functions, lambdas and classes it holds, and each comprehension but its first
/// iterable. Their decorators, defaults and bases run in the class body and see them.
fn class_gaps(class: Node<'_>) -> Vec<(usize, usize)> {
    // § kv22y3ap6.e@4g50e
    let mut out = Vec::new();
    let mut stack: Vec<Node<'_>> = class
        .child_by_field_name("body")
        .map(|b| b.named_children(&mut b.walk()).collect())
        .unwrap_or_default();
    while let Some(node) = stack.pop() {
        match node.kind() {
            "function_definition" | "lambda" | "class_definition" => {
                if let Some(body) = node.child_by_field_name("body") {
                    out.push((body.start_byte(), body.end_byte()));
                }
                // The defaults, decorators and bases outside that body still run here.
                stack.extend(
                    node.named_children(&mut node.walk())
                        .filter(|c| Some(*c) != node.child_by_field_name("body")),
                );
            }
            kind if PY_COMPREHENSIONS.contains(&kind) => {
                let first = node
                    .named_children(&mut node.walk())
                    .find(|c| c.kind() == "for_in_clause")
                    .and_then(|c| c.child_by_field_name("right"));
                match first {
                    Some(iter) => {
                        out.push((node.start_byte(), iter.start_byte()));
                        out.push((iter.end_byte(), node.end_byte()));
                        stack.push(iter);
                    }
                    None => out.push((node.start_byte(), node.end_byte())),
                }
            }
            _ => stack.extend(node.named_children(&mut node.walk())),
        }
    }
    out
}

/// The identifiers an assignment target binds. An attribute or a subscript writes into a
/// value that already exists and binds nothing.
fn py_target(node: Node<'_>) -> Vec<Node<'_>> {
    match node.kind() {
        "identifier" => vec![node],
        "pattern_list"
        | "tuple_pattern"
        | "list_pattern"
        | "tuple"
        | "list"
        | "parenthesized_expression"
        | "list_splat_pattern"
        | "list_splat"
        | "dictionary_splat_pattern"
        | "as_pattern_target" => {
            let mut cursor = node.walk();
            let children: Vec<_> = node.named_children(&mut cursor).collect();
            children.into_iter().flat_map(py_target).collect()
        }
        _ => Vec::new(),
    }
}

fn is_python_reference(field: Option<&str>, parent: Option<Node<'_>>) -> bool {
    let Some(parent) = parent else {
        return true;
    };
    !matches!(
        (parent.kind(), field),
        ("attribute", Some("attribute"))
            | ("keyword_argument", Some("name"))
            | ("function_definition" | "class_definition", Some("name"))
            | ("dotted_name" | "aliased_import", _)
    )
}

/// A nested span leaves one token where it stands, so code moved across it moves the outer
/// stream. The token names no address: a remint of the nested law moves no pin of another.
/// A hole only the close of the span follows is dropped once the walk ends.
fn hole(walk: &mut Walk<'_>, at: usize) {
    // § rr512n5e2.c@2s2gg
    if !std::mem::replace(&mut walk.holes[at], true) {
        walk.out.push("hole".to_string());
    }
}

/// The index of the first punched range that holds `node`.
fn punch_holding(node: Node<'_>, punch: &[(usize, usize)]) -> Option<usize> {
    let (start, end) = (node.start_byte(), node.end_byte());
    punch
        .iter()
        .position(|(ps, pe)| start >= *ps && end <= *pe && end > start)
}

fn punched_out(node: Node<'_>, punch: &[(usize, usize)]) -> bool {
    punch_holding(node, punch).is_some()
}

pub(crate) fn line_to_byte(source: &str, line: usize) -> Option<usize> {
    if line == 0 {
        return None;
    }
    let mut current = 1usize;
    for (idx, ch) in source.char_indices() {
        if current == line {
            return Some(idx);
        }
        if ch == '\n' {
            current += 1;
        }
    }
    if current == line {
        return Some(source.len());
    }
    None
}

pub(crate) fn encode_digest(serialized: &str) -> String {
    // § d1bc2zca5.b@5fa56
    use blake3::Hasher;
    const ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
    let mut hasher = Hasher::new();
    hasher.update(serialized.as_bytes());
    let mut xof = hasher.finalize_xof();
    let mut bits = [0u8; 4];
    xof.fill(&mut bits);
    let mut value = u32::from_be_bytes(bits) as u64;
    let mut out = String::with_capacity(5);
    for _ in 0..5 {
        let idx = (value & 0x1f) as usize;
        out.push(ALPHABET[idx] as char);
        value >>= 5;
    }
    out
}

#[cfg(test)]
mod lang_contracts {
    //! Per-language span digest contracts.
    //! Each submodule documents comment forms, marker wrappers, and span root AST kinds.

    use super::*;

    /// d0ta3jafx.n: a file name that is not UTF-8 is read like any other.
    #[cfg(unix)]
    #[test]
    fn a_file_name_that_is_not_utf8_picks_its_grammar() {
        use std::os::unix::ffi::OsStrExt;
        let path = Path::new(std::ffi::OsStr::from_bytes(b"src/caf\xe9.rs"));
        assert_eq!(lang_for_path(path).map(|lang| lang.id), Some("rust"));
    }

    #[test]
    fn a_conflict_marker_is_seven_signs_then_a_label_or_the_line_end() {
        for line in [
            "<<<<<<< HEAD",
            "<<<<<<<",
            "|||||||  base",
            "=======",
            "=======\r",
            ">>>>>>> feat\nx",
        ] {
            assert!(is_conflict_marker(line), "{line:?}");
        }
        for line in [
            "========",
            "<<<<<<<<",
            " =======",
            ">>>>>>>x",
            "a <<<<<<< b",
        ] {
            assert!(!is_conflict_marker(line), "{line:?}");
        }
    }

    fn assert_comment_invariant(lang: &LangSpec, clean: &str, commented: &str, marker_line: usize) {
        let a = mint_span_digest(lang, clean, marker_line, &[]).expect("clean digest");
        let b = mint_span_digest(lang, commented, marker_line, &[]).expect("commented digest");
        assert_eq!(a, b, "{}: comments must not move digest", lang.id);
    }

    fn assert_whitespace_invariant(lang: &LangSpec, a: &str, b: &str, marker_line: usize) {
        let da = mint_span_digest(lang, a, marker_line, &[]).expect("a digest");
        let db = mint_span_digest(lang, b, marker_line, &[]).expect("b digest");
        assert_eq!(da, db, "{}: whitespace must not move digest", lang.id);
    }

    mod rust {
        //! Wrappers: `//`, `/* */`, `#` (not in rust source for laws).
        //! Comments skipped: `line_comment`, `block_comment`, attributes.
        //! Span roots: `function_item`, `impl_item`, `block`, …
        use super::*;

        #[test]
        fn contract() {
            let src = "fn foo() {\n    return value;\n}\n";
            let commented = "fn foo() {\n    // line\n    /* block */\n    return   value;\n}\n";
            assert_comment_invariant(&RUST, src, commented, 1);
            assert_whitespace_invariant(&RUST, src, commented, 1);
        }

        #[test]
        fn pin_inside_block_is_that_block() {
            let src = "impl Project {\n    // pin\n    pub fn inner() {\n        // pin\n        value();\n    }\n}\n";
            let outer = span_bytes(&RUST, Path::new("a.rs"), src, 2).expect("impl");
            let inner = span_bytes(&RUST, Path::new("a.rs"), src, 4).expect("body");
            assert_eq!(
                &src[outer.0..outer.1],
                "impl Project {\n    // pin\n    pub fn inner() {\n        // pin\n        value();\n    }\n}"
            );
            assert_eq!(
                &src[inner.0..inner.1],
                "{\n        // pin\n        value();\n    }"
            );
        }

        #[test]
        fn pin_outside_construct_has_no_span() {
            let src = "// pin\nimpl Foo {}\n";
            assert!(span_bytes(&RUST, Path::new("a.rs"), src, 1).is_none());
            let src = "// pin\n#[inline]\nfn foo() {}\n";
            let (start, end) = span_bytes(&RUST, Path::new("a.rs"), src, 1).expect("fn");
            assert_eq!(&src[start..end], "#[inline]\nfn foo() {}");
        }

        #[test]
        fn explicit_end_bounds_a_stretch() {
            let src = "fn quote() {\n    setup();\n    // § abcdefgh1\n    price();\n    // § end abcdefgh1\n    teardown();\n}\n";
            let extent = span_bytes(&RUST, Path::new("a.rs"), src, 3).expect("explicit");
            let text = &src[extent.0..extent.1];
            assert!(text.contains("price();"));
            assert!(!text.contains("setup();"));
            assert!(!text.contains("teardown();"));
        }

        #[test]
        fn explicit_end_opens_a_span_outside_any_construct() {
            let src = "// § abcdefgh1\nconst A: u8 = 1;\nconst B: u8 = 2;\n// § end abcdefgh1\n";
            assert!(span_bytes(&RUST, Path::new("a.rs"), src, 1).is_some());
        }

        #[test]
        fn trailing_comma_is_formatting() {
            let flat = "fn f() {\n    // pin\n    save(a, b);\n}\n";
            let wrapped = "fn f() {\n    // pin\n    save(\n        a,\n        b,\n    );\n}\n";
            let one = mint_span_digest(&RUST, flat, 2, &[]).unwrap();
            assert_eq!(one, mint_span_digest(&RUST, wrapped, 2, &[]).unwrap());
            let call = "fn f() {\n    // pin\n    save(a, b);\n}\n";
            let dropped = "fn f() {\n    // pin\n    save(a);\n}\n";
            assert_ne!(
                mint_span_digest(&RUST, call, 2, &[]).unwrap(),
                mint_span_digest(&RUST, dropped, 2, &[]).unwrap()
            );
        }

        #[test]
        fn trailing_comma_in_a_macro_is_formatting() {
            let flat =
                "fn f() {\n    // pin\n    let v = vec![a, b];\n    assert_eq!(x, (y, z));\n}\n";
            let wrapped = "fn f() {\n    // pin\n    let v = vec![\n        a,\n        b,\n    ];\n    assert_eq!(x, (y, z,),);\n}\n";
            assert_eq!(
                mint_span_digest(&RUST, flat, 2, &[]).unwrap(),
                mint_span_digest(&RUST, wrapped, 2, &[]).unwrap()
            );
        }

        #[test]
        fn trailing_comma_in_a_user_macro_is_a_token() {
            // `macro_rules! m { ($a:expr) => {..}; ($a:expr,) => {..} }` tells the two apart.
            let one = "fn f() {\n    // pin\n    m!(0);\n}\n";
            let two = "fn f() {\n    // pin\n    m!(0,);\n}\n";
            assert_ne!(
                mint_span_digest(&RUST, one, 2, &[]).unwrap(),
                mint_span_digest(&RUST, two, 2, &[]).unwrap()
            );
        }

        #[test]
        fn a_one_tuple_in_a_macro_is_not_a_trailing_separator() {
            let tuple = "fn f() {\n    // pin\n    m!(x, (y,));\n}\n";
            let paren = "fn f() {\n    // pin\n    m!(x, (y));\n}\n";
            assert_ne!(
                mint_span_digest(&RUST, tuple, 2, &[]).unwrap(),
                mint_span_digest(&RUST, paren, 2, &[]).unwrap()
            );
        }

        #[test]
        fn grouping_block_is_the_close() {
            let src = "fn quote() {\n    setup();\n    {\n        // pin\n        price();\n    }\n    teardown();\n}\n";
            let extent = span_bytes(&RUST, Path::new("a.rs"), src, 4).expect("block");
            assert_eq!(
                &src[extent.0..extent.1],
                "{\n        // pin\n        price();\n    }"
            );
        }
    }

    mod python {
        //! Wrappers: `#` (laws use `//` in Rust; Python code uses `#`).
        //! Comments skipped: `comment`.
        //! Span roots: `function_definition`, `class_definition`, `block`.
        use super::*;

        #[test]
        fn contract() {
            let src = "def foo():\n    return value\n";
            let commented = "def foo():\n    # line\n    return   value\n";
            assert_comment_invariant(&PYTHON, src, commented, 1);
            assert_whitespace_invariant(&PYTHON, src, commented, 1);
        }
    }

    mod javascript {
        //! Wrappers: `//`, `/* */`.
        //! Comments skipped: `comment`, `html_comment` (JSX).
        //! Span roots: `function_declaration`, `class_declaration`, `export_statement`, `statement_block`, …
        use super::*;

        #[test]
        fn contract() {
            let src = "function foo() {\n  return value;\n}\n";
            let commented = "function foo() {\n  // line\n  /* block */\n  return   value;\n}\n";
            assert_comment_invariant(&JAVASCRIPT, src, commented, 1);
        }
    }

    mod typescript {
        //! Same comment and span contract as JavaScript on `.ts` files, plus `export_statement`.
        use super::*;

        #[test]
        fn contract() {
            let src = "function foo(): number {\n  return value;\n}\n";
            let commented = "function foo(): number {\n  // line\n  return   value;\n}\n";
            assert_comment_invariant(&TYPESCRIPT, src, commented, 1);
        }
    }

    mod tsx {
        //! TSX uses the `tsx` grammar; JSX comments use `{/* */}` inside tags.
        //! Span roots include `export_statement` for `export function` / `export class`.
        use super::*;

        #[test]
        fn contract() {
            let src = "export function Foo() {\n  return <span>ok</span>;\n}\n";
            let commented = "export function Foo() {\n  // line\n  return <span>ok</span>;\n}\n";
            assert_comment_invariant(&TSX, src, commented, 1);
        }
    }

    mod html {
        //! Wrappers: `<!-- -->`.
        //! Comments skipped: `comment`.
        //! Span roots: `element`, `script_element`, `style_element`.
        use super::*;

        #[test]
        fn contract() {
            let src = "<div>\n  value\n</div>\n";
            let commented = "<div>\n  <!-- line -->\n  value\n</div>\n";
            assert_comment_invariant(&HTML, src, commented, 1);
        }
    }

    mod css {
        //! Wrappers: `/* */`.
        //! Comments skipped: `comment`.
        //! Span roots: `rule_set`, `stylesheet`.
        use super::*;

        #[test]
        fn contract() {
            let src = ".a {\n  color: red;\n}\n";
            let commented = ".a {\n  /* line */\n  color:   red;\n}\n";
            assert_comment_invariant(&CSS, src, commented, 1);
        }
    }

    mod hcl {
        //! Wrappers: `#`, `//`, `/* */`.
        //! Comments skipped: `comment`.
        //! Span roots: `block`, `attribute`, `body`.
        use super::*;

        #[test]
        fn contract() {
            let src = "resource \"a\" \"b\" {\n  x = 1\n}\n";
            let commented = "resource \"a\" \"b\" {\n  # line\n  x = 1\n}\n";
            assert_comment_invariant(&HCL, src, commented, 1);
        }
    }

    mod yaml {
        //! Wrappers: `#`.
        //! Comments skipped: `comment`.
        //! Spans: the mapping entry or sequence item below the marker.
        use super::*;

        #[test]
        fn contract() {
            let src = "# pin\na:\n  b: 1\n";
            let commented = "# pin\na:\n  # line\n  b:   1 # trailing\n";
            assert_comment_invariant(&YAML, src, commented, 1);
            assert_whitespace_invariant(&YAML, src, commented, 1);
        }
    }

    mod cedar {
        //! Wrappers: `//`.
        //! Comments skipped: `comment`.
        //! Span roots: `policy`, `condition`, and a policy below a marker no policy holds.
        use super::*;

        #[test]
        fn contract() {
            let src = "// pin\npermit (principal, action, resource)\nwhen { context.a };\n";
            let commented = "// pin\npermit (principal, action, resource)\nwhen {\n  // line\n  context.a // trailing\n};\n";
            assert_comment_invariant(&CEDAR, src, commented, 1);
            assert_whitespace_invariant(&CEDAR, src, commented, 1);
        }
    }

    mod bash {
        //! Wrappers: `#`.
        //! Comments skipped: `comment`, the shebang included.
        //! Span roots: `function_definition`, `compound_statement`, `subshell`, `if_statement`, `do_group`, `case_item`.
        use super::*;

        #[test]
        fn contract() {
            let src = "#!/bin/sh\nfoo() {\n  echo value\n}\n";
            let commented = "#!/bin/bash\nfoo() {\n  # line\n  echo   value\n}\n";
            assert_comment_invariant(&BASH, src, commented, 2);
            assert_whitespace_invariant(&BASH, src, commented, 2);
        }

        #[test]
        fn pin_inside_body_is_the_body() {
            let src = "foo() {\n  # pin\n  echo value\n}\n";
            let extent = span_bytes(&BASH, Path::new("a.sh"), src, 2).expect("body");
            assert_eq!(&src[extent.0..extent.1], "{\n  # pin\n  echo value\n}");
        }

        #[test]
        fn pin_at_top_level_has_no_span() {
            let src = "# pin\necho value\n";
            assert!(span_bytes(&BASH, Path::new("a.sh"), src, 1).is_none());
        }
    }

    mod markdown {
        //! A product `.md`. Decision notes still forbid a digest.
        //! Span roots: `section`, `fenced_code_block`, `document`.
        use super::*;

        #[test]
        fn contract() {
            let src = "# Title\n\nhello\n";
            let spaced = "# Title\n\nhello   \n";
            assert_whitespace_invariant(&MARKDOWN, src, spaced, 1);
        }
    }

    #[test]
    fn every_code_ext_is_pinned() {
        for ext in crate::walk::CODE_EXTS {
            assert!(
                lang_for_extension(ext).is_some(),
                "extension `{ext}` has no pinned Tree-sitter grammar"
            );
        }
    }
}

#[cfg(test)]
#[path = "shape_cases/mod.rs"]
mod shape_cases;

#[cfg(test)]
mod placement_reads {
    use super::*;

    /// The 1-based lines of `bytes` in `source`.
    fn lines(source: &str, bytes: &[usize]) -> Vec<usize> {
        bytes
            .iter()
            .map(|&b| source[..b].matches('\n').count() + 1)
            .collect()
    }

    fn span_of(source: &str, first: &str, last: &str) -> (usize, usize) {
        let start = source.find(first).unwrap();
        let end = source.find(last).unwrap() + last.len();
        (start, end)
    }

    #[test]
    fn a_python_binding_is_used_after_its_span_and_a_mutated_list_too() {
        let lang = lang_for_path(Path::new("a.py")).unwrap();
        let source = "def pay(amount, account):\n    faults = []\n    limit = account.limit()\n    faults.append(limit)\n    check(amount, limit)\n    other = 3\n    return faults\n";
        let tree = parse_source(lang, source).unwrap();
        let span = span_of(source, "limit = account", "append(limit)");
        let uses = uses_after(lang, source, &tree, span, &[]);
        assert_eq!(lines(source, &uses), [5, 7]);
    }

    #[test]
    fn a_typescript_span_that_returns_names_the_calls_of_its_function_in_its_file() {
        let lang = lang_for_path(Path::new("a.ts")).unwrap();
        let source = "function limit(a: number): number {\n  const cap = 5;\n  return a > cap ? cap : a;\n}\nfunction pay(a: number) {\n  return limit(a) + 1;\n}\n";
        let tree = parse_source(lang, source).unwrap();
        let span = span_of(source, "return a >", "cap : a;");
        let callers = result_callers(lang, source, &tree, span, &[]);
        assert_eq!(lines(source, &callers), [6]);
        let kept = span_of(source, "const cap", "= 5;");
        assert!(result_callers(lang, source, &tree, kept, &[]).is_empty());
    }

    #[test]
    fn a_lua_span_that_returns_names_the_calls_of_its_function_in_its_file() {
        let lang = lang_for_path(Path::new("a.lua")).unwrap();
        let source = "local function limit(a)\n  local cap = 5\n  return math.min(a, cap)\nend\nlocal function pay(a)\n  return limit(a) + 1\nend\nprint(limit(2))\n";
        let tree = parse_source(lang, source).unwrap();
        let span = span_of(source, "return math", "cap)");
        let callers = result_callers(lang, source, &tree, span, &[]);
        assert_eq!(lines(source, &callers), [6, 8]);
        let kept = span_of(source, "local cap", "= 5");
        assert!(result_callers(lang, source, &tree, kept, &[]).is_empty());
        let names: Vec<(String, Reach)> = span_calls(source, &tree, span, &[])
            .into_iter()
            .map(|(name, _, reach)| (name, reach))
            .collect();
        assert_eq!(names, [("min".to_string(), Reach::Method)]);
    }

    #[test]
    fn a_lua_span_in_a_module_function_names_its_callers_by_the_module_path() {
        let lang = lang_for_path(Path::new("a.lua")).unwrap();
        for (sep, call) in [(".", "M.f()"), (":", "M:f()")] {
            let source = format!(
                "local M = {{}}\nfunction M{sep}f()\n  return 1\nend\nprint({call})\nprint(f())\n"
            );
            let tree = parse_source(lang, &source).unwrap();
            let span = span_of(&source, "return 1", "return 1");
            let callers = result_callers(lang, &source, &tree, span, &[]);
            assert_eq!(lines(&source, &callers), [5], "{source}");
        }
    }

    #[test]
    fn a_rust_call_with_type_arguments_is_a_caller() {
        let source =
            "fn cap<T>(a: T) -> bool {\n    a > 5\n}\nfn one() {\n    let x = cap::<u32>(1);\n}\n";
        let tree = parse_source(&RUST, source).unwrap();
        let span = span_of(source, "    a > 5", "    a > 5");
        let callers = result_callers(&RUST, source, &tree, span, &[]);
        assert_eq!(lines(source, &callers), [5]);
    }

    #[test]
    fn a_rust_span_names_each_call_by_its_last_name() {
        let lang = lang_for_path(Path::new("a.rs")).unwrap();
        let source = "fn pay(a: u32, account: &Account) {\n    let limit = account.limit();\n    crate::check::run(a, limit);\n}\n";
        let tree = parse_source(lang, source).unwrap();
        let span = span_of(source, "let limit", "limit);");
        let names: Vec<(String, Reach)> = span_calls(source, &tree, span, &[])
            .into_iter()
            .map(|(name, _, reach)| (name, reach))
            .collect();
        assert_eq!(
            names,
            [
                ("limit".to_string(), Reach::Method),
                ("run".to_string(), Reach::Free)
            ]
        );
    }
}
