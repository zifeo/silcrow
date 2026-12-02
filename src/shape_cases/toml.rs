use super::*;

const SETTINGS: &str = "# Shop settings\ntitle = \"shop\"\n\n[server]\n# pin\nport = 8080\nhost = \"0.0.0.0\" # bind all\n\n# pin\n[limits]\nrate = 10\nburst = 20\n\n[[plugins]]\n# pin\nname = \"audit\"\nnotes = \"\"\"\n# §\n\"\"\"\ndeps = [\n  # pin\n  \"a\",\n]\n";

fn spanned(src: &str, line: usize) -> Option<&str> {
    let tree = parse(&TOML, src).expect("parse");
    span_range(&TOML, src, &tree, line).map(|(s, e)| &src[s..e])
}

#[test]
fn a_marker_spans_the_pair_or_table_below_it() {
    assert!(!parse(&TOML, SETTINGS).unwrap().root_node().has_error());
    assert_eq!(spanned(SETTINGS, 5), Some("port = 8080"));
    assert_eq!(
        spanned(SETTINGS, 9),
        Some("[limits]\nrate = 10\nburst = 20")
    );
    assert_eq!(spanned(SETTINGS, 15), Some("name = \"audit\""));
    assert_eq!(spanned(SETTINGS, 21), None, "inside an array");
    let above = SETTINGS.replace("\n[[plugins]]", "\n# pin\n[[plugins]]");
    assert!(spanned(&above, 14).is_some_and(|s| s.starts_with("[[plugins]]\n# pin\nname")));
}

#[test]
fn an_edit_of_the_spanned_member_drifts_and_one_of_a_sibling_does_not() {
    moves(&TOML, SETTINGS, &SETTINGS.replace("8080", "8081"), 5);
    stays(
        &TOML,
        SETTINGS,
        &SETTINGS.replace("0.0.0.0", "127.0.0.1"),
        5,
    );
    for (from, to) in [("burst = 20", "burst = 30"), ("[limits]", "[limit]")] {
        moves(&TOML, SETTINGS, &SETTINGS.replace(from, to), 9);
    }
    stays(&TOML, SETTINGS, &SETTINGS.replace("8080", "8081"), 9);
    stays(
        &TOML,
        SETTINGS,
        &SETTINGS.replace("\"audit\"", "\"trace\""),
        9,
    );
    every_byte_reaches_the_walk(&TOML, SETTINGS, 9);
    every_byte_reaches_the_walk(&TOML, SETTINGS, 5);
}

/// [kv22y3ap6.jc]: the pin of a pair reads the header of its table, so renaming the table or
/// opening another one above the pair drifts it.
#[test]
fn a_pair_reads_the_header_of_its_table() {
    for (from, to, line) in [
        ("[server]", "[backend]", 5),
        ("\n[server]\n", "[server]\n[backend]\n", 5),
        ("[[plugins]]", "[[plugin]]", 15),
    ] {
        moves(&TOML, SETTINGS, &SETTINGS.replace(from, to), line);
    }
    stays(&TOML, SETTINGS, &SETTINGS.replace("[limits]", "[limit]"), 5);
    stays(
        &TOML,
        SETTINGS,
        &SETTINGS.replace("[server]", "[server] # the API"),
        5,
    );
}

#[test]
fn comments_and_whitespace_do_not_drift() {
    let edited = SETTINGS
        .replace("port = 8080", "port=8080")
        .replace("rate = 10\n", "rate   =   10 # per second\n\n")
        .replace("# bind all", "# every interface")
        .replace("# Shop settings", "# Settings");
    for line in [5, 9] {
        stays(&TOML, SETTINGS, &edited, line);
    }
}

#[test]
fn a_marker_line_inside_a_multi_line_string_is_text() {
    let marked = SETTINGS.replace("# §\n", "# § abcdefgh1\n");
    let tree = parse(&TOML, &marked).expect("parse");
    let literal = literal_lines(&TOML, &marked, &tree);
    let lines: Vec<usize> = (0..literal.len()).filter(|&i| literal[i]).collect();
    assert_eq!(lines, [17]);
}
