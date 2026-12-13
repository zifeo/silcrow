//! A second reading of the same span. Keep tree structure and exact leaves so
//! a normalisation shared by the complete and shape walks cannot hide a change.
use super::*;

#[derive(Debug, PartialEq, Eq)]
enum Syntax<'a> {
    Leaf(u16, &'a [u8]),
    Branch(u16, Vec<Self>),
}

fn witness<'a>(lang: &LangSpec, source: &'a str, line: usize) -> Vec<Syntax<'a>> {
    fn collect_syntax<'a>(
        node: Node<'_>,
        bytes: &'a [u8],
        (start, end): (usize, usize),
        out: &mut Vec<Syntax<'a>>,
    ) {
        if node.end_byte() <= start || node.start_byte() >= end {
            return;
        }
        if node.child_count() == 0 {
            let leaf = &bytes[start.max(node.start_byte())..end.min(node.end_byte())];
            out.push(Syntax::Leaf(node.kind_id(), leaf));
            return;
        }
        let mut children = Vec::new();
        for child in node.children(&mut node.walk()) {
            collect_syntax(child, bytes, (start, end), &mut children);
        }
        // Ancestors outside the cut do not belong to this span.
        if start <= node.start_byte() && node.end_byte() <= end {
            out.push(Syntax::Branch(node.kind_id(), children));
        } else {
            out.extend(children);
        }
    }

    let tree = parse(lang, source).unwrap();
    assert!(!tree.root_node().has_error(), "{source}");
    let range = span_range(lang, source, &tree, line).unwrap();
    let mut syntax = Vec::new();
    collect_syntax(tree.root_node(), source.as_bytes(), range, &mut syntax);
    assert!(!syntax.is_empty());
    syntax
}

#[test]
fn compare_raw_syntax_with_both_pin_walks() {
    let changes = |lang: &LangSpec, before: &str, after: &str, line| {
        let (a, b) = (pair(lang, before, line), pair(lang, after, line));
        (
            witness(lang, before, line) != witness(lang, after, line),
            a.complete != b.complete,
            a.shape != b.shape,
        )
    };
    let code = "fn f() { let n = 500; save(n > 1); }\n";
    for (from, to) in [("500", "501"), (">", ">="), ("1", "2")] {
        assert_eq!(
            changes(&RUST, code, &code.replace(from, to), 1),
            (true, true, true)
        );
    }
    // Same tokens, different parents. Moving the return changes the outcome.
    let guarded = "def f(x):\n    if x:\n        save(x)\n        return True\n";
    let always = guarded.replace("        return", "    return");
    assert_eq!(changes(&PYTHON, guarded, &always, 1), (true, true, true));
    let message = "fn f() { save(\"a b\"); }\n";
    assert_eq!(
        changes(&RUST, message, &message.replace("a b", "a  b"), 1),
        (true, true, true)
    );

    // Intentional differences. Comments and local spellings survive in the raw tree.
    let commented = code.replace("save", "/* why */ save");
    assert_eq!(changes(&RUST, code, &commented, 1), (true, false, false));
    let renamed = code.replace("n =", "total =").replace("(n >", "(total >");
    assert_eq!(changes(&RUST, code, &renamed, 1), (true, true, false));
    let spaced = code.replace("n >", "n    >");
    assert_eq!(changes(&RUST, code, &spaced, 1), (false, false, false));
    let outside = format!("{code}fn other() {{ save(1); }}\n");
    assert_eq!(
        changes(&RUST, &outside, &outside.replace("save(1)", "save(2)"), 1),
        (false, false, false)
    );
}
