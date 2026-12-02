use super::*;

const UNIT: &str = "# Shop worker\n[Unit]\nDescription=Shop worker\nAfter=network.target\n\n[Service]\n# pin\nExecStart=/usr/bin/shop \\\n    --port 8080 \\\n    --mode \"a  b\"\nRestart=always\n; pin\nEnvironment=TIER=web\n\n# pin\n[Install]\nWantedBy=multi-user.target\n";

fn spanned(src: &str, line: usize) -> Option<&str> {
    let tree = parse(&INI, src).expect("parse");
    span_range(&INI, src, &tree, line).map(|(s, e)| &src[s..e])
}

#[test]
fn a_marker_spans_the_directive_or_section_below_it() {
    assert!(!parse(&INI, UNIT).unwrap().root_node().has_error());
    assert_eq!(
        spanned(UNIT, 7),
        Some("ExecStart=/usr/bin/shop \\\n    --port 8080 \\\n    --mode \"a  b\"")
    );
    assert_eq!(spanned(UNIT, 12), Some("Environment=TIER=web"));
    assert_eq!(
        spanned(UNIT, 15),
        Some("[Install]\nWantedBy=multi-user.target")
    );
    let inside = UNIT.replace("    --mode", "# § abcdefgh1\n    --mode");
    assert_eq!(spanned(&inside, 10), None, "inside a continued directive");
    let section = UNIT.replace("\n[Service]", "\n# pin\n[Service]");
    assert!(spanned(&section, 6).is_some_and(
        |s| s.starts_with("[Service]\n# pin\nExecStart") && s.ends_with("Environment=TIER=web")
    ));
}

#[test]
fn an_edit_of_the_spanned_member_drifts_and_one_of_a_sibling_does_not() {
    for (from, to) in [
        ("8080", "8081"),
        ("\"a  b\"", "\"a b\""),
        ("shop \\\n", "shop\\\n"),
        ("ExecStart=", "ExecStartPre="),
    ] {
        moves(&INI, UNIT, &UNIT.replace(from, to), 7);
    }
    stays(&INI, UNIT, &UNIT.replace("Restart=always", "Restart=no"), 7);
    stays(&INI, UNIT, &UNIT.replace("TIER=web", "TIER=api"), 7);
    moves(&INI, UNIT, &UNIT.replace("multi-user", "graphical"), 15);
    stays(&INI, UNIT, &UNIT.replace("8080", "8081"), 15);
    every_byte_reaches_the_walk(&INI, UNIT, 7);
    every_byte_reaches_the_walk(&INI, UNIT, 15);
}

/// [kv22y3ap6.jc]: the pin of a directive reads the header of its section, so renaming the
/// section or opening another one above the directive drifts it.
#[test]
fn a_directive_reads_the_header_of_its_section() {
    moves(&INI, UNIT, &UNIT.replace("[Service]", "[Socket]"), 7);
    moves(
        &INI,
        UNIT,
        &UNIT.replace("\n[Service]\n", "[Service]\n[X-Extra]\n"),
        7,
    );
    stays(&INI, UNIT, &UNIT.replace("[Unit]", "[X-Unit]"), 7);
}

#[test]
fn comments_and_whitespace_do_not_drift() {
    let edited = UNIT
        .replace("# Shop worker", "# Worker")
        .replace("Restart=always\n; pin", "Restart=always\n;   pin")
        .replace("WantedBy=", "  WantedBy=");
    for line in [7, 15] {
        stays(&INI, UNIT, &edited, line);
    }
    let noted = UNIT.replace("    --port 8080 \\\n", "    --port 8080 \\\n; a note\n");
    assert!(spanned(&noted, 7).is_some_and(|s| s.contains("; a note\n    --mode")));
    stays(&INI, UNIT, &noted, 7);
}

#[test]
fn no_line_of_a_unit_opens_inside_a_string() {
    let marked = UNIT.replace("TIER=web", "TIER=web # § abcdefgh1");
    let tree = parse(&INI, &marked).expect("parse");
    assert!(literal_lines(&INI, &marked, &tree).iter().all(|l| !l));
}
