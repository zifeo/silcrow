use super::*;

#[test]
fn type_change_is_technical() {
    let a = "export function f(x: number) { return save(x); }\n";
    let b = "export function f(x: string) { return save(x); }\n";
    let pa = pair(&TSX, a, 1);
    let pb = pair(&TSX, b, 1);
    assert_ne!(pa.complete, pb.complete);
    assert_eq!(pa.shape, pb.shape);
}

#[test]
fn arg_plus_one_moves() {
    let a = "export function f(x: number) { return save(x); }\n";
    let b = "export function f(x: number) { return save(x + 1); }\n";
    let pa = pair(&TSX, a, 1);
    let pb = pair(&TSX, b, 1);
    assert_ne!(pa.complete, pb.complete);
    assert_ne!(pa.shape, pb.shape);
}

#[test]
fn callee_rename_moves() {
    let a = "export function f(x: number) { return save(x); }\n";
    let b = "export function f(x: number) { return log(x); }\n";
    assert_ne!(pair(&TSX, a, 1).shape, pair(&TSX, b, 1).shape);
}

#[test]
fn jsx_tag_rename_moves() {
    let a = "export function f(x: number) { return <span>{x}</span>; }\n";
    let b = "export function f(x: number) { return <div>{x}</div>; }\n";
    let pa = pair(&TSX, a, 1);
    let pb = pair(&TSX, b, 1);
    assert_ne!(pa.complete, pb.complete);
    assert_ne!(pa.shape, pb.shape);
}

/// A lowercase tag names an element of the page, never the local of the same name.
#[test]
fn a_tag_that_bears_the_name_of_a_local_is_no_read_of_it() {
    let f = |tag: &str, name: &str| {
        let src = format!("export function f(p: P) {{ const {name} = p.text; return <{tag}>{{{name}}}</{tag}>; }}\n");
        pair(&TSX, &src, 1).shape
    };
    assert_ne!(f("code", "code"), f("title", "title"));
    assert_eq!(f("code", "code"), f("code", "text"));
}

#[test]
fn local_rename_stays() {
    let a = "export function f(x: number) { return <span>{x}</span>; }\n";
    let b = "export function f(y: number) { return <span>{y}</span>; }\n";
    assert_eq!(pair(&TSX, a, 1).shape, pair(&TSX, b, 1).shape);
}

#[test]
fn swapped_props_move() {
    let a = "export function f(a: number, b: number) { return <Pay from={a} to={b} />; }\n";
    let b = "export function f(a: number, b: number) { return <Pay from={b} to={a} />; }\n";
    assert_ne!(pair(&TSX, a, 1).shape, pair(&TSX, b, 1).shape);
}

#[test]
fn body_marker_reads_the_parameter_default() {
    let a = "function f(days = 14) {\n  renew(days);\n}\n";
    let b = "function f(days = 30) {\n  renew(days);\n}\n";
    let at = |s: &str| pair(&TSX, s, 2).shape;
    assert_ne!(at(a), at(b));
}

#[test]
fn a_tagged_template_with_type_arguments_parses_and_its_types_are_technical() {
    let bare =
        "function f(sql: Q) {\n  // pin\n  return sql`select id from users where id = ${1}`;\n}\n";
    let typed = "function f(sql: Q) {\n  // pin\n  return sql<Array<Usér>>`select id from users where id = ${1}`;\n}\n";
    let other = "function f(sql: Q) {\n  // pin\n  return sql<Row>`select id from users where id = ${1}`;\n}\n";
    let moved = "function f(sql: Q) {\n  // pin\n  return sql<Row>`select id from users where id = ${2}`;\n}\n";
    assert!(!parse(&TSX, typed).unwrap().root_node().has_error());
    let (a, b) = (pair(&TSX, typed, 2), pair(&TSX, other, 2));
    assert_ne!(a.complete, b.complete);
    assert_eq!(a.shape, b.shape);
    assert_eq!(a.shape, pair(&TSX, bare, 2).shape);
    assert_ne!(b.shape, pair(&TSX, moved, 2).shape);
}

#[test]
fn a_comparison_before_a_parenthesis_keeps_its_operators() {
    let src = "function f(a: number, b: number) {\n  // pin\n  return a < b && b > (a + 1);\n}\n";
    assert!(!parse(&TSX, src).unwrap().root_node().has_error());
    let swapped =
        "function f(a: number, b: number) {\n  // pin\n  return a > b && b < (a + 1);\n}\n";
    assert_ne!(pair(&TSX, src, 2).shape, pair(&TSX, swapped, 2).shape);
}

/// A card whose JSX child on line 5 carries a marker: `{/* pin */}` on line 4.
const CARD: &str = "export function Card({ user }: Props) {\n  return (\n    <div>\n      {/* pin */}\n      <Approve user={user} limit={500} />\n      <Footer note=\"thanks\" />\n    </div>\n  );\n}\n";

/// The text of the span of the marker on 1-based `line`, or `None` when it spans nothing.
fn spanned(lang: &LangSpec, src: &str, line: usize) -> Option<String> {
    let tree = parse(lang, src).expect("parse");
    span_range(lang, src, &tree, line).map(|(start, end)| src[start..end].to_string())
}

#[test]
fn a_jsx_marker_spans_the_child_right_below_it() {
    // § rr512n5e2.k@y6ysa
    assert_eq!(
        spanned(&TSX, CARD, 4).as_deref(),
        Some("<Approve user={user} limit={500} />")
    );
    let element = "function F() {\n  return (\n    <ul>\n      {/* pin */}\n      {/* note */}\n\n      <li className=\"x\">\n        {count}\n      </li>\n      <li />\n    </ul>\n  );\n}\n";
    assert_eq!(
        spanned(&TSX, element, 4).as_deref(),
        Some("<li className=\"x\">\n        {count}\n      </li>")
    );
    let container = "function F() {\n  return (\n    <>\n      {/* pin */}\n      {open && <Menu />}\n    </>\n  );\n}\n";
    assert_eq!(
        spanned(&TSX, container, 4).as_deref(),
        Some("{open && <Menu />}")
    );
    let jsx = CARD.replace(": Props", "");
    assert_eq!(
        spanned(&JAVASCRIPT, &jsx, 4).as_deref(),
        Some("<Approve user={user} limit={500} />")
    );
}

#[test]
fn a_jsx_marker_with_no_child_below_it_spans_nothing() {
    let last = "function F() {\n  return (\n    <div>\n      <A />\n      {/* pin */}\n    </div>\n  );\n}\n";
    assert_eq!(spanned(&TSX, last, 5), None);
    let text =
        "function F() {\n  return (\n    <p>\n      {/* pin */}\n      Hello\n    </p>\n  );\n}\n";
    assert_eq!(spanned(&TSX, text, 4), None);
}

#[test]
fn a_prop_of_the_child_moves_a_jsx_pin_and_a_sibling_after_it_or_a_reformat_does_not() {
    moves(&TSX, CARD, &CARD.replace("limit={500}", "limit={1000}"), 4);
    moves(&TSX, CARD, &CARD.replace("<Approve ", "<Reject "), 4);
    stays(&TSX, CARD, &CARD.replace("thanks", "bye"), 4);
    stays(
        &TSX,
        CARD,
        &CARD.replace(
            "<Footer note=\"thanks\" />",
            "<Footer note=\"thanks\" />\n      <Extra />",
        ),
        4,
    );
    let reformatted = CARD.replace(
        "<Approve user={user} limit={500} />",
        "<Approve\n        user={user}\n        limit={500}\n      />",
    );
    stays(&TSX, CARD, &reformatted, 4);
    // A JSX comment elsewhere in the function is a comment: it moves no pin.
    let noted = CARD.replace("<div>\n", "<div>\n      {/* a note */}\n");
    assert_eq!(pair(&TSX, CARD, 4), pair(&TSX, &noted, 5));
}
