use super::*;

const POLICY: &str = "// Staff can't read drafts.\n// pin\n@id(\"p1\")\npermit (\n  principal == User::\"alice\",\n  action in [Action::\"view\", Action::\"edit\"],\n  resource\n)\nwhen {\n  // pin\n  resource.owner == principal &&\n  context.ip.isInRange(ip(\"10.0.0.0/8\"))\n}\nunless { principal has banned };\n";

fn spanned(src: &str, line: usize) -> Option<&str> {
    let tree = parse(&CEDAR, src).expect("parse");
    span_range(&CEDAR, src, &tree, line).map(|(s, e)| &src[s..e])
}

#[test]
fn a_marker_spans_its_condition_or_the_policy_below_it() {
    assert!(!parse(&CEDAR, POLICY).unwrap().root_node().has_error());
    assert_eq!(
        spanned(POLICY, 2),
        Some(&POLICY[POLICY.find("@id").unwrap()..POLICY.len() - 1])
    );
    assert_eq!(
        spanned(POLICY, 10),
        Some("when {\n  // pin\n  resource.owner == principal &&\n  context.ip.isInRange(ip(\"10.0.0.0/8\"))\n}")
    );
    let one = POLICY.replace("// pin\n@id", "// § one abcdefgh1\n@id");
    assert_eq!(spanned(&one, 2), spanned(POLICY, 2));
}

#[test]
fn an_apostrophe_in_a_comment_opens_no_string() {
    let tree = parse(&CEDAR, POLICY).expect("parse");
    let with_marker = POLICY.replace("// pin", "// § abcdefgh1");
    let marked = parse(&CEDAR, &with_marker).expect("parse");
    assert!(literal_lines(&CEDAR, &with_marker, &marked)
        .iter()
        .all(|line| !line));
    assert!(literal_ranges(&CEDAR, &tree)
        .iter()
        .all(|&(s, _)| s > POLICY.find("@id").unwrap()));
}

#[test]
fn a_condition_change_moves_and_a_reformat_stays() {
    for (from, to) in [
        ("owner == principal", "owner != principal"),
        ("principal == User", "principal in User"),
        ("\"alice\"", "\"bob\""),
        ("permit", "forbid"),
        ("10.0.0.0/8", "10.0.0.0/16"),
        ("has banned", "has blocked"),
        ("\"p1\"", "\"p2\""),
    ] {
        moves(&CEDAR, POLICY, &POLICY.replace(from, to), 2);
    }
    moves(&CEDAR, POLICY, &POLICY.replace("&&", "||"), 10);
    let reformatted = POLICY
        .replace("Staff can't read drafts.", "Other prose.")
        .replace("&&\n  context", "&& context")
        .replace(
            "[Action::\"view\", Action::\"edit\"]",
            "[ Action::\"view\",Action::\"edit\" ]",
        );
    stays(&CEDAR, POLICY, &reformatted, 2);
    stays(&CEDAR, POLICY, &reformatted, 10);
    every_byte_reaches_the_walk(&CEDAR, POLICY, 2);
}
