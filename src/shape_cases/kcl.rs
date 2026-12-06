use super::*;

const SHOP: &str = concat!(
    "import regex\n",
    "\n",
    "schema Shop:\n",
    "    \"\"\"A shop.\"\"\"\n",
    "    name: str\n",
    "    # § one abcdefgh1\n",
    "    replicas: int = 1\n",
    "    labels?: {str:str} = {}\n",
    "\n",
    "    check:\n",
    "        # § one abcdefgh1\n",
    "        replicas >= 1, \"at least one\"\n",
    "        regex.match(name, r\"^[a-z]+$\")\n",
    "\n",
    "# pin\n",
    "rule Small for Shop:\n",
    "    replicas < 10\n",
    "\n",
    "scale = lambda n: int -> int {\n",
    "    m = n * 2\n",
    "    # pin\n",
    "    m + 1\n",
    "}\n",
    "notes = \"\"\"\n",
    "# §\n",
    "\"\"\"\n",
);

fn spanned(src: &str, line: usize) -> Option<&str> {
    let tree = parse(&KCL, src).expect("parse");
    span_range(&KCL, src, &tree, line).map(|(s, e)| &src[s..e])
}

#[test]
fn a_marker_spans_its_construct_and_a_one_marker_the_member_below_it() {
    assert!(!parse(&KCL, SHOP).unwrap().root_node().has_error());
    assert_eq!(spanned(SHOP, 6), Some("replicas: int = 1"));
    assert_eq!(spanned(SHOP, 11), Some("replicas >= 1, \"at least one\""));
    assert_eq!(
        spanned(SHOP, 15),
        Some("rule Small for Shop:\n    replicas < 10")
    );
    assert_eq!(spanned(SHOP, 21), Some("m = n * 2\n    # pin\n    m + 1"));
    let plain = SHOP.replace(
        "    # § one abcdefgh1\n    replicas",
        "    # pin\n    replicas",
    );
    assert!(
        spanned(&plain, 6).is_some_and(|s| s.starts_with("\"\"\"A shop.") && s.ends_with("$\")"))
    );
    let above = SHOP.replace("\nschema Shop:", "\n# pin\nschema Shop:");
    assert!(spanned(&above, 3).is_some_and(|s| s.starts_with("schema Shop:")));
    let decorated = above.replace("# pin\nschema", "# pin\n@deprecated\nschema");
    assert!(spanned(&decorated, 3).is_some_and(|s| s.starts_with("@deprecated\nschema Shop:")));
    let lambda = SHOP.replace("\nscale = ", "\n# pin\nscale = ");
    assert!(spanned(&lambda, 19).is_some_and(|s| s.starts_with("scale = lambda")));
}

#[test]
fn an_edit_of_the_member_or_the_code_before_it_drifts_and_one_after_it_does_not() {
    for (from, to) in [
        ("int = 1", "int = 2"),
        ("replicas: int", "replicas: float"),
        ("name: str\n", "name: int\n"),
        ("schema Shop:", "schema Store:"),
    ] {
        moves(&KCL, SHOP, &SHOP.replace(from, to), 6);
    }
    stays(
        &KCL,
        SHOP,
        &SHOP.replace("{str:str} = {}", "{str:str} = {a = \"b\"}"),
        6,
    );
    stays(
        &KCL,
        SHOP,
        &SHOP.replace("replicas < 10", "replicas < 20"),
        6,
    );
    for (from, to) in [
        (">= 1, \"at", ">= 2, \"at"),
        ("at least one", "one at least"),
    ] {
        moves(&KCL, SHOP, &SHOP.replace(from, to), 11);
    }
    stays(&KCL, SHOP, &SHOP.replace("[a-z]+", "[a-z0-9]+"), 11);
    moves(
        &KCL,
        SHOP,
        &SHOP.replace("replicas < 10", "replicas < 20"),
        15,
    );
    stays(&KCL, SHOP, &SHOP.replace("int = 1", "int = 2"), 15);
    moves(&KCL, SHOP, &SHOP.replace("n * 2", "n * 3"), 21);
    stays(
        &KCL,
        SHOP,
        &SHOP.replace("replicas < 10", "replicas < 20"),
        21,
    );
    every_byte_reaches_the_walk(&KCL, SHOP, 6);
    every_byte_reaches_the_walk(&KCL, SHOP, 15);
}

#[test]
fn comments_and_whitespace_do_not_drift() {
    let edited = SHOP
        .replace("int = 1", "int  =  1")
        .replace(">= 1, \"at", ">=1 ,\"at")
        .replace("# pin\nrule", "#   a rule\nrule")
        .replace("    replicas < 10", "    replicas < 10  # cap");
    for line in [6, 11, 15, 21] {
        stays(&KCL, SHOP, &edited, line);
    }
}

#[test]
fn a_marker_line_inside_a_string_is_text() {
    let marked = SHOP.replace("# §\n", "# § abcdefgh1\n");
    let tree = parse(&KCL, &marked).expect("parse");
    let literal = literal_lines(&KCL, &marked, &tree);
    let lines: Vec<usize> = (0..literal.len()).filter(|&i| literal[i]).collect();
    assert_eq!(lines, [24]);
}

const CONFIG: &str = concat!(
    "# pin\n",
    "replicas = 3\n",
    "\n",
    "config = {\n",
    "    # pin\n",
    "    name = \"shop\"\n",
    "    # § one abcdefgh1\n",
    "    port = 8080\n",
    "    labels = {\n",
    "        # pin\n",
    "        tier = \"web\"\n",
    "    }\n",
    "    # pin\n",
    "}\n",
    "\n",
    "app = App {\n",
    "    # pin\n",
    "    replicas = 2\n",
    "}\n",
);

/// A marker above a module-level assignment spans it, and a marker or a `§ one` among the
/// entries of a config literal spans the entry below it, with nothing below it none.
#[test]
fn a_marker_spans_a_module_level_assignment_or_the_config_entry_below_it() {
    assert!(!parse(&KCL, CONFIG).unwrap().root_node().has_error());
    assert_eq!(spanned(CONFIG, 1), Some("replicas = 3"));
    assert_eq!(spanned(CONFIG, 5), Some("name = \"shop\""));
    assert_eq!(spanned(CONFIG, 7), Some("port = 8080"));
    assert_eq!(spanned(CONFIG, 10), Some("tier = \"web\""));
    assert_eq!(spanned(CONFIG, 13), None, "nothing below it");
    assert_eq!(spanned(CONFIG, 17), Some("replicas = 2"));
    let whole = CONFIG.replace("\nconfig = {", "\n# pin\nconfig = {");
    assert!(spanned(&whole, 4).is_some_and(|s| s.starts_with("config = {") && s.ends_with('}')));
}

#[test]
fn an_edit_of_a_config_entry_drifts_its_pin_and_one_of_a_later_entry_does_not() {
    moves(&KCL, CONFIG, &CONFIG.replace("= 3", "= 4"), 1);
    stays(&KCL, CONFIG, &CONFIG.replace("8080", "8081"), 1);
    moves(&KCL, CONFIG, &CONFIG.replace("8080", "8081"), 7);
    stays(&KCL, CONFIG, &CONFIG.replace("\"web\"", "\"api\""), 7);
    moves(&KCL, CONFIG, &CONFIG.replace("\"web\"", "\"api\""), 10);
    moves(&KCL, CONFIG, &CONFIG.replace("= 2", "= 5"), 17);
    moves(&KCL, CONFIG, &CONFIG.replace("App {", "Shop {"), 17);
    every_byte_reaches_the_walk(&KCL, CONFIG, 7);
    every_byte_reaches_the_walk(&KCL, CONFIG, 17);
}

const DECORATED: &str = concat!(
    "schema Policy:\n",
    "    @info(polarity=\"widen\")\n",
    "    cedar: str\n",
    "\n",
    "# pin\n",
    "@info(name=\"config\", order=1)\n",
    "schema Config:\n",
    "    \"\"\"Settings.\"\"\"\n",
    "    @info(polarity=\"widen\", hidden=False)\n",
    "    network: Network\n",
    "    @info(polarity=\"mixed\", tags=['a', 'b'], weight=0.5)\n",
    "    @deprecated(\"use rules\")\n",
    "    policies: {str:Policy}\n",
    "    # § one abcdefgh1\n",
    "    @info(polarity=\"narrow\")\n",
    "    port?: int = 8080\n",
);

/// Decorators on a schema and on its attributes parse, a marker above the schema spans it with
/// its decorators, and a `§ one` above a decorated attribute spans the attribute with its own.
#[test]
fn a_marker_spans_a_decorated_schema_and_a_one_marker_a_decorated_attribute() {
    assert!(!parse(&KCL, DECORATED).unwrap().root_node().has_error());
    assert!(spanned(DECORATED, 5).is_some_and(|s| s
        .starts_with("@info(name=\"config\", order=1)\nschema Config:")
        && s.ends_with("port?: int = 8080")));
    assert_eq!(
        spanned(DECORATED, 14),
        Some("@info(polarity=\"narrow\")\n    port?: int = 8080")
    );
}

/// The arguments of a decorator carry the decision it records, so an edit of one drifts the
/// pin of the schema, as an exchange of two attributes' decorators does.
#[test]
fn an_edit_or_a_swap_of_a_decorator_drifts_the_pin_of_its_schema() {
    for (from, to) in [
        ("order=1", "order=2"),
        ("\"widen\", hidden", "\"narrow\", hidden"),
        ("hidden=False", "hidden=True"),
        ("['a', 'b']", "['a', 'c']"),
        ("weight=0.5", "weight=0.7"),
        ("\"use rules\"", "\"use policies\""),
        ("@deprecated(\"use rules\")\n", ""),
        ("\"narrow\"", "\"wide\""),
    ] {
        moves(&KCL, DECORATED, &DECORATED.replace(from, to), 5);
    }
    stays(
        &KCL,
        DECORATED,
        &DECORATED.replace(
            "@info(polarity=\"widen\")\n    cedar",
            "@info(polarity=\"mixed\")\n    cedar",
        ),
        5,
    );
    stays(
        &KCL,
        DECORATED,
        &DECORATED.replace(
            "polarity=\"widen\", hidden",
            "polarity = \"widen\",  hidden",
        ),
        5,
    );
    moves(
        &KCL,
        DECORATED,
        &DECORATED.replace("\"narrow\"", "\"wide\""),
        14,
    );
    let one = |a: &str, b: &str| {
        DECORATED
            .replace("@info(polarity=\"widen\", hidden=False)", a)
            .replace("@info(polarity=\"mixed\", tags=['a', 'b'], weight=0.5)\n    @deprecated(\"use rules\")", b)
    };
    let (widen, mixed) = ("@info(polarity=\"widen\")", "@info(polarity=\"mixed\")");
    moves(&KCL, &one(widen, mixed), &one(mixed, widen), 5);
    moves(&KCL, &one(widen, mixed), &one(mixed, widen), 14);
    every_byte_reaches_the_walk(&KCL, DECORATED, 5);
    every_byte_reaches_the_walk(&KCL, DECORATED, 14);
}

/// Decorated schema attributes parse since the grammar took them, and a file that parsed before
/// hashes as it did: each digest below is the one the grammar before that change minted.
#[test]
fn a_file_that_parsed_before_decorated_attributes_hashes_as_it_did() {
    let decorated = SHOP.replace(
        "\nschema Shop:",
        "\n# pin\n@deprecated(reason=\"x\", since=2)\nschema Shop:",
    );
    for (src, line, complete, shape) in [
        (SHOP, 6, "pbt9d", "abr2h"),
        (SHOP, 11, "2ze6m", "ca1cn"),
        (SHOP, 15, "4prc0", "4prc0"),
        (SHOP, 21, "rx9sf", "9sfcq"),
        (decorated.as_str(), 3, "2hg9h", "2hg9h"),
        (CONFIG, 1, "4tx4w", "4tx4w"),
        (CONFIG, 5, "src6t", "6tqfj"),
        (CONFIG, 7, "bw3wx", "w98ny"),
        (CONFIG, 10, "q1pzf", "s49cm"),
        (CONFIG, 17, "7httm", "jwfn0"),
    ] {
        let digests = pair(&KCL, src, line);
        assert_eq!(
            (digests.complete.as_str(), digests.shape.as_str()),
            (complete, shape),
            "line {line} of {src:?}"
        );
    }
}
