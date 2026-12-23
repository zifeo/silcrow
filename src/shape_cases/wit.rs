use super::*;

const WORLD: &str = concat!(
    "// pin\n",
    "package a:wasm@0.1.0;\n",
    "\n",
    "/// The verbs, it's said.\n",
    "interface context {\n",
    "    /// A failure.\n",
    "    record failure {\n",
    "        kind: string,\n",
    "        // pin\n",
    "        message: string,\n",
    "    }\n",
    "\n",
    "    resource call {\n",
    "        /// Taken once.\n",
    "        take: func() -> option<result<string, failure>>;\n",
    "    }\n",
    "\n",
    "    // § one abcdefgh1\n",
    "    wait: func(calls: list<borrow<call>>) -> list<u32>;\n",
    "\n",
    "    enum level {\n",
    "        // pin\n",
    "        trace,\n",
    "        debug,\n",
    "    }\n",
    "}\n",
    "\n",
    "// pin\n",
    "world module {\n",
    "    import context;\n",
    "    export run: func(input: string) -> result<string, string>;\n",
    "}\n",
);

fn spanned(src: &str, line: usize) -> Option<&str> {
    let tree = parse(&WIT, src).expect("parse");
    span_range(&WIT, src, &tree, line).map(|(s, e)| &src[s..e])
}

fn between<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
    let start = src.find(from).unwrap();
    &src[start..start + src[start..].find(to).unwrap() + to.len()]
}

#[test]
fn a_marker_at_the_top_spans_the_file_and_one_above_an_item_spans_the_item() {
    assert!(!parse(&WIT, WORLD).unwrap().root_node().has_error());
    assert_eq!(spanned(WORLD, 1), Some(WORLD));
    assert_eq!(
        spanned(WORLD, 9),
        Some(between(WORLD, "record failure", "string,\n    }"))
    );
    assert_eq!(
        spanned(WORLD, 18),
        Some("wait: func(calls: list<borrow<call>>) -> list<u32>;")
    );
    assert_eq!(
        spanned(WORLD, 22),
        Some(between(WORLD, "enum level", "debug,\n    }"))
    );
    assert_eq!(
        spanned(WORLD, 28),
        Some(between(WORLD, "world module", "string>;\n}"))
    );
    let doc = WORLD.replace("// pin\nworld", "/// The world.\n// pin\nworld");
    assert!(spanned(&doc, 29).is_some_and(|s| s.starts_with("world module")));
    let interface = WORLD.replace("/// The verbs, it's said.\n", "// pin\n");
    assert!(spanned(&interface, 4).is_some_and(|s| s.starts_with("interface context {")));
}

/// A gate or an external id is a sibling of its item in the grammar, and part of it in a span.
#[test]
fn a_one_marker_spans_a_gated_item_and_a_member_of_a_nested_package() {
    let gated = "interface i {\n  // § one abcdefgh1\n  @since(version = 0.2.0)\n  get: func() -> u32;\n}\n";
    assert_eq!(
        spanned(gated, 2),
        Some("@since(version = 0.2.0)\n  get: func() -> u32;")
    );
    moves(&WIT, gated, &gated.replace("u32", "string"), 2);
    let nested = "package a:b {\n  // § one abcdefgh1\n  interface i { f: func(); }\n}\n";
    assert_eq!(spanned(nested, 2), Some("interface i { f: func(); }"));
    let external = "interface i {\n  // pin\n  @external-id(\"a b\")\n  f: func();\n}\n";
    moves(&WIT, external, &external.replace("a b", "a  b"), 2);
}

#[test]
fn a_type_or_name_drifts_and_a_doc_comment_or_layout_does_not() {
    for (from, to) in [
        ("message: string", "message: u32"),
        ("message: string", "text: string"),
        ("record failure", "record fault"),
        ("kind: string,\n", "kind: string,\n        code: u8,\n"),
    ] {
        moves(&WIT, WORLD, &WORLD.replace(from, to), 9);
    }
    moves(&WIT, WORLD, &WORLD.replace("list<u32>", "list<u64>"), 18);
    moves(&WIT, WORLD, &WORLD.replace("debug,", "info,"), 22);
    moves(
        &WIT,
        WORLD,
        &WORLD.replace("import context", "export context"),
        28,
    );
    moves(&WIT, WORLD, &WORLD.replace("@0.1.0", "@0.2.0"), 1);
    let documented = WORLD
        .replace(
            "/// The verbs, it's said.\n",
            "/// Other verbs.\n/// Two lines.\n",
        )
        .replace("/// A failure.", "/** A fault. */")
        .replace("/// Taken once.", "/// Taken at most once.")
        .replace("        kind: string,", "        kind:    string,");
    stays(&WIT, WORLD, &documented, 9);
    stays(&WIT, WORLD, &documented, 1);
    every_byte_reaches_the_walk(&WIT, WORLD, 9);
}

#[test]
fn the_sides_of_a_result_and_a_gate_move() {
    let item = |i: &str| format!("interface a {{\n  // pin\n  {i}\n}}\n");
    for (one, two) in [
        ("f: func() -> result<a, b>;", "f: func() -> result<b, a>;"),
        ("f: func() -> result<_, b>;", "f: func() -> result<b>;"),
        ("f: func(a: borrow<r>);", "f: func(a: r);"),
        (
            "@since(version = 1.0.0)\n  f: func();",
            "@since(version = 2.0.0)\n  f: func();",
        ),
        ("record r { a: u8, b: u8 }", "record r { b: u8, a: u8 }"),
    ] {
        moves(&WIT, &item(one), &item(two), 2);
    }
    stays(
        &WIT,
        &item("record r { a: u8, b: u8 }"),
        &item("record r { a: u8, b: u8, }"),
        2,
    );
}
