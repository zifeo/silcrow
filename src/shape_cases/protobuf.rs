use super::*;

const LAYOUT: &str = concat!(
    "// it's the layout\n",
    "// pin\n",
    "syntax = \"proto3\";\n",
    "\n",
    "package a.layout.v1;\n",
    "\n",
    "import \"google/protobuf/any.proto\";\n",
    "\n",
    "// pin\n",
    "message Start {\n",
    "  string workflow = 1;\n",
    "  // pin\n",
    "  optional uint32 version = 2;\n",
    "  // § one abcdefgh1\n",
    "  repeated string carried = 11;\n",
    "  reserved 10;\n",
    "  oneof kind {\n",
    "    // § one abcdefgh1\n",
    "    bytes json = 3;\n",
    "    bytes raw = 4;\n",
    "  }\n",
    "}\n",
    "\n",
    "enum Status {\n",
    "  // pin\n",
    "  STATUS_UNSPECIFIED = 0;\n",
    "  STATUS_DONE = 1;\n",
    "}\n",
    "\n",
    "service Runs {\n",
    "  // § one abcdefgh1\n",
    "  rpc Get(Start) returns (Start);\n",
    "}\n",
);

fn spanned(src: &str, line: usize) -> Option<&str> {
    let tree = parse(&PROTOBUF, src).expect("parse");
    span_range(&PROTOBUF, src, &tree, line).map(|(s, e)| &src[s..e])
}

fn between<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
    let start = src.find(from).unwrap();
    &src[start..start + src[start..].find(to).unwrap() + to.len()]
}

#[test]
fn a_marker_at_the_top_spans_the_file_and_one_above_an_item_spans_the_item() {
    assert!(!parse(&PROTOBUF, LAYOUT).unwrap().root_node().has_error());
    assert_eq!(spanned(LAYOUT, 2), Some(LAYOUT));
    let start = between(LAYOUT, "message Start", "  }\n}");
    assert_eq!(spanned(LAYOUT, 9), Some(start));
    assert_eq!(spanned(LAYOUT, 12), Some(start));
    assert_eq!(spanned(LAYOUT, 14), Some("repeated string carried = 11;"));
    assert_eq!(spanned(LAYOUT, 18), Some("bytes json = 3;"));
    assert_eq!(
        spanned(LAYOUT, 25),
        Some(between(LAYOUT, "enum Status", "= 1;\n}"))
    );
    assert_eq!(spanned(LAYOUT, 31), Some("rpc Get(Start) returns (Start);"));
    // Above a statement that is no item, a marker the file alone holds spans the file.
    let package = LAYOUT.replace("package a", "// pin\npackage a");
    assert_eq!(spanned(&package, 5), Some(package.as_str()));
    let service = LAYOUT.replace("service Runs", "// pin\nservice Runs");
    assert_eq!(
        spanned(&service, 30),
        Some(between(&service, "service Runs", "(Start);\n}"))
    );
}

#[test]
fn a_one_marker_spans_an_option_of_an_rpc() {
    let src = "service Runs {\n  rpc Get(A) returns (B) {\n    // § one abcdefgh1\n    option deadline = 5;\n  }\n}\n";
    assert_eq!(spanned(src, 3), Some("option deadline = 5;"));
}

/// The encoding reads a field's number and type, and JSON and the generated code its name.
#[test]
fn a_number_type_or_name_drifts_and_a_comment_or_layout_does_not() {
    for (from, to) in [
        ("version = 2", "version = 5"),
        ("uint32 version", "uint64 version"),
        ("uint32 version", "uint32 release"),
        ("optional uint32", "uint32"),
        ("reserved 10", "reserved 9"),
        ("json = 3", "json = 5"),
        ("message Start", "message Begin"),
    ] {
        moves(&PROTOBUF, LAYOUT, &LAYOUT.replace(from, to), 12);
    }
    moves(
        &PROTOBUF,
        LAYOUT,
        &LAYOUT.replace("DONE = 1", "DONE = 2"),
        25,
    );
    moves(
        &PROTOBUF,
        LAYOUT,
        &LAYOUT.replace("any.proto", "struct.proto"),
        2,
    );
    moves(
        &PROTOBUF,
        LAYOUT,
        &LAYOUT.replace("returns (Start)", "returns (stream Start)"),
        31,
    );
    stays(
        &PROTOBUF,
        LAYOUT,
        &LAYOUT
            .replace("it's the layout", "the layout")
            .replace("  string workflow = 1;", "  string   workflow =1 ;")
            .replace(
                "    // § one abcdefgh1\n    bytes json",
                "    // a value\n    bytes json",
            ),
        12,
    );
    stays(
        &PROTOBUF,
        LAYOUT,
        &LAYOUT.replace("DONE = 1", "DONE = 2"),
        12,
    );
    every_byte_reaches_the_walk(&PROTOBUF, LAYOUT, 12);
}
