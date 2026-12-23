//! Each row of the models (docs/decisions/model.md, model/markers.md, model/block.md) is walked
//! by at least one path through the real binary here, in tests/matrix.rs, or for the pin rows a
//! nested span moves in tests/punch.rs, and each test names the rows it checks.
#[path = "matrix/repo.rs"]
#[allow(dead_code)]
mod repo;

mod common;

use repo::{Repo, Template};

/// A fresh repo on `main` with the block installed at its root and in each of `subs`, committed.
fn fresh(subs: &[&str]) -> Repo {
    let r = Repo::empty();
    Template::init(&r, subs);
    r
}

/// The id of the law whose head holds `sentence` in note `rel`.
fn id_of(r: &Repo, rel: &str, sentence: &str) -> String {
    let note = r.read(rel);
    let line = note
        .lines()
        .find(|l| l.contains(sentence))
        .unwrap_or_else(|| panic!("no `{sentence}` in {note}"));
    line.split("id=\"").nth(1).unwrap()[..9].to_string()
}

/// A law of one sentence declared in `note` and marked in `src/lib.rs`, minted and committed:
/// its id.
fn marked_law(r: &Repo, note: &str, sentence: &str) -> String {
    r.append(note, &format!("\n**§ +law {sentence}**\n"));
    r.append("src/lib.rs", "// § +law\npub fn f() {}\n");
    r.ok("", &["fix", "--write"]);
    r.commit("law");
    id_of(r, note, sentence)
}

// ---------------------------------------------------------------------------------------------
// Law: sh08cg85f

/// sh08cg85f.a, sh08cg85f.b, sh08cg85f.m: a provisional head fails `check` until `fix` mints it,
/// public or draft public alike, and a `§ +name` in a fence or in inline code is no head.
#[test]
fn a_provisional_public_head_fails_check_until_fix_mints_it() {
    let r = fresh(&[]);
    r.write(
        "docs/decisions/x.md",
        "# X\n\nExample: `§ +demo` and fenced:\n\n```markdown\n**§ +fenced Example.**\n```\n\n**§! +pub A public promise.**\n\n**§!? +pubdraft A draft public promise.**\n",
    );
    let o = r.sx("", &["check"]);
    assert!(!o.ok, "{}", o.text);
    assert!(o.text.contains("§ +pub must be resolved"), "{}", o.text);
    assert!(
        o.text.contains("§ +pubdraft must be resolved"),
        "{}",
        o.text
    );
    assert!(!o.text.contains("+demo"), "{}", o.text);
    assert!(!o.text.contains("+fenced"), "{}", o.text);
    r.ok("", &["fix", "--write"]);
    let note = r.read("docs/decisions/x.md");
    assert!(note.contains("**§! <a id="), "{note}");
    assert!(note.contains("**§!? <a id="), "{note}");
    assert!(note.contains("`§ +demo`"), "{note}");
    let o = r.sx("", &["check"]);
    assert!(!o.text.contains("must be resolved"), "{}", o.text);
}

/// sh08cg85f.e, tavfa9ps9.g, tavfa9ps9.o, qeka6zh48.o: a remint rewrites a pointer after a
/// double-backtick code span and leaves one inside it, and `eject` deletes a cite that is an id
/// alike.
#[test]
fn a_remint_and_eject_read_double_backtick_code_spans_as_markdown_does() {
    let r = fresh(&[]);
    let id = marked_law(&r, "docs/decisions/x.md", "The sentence as minted.");
    r.write(
        "docs/decisions/y.md",
        &format!("# Y\n\nLiteral ``§ {id}`` and after `` ` `` a cite [{id}](x.md#{id}).\n"),
    );
    r.commit("cite");
    r.git(&["checkout", "-q", "-b", "br"]);
    r.replace(
        "docs/decisions/x.md",
        "The sentence as minted.",
        "The sentence reworded.",
    );
    r.ok("", &["accept", &id, "--write"]);
    let new = id_of(&r, "docs/decisions/x.md", "The sentence reworded.");
    assert_eq!(
        r.read("docs/decisions/y.md"),
        format!("# Y\n\nLiteral ``§ {id}`` and after `` ` `` a cite [{new}](x.md#{new}).\n")
    );
    r.write(
        "docs/decisions/y.md",
        &format!("# Y\n\nLiteral ``[{new}](x.md#{new})`` and after `` ` `` [{new}](x.md#{new}).\n"),
    );
    r.ok("", &["eject", "--write"]);
    assert_eq!(
        r.read("docs/decisions/y.md"),
        format!("# Y\n\nLiteral ``[{new}](x.md#{new})`` and after `` ` ``.\n")
    );
}

// ---------------------------------------------------------------------------------------------
// Clause: pxb8k3rpp

/// pxb8k3rpp.a, pxb8k3rpp.b, pxb8k3rpp.c, sh08cg85f.c: a row of a lettered table takes a draft
/// mark as an item does, `fix` letters `(+)?` as a draft, keeps a row no marker names a draft
/// when its law is implemented, and drops the `?` of a row a marker names, never touching a `§`
/// in the row's text.
#[test]
fn a_table_row_is_a_draft_as_an_item_is() {
    let r = fresh(&[]);
    let note = "docs/decisions/x.md";
    r.write(
        note,
        "# X\n\n**§? +tbl A table law.**\n\n| row | rule |\n| --- | --- |\n| (+) | First row. |\n| (+) | Second row names the `§` sign. |\n| (+)? | Third row. |\n",
    );
    r.ok("", &["fix", "--write"]);
    let id = id_of(&r, note, "A table law.");
    r.write("src/lib.rs", &format!("// § {id}.a\npub fn f() {{}}\n"));
    r.ok("", &["fix", "--write"]);
    assert_eq!(
        r.read(note),
        format!("# X\n\n**§ <a id=\"{id}\">{id}</a> A table law.**\n\n| row | rule |\n| --- | --- |\n| (a) | First row. |\n| (b)? | Second row names the `§` sign. |\n| (c)? | Third row. |\n")
    );
    let o = r.sx("", &["check"]);
    assert!(o.ok, "{}", o.text);
    r.append("src/lib.rs", &format!("// § {id}.b\npub fn g() {{}}\n"));
    r.ok("", &["fix", "--write"]);
    assert!(r
        .read(note)
        .contains("| (b) | Second row names the `§` sign. |\n| (c)? |"));
    let o = r.sx("", &["check"]);
    assert!(o.ok, "{}", o.text);
}

/// sh08cg85f.k, tavfa9ps9.k: `compress` of two struck laws, one citing the other, reaches one
/// tree whatever the order of its addresses, and refuses the cited one alone.
#[test]
fn compress_reads_every_address_before_any_reference() {
    let r = fresh(&[]);
    let note = "docs/decisions/x.md";
    r.write(
        note,
        "# X\n\n**§ +alpha The first law to compress.**\n\n**§ +beta The second law to compress.**\n",
    );
    r.ok("", &["fix", "--write"]);
    let a = id_of(&r, note, "The first law to compress.");
    let b = id_of(&r, note, "The second law to compress.");
    r.write(
        note,
        &format!("# X\n\n**§ <a id=\"{a}\">{a}</a> ~~The first law to compress.~~**\n\n**§ <a id=\"{b}\">{b}</a> ~~The second law to compress.~~**\n\n- (a) ~~It reads [{a}](x.md#{a}).~~\n"),
    );
    r.commit("struck");
    let o = r.sx("", &["compress", &a, "--on-default-branch", "--write"]);
    assert!(
        !o.ok && o.text.contains("names it in its text"),
        "{}",
        o.text
    );
    let mut trees = Vec::new();
    for order in [[&a, &b], [&b, &a]] {
        let o = r.sx(
            "",
            &[
                "compress",
                order[0],
                order[1],
                "--on-default-branch",
                "--write",
            ],
        );
        assert!(o.ok, "{}", o.text);
        trees.push(r.read(note));
        r.git(&["checkout", "-q", "--", "."]);
    }
    assert_eq!(trees[0], trees[1]);
    assert_eq!(trees[0], "# X\n");
}

/// wt9yvd3gw: `compress` reads a qualified address as `accept` does, from the workspace root as
/// from the project it names.
#[test]
fn compress_takes_a_qualified_address_from_the_root() {
    let tpl = Template::mono();
    let r = Repo::from(tpl);
    let id = tpl.id("stwo").to_string();
    r.replace(
        "svc/docs/decisions/s.md",
        "The worker logs each job it drops.",
        "~~The worker logs each job it drops.~~",
    );
    r.ok("", &["accept", &format!("svc:{id}"), "--write"]);
    r.commit("struck");
    let o = r.sx(
        "",
        &[
            "compress",
            &format!("svc:{id}"),
            "--on-default-branch",
            "--write",
        ],
    );
    assert!(o.ok, "{}", o.text);
    assert!(!r.read("svc/docs/decisions/s.md").contains(&id));
    let o = r.sx(
        "",
        &[
            "compress",
            &format!("svc:{id}"),
            "rone",
            "--on-default-branch",
        ],
    );
    assert!(
        !o.ok && o.text.contains("more than one project"),
        "{}",
        o.text
    );
}

/// pxb8k3rpp.i: `compress` turns a struck clause that cites itself into its tombstone, and
/// refuses a tombstone.
#[test]
fn compress_takes_a_self_citing_clause_and_refuses_a_tombstone() {
    let r = fresh(&[]);
    let note = "docs/decisions/x.md";
    r.write(
        note,
        "# X\n\n**§ +law A law with clauses.**\n\n- (+) The first clause stays.\n\n- (+) The second clause goes.\n\n- (+) The third clause went.\n",
    );
    r.write("src/lib.rs", "// § +law.a\npub fn f() {}\n");
    r.ok("", &["fix", "--write"]);
    let id = id_of(&r, note, "A law with clauses.");
    r.replace(
        note,
        "- (b) The second clause goes.",
        &format!("- (b) ~~The second clause goes, as [{id}.b](x.md#{id}) says.~~"),
    );
    r.replace(note, "- (c) The third clause went.", "- (c) **Retired.**");
    r.commit("struck");
    let o = r.sx("", &["compress", &format!("{id}.c"), "--on-default-branch"]);
    assert!(
        !o.ok && o.text.contains("a tombstone already"),
        "{}",
        o.text
    );
    r.ok(
        "",
        &[
            "compress",
            &format!("{id}.b"),
            "--on-default-branch",
            "--write",
        ],
    );
    assert!(
        r.read(note).contains("- (b) **Retired.**\n"),
        "{}",
        r.read(note)
    );
}

// ---------------------------------------------------------------------------------------------
// Pointer: tavfa9ps9

/// tavfa9ps9.j: `squash` refuses on a pointer or an adoption of another project that names what
/// it would erase, and a pointer qualified by another project never names its own law of the
/// same id.
#[test]
fn squash_reads_pointers_by_the_project_they_name() {
    let r = fresh(&["svc"]);
    let sentence = "The same sentence in two projects.";
    r.write(
        "svc/docs/decisions/x.md",
        &format!("# X\n\n**§ +shared {sentence}**\n"),
    );
    r.write("svc/src/lib.rs", "// § +shared\npub fn s() {}\n");
    r.ok("svc", &["fix", "--write"]);
    let id = id_of(&r, "svc/docs/decisions/x.md", sentence);
    r.write("src/lib.rs", &format!("// § svc:{id}\npub fn r() {{}}\n"));
    r.ok("", &["fix", "--write"]);
    r.commit("main");
    r.git(&["checkout", "-q", "-b", "br"]);
    // The root declares and strikes the same sentence on the branch: its qualified marker names
    // the law of `svc`.
    r.write(
        "docs/decisions/y.md",
        &format!("# Y\n\n**§ <a id=\"{id}\">{id}</a> ~~{sentence}~~**\n"),
    );
    r.ok("", &["squash", "--write"]);
    assert!(r
        .try_read("docs/decisions/y.md")
        .is_none_or(|t| !t.contains(&id)));
    r.commit("squashed");
    // `svc` bears a draft and strikes it on the branch, while the root adopts it.
    r.write(
        "svc/docs/decisions/z.md",
        "# Z\n\n**§? +born A law born on the branch.**\n",
    );
    r.ok("svc", &["fix", "--write"]);
    let born = id_of(&r, "svc/docs/decisions/z.md", "A law born on the branch.");
    r.write(
        "docs/decisions/adopt.md",
        &format!("# Adopt\n\n**§ svc:{born}**\n"),
    );
    r.replace(
        "svc/docs/decisions/z.md",
        "A law born on the branch.",
        "~~A law born on the branch.~~",
    );
    let o = r.sx("svc", &["squash", "--write"]);
    assert!(!o.ok, "{}", o.text);
    assert!(
        o.text
            .contains(&format!("[.] docs/decisions/adopt.md:3: § {born}")),
        "{}",
        o.text
    );
    assert!(r.read("svc/docs/decisions/z.md").contains(&born));
}

// ---------------------------------------------------------------------------------------------
// Id: n78k6apjw

/// n78k6apjw.a, n78k6apjw.g: an id is taken in a project only by a law of that project, so a cite
/// or an adoption of another project's law of that id on the default branch leaves it free.
#[test]
fn a_cite_or_an_adoption_of_another_project_takes_no_id() {
    for adopt in [false, true] {
        let r = fresh(&["svc"]);
        let sentence = "The same rule in two projects.";
        r.write(
            "svc/docs/decisions/x.md",
            &format!("# X\n\n**§ +s1 {sentence}**\n"),
        );
        r.write("svc/src/lib.rs", "// § +s1\npub fn s() {}\n");
        r.ok("svc", &["fix", "--write"]);
        let id = id_of(&r, "svc/docs/decisions/x.md", sentence);
        let pointer = match adopt {
            true => format!("**§ svc:{id}**\n"),
            false => format!("See [svc:{id}](../../svc/docs/decisions/x.md#{id}).\n"),
        };
        r.write("docs/decisions/r.md", &format!("# R\n\n{pointer}"));
        r.commit("main");
        r.write("docs/decisions/r.md", "# R\n");
        r.commit("dropped");
        r.git(&["checkout", "-q", "-b", "br"]);
        assert_eq!(r.mint_probe("", sentence), Ok(id.clone()), "adopt={adopt}");
    }
}

// ---------------------------------------------------------------------------------------------
// Pin: t01d8tt8q

/// t01d8tt8q.k, t01d8tt8q.e: in a nested project, a drift fails `check`, which names a
/// `diff --law` and an `accept` that both run there, and `accept` pins it again.
#[test]
fn a_drift_in_a_nested_project_is_read_and_accepted_where_check_says() {
    let r = fresh(&["svc"]);
    r.write(
        "svc/docs/decisions/x.md",
        "# X\n\n**§ +law A nested law.**\n",
    );
    r.write(
        "svc/src/lib.rs",
        "pub fn f() -> u8 {\n    // § +law\n    1\n}\n",
    );
    r.ok("svc", &["fix", "--write"]);
    r.commit("main");
    let id = id_of(&r, "svc/docs/decisions/x.md", "A nested law.");
    r.replace("svc/src/lib.rs", "    1\n", "    2\n");
    let o = r.sx("svc", &["check"]);
    assert!(!o.ok, "{}", o.text);
    assert!(
        o.text.contains(&format!("`silcrow diff --law {id}`")),
        "{}",
        o.text
    );
    assert!(
        o.text
            .contains(&format!("in one call: `silcrow accept {id}`")),
        "{}",
        o.text
    );
    let diff = r.ok("svc", &["diff", "--law", &id]);
    assert!(diff.contains("2"), "{diff}");
    r.ok("svc", &["accept", &id, "--write"]);
    r.ok("svc", &["check"]);
}

/// sh08cg85f.e, pxb8k3rpp.d, pxb8k3rpp.f: a law reminted on the branch keeps every other change a comparing
/// `check` names, its context and a clause struck alike.
#[test]
fn a_reminted_law_still_names_its_context_and_its_clause_changes() {
    let r = fresh(&[]);
    let note = "docs/decisions/x.md";
    r.write(
        note,
        "# X\n\n**§ +law The sentence as minted.**\n\nThe context as written.\n\n- (+) The first clause.\n\n- (+) The second clause.\n",
    );
    r.write(
        "src/lib.rs",
        "// § +law.a\npub fn a() {}\n\n// § +law.b\npub fn b() {}\n",
    );
    r.ok("", &["fix", "--write"]);
    r.commit("main");
    let id = id_of(&r, note, "The sentence as minted.");
    r.git(&["checkout", "-q", "-b", "br"]);
    r.replace(note, "The sentence as minted.", "The sentence reworded.");
    r.replace(note, "The context as written.", "The context rewritten.");
    r.ok("", &["accept", &id, "--write"]);
    let new = id_of(&r, note, "The sentence reworded.");
    r.strike_clause(note, "The second clause.");
    r.ok("", &["accept", &format!("{new}.b"), "--write"]);
    let o = r.sx("", &["check", "--base", "main"]);
    assert!(
        o.text.contains(&format!(
            "§ {new} was published at main as § {id}, and its context"
        )),
        "{}",
        o.text
    );
    assert!(o.text.contains("(b) is struck"), "{}", o.text);
}

// ---------------------------------------------------------------------------------------------
// Adoption: zrsmexfjm

/// A root that adopts law `sone` of `svc` from the mono template, on a branch, its id returned.
fn adopting(tpl: &Template) -> (Repo, String) {
    let r = Repo::from(tpl);
    r.git(&["checkout", "-q", "-b", "work"]);
    let id = tpl.id("sone").to_string();
    r.write(
        "docs/decisions/adopt.md",
        &format!("# Adopt\n\n**§ svc:{id}**\n\n- The root drains its own queue too, as [svc:{id}](../../svc/docs/decisions/s.md#{id}) says.\n"),
    );
    (r, id)
}

fn has(findings: &[String], needle: &str) -> bool {
    findings.iter().any(|f| f.contains(needle))
}

/// zrsmexfjm.a, zrsmexfjm.b, zrsmexfjm.c, zrsmexfjm.d: an adoption owes qualified markers while
/// its address is active, fails on an address its project never declared or on its own
/// project, waits while the address is a draft and owes again once the `?` is dropped.
#[test]
fn an_adoption_owes_markers_while_its_address_is_active() {
    let tpl = Template::mono();
    let (r, id) = adopting(tpl);
    let (ok, f) = r.findings("", &[]);
    assert!(
        !ok && has(&f, &format!("§ svc:{id}.a has no code marker")),
        "{f:?}"
    );
    r.write(
        "src/a.rs",
        &format!("// § svc:{id}.a\npub fn drain() {{}}\n"),
    );
    r.ok("", &["fix", "--write"]);
    let (ok, f) = r.findings("", &[]);
    assert!(ok, "{f:?}");
    // (c): the declaring project makes it a draft, its markers there gone.
    r.write("src/a.rs", "");
    r.replace(
        "svc/docs/decisions/s.md",
        &format!("**§ <a id=\"{id}\""),
        &format!("**§? <a id=\"{id}\""),
    );
    let code = r.read("svc/src/w.rs");
    let kept: Vec<&str> = code
        .split("\n\n")
        .filter(|b| !b.contains(&format!("§ {id}")))
        .collect();
    r.write("svc/src/w.rs", &format!("{}\n", kept.join("\n\n")));
    let (ok, f) = r.findings("", &["--all"]);
    assert!(ok, "a waiting adoption owes nothing: {f:?}");
    // (d): the declaring project drops its `?`, and the adoption owes again.
    r.replace(
        "svc/docs/decisions/s.md",
        &format!("**§? <a id=\"{id}\""),
        &format!("**§ <a id=\"{id}\""),
    );
    let (_, f) = r.findings("", &[]);
    assert!(
        has(&f, &format!("§ svc:{id}.a has no code marker")),
        "{f:?}"
    );
    // (b): an address never declared, or one of the adopter's own.
    r.write(
        "docs/decisions/adopt.md",
        "# Adopt\n\n**§ svc:abcdefgh1**\n",
    );
    let (_, f) = r.findings("", &[]);
    assert!(has(&f, "never declared"), "{f:?}");
    let own = tpl.id("rone");
    r.write(
        "docs/decisions/adopt.md",
        &format!("# Adopt\n\n**§ .:{own}**\n"),
    );
    let (ok, _) = r.findings("", &[]);
    assert!(!ok);
}

/// zrsmexfjm.e, zrsmexfjm.f, zrsmexfjm.g, b73qzqyt9.b: a remint keeps the adoption's duty under
/// the new id, a strike fails it naming the `accept` that removes it with its body, and that
/// `accept` runs from the adopter, through the alias the adoption still names.
#[test]
fn an_adoption_follows_a_remint_and_leaves_with_a_struck_address() {
    let tpl = Template::mono();
    let (r, id) = adopting(tpl);
    r.write(
        "src/a.rs",
        &format!("// § svc:{id}.a\npub fn drain() {{}}\n"),
    );
    r.ok("", &["fix", "--write"]);
    r.commit("adopted");
    let sentence = "The worker drains its queue before it stops.";
    r.replace(
        "svc/docs/decisions/s.md",
        sentence,
        "The worker drains its whole queue before it stops.",
    );
    r.ok("svc", &["accept", &id, "--write"]);
    let new = id_of(&r, "svc/docs/decisions/s.md", "whole queue");
    assert!(r
        .read("docs/decisions/adopt.md")
        .contains(&format!("**§ svc:{new}**")));
    let (ok, f) = r.findings("", &["--all"]);
    assert!(ok, "{f:?}");
    // The root goes back to the alias, then the law is struck.
    r.replace(
        "docs/decisions/adopt.md",
        &format!("**§ svc:{new}**"),
        &format!("**§ svc:{id}**"),
    );
    r.replace("src/a.rs", &format!("svc:{new}.a"), &format!("svc:{id}.a"));
    r.replace(
        "svc/docs/decisions/s.md",
        "The worker drains its whole queue before it stops.",
        "~~The worker drains its whole queue before it stops.~~",
    );
    let (_, f) = r.findings("", &[]);
    assert!(
        has(
            &f,
            &format!("Run `silcrow accept svc:{id}` to remove the adoption")
        ),
        "{f:?}"
    );
    r.ok("", &["accept", &format!("svc:{id}"), "--write"]);
    assert_eq!(r.read("docs/decisions/adopt.md"), "# Adopt\n");
    assert!(!r.read("src/a.rs").contains('§'));
}

/// zrsmexfjm.g, tavfa9ps9.l: `compress` in the declaring project deletes the adoption with its
/// body, and a cite in that body refuses nothing.
#[test]
fn compress_deletes_an_adoption_with_its_body() {
    let r = fresh(&["svc"]);
    r.write(
        "svc/docs/decisions/x.md",
        "# X\n\n**§ +s1 A service law to compress.**\n",
    );
    r.ok("svc", &["fix", "--write"]);
    let id = id_of(&r, "svc/docs/decisions/x.md", "A service law to compress.");
    r.write(
        "svc/docs/decisions/x.md",
        &format!("# X\n\n**§ <a id=\"{id}\">{id}</a> ~~A service law to compress.~~**\n"),
    );
    r.write(
        "docs/decisions/a.md",
        &format!("# A\n\n**§ svc:{id}**\n\n- The adoption reads [svc:{id}](../../svc/docs/decisions/x.md#{id}).\n"),
    );
    r.commit("main");
    r.ok("svc", &["compress", &id, "--on-default-branch", "--write"]);
    assert_eq!(r.read("docs/decisions/a.md"), "# A\n");
    assert!(!r.read("svc/docs/decisions/x.md").contains(&id));
}

/// The `+` lines of a dry run's diff that carry a marker.
fn planned_markers(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| l.starts_with('+') && !l.starts_with("+++") && l.contains("// §"))
        .map(|l| l[1..].to_string())
        .collect()
}

/// t01d8tt8q.a, t01d8tt8q.b, t01d8tt8q.f: a marker written by hand is bare, `fix` pins it, and a
/// remint pins it to the new digest; each dry run shows the pin `--write` writes.
#[test]
fn a_dry_run_of_fix_shows_the_pins_it_writes() {
    let r = fresh(&[]);
    let note = "docs/decisions/x.md";
    r.write(note, "# X\n\n**§ +law The sentence as minted.**\n");
    r.write(
        "src/lib.rs",
        "pub fn f() -> u8 {\n    // § +law\n    1\n}\n",
    );
    let o = r.sx("", &["check"]);
    assert!(!o.ok, "{}", o.text);
    let dry = planned_markers(&r.ok("", &["fix"]));
    r.ok("", &["fix", "--write"]);
    let id = id_of(&r, note, "The sentence as minted.");
    assert_eq!(
        dry,
        vec![r.read("src/lib.rs").lines().nth(1).unwrap().to_string()]
    );
    assert!(dry[0].contains(&format!("§ {id}@")), "{dry:?}");
    r.commit("main");
    r.replace(note, "The sentence as minted.", "The sentence reworded.");
    let dry = planned_markers(&r.ok("", &["fix", "--remint"]));
    r.ok("", &["fix", "--remint", "--write"]);
    let line = r.read("src/lib.rs").lines().nth(1).unwrap().to_string();
    assert_eq!(dry, vec![line.clone()]);
    assert!(!line.contains(&id), "{line}");
    r.ok("", &["check"]);
}

// ---------------------------------------------------------------------------------------------
// Block: qmvyyezgg

/// The opening tag of the block in the `AGENTS.md` of `sub`.
fn tag(r: &Repo, sub: &str) -> String {
    let rel = if sub.is_empty() {
        "AGENTS.md".to_string()
    } else {
        format!("{sub}/AGENTS.md")
    };
    let text = r.read(&rel);
    let start = text.find("<silcrow").unwrap();
    text[start..start + text[start..].find('>').unwrap() + 1].to_string()
}

/// qmvyyezgg.a, qmvyyezgg.b, qmvyyezgg.d: `install` writes an absent block with the current
/// branch as `default-branch` when it is not `main`, then its scheme, keeps each attribute the
/// block writes, and an attribute written at its default or dropped changes no policy.
#[test]
fn install_writes_and_keeps_the_block() {
    let r = Repo::empty();
    r.git(&["init", "-q", "-b", "trunk", "--template="]);
    r.ok("", &["install", "--write"]);
    let t = tag(&r, "");
    assert!(
        t.starts_with("<silcrow default-branch=\"trunk\" scheme=\""),
        "{t}"
    );
    let agents =
        r.read("AGENTS.md")
            .replacen("<silcrow ", "<silcrow note-words=\"error:3000\" ", 1);
    r.write("AGENTS.md", &agents);
    r.ok("", &["install", "--write"]);
    assert!(
        tag(&r, "").contains("note-words=\"error:3000\""),
        "{}",
        tag(&r, "")
    );
    r.commit("block");
    let before = r.findings("", &["--base", "trunk"]);
    let agents = r
        .read("AGENTS.md")
        .replacen(" note-words=\"error:3000\"", "", 1);
    r.write("AGENTS.md", &agents);
    assert_eq!(r.findings("", &["--base", "trunk"]).0, before.0);
    let o = r.sx("", &["check", "--base", "trunk"]);
    assert!(!o.text.contains("note-words"), "{}", o.text);
}

/// qmvyyezgg.c, qmvyyezgg.e: an unknown attribute, a bare word or an unquoted value fails
/// `check` and `install` alike, naming it, and `install` writes nothing; a changed attribute is
/// named by a comparing `check`.
#[test]
fn a_block_attribute_is_read_strictly() {
    let r = fresh(&[]);
    let good = r.read("AGENTS.md");
    for bad in [
        "bogus ",
        "foo=bar ",
        "color=\"red\" ",
        "notes=\"a/**/*.md\" notes=\"b/**/*.md\" ",
    ] {
        let agents = good.replacen("<silcrow ", &format!("<silcrow {bad}"), 1);
        r.write("AGENTS.md", &agents);
        let word = bad.split(['=', ' ']).next().unwrap();
        for args in [&["check"][..], &["install", "--write"][..]] {
            let o = r.sx("", args);
            assert!(!o.ok, "{args:?} {bad}: {}", o.text);
            assert!(
                o.text.contains(&format!("`{word}")),
                "{args:?} {bad}: {}",
                o.text
            );
        }
        assert_eq!(r.read("AGENTS.md"), agents, "install wrote nothing");
    }
    r.write(
        "AGENTS.md",
        &good.replacen("<silcrow ", "<silcrow note-words=\"warn:2000\" ", 1),
    );
    let o = r.sx("", &["check", "--base", "main"]);
    assert!(o.text.contains("note-words"), "{}", o.text);
}

/// r40mp2y8s.f: a comma outside braces and brackets fails `check`, naming the list split at its
/// commas, and a comma in a brace set or a class reads as the glob writes it.
#[test]
fn a_comma_separated_list_fails_check() {
    let r = fresh(&[]);
    let good = r.read("AGENTS.md");
    let at = good.find(" docs=\"").expect("the block writes `docs`") + " docs=\"".len();
    let end = at + good[at..].find('"').unwrap();
    let with = |docs: &str| format!("{}{docs}{}", &good[..at], &good[end..]);
    r.write("AGENTS.md", &with("README.md,guide/**"));
    let o = r.sx("", &["check"]);
    assert!(
        !o.ok
            && o.text.contains("holds a comma outside braces")
            && o.text.contains("`README.md guide/**`"),
        "{}",
        o.text
    );
    for docs in ["{README,CHANGELOG}.md", "guide/a[,]b.md"] {
        r.write("AGENTS.md", &with(docs));
        let o = r.sx("", &["check"]);
        assert!(!o.text.contains("comma"), "{docs}: {}", o.text);
    }
}

/// A file whose name is not UTF-8, which git stores as bytes, leaves a read of the base whole.
#[cfg(unix)]
#[test]
fn a_name_that_is_not_utf8_leaves_a_base_read_whole() {
    use std::os::unix::ffi::OsStrExt;
    let r = fresh(&[]);
    let blob = r.git(&["hash-object", "-w", "AGENTS.md"]);
    let info = [b"100644,", blob.trim().as_bytes(), b",docs/caf\xe9.txt"].concat();
    let added = std::process::Command::new("git")
        .current_dir(r.root())
        .args(["update-index", "--add", "--cacheinfo"])
        .arg(std::ffi::OsStr::from_bytes(&info))
        .status()
        .unwrap();
    assert!(added.success());
    r.commit("latin-1 name");
    r.git(&["checkout", "-qb", "feat"]);
    for args in [
        &["check", "--base", "main"][..],
        &["diff", "main"][..],
        &["squash"][..],
    ] {
        let o = r.sx("", args);
        assert!(o.ok, "{args:?}: {}", o.text);
    }
}

/// qmvyyezgg.f: a block that differs fails `check`, warns under `CI`, and is reported by another
/// verb on stderr; one written with CRLF endings differs in nothing. A skill pointer an older
/// release wrote is a file like any other.
#[test]
fn a_differing_block_fails_check_and_crlf_differs_in_nothing() {
    let r = fresh(&[]);
    let good = r.read("AGENTS.md");
    r.write(
        "AGENTS.md",
        &good.replacen("This repo follows", "This repository follows", 1),
    );
    let o = r.sx("", &["check"]);
    assert!(
        !o.ok && o.text.contains("differs from this binary"),
        "{}",
        o.text
    );
    let o = r.sx("", &["list"]);
    assert!(
        o.ok && o.text.contains("differs from this binary"),
        "{}",
        o.text
    );
    r.ok("", &["install", "--write"]);
    let text = r.read("AGENTS.md").replace('\n', "\r\n");
    r.write("AGENTS.md", &text);
    r.ok("", &["check"]);
    let skill = ".agents/skills/silcrow/SKILL.md";
    r.write(skill, "");
    r.ok("", &["check"]);
    r.ok("", &["install", "--write"]);
    assert!(r.path(skill).exists());
}

/// qmvyyezgg.g, qmvyyezgg.h, sz5rb62rg.f: a block that records no scheme fails `check`, and
/// `accept` refuses it, each naming `fix --remint`, which records this binary's.
#[test]
fn fix_remint_records_the_scheme_a_block_lacks() {
    let r = fresh(&[]);
    marked_law(&r, "docs/decisions/x.md", "A law to pin.");
    common::unrecord_scheme(r.root());
    let o = r.sx("", &["check"]);
    assert!(!o.ok && o.text.contains("fix --remint"), "{}", o.text);
    let id = id_of(&r, "docs/decisions/x.md", "A law to pin.");
    r.replace("src/lib.rs", "pub fn f() {}", "pub fn f() { let _ = 1; }");
    for verb in [
        &["accept", id.as_str(), "--write"][..],
        &["accept", "--drifted", "--write"],
    ] {
        let o = r.sx("", verb);
        assert!(
            !o.ok && o.text.contains("fix --remint"),
            "{verb:?}: {}",
            o.text
        );
    }
    r.replace("src/lib.rs", "pub fn f() { let _ = 1; }", "pub fn f() {}");
    r.ok("", &["fix", "--remint", "--write"]);
    assert_eq!(
        common::recorded_scheme(r.root()),
        Some(common::binary_scheme())
    );
    r.ok("", &["check"]);
}

/// qmvyyezgg.i: `eject` takes the block out and deletes an `AGENTS.md` left with only whitespace.
#[test]
fn eject_takes_the_block_out() {
    for guide in ["", "\nThe guide stays.\n"] {
        let r = fresh(&[]);
        r.append("AGENTS.md", guide);
        r.ok("", &["eject", "--write"]);
        match guide {
            "" => assert!(r.try_read("AGENTS.md").is_none()),
            _ => assert_eq!(r.read("AGENTS.md").trim(), "The guide stays."),
        }
    }
}

/// d0ta3jafx.y, qmvyyezgg.g, jed5hb8sa.a: outside git, `accept` fails, as it reads the
/// comparison point, and `fix --remint` records this binary's scheme over an older one, naming
/// each pin that does not hold for `accept`, as in a repository with no commit.
#[test]
fn a_remint_runs_outside_git() {
    let r = Repo::empty();
    r.write("AGENTS.md", "<silcrow scheme=\"24\">\n</silcrow>\n");
    let note = "docs/decisions/x.md";
    r.write(note, "# X\n\n**§ +law A law outside git.**\n");
    r.write(
        "src/lib.rs",
        "pub fn f() -> u8 {\n    // § +law\n    1\n}\n",
    );
    r.ok("", &["fix", "--write"]);
    let new = id_of(&r, note, "A law outside git.");
    let before = r.read("src/lib.rs");
    let o = r.sx("", &["accept", &new, "--write"]);
    assert!(
        !o.ok && o.text.contains("is in no git repository"),
        "{}",
        o.text
    );
    assert_eq!(r.read("src/lib.rs"), before);
    let src = r.read("src/lib.rs");
    let pin = src.split(&format!("{new}@")).nth(1).unwrap()[..5].to_string();
    r.replace(
        "src/lib.rs",
        &format!("{new}@{pin}"),
        &format!("{new}@00000"),
    );
    let o = r.ok("", &["fix", "--remint", "--write"]);
    assert!(
        o.contains(&format!("DRIFT src/lib.rs:2: § {new}:"))
            && o.contains(&format!("silcrow accept {new}`")),
        "{o}"
    );
    assert!(r.read("src/lib.rs").contains(&format!("{new}@00000")));
    assert_eq!(
        common::recorded_scheme(r.root()),
        Some(common::binary_scheme())
    );
}

/// t01d8tt8q.k, t01d8tt8q.e: a callee two pins read, one of them a qualified marker, is a shared
/// cause whose one `accept` re-pins both from the project that holds them.
#[test]
fn a_shared_cause_accepts_a_qualified_marker_where_it_sits() {
    let r = fresh(&["svc"]);
    r.write(
        "svc/docs/decisions/x.md",
        "# X\n\n**§ +s1 Service rule one.**\n",
    );
    r.write("svc/src/lib.rs", "// § +s1\npub fn s() {}\n");
    r.ok("svc", &["fix", "--write"]);
    let sid = id_of(&r, "svc/docs/decisions/x.md", "Service rule one.");
    r.write("docs/decisions/r.md", "# R\n\n**§ +r1 Root rule one.**\n");
    r.write(
        "src/lib.rs",
        &format!("fn helper() -> i32 {{\n    1\n}}\n\nfn a() -> i32 {{\n    // § +r1\n    helper()\n}}\n\nfn b() -> i32 {{\n    // § svc:{sid}\n    helper()\n}}\n"),
    );
    r.ok("", &["fix", "--write"]);
    let rid = id_of(&r, "docs/decisions/r.md", "Root rule one.");
    r.commit("main");
    r.replace("src/lib.rs", "    1\n", "    2\n");
    let md = r.ok("", &["diff", "--md"]);
    assert!(
        md.contains(&format!("    silcrow accept {rid} svc:{sid}\n")),
        "{md}"
    );
    r.ok("", &["accept", &rid, &format!("svc:{sid}"), "--write"]);
    r.ok("", &["check"]);
}

/// n78k6apjw.g, cmx8g7zp2.a: a law a nested project removed takes its id in that project only,
/// even where the root's `notes` list reaches into the nested project's directory.
#[test]
fn a_nested_project_removed_law_takes_no_id_of_the_root() {
    let r = Repo::empty();
    r.git(&["init", "-q", "-b", "main", "--template="]);
    r.write("AGENTS.md", "<silcrow notes=\"**/*.md\">\n</silcrow>\n");
    r.write("svc/AGENTS.md", "<silcrow>\n</silcrow>\n");
    r.ok("", &["install", "--write"]);
    r.ok("svc", &["install", "--write"]);
    let sentence = "The same rule in two projects.";
    r.write(
        "svc/docs/decisions/x.md",
        &format!("# X\n\n**§ +s1 {sentence}**\n"),
    );
    r.ok("svc", &["fix", "--write"]);
    let id = id_of(&r, "svc/docs/decisions/x.md", sentence);
    r.commit("declared");
    r.write("svc/docs/decisions/x.md", "# X\n");
    r.commit("removed");
    assert_eq!(r.mint_probe("", sentence), Ok(id));
    assert!(r.mint_probe("svc", sentence).is_err());
}

/// tavfa9ps9: a qualified marker counts for the law of the project it names, a pointer
/// qualified with its own project path names a repair that works, and an address typed in
/// another case or with a homoglyph reads as its id in `accept` and `diff --law`.
#[test]
fn a_pointer_names_the_law_of_the_project_it_names() {
    let r = fresh(&["svc"]);
    let sentence = "A shared rule.";
    for note in ["docs/decisions/x.md", "svc/docs/decisions/x.md"] {
        r.write(note, &format!("# X\n\n**§ +s1 {sentence}**\n"));
    }
    r.write("svc/src/lib.rs", "// § +s1\npub fn s() {}\n");
    r.ok("svc", &["fix", "--write"]);
    let id = id_of(&r, "svc/docs/decisions/x.md", sentence);
    r.write(
        "src/lib.rs",
        &format!(
            "pub fn f() -> u8 {{\n    // § +s1\n    1\n}}\n\n// § svc:{id}\npub fn g() {{}}\n"
        ),
    );
    r.ok("", &["fix", "--write"]);
    r.commit("main");
    let long = r.ok("", &["list", "--long"]);
    assert!(long.contains("markers  code 1  doc 0"), "{long}");
    r.write("svc/src/other.rs", "// § svc:abcdefgh1\npub fn o() {}\n");
    let o = r.sx("svc", &["check"]);
    assert!(
        o.text.contains("names no law of this project"),
        "{}",
        o.text
    );
    std::fs::remove_file(r.path("svc/src/other.rs")).unwrap();
    r.replace("src/lib.rs", "    1\n", "    2\n");
    let typed: String = id.to_uppercase().replace('1', "L").replace('0', "O");
    r.ok("", &["diff", "--law", &typed]);
    r.ok("", &["accept", &typed, "--write"]);
    r.ok("", &["check"]);
}

/// sh08cg85f.o, sh08cg85f.p: a published strike keeps its text, what its head holds below it
/// included, and a struck head that cites an alias keeps that cite: neither `fix` nor `check`
/// asks to rewrite it.
#[test]
fn a_published_strike_keeps_its_text_and_its_cites() {
    let r = fresh(&[]);
    let note = "docs/decisions/x.md";
    r.write(
        note,
        "# X\n\n**§ +first The first law as minted.**\n\n**§ +tbl A law with a table below its head.**\n\n| key | value |\n| --- | --- |\n| a | one |\n",
    );
    r.write("src/lib.rs", "// § +first\npub fn f() {}\n");
    r.ok("", &["fix", "--write"]);
    let first = id_of(&r, note, "The first law as minted.");
    r.append(
        note,
        &format!("\n**§ +second The second law reads [{first}](x.md#{first}).**\n"),
    );
    r.ok("", &["fix", "--write"]);
    let second = id_of(&r, note, "The second law reads");
    r.strike_law(note, "A law with a table below its head.");
    r.commit("main");
    r.git(&["checkout", "-q", "-b", "br"]);
    r.replace(note, "| a | one |", "| a | two |");
    let o = r.sx("", &["check", "--base", "main"]);
    assert!(
        !o.ok && o.text.contains("in what its head holds below it"),
        "{}",
        o.text
    );
    let tbl = id_of(&r, note, "A law with a table below its head.");
    for args in [
        &["accept", tbl.as_str(), "--write"][..],
        &["fix", "--remint", "--write"][..],
    ] {
        let o = r.sx("", args);
        assert!(
            !o.ok
                && o.text
                    .contains("Restore the struck text as the base wrote it"),
            "{args:?}: {}",
            o.text
        );
    }
    r.replace(note, "| a | two |", "| a | one |");
    r.replace(note, "The first law as minted.", "The first law reworded.");
    r.ok("", &["accept", &first, "--write"]);
    r.strike_law(
        note,
        &format!("The second law reads [{first}](x.md#{first})."),
    );
    r.ok("", &["accept", &second, "--write"]);
    let fixed = r.ok("", &["fix", "--write"]);
    assert!(!fixed.contains("ALIAS"), "{fixed}");
    let o = r.sx("", &["check"]);
    assert!(o.ok && !o.text.contains("alias anchor"), "{}", o.text);
    r.ok("", &["accept", &second, "--write"]);
}

/// tavfa9ps9.c: a struck mention of an address an external project removed is history, read
/// from that project's own repository.
#[test]
fn a_struck_mention_of_an_external_project_reads_its_history() {
    let r = fresh(&[]);
    r.write("vendor/ext/AGENTS.md", "<silcrow>\n</silcrow>\n");
    let git = |args: &[&str]| {
        let mut all = vec!["-C", "vendor/ext"];
        all.extend(args);
        r.git(&all);
    };
    git(&["init", "-q", "-b", "main", "--template="]);
    r.ok("vendor/ext", &["install", "--write"]);
    r.write(
        "vendor/ext/docs/decisions/e.md",
        "# E\n\n**§ +gone A law the external project removed.**\n",
    );
    r.ok("vendor/ext", &["fix", "--write"]);
    let id = id_of(
        &r,
        "vendor/ext/docs/decisions/e.md",
        "A law the external project removed.",
    );
    git(&["add", "-A"]);
    git(&["commit", "-q", "--no-verify", "-m", "one"]);
    r.write("vendor/ext/docs/decisions/e.md", "# E\n");
    git(&["add", "-A"]);
    git(&["commit", "-q", "--no-verify", "-m", "two"]);
    r.write(
        "docs/guide.md",
        &format!("# Guide\n\nOnce ~~§ vendor/ext:{id}~~ held.\n"),
    );
    let o = r.sx("", &["check"]);
    assert!(o.ok, "{}", o.text);
    r.append(
        "docs/guide.md",
        "\nNever ~~§ vendor/ext:abcdefgh1~~ held.\n",
    );
    let o = r.sx("", &["check"]);
    assert!(!o.ok && o.text.contains("abcdefgh1"), "{}", o.text);
}

// ---------------------------------------------------------------------------------------------
// Rows the sections above leave: each walks its rows on the single template.

/// A branch `work` off the single template: law `law` with (a), `other` with (a), each marked.
fn single() -> (Repo, &'static Template) {
    let tpl = Template::single();
    let r = Repo::from(tpl);
    r.git(&["checkout", "-q", "-b", "work"]);
    (r, tpl)
}

const NOTE: &str = "docs/decisions/a.md";
const LAW: &str = "The service retries a failed upload.";

/// sh08cg85f.d: a `?` added to an active law no marker names makes it a draft a comparing
/// `check` names, keeping its id and its clauses.
#[test]
fn an_active_law_made_a_draft_is_named() {
    let (r, tpl) = single();
    let id = tpl.id("law");
    r.replace(
        NOTE,
        &format!("**§ <a id=\"{id}\""),
        &format!("**§? <a id=\"{id}\""),
    );
    let code: Vec<&str> = tpl
        .src
        .split("\n\n")
        .filter(|b| !b.contains(&format!("§ {id}")))
        .collect();
    r.write("src/lib.rs", &format!("{}\n", code.join("\n\n").trim_end()));
    let o = r.sx("", &["check", "--base", "main"]);
    assert!(
        o.text.contains(&format!("§ {id}")) && o.text.contains("draft"),
        "{}",
        o.text
    );
    assert!(r.read(NOTE).contains("- (a) Each retry waits one second."));
}

/// sh08cg85f.f, pxb8k3rpp.e, t01d8tt8q.j: a struck law retires its clauses, its markers fail
/// `check` until `accept`, which deletes them and keeps the text.
#[test]
fn a_struck_law_fails_its_markers_until_accept() {
    let (r, tpl) = single();
    let id = tpl.id("law");
    r.strike_law(NOTE, LAW);
    let (ok, f) = r.findings("", &[]);
    assert!(
        !ok && has(&f, &format!("`{id}` points at a struck law")),
        "{f:?}"
    );
    assert!(
        has(&f, &format!("`{id}.a` points at a retired clause")),
        "{f:?}"
    );
    r.ok("", &["accept", id, "--write"]);
    assert!(!r.read("src/lib.rs").contains(id));
    assert!(r.read(NOTE).contains(&format!("~~{LAW}~~")));
    assert!(r.read(NOTE).contains("- (a) Each retry waits one second."));
    r.ok("", &["check"]);
}

/// sh08cg85f.g, sh08cg85f.h, pxb8k3rpp.l: tildes taken off a strike the comparison point holds
/// fail a comparing `check`, and off a strike only the branch wrote give the law back.
#[test]
fn tildes_taken_off_a_strike_revive_only_an_unpublished_one() {
    let (r, tpl) = single();
    let id = tpl.id("law");
    r.strike_law(NOTE, LAW);
    r.strike_clause(NOTE, "Each log line names the file.");
    r.replace(NOTE, &format!("~~{LAW}~~"), LAW);
    r.replace(
        NOTE,
        "~~Each log line names the file.~~",
        "Each log line names the file.",
    );
    r.ok("", &["check", "--base", "main"]);
    r.strike_law(NOTE, LAW);
    r.ok("", &["accept", id, "--write"]);
    r.commit("struck");
    r.git(&["checkout", "-q", "main"]);
    r.git(&["merge", "-q", "--ff-only", "work"]);
    r.git(&["checkout", "-q", "-b", "revive"]);
    r.replace(NOTE, &format!("~~{LAW}~~"), LAW);
    let o = r.sx("", &["check", "--base", "main"]);
    assert!(
        !o.ok && o.text.contains("a published strike is terminal"),
        "{}",
        o.text
    );
    let d = r.ok("", &["diff", "--law", id]);
    assert!(d.contains(id), "{d}");
}

/// sh08cg85f.l, pxb8k3rpp.j: deleting a law or a clause the comparison point held is named by a
/// comparing `check`, and a pointer left on it fails.
#[test]
fn a_deleted_law_or_clause_is_named() {
    let (r, tpl) = single();
    let other = tpl.id("other");
    r.replace(NOTE, "\n- (a) Each retry waits one second.\n", "");
    let o = r.sx("", &["check", "--base", "main"]);
    assert!(!o.ok, "{}", o.text);
    assert!(
        o.text.contains(&format!("{}.a", tpl.id("law"))),
        "{}",
        o.text
    );
    let note = r.read(NOTE);
    let at = note.find("**§ <a id=\"").unwrap();
    let keep = &note[..note[at + 1..]
        .find("**§ <a id=\"")
        .map_or(note.len(), |p| p + at + 1)];
    r.write(NOTE, keep);
    let o = r.sx("", &["check", "--base", "main"]);
    assert!(!o.ok && o.text.contains(other), "{}", o.text);
}

/// sh08cg85f.q, pxb8k3rpp.p, zrsmexfjm.h, qeka6zh48.r: `eject` leaves an active sentence in bold
/// and a clause as written, deletes a struck law with its clauses and a tombstone, and deletes an
/// adoption with its body.
#[test]
fn eject_leaves_prose() {
    let tpl = Template::mono();
    let (r, id) = adopting(tpl);
    r.strike_law("docs/decisions/r.md", "The gateway signs each response.");
    r.replace(
        "docs/decisions/r.md",
        "- (a) The signature names its key.",
        "- (a) **Retired.**",
    );
    r.ok("", &["eject", "--write"]);
    let note = r.read("docs/decisions/r.md");
    assert!(
        note.contains("**The gateway rejects an unsigned request.**"),
        "{note}"
    );
    assert!(!note.contains("The gateway signs each response."), "{note}");
    assert!(!note.contains("~~"), "{note}");
    assert!(
        note.contains("- (a) The gateway logs each rejection."),
        "{note}"
    );
    assert!(!note.contains("Retired"), "{note}");
    assert_eq!(
        r.try_read("docs/decisions/adopt.md")
            .unwrap_or_default()
            .trim(),
        "# Adopt"
    );
    let _ = id;
}

/// pxb8k3rpp.o, n78k6apjw.g: on the default branch, where no comparing check runs, `fix`
/// refuses an active clause written by hand on a letter the last commit holds struck, as it
/// refuses a taken id.
#[test]
fn fix_refuses_a_retired_letter_written_by_hand() {
    let tpl = Template::single();
    let r = Repo::from(tpl);
    let id = tpl.id("law");
    r.strike_clause(NOTE, "Each retry waits one second.");
    r.ok("", &["accept", &format!("{id}.a"), "--write"]);
    r.commit("retired");
    r.replace(
        NOTE,
        "~~Each retry waits one second.~~",
        "Approvals expire after a day.",
    );
    r.append(
        "src/lib.rs",
        &format!("\n// § {id}.a\npub fn expire() {{}}\n"),
    );
    let o = r.sx("", &["fix", "--write"]);
    assert!(
        !o.ok
            && o.text.contains(&format!("§ {id}.a"))
            && o.text.contains("never takes another meaning"),
        "{}",
        o.text
    );
}

/// pxb8k3rpp.n: a clause struck at the comparison point keeps its text.
#[test]
fn a_published_struck_clause_keeps_its_text() {
    let (r, _) = single();
    r.strike_clause(NOTE, "Each log line names the file.");
    r.ok("", &["fix", "--write"]);
    r.commit("struck");
    r.git(&["checkout", "-q", "main"]);
    r.git(&["merge", "-q", "--ff-only", "work"]);
    r.git(&["checkout", "-q", "-b", "edit"]);
    r.replace(
        NOTE,
        "~~Each log line names the file.~~",
        "~~Each log line names the path.~~",
    );
    let o = r.sx("", &["check", "--base", "main"]);
    assert!(
        !o.ok && o.text.contains("Restore the struck text"),
        "{}",
        o.text
    );
}

/// n78k6apjw.d, n78k6apjw.e: a remint of a law the base lacks and nothing cites frees its old
/// id, and a remint back to an alias anchor declares it again.
#[test]
fn a_remint_frees_or_takes_back_an_id() {
    let (r, tpl) = single();
    r.append(NOTE, "\n**§ +born A law born on the branch.**\n");
    r.append("src/lib.rs", "\n// § +born\npub fn born() {}\n");
    r.ok("", &["fix", "--write"]);
    let born = id_of(&r, NOTE, "A law born on the branch.");
    r.replace(
        NOTE,
        "A law born on the branch.",
        "A law born on this branch.",
    );
    r.ok("", &["accept", &born, "--write"]);
    assert!(!r.read(NOTE).contains(&born), "{}", r.read(NOTE));
    assert_eq!(r.mint_probe("", "A law born on the branch."), Ok(born));
    let id = tpl.id("law");
    r.replace(NOTE, LAW, "The service retries each failed upload.");
    r.ok("", &["accept", id, "--write"]);
    let new = id_of(&r, NOTE, "The service retries each failed upload.");
    assert!(r.read(NOTE).contains(&format!("<a id=\"{id}\"></a>")));
    r.replace(NOTE, "The service retries each failed upload.", LAW);
    r.ok("", &["accept", &new, "--write"]);
    assert_eq!(id_of(&r, NOTE, LAW), id);
    assert!(!r.read(NOTE).contains(&format!("<a id=\"{id}\"></a>")));
    r.ok("", &["check"]);
}

/// tavfa9ps9.f: a pointer to an alias anchor warns in `check`, and `fix` writes the current id.
#[test]
fn fix_rewrites_a_pointer_to_an_alias() {
    let (r, tpl) = single();
    let id = tpl.id("law");
    r.replace(NOTE, LAW, "The service retries each failed upload.");
    r.ok("", &["accept", id, "--write"]);
    let new = id_of(&r, NOTE, "The service retries each failed upload.");
    r.write("docs/guide.md", &format!("# Guide\n\nRead § {id}.\n"));
    let o = r.sx("", &["check"]);
    assert!(o.text.contains("names an alias anchor"), "{}", o.text);
    r.ok("", &["fix", "--write"]);
    assert!(r.read("docs/guide.md").contains(&format!("§ {new}")));
    let o = r.sx("", &["check"]);
    assert!(!o.text.contains("alias anchor"), "{}", o.text);
}

/// t01d8tt8q.c: a digest taken off a marker whose span drifted since `HEAD` leaves it bare, and
/// `fix` fails naming the `accept` that reads it.
#[test]
fn fix_pins_no_drift_left_bare() {
    let (r, tpl) = single();
    let id = tpl.id("law");
    let src = r.read("src/lib.rs");
    let pinned = src
        .lines()
        .find(|l| l.starts_with(&format!("// § {id}@")))
        .unwrap();
    r.write(
        "src/lib.rs",
        &src.replacen(pinned, &format!("// § {id}"), 1).replacen(
            "pub fn up() {}",
            "pub fn up() { let _ = 1; }",
            1,
        ),
    );
    let o = r.sx("", &["fix", "--write"]);
    assert!(
        !o.ok && o.text.contains("`fix` pins no drift"),
        "{}",
        o.text
    );
    assert!(r.read("src/lib.rs").contains(&format!("// § {id}\n")));
    // Committed bare, the drift is read since the last commit that held the pin: neither
    // `check` nor `fix` takes it for a marker never pinned.
    r.commit("bare and drifted");
    r.write(
        "src/lib.rs",
        &format!("{}\n// touch\n", r.read("src/lib.rs")),
    );
    r.commit("touch");
    let o = r.sx("", &["check"]);
    assert!(
        !o.ok
            && o.text.contains("is bare, and ")
            && !o.text.contains("Run `silcrow fix` to pin it"),
        "{}",
        o.text
    );
    let o = r.sx("", &["fix", "--write"]);
    assert!(
        !o.ok && o.text.contains("`fix` pins no drift"),
        "{}",
        o.text
    );
    assert!(r.read("src/lib.rs").contains(&format!("// § {id}\n")));
    r.ok("", &["accept", id, "--write"]);
    r.ok("", &["check"]);
}

/// t01d8tt8q.g, qmvyyezgg.g: `fix --remint` after a scheme change pins each held pin under this
/// binary's scheme and records it.
#[test]
fn fix_remint_pins_under_the_new_scheme() {
    let (r, _) = single();
    common::record_scheme(r.root(), "24");
    r.commit("old scheme");
    r.ok("", &["fix", "--remint", "--write"]);
    assert_eq!(
        common::recorded_scheme(r.root()),
        Some(common::binary_scheme())
    );
    r.ok("", &["check"]);
}

/// t01d8tt8q.h: a merge whose only conflict on a marker is its digest leaves it bare and drifted
/// after `fix`, for `accept`.
#[test]
fn a_digest_conflict_leaves_a_bare_drift() {
    let (r, tpl) = single();
    let id = tpl.id("other");
    let body =
        "pub fn log() {\n    let a = 1;\n    let b = 2;\n    let c = 3;\n    let _ = (a, b, c);\n}";
    r.replace("src/lib.rs", "pub fn log() {}", body);
    r.ok("", &["accept", id, "--write"]);
    r.commit("span");
    r.git(&["checkout", "-q", "-b", "side"]);
    r.replace("src/lib.rs", "let a = 1;", "let a = 10;");
    r.ok("", &["accept", id, "--write"]);
    r.commit("side");
    r.git(&["checkout", "-q", "work"]);
    r.replace("src/lib.rs", "let c = 3;", "let c = 30;");
    r.ok("", &["accept", id, "--write"]);
    r.commit("work");
    let merged = r.git_out(&["merge", "-q", "side"]);
    assert!(!merged.ok, "the merge did not conflict: {}", merged.text);
    let o = r.sx("", &["fix", "--write"]);
    assert!(o.text.contains("RESOLVE src/lib.rs"), "{}", o.text);
    r.git(&["add", "src/lib.rs"]);
    let o = r.sx("", &["fix", "--write"]);
    assert!(!o.ok && o.text.contains("accept"), "{}", o.text);
}

/// t01d8tt8q.i: a marker whose span cannot be parsed fails `check`, `fix` and `accept`.
#[test]
fn an_unreadable_span_fails_every_verb() {
    let (r, tpl) = single();
    let id = tpl.id("law");
    r.replace("src/lib.rs", "pub fn up() {}", "pub fn up( {}");
    for args in [
        &["check"][..],
        &["fix", "--write"][..],
        &["accept", id, "--write"][..],
    ] {
        let o = r.sx("", args);
        assert!(!o.ok, "{args:?}: {}", o.text);
    }
}

// ---------------------------------------------------------------------------------------------
// Second audit

/// The ids of the laws of `rel`, in order.
fn ids(r: &Repo, rel: &str) -> Vec<String> {
    r.read(rel)
        .split("id=\"")
        .skip(1)
        .map(|s| s[..9].to_string())
        .collect()
}

/// t01d8tt8q.j: an `accept` that moves one peer of a `§ one` line re-pins that
/// peer alone, and a peer that had drifted stays drifted, though it moved elsewhere.
#[test]
fn a_removal_leaves_a_drifted_peer_of_a_one_line_drifted() {
    let r = fresh(&[]);
    r.write(
        "docs/decisions/x.md",
        "# X\n\n**§ +a Law A.**\n\n- (a) Clause A.a.\n\n**§ +b Law B.**\n\n- (a) Clause B.a.\n",
    );
    r.ok("", &["fix", "--write"]);
    let [a, b] = <[String; 2]>::try_from(ids(&r, "docs/decisions/x.md")).unwrap();
    r.write(
        "src/lib.rs",
        &format!("fn f(c: bool) {{\n    // § {a}\n    let u = 1;\n    if c {{\n        // § {a}.a\n        let _ = u;\n    }}\n}}\n\nfn g(c: bool) {{\n    // § one {a}, {b}\n    if c {{\n        // § {b}.a\n        let _ = 2;\n    }}\n}}\n"),
    );
    r.ok("", &["fix", "--write"]);
    r.commit("main");
    let src = r.read("src/lib.rs");
    let pin = src.split(&format!("one {a}@")).nth(1).unwrap()[..5].to_string();
    r.replace(
        "src/lib.rs",
        &format!("one {a}@{pin}"),
        &format!("one {a}@00000"),
    );
    r.replace("docs/decisions/x.md", "Clause A.a.", "~~Clause A.a.~~");
    r.replace("docs/decisions/x.md", "Clause B.a.", "~~Clause B.a.~~");
    r.ok(
        "",
        &["accept", &format!("{a}.a"), &format!("{b}.a"), "--write"],
    );
    assert!(
        r.read("src/lib.rs").contains(&format!("one {a}@00000")),
        "{}",
        r.read("src/lib.rs")
    );
    let o = r.sx("", &["check"]);
    assert!(
        !o.ok
            && o.text
                .contains(&format!("§ {a} changed since its pin @00000")),
        "{}",
        o.text
    );
}

/// A project behind its own `.git` at `vendor/ext` declaring `sentence`, committed there: its id.
fn external(r: &Repo, sentence: &str) -> String {
    r.write("vendor/ext/AGENTS.md", "<silcrow>\n</silcrow>\n");
    r.git(&[
        "-C",
        "vendor/ext",
        "init",
        "-q",
        "-b",
        "main",
        "--template=",
    ]);
    r.ok("vendor/ext", &["install", "--write"]);
    r.write(
        "vendor/ext/docs/decisions/e.md",
        &format!("# E\n\n**§ +ext {sentence}**\n"),
    );
    r.ok("vendor/ext", &["fix", "--write"]);
    r.git(&["-C", "vendor/ext", "add", "-A"]);
    r.git(&[
        "-C",
        "vendor/ext",
        "commit",
        "-q",
        "--no-verify",
        "-m",
        "ext",
    ]);
    id_of(r, "vendor/ext/docs/decisions/e.md", sentence)
}

/// z0xqn70bp.h, z0xqn70bp.b, d0ta3jafx.a: the `diff --law`, the `accept` and the `accept`
/// placeholder of a drifted pin of an external project's law name the project that marks it with
/// `-C :/<path>`, and run as printed from the root project, a directory below it and another
/// project; the project that marks it names it bare.
#[test]
fn the_accept_of_an_external_pin_names_its_project_from_the_root() {
    let r = fresh(&["packages/app", "packages/web"]);
    let eid = external(&r, "An external rule.");
    r.write(
        "packages/app/src/lib.rs",
        &format!("pub fn e() {{\n    // § vendor/ext:{eid}\n    let _ = 1;\n}}\n"),
    );
    r.write("packages/web/src/lib.rs", "pub fn w() {}\n");
    r.write("src/lib.rs", "pub fn f() {}\n");
    r.ok("", &["fix", "--all", "--write"]);
    r.commit("pins");
    r.replace("packages/app/src/lib.rs", "let _ = 1;", "let _ = 2;");
    let call = format!("`silcrow -C :/packages/app accept vendor/ext:{eid}`");
    let bare = r.sx("packages/app/src", &["check", "--all"]);
    assert!(
        bare.text
            .contains(&format!("`silcrow accept vendor/ext:{eid}`")),
        "{}",
        bare.text
    );
    let review = format!("`silcrow -C :/packages/app diff --law vendor/ext:{eid}`");
    for dir in ["", "src", "packages/web"] {
        let o = r.sx(dir, &["check", "--all"]);
        assert!(!o.ok && o.text.contains(&call), "{dir}: {}", o.text);
        assert!(o.text.contains(&review), "{dir}: {}", o.text);
        let shown = r.sx(
            dir,
            &[
                "-C",
                ":/packages/app",
                "diff",
                "--law",
                &format!("vendor/ext:{eid}"),
            ],
        );
        assert!(
            shown.ok && shown.text.contains("+    let _ = 2;"),
            "{dir}: {}",
            shown.text
        );
        r.ok(
            dir,
            &[
                "-C",
                ":/packages/app",
                "accept",
                &format!("vendor/ext:{eid}"),
                "--dry-run",
            ],
        );
        // The placeholder of the drift line, filled with the address, runs as printed.
        let placeholder = "`silcrow -C :/packages/app accept vendor/ext:<address>...`";
        assert!(o.text.contains(placeholder), "{dir}: {}", o.text);
        let filled = placeholder.trim_matches('`').replace("<address>...", &eid);
        let args: Vec<&str> = filled.split(' ').skip(1).chain(["--dry-run"]).collect();
        r.ok(dir, &args);
    }
    r.ok(
        "packages/web",
        &[
            "-C",
            ":/packages/app",
            "accept",
            &format!("vendor/ext:{eid}"),
            "--write",
        ],
    );
    r.ok("", &["check", "--all"]);
}

/// sh08cg85f.i, sh08cg85f.p, zrsmexfjm.g: `accept` of a struck address of an external project
/// runs alone or with local addresses, and refuses one the external project reworded as it struck
/// it, naming that project.
#[test]
fn accept_takes_a_struck_address_of_an_external_project() {
    let r = fresh(&[]);
    let eid = external(&r, "An external rule.");
    let local = marked_law(&r, "docs/decisions/x.md", "A local rule.");
    r.append(
        "src/lib.rs",
        &format!("\n// § vendor/ext:{eid}\npub fn e() {{}}\n"),
    );
    r.ok("", &["fix", "--write"]);
    r.commit("pins");
    r.replace("src/lib.rs", "pub fn f() {}", "pub fn f() { let _ = 1; }");
    r.replace(
        "vendor/ext/docs/decisions/e.md",
        "An external rule.",
        "~~An external rule.~~",
    );
    let addr = format!("vendor/ext:{eid}");
    r.ok("", &["accept", &addr, &local, "--write"]);
    assert!(
        !r.read("src/lib.rs").contains(&addr),
        "{}",
        r.read("src/lib.rs")
    );
    r.ok("", &["check"]);
    r.git(&["checkout", "-q", "--", "src/lib.rs"]);
    r.replace(
        "vendor/ext/docs/decisions/e.md",
        "~~An external rule.~~",
        "~~An external rule, reworded.~~",
    );
    let o = r.sx("", &["accept", &addr, "--write"]);
    assert!(
        !o.ok && o.text.contains("[vendor/ext]") && o.text.contains("Restore"),
        "{}",
        o.text
    );
}

/// The copy a dry run or a multi-address `accept` writes into reads the laws of an external
/// project where they are, as the write does.
#[test]
fn a_copy_of_the_workspace_resolves_the_laws_of_an_external_project() {
    let r = fresh(&[]);
    let eid = external(&r, "An external rule holds.");
    r.append(
        "docs/decisions/x.md",
        "# X\n\n**§ +law A local rule holds.**\n",
    );
    r.append(
        "src/lib.rs",
        &format!("// § +law\npub fn f() {{}}\n// § vendor/ext:{eid}\npub fn e() {{}}\n"),
    );
    let addr = format!("vendor/ext:{eid}");
    let dry = r.ok("", &["fix"]);
    assert!(dry.contains(&format!("{addr}@")), "{dry}");
    r.ok("", &["fix", "--write"]);
    let local = id_of(&r, "docs/decisions/x.md", "A local rule holds.");
    r.commit("pins");
    r.replace(
        "docs/decisions/x.md",
        "A local rule holds.",
        "~~A local rule holds.~~",
    );
    let lib = r.read("src/lib.rs");
    let pinned = lib
        .lines()
        .find(|l| l.contains(&addr))
        .unwrap()
        .trim()
        .to_string();
    r.replace("src/lib.rs", &pinned, &format!("// § {addr}@bbbbb"));
    r.ok("", &["accept", &local, &addr, "--write"]);
    r.ok("", &["check"]);
}

/// The id `fix` mints for `sentence`, read from a scratch note it then deletes.
fn mint_of(r: &Repo, sentence: &str) -> String {
    r.write(
        "docs/decisions/tmp.md",
        &format!("# T\n\n**§ +t {sentence}**\n"),
    );
    r.ok("", &["fix", "--write"]);
    let id = id_of(r, "docs/decisions/tmp.md", sentence);
    std::fs::remove_file(r.path("docs/decisions/tmp.md")).unwrap();
    id
}

/// cmx8g7zp2.b, n78k6apjw.g: an id a head without an anchor carried on the default branch is
/// taken once deleted, and an id that only a fenced example wrote there is not.
#[test]
fn an_id_is_taken_by_a_published_head_and_never_by_a_fenced_example() {
    let r = fresh(&[]);
    let gone = mint_of(&r, "An anchorless law on main.");
    r.write(
        "docs/decisions/x.md",
        &format!("# X\n\n**§ {gone} An anchorless law on main.**\n"),
    );
    r.commit("anchorless");
    r.write("docs/decisions/x.md", "# X\n");
    r.commit("deleted");
    let fenced = mint_of(&r, "A fenced example law.");
    r.write(
        "docs/decisions/z.md",
        &format!("# Z\n\n```markdown\n**§ <a id=\"{fenced}\">{fenced}</a> A fenced example law.**\n```\n"),
    );
    r.commit("example");
    r.git(&["checkout", "-q", "-b", "br"]);
    r.write(
        "docs/decisions/y.md",
        "# Y\n\n**§ +back An anchorless law on main.**\n",
    );
    let o = r.sx("", &["fix", "--write"]);
    assert!(
        !o.ok && o.text.contains(&format!("mints {gone}")),
        "{}",
        o.text
    );
    r.write(
        "docs/decisions/y.md",
        "# Y\n\n**§ +real A fenced example law.**\n",
    );
    r.ok("", &["fix", "--write"]);
    assert!(r.read("docs/decisions/y.md").contains(&fenced));
}

/// cme63msgx.d, t0jfkh0n1.j: in a nested project, `diff --law` takes the qualified addresses its
/// `check` names, and the one `accept` of a shared cause runs from the root, re-pinning each
/// address where its pins sit.
#[test]
fn a_nested_project_diffs_and_accepts_the_laws_of_others_it_pins() {
    let r = fresh(&["app", "svc"]);
    r.write("docs/decisions/r.md", "# R\n\n**§ +r1 Root law.**\n");
    r.ok("", &["fix", "--write"]);
    let rid = id_of(&r, "docs/decisions/r.md", "Root law.");
    r.write("svc/docs/decisions/s.md", "# S\n\n**§ +s1 Svc law.**\n");
    r.ok("svc", &["fix", "--write"]);
    let sid = id_of(&r, "svc/docs/decisions/s.md", "Svc law.");
    r.write("app/docs/decisions/a.md", "# A\n\n**§ +a1 App law.**\n");
    r.ok("app", &["fix", "--write"]);
    let aid = id_of(&r, "app/docs/decisions/a.md", "App law.");
    r.write(
        "app/src/lib.rs",
        &format!("fn helper() -> i32 {{\n    1\n}}\nfn f() -> i32 {{\n    // § {aid}\n    helper()\n}}\nfn g() -> i32 {{\n    // § .:{rid}\n    helper()\n}}\nfn h() -> i32 {{\n    // § svc:{sid}\n    helper()\n}}\n"),
    );
    r.ok("app", &["fix", "--write"]);
    r.commit("main");
    r.replace("app/src/lib.rs", "\n    1\n", "\n    2\n");
    for addr in [format!(".:{rid}"), format!("svc:{sid}"), aid.clone()] {
        let o = r.sx("app", &["diff", "--law", &addr]);
        assert!(o.ok && o.text.contains("helper"), "{addr}: {}", o.text);
    }
    r.ok("", &["diff", "--all", "--law", &format!(".:{rid}")]);
    let md = r.ok("app", &["diff", "--md"]);
    let line = md
        .lines()
        .find(|l| l.trim_start().starts_with("silcrow accept"))
        .unwrap_or_else(|| panic!("{md}"));
    assert!(
        line.contains(&format!(".:{rid}")) || line.contains(&rid),
        "{line}"
    );
    let mut args: Vec<&str> = line.split_whitespace().skip(1).collect();
    args.push("--write");
    r.ok("", &args);
    r.ok("app", &["check"]);
}

/// fxas3vhge.e: a provisional marker in a fence or in inline code of a Markdown manual is an
/// example `check` leaves, as `fix` does, and one in its prose fails until `fix` mints it.
#[test]
fn a_provisional_marker_in_a_manual_example_is_no_marker() {
    let r = fresh(&[]);
    r.replace("AGENTS.md", "docs=\"docs/*.md\"", "docs=\"README.md\"");
    r.write(
        "README.md",
        "# Guide\n\n```markdown\n<!-- § +fenced-doc -->\n```\n\nInline `<!-- § +inline-doc -->`.\n",
    );
    r.ok("", &["check"]);
    r.append("README.md", "\n<!-- § +real -->\nText.\n");
    let o = r.sx("", &["check"]);
    assert!(
        !o.ok && o.text.contains("README.md:9: provisional marker § +real"),
        "{}",
        o.text
    );
}

/// wt9yvd3gw.e: a struck row or a row tombstone that no law of its note holds fails `check`, as
/// a struck item does.
#[test]
fn a_leftover_retired_row_fails_check() {
    let r = fresh(&[]);
    r.write(
        "docs/decisions/x.md",
        "# X\n\n| col | rule |\n| --- | --- |\n| (a) | ~~Leftover struck row under no law.~~ |\n| (b) **Retired.** | |\n",
    );
    let o = r.sx("", &["check"]);
    for line in [5, 6] {
        assert!(
            o.text.contains(&format!(
                "x.md:{line}: a struck clause or a tombstone that no law holds"
            )),
            "{}",
            o.text
        );
    }
}

/// tavfa9ps9.f, sh08cg85f.o: a struck head that cites an alias of another project keeps that
/// cite, and neither `fix` nor `check` asks to edit it.
#[test]
fn a_struck_head_keeps_its_qualified_alias_cite() {
    let r = fresh(&["svc"]);
    r.write(
        "svc/docs/decisions/s.md",
        "# S\n\n**§ +s1 Original service sentence.**\n",
    );
    r.write("svc/src/lib.rs", "// § +s1\npub fn s() {}\n");
    r.ok("svc", &["fix", "--write"]);
    let sid = id_of(&r, "svc/docs/decisions/s.md", "Original service sentence.");
    let cite = format!("Root law citing [svc:{sid}](../../svc/docs/decisions/s.md#{sid}).");
    r.write("docs/decisions/r.md", &format!("# R\n\n**§ +r1 {cite}**\n"));
    r.write("src/lib.rs", "// § +r1\npub fn r() {}\n");
    r.ok("", &["fix", "--write"]);
    let rid = id_of(&r, "docs/decisions/r.md", "Root law citing");
    r.commit("main");
    r.replace(
        "svc/docs/decisions/s.md",
        "Original service sentence.",
        "Reworded service sentence.",
    );
    r.ok("svc", &["accept", &sid, "--write"]);
    r.replace("docs/decisions/r.md", &cite, &format!("~~{cite}~~"));
    r.ok("", &["accept", &rid, "--write"]);
    let o = r.ok("", &["fix", "--write"]);
    assert!(!o.contains("ALIAS"), "{o}");
    assert!(r.read("docs/decisions/r.md").contains(&cite));
    let o = r.ok("", &["check"]);
    assert!(!o.contains("WRN"), "{o}");
}

/// pxmeee9ra.c, pxmeee9ra.g: a `?` in a table no law letters, here one in the body of a clause,
/// is text its pin reads.
#[test]
fn a_question_mark_in_a_table_of_a_clause_body_is_text() {
    let r = fresh(&[]);
    r.write(
        "docs/decisions/x.md",
        "# X\n\n**§ +l1 Law with list clause.**\n\n- (a) List clause with an example table in its body:\n\n  | col | meaning |\n  | --- | --- |\n  | (a)? | Literal question mark. |\n",
    );
    r.write("src/lib.rs", "// § +l1.a\npub fn f() {}\n");
    r.ok("", &["fix", "--write"]);
    r.ok("", &["check"]);
    r.replace("docs/decisions/x.md", "| (a)? |", "| (a) |");
    let o = r.sx("", &["check"]);
    assert!(
        !o.ok && o.text.contains("changed since its pin"),
        "{}",
        o.text
    );
}

/// qeka6zh48.l, qeka6zh48.s, sh08cg85f.q, pxb8k3rpp.p: `eject` takes the `§?` of a draft head
/// with its `§`, and the `?` of a draft clause, an item or a row, which stays the clause it is,
/// deletes a struck one, and letters the rest in order.
#[test]
fn eject_takes_off_the_draft_mark_of_a_clause() {
    let r = fresh(&[]);
    r.write(
        "docs/decisions/x.md",
        "# X\n\n**§? +draft A draft law.**\n\n- (+) Its clause.\n\n**§ +list Law with items.**\n\n- (a) Active item.\n- (b)? ~~Struck draft item.~~\n- (c)? Draft item.\n\n**§ +tbl Law with a table.**\n\n| row | rule |\n| --- | --- |\n| (a) | Active row. |\n| (b)? | Draft row. |\n",
    );
    r.write(
        "src/lib.rs",
        "// § +list.a\npub fn f() {}\n\n// § +tbl.a\npub fn g() {}\n",
    );
    r.ok("", &["fix", "--write"]);
    r.ok("", &["eject", "--write"]);
    let note = r.read("docs/decisions/x.md");
    assert!(!note.contains('?') && !note.contains("Struck"), "{note}");
    for line in [
        "\n**A draft law.**\n",
        "\n- (a) Its clause.\n",
        "\n- (a) Active item.\n\n- (b) Draft item.\n\n",
        "\n| (a) | Active row. |\n| (b) | Draft row. |\n",
    ] {
        assert!(note.contains(line), "{line:?} in {note}");
    }
}

// ---------------------------------------------------------------------------------------------
// Third audit

/// sh08cg85f.o, xnsbksxv6.k, z50y8eyxx.g: `accept` of several addresses refuses a struck
/// address of a sibling project whose published strike reads otherwise, as `accept` of it alone
/// does, and a write names each re-pin as written.
#[test]
fn accept_of_several_addresses_refuses_an_edited_published_strike_of_a_sibling() {
    let r = fresh(&["svc"]);
    let note = "svc/docs/decisions/s.md";
    r.write(
        note,
        "# S\n\n**§ +s1 A service rule.**\n\n| key | value |\n| --- | --- |\n| a | one |\n",
    );
    r.write("svc/src/lib.rs", "// § +s1\npub fn s() {}\n");
    r.ok("svc", &["fix", "--write"]);
    let sid = id_of(&r, note, "A service rule.");
    let local = marked_law(&r, "docs/decisions/x.md", "A local rule.");
    r.append(
        "src/lib.rs",
        &format!("\n// § svc:{sid}\npub fn e() {{}}\n"),
    );
    r.ok("", &["fix", "--write"]);
    r.replace(note, "A service rule.", "~~A service rule.~~");
    r.commit("main");
    r.git(&["checkout", "-q", "-b", "br"]);
    r.replace("src/lib.rs", "pub fn f() {}", "pub fn f() { let _ = 1; }");
    let addr = format!("svc:{sid}");
    let o = r.ok("", &["accept", &addr, &local, "--write"]);
    assert!(
        o.contains("  [.] REPIN ") && !o.contains("would REPIN"),
        "{o}"
    );
    r.git(&["checkout", "-q", "--", "src/lib.rs"]);
    r.replace("src/lib.rs", "pub fn f() {}", "pub fn f() { let _ = 1; }");
    r.replace(note, "| a | one |", "| a | two |");
    for args in [
        vec!["accept", &addr, "--write"],
        vec!["accept", &addr, &local, "--write"],
    ] {
        let o = r.sx("", &args);
        assert!(
            !o.ok
                && o.text
                    .contains("Restore the struck text as the base wrote it"),
            "{args:?}: {}",
            o.text
        );
    }
}

/// cme63msgx.b, cme63msgx.d: `diff --law` of a range reads a sibling project's laws at the two
/// ends as committed, so a law deleted on the branch is known and one only in the worktree is
/// not.
#[test]
fn diff_law_of_a_range_reads_a_sibling_at_its_committed_ends() {
    let r = fresh(&["app", "svc"]);
    let note = "svc/docs/decisions/s.md";
    r.write(note, "# S\n\n**§ +s1 A service rule.**\n");
    r.write("svc/src/lib.rs", "// § +s1\npub fn s() {}\n");
    r.ok("svc", &["fix", "--write"]);
    let sid = id_of(&r, note, "A service rule.");
    r.write("app/docs/decisions/a.md", "# A\n\n**§ +a1 An app rule.**\n");
    r.write(
        "app/src/lib.rs",
        &format!("// § +a1\npub fn f() {{}}\n\n// § svc:{sid}\npub fn g() {{}}\n"),
    );
    r.ok("app", &["fix", "--write"]);
    r.commit("main");
    r.git(&["checkout", "-q", "-b", "br"]);
    r.write(note, "# S\n");
    r.write("svc/src/lib.rs", "pub fn s() {}\n");
    let app = r.read("app/src/lib.rs");
    let kept: Vec<&str> = app
        .lines()
        .filter(|l| !l.contains(&format!("svc:{sid}")))
        .collect();
    r.write("app/src/lib.rs", &(kept.join("\n") + "\n"));
    r.commit("drop");
    r.write(note, "# S\n\n**§ +s2 A worktree rule.**\n");
    r.ok("svc", &["fix", "--write"]);
    let wid = id_of(&r, note, "A worktree rule.");
    r.ok(
        "app",
        &["diff", "main..HEAD", "--law", &format!("svc:{sid}")],
    );
    let o = r.sx(
        "app",
        &["diff", "main..HEAD", "--law", &format!("svc:{wid}")],
    );
    assert!(!o.ok && o.text.contains("names no law"), "{}", o.text);
    r.ok("app", &["diff", "main", "--law", &format!("svc:{wid}")]);
}

// ---------------------------------------------------------------------------------------------
// Fourth audit

/// z50y8eyxx.g, z50y8eyxx.h: each write step of a dry run of `fix`, of `accept` of one address
/// or of several, of `squash`, `compress`, `install` and `eject` says it would happen, and none
/// does under `--write`.
#[test]
fn a_dry_run_says_each_step_would_happen_and_a_write_does_not() {
    let r = fresh(&[]);
    let note = "docs/decisions/x.md";
    let kept = marked_law(&r, note, "A kept rule.");
    let gone = marked_law(&r, note, "A gone rule.");
    r.replace(note, "A gone rule.", "~~A gone rule.~~");
    r.replace("src/lib.rs", "pub fn f() {}", "pub fn f() { let _ = 1; }");
    // Each step line, its leading project tag set aside, as `[x] would STEP` writes it.
    let said = |args: &[&str], steps: &[&str]| {
        let o = r.ok("", args);
        let dry = args.contains(&"--dry-run");
        let lines: Vec<&str> = o
            .lines()
            .filter_map(|l| l.strip_prefix("  "))
            .map(
                |l| match l.strip_prefix('[').and_then(|r| r.split_once("] ")) {
                    Some((_, rest)) => rest,
                    None => l,
                },
            )
            .collect();
        for step in steps {
            let (would, bare) = (format!("would {step} "), format!("{step} "));
            let has = |start: &str| lines.iter().any(|l| l.starts_with(start));
            match dry {
                true => assert!(has(&would) && !has(&bare), "{args:?}: {o}"),
                false => assert!(has(&bare) && !o.contains("would"), "{args:?}: {o}"),
            }
        }
        o
    };
    let o = said(&["accept", &gone, "--dry-run"], &["UNMARK"]);
    assert!(o.contains("  [.] would UNMARK src/lib.rs:"), "{o}");
    said(&["accept", &gone, &kept, "--dry-run"], &["UNMARK", "REPIN"]);
    said(&["accept", &gone, &kept, "--write"], &["UNMARK", "REPIN"]);
    r.commit("main");
    r.git(&["checkout", "-q", "-b", "br"]);
    said(&["compress", &gone, "--dry-run"], &["REMOVE"]);
    said(&["compress", &gone, "--write"], &["REMOVE"]);
    r.append(note, "\n**§ +new A new rule.**\n");
    r.append("src/lib.rs", "// § +new\npub fn n() {}\n");
    said(&["fix", "--dry-run"], &["MINT", "PIN"]);
    said(&["fix", "--write"], &["MINT", "PIN"]);
    r.commit("fixed");
    r.append(note, "\n**§? +tmp A passing rule.**\n");
    r.ok("", &["fix", "--write"]);
    r.replace(note, "A passing rule.", "~~A passing rule.~~");
    said(&["squash", "--dry-run"], &["SQUASH"]);
    said(&["squash", "--write"], &["SQUASH"]);
    std::fs::remove_file(r.path(".git/hooks/pre-push")).unwrap();
    said(&["install", "--dry-run"], &["WRITE"]);
    said(&["install", "--write"], &["WRITE"]);
    said(&["eject", "--dry-run"], &["EJECT", "DELETE"]);
    said(&["eject", "--write"], &["EJECT", "DELETE"]);
}

/// f46qcnawn.g, j44p1s9z8.a: a comparison reads the point with the block the point
/// held, so a branch that makes a file a decision note still names the pin the point held there.
#[test]
fn a_comparison_reads_the_point_with_the_block_it_held() {
    let r = fresh(&[]);
    r.write("docs/decisions/x.md", "# X\n\n**§ +l1 A guided rule.**\n");
    r.write("src/lib.rs", "// § +l1\npub fn f() {}\n");
    r.write("guide/g.md", "# G\n\n<!-- § +l1 -->\nThe guide says it.\n");
    r.ok("", &["fix", "--write"]);
    r.commit("main");
    r.git(&["checkout", "-q", "-b", "br"]);
    r.replace(
        "AGENTS.md",
        "<silcrow ",
        "<silcrow notes=\"docs/decisions/**/*.md guide/*.md\" ",
    );
    r.write("guide/g.md", "# G\n\nThe guide says it.\n");
    let o = r.sx("", &["check", "--base", "main"]);
    assert!(
        o.text.contains("guide/g.md: § ") && o.text.contains("was pinned @"),
        "{}",
        o.text
    );
}

// ---------------------------------------------------------------------------------------------
// Fifth audit

/// f46qcnawn.g, cme63msgx.b: a range reads its ends with the nested projects and the test code
/// they held, so neither a nested block nor a `tests` list written only in the worktree hides
/// a committed change.
#[test]
fn a_range_reads_its_ends_with_their_boundaries_and_test_code() {
    let r = fresh(&[]);
    let note = "docs/decisions/x.md";
    r.write(note, "# X\n\n**§ +l1 A followed helper.**\n");
    r.write("src/sub/helper.rs", "pub fn help() -> i32 { 1 }\n");
    r.write(
        "src/lib.rs",
        "mod sub;\nuse sub::helper::help;\nfn f() -> i32 {\n    // § +l1\n    help()\n}\n",
    );
    r.write("src/extra.rs", "pub fn extra() -> i32 {\n    10\n}\n");
    r.ok("", &["fix", "--write"]);
    let id = id_of(&r, note, "A followed helper.");
    r.commit("main");
    r.git(&["checkout", "-q", "-b", "br"]);
    r.write("src/sub/helper.rs", "pub fn help() -> i32 { 2 }\n");
    r.write("src/extra.rs", "pub fn extra() -> i32 {\n    20\n}\n");
    r.ok("", &["accept", &id, "--write"]);
    r.commit("br");
    let shown = |r: &Repo| {
        let law = r.ok("", &["diff", "main..HEAD", "--law", &id]);
        let md = r.ok("", &["diff", "main..HEAD", "--md"]);
        (
            law.contains("src/sub/helper.rs"),
            md.contains("1 file changed under no law"),
        )
    };
    assert_eq!(shown(&r), (true, true));
    r.write("src/sub/AGENTS.md", "<silcrow scheme=\"25\"/>\n");
    assert_eq!(shown(&r), (true, true));
    std::fs::remove_file(r.path("src/sub/AGENTS.md")).unwrap();
    r.replace(
        "AGENTS.md",
        "<silcrow ",
        "<silcrow tests=\"src/sub/** src/extra.rs\" ",
    );
    assert_eq!(shown(&r), (true, true));
}

/// hvzg5fg8a.b: `squash --on-default-branch` never erases what that branch held active, a law
/// a plain commit brought or a merge brought, struck on top in the worktree: that is for
/// `compress`, once the strike is committed.
#[test]
fn squash_on_the_default_branch_keeps_what_it_held_active() {
    for merged in [false, true] {
        let r = fresh(&[]);
        let note = "docs/decisions/x.md";
        if merged {
            r.git(&["checkout", "-q", "-b", "work"]);
        }
        r.write(note, "# X\n\n**§ +l1 A late refund is refused.**\n");
        r.write("src/lib.rs", "fn f() -> i32 {\n    // § +l1\n    1\n}\n");
        r.ok("", &["fix", "--write"]);
        let id = id_of(&r, note, "A late refund is refused.");
        r.commit("law");
        if merged {
            r.git(&["checkout", "-q", "main"]);
            r.git(&["merge", "-q", "--no-ff", "--no-edit", "work"]);
        }
        r.replace(
            note,
            "A late refund is refused.",
            "~~A late refund is refused.~~",
        );
        r.ok("", &["accept", &id, "--write"]);
        r.ok("", &["squash", "--on-default-branch", "--write"]);
        assert!(
            r.read(note).contains("~~A late refund is refused.~~"),
            "{merged}"
        );
        r.commit("strike");
        r.ok("", &["compress", &id, "--on-default-branch", "--write"]);
        assert!(!r.read(note).contains("A late refund"), "{merged}");
    }
}

/// f46qcnawn.g, b97mwqfe3.a, j44p1s9z8.a: a directory a branch makes a nested project, or
/// stops being one, is read at each end with the boundaries that end holds: the callee it holds
/// leaves or enters the pin's read, and a pin the parent held there stays the parent's.
#[test]
fn a_project_made_or_unmade_on_a_branch_reads_each_end_with_its_boundaries() {
    let r = fresh(&[]);
    let note = "docs/decisions/x.md";
    r.write(note, "# X\n\n**§ +l1 A followed helper.**\n");
    r.write("src/sub/helper.rs", "pub fn help() -> i32 { 1 }\n");
    r.write(
        "src/sub/foo.rs",
        "pub fn foo() -> i32 {\n    // § +l1\n    3\n}\n",
    );
    r.write(
        "src/lib.rs",
        "mod sub;\nuse sub::helper::help;\nfn f() -> i32 {\n    // § +l1\n    help()\n}\n",
    );
    r.ok("", &["fix", "--write"]);
    let id = id_of(&r, note, "A followed helper.");
    r.commit("main");
    r.git(&["checkout", "-q", "-b", "made"]);
    r.write("src/sub/AGENTS.md", &r.read("AGENTS.md"));
    r.write("src/sub/foo.rs", "pub fn foo() -> i32 {\n    3\n}\n");
    r.ok("", &["accept", &id, "--write"]);
    r.commit("made");
    let md = r.ok("", &["diff", "main..HEAD", "--md"]);
    assert!(
        md.contains("No longer followed") && !md.contains("read alike"),
        "{md}"
    );
    let check = r.ok("", &["check", "--all", "--base", "main"]);
    assert!(
        !check.contains("src/sub:") && !check.contains("[src/sub] §"),
        "{check}"
    );
    assert!(
        check.contains(&format!("[.] src/sub/foo.rs: § {id} was pinned @")),
        "{check}"
    );
    r.git(&["checkout", "-q", "main"]);
    r.git(&["checkout", "-q", "-b", "unmade"]);
    r.write("src/sub/AGENTS.md", &r.read("AGENTS.md"));
    r.commit("nested");
    r.git(&["rm", "-q", "src/sub/AGENTS.md"]);
    r.ok("", &["accept", &id, "--write"]);
    r.commit("unmade");
    let md = r.ok("", &["diff", "HEAD~1..HEAD", "--md"]);
    assert!(
        md.contains("followed callee help") && !md.contains("read alike"),
        "{md}"
    );
}

/// s4rc762ft, s4rc762ft.a: `log` reads a note whose path holds a space, and a law declared
/// before the project had a block, then moved and reminted in one commit.
#[test]
fn log_reads_spaced_notes_and_history_before_the_block() {
    let r = Repo::empty();
    r.git(&["init", "-q", "-b", "main", "--template="]);
    r.write(
        "docs/decisions/my law.md",
        "# X\n\n**§ +l1 Born before the block.**\n",
    );
    r.write("src/lib.rs", "fn f() -> i32 {\n    // § +l1\n    1\n}\n");
    r.write("AGENTS.md", "<silcrow>\n</silcrow>\n");
    r.ok("", &["install", "--write"]);
    r.ok("", &["fix", "--write"]);
    let first = id_of(&r, "docs/decisions/my law.md", "Born before the block.");
    let block = r.read("AGENTS.md");
    std::fs::remove_file(r.path("AGENTS.md")).unwrap();
    r.commit("declare without a block");
    r.write(
        "AGENTS.md",
        &block.replace("<silcrow ", "<silcrow notes=\"other/*.md\" "),
    );
    r.write(
        "other/x.md",
        &r.read("docs/decisions/my law.md")
            .replace("Born before the block.", "Reworded with it."),
    );
    std::fs::remove_file(r.path("docs/decisions/my law.md")).unwrap();
    r.ok("", &["accept", &first, "--write"]);
    let second = id_of(&r, "other/x.md", "Reworded with it.");
    r.commit("block, move and remint");
    let log = r.ok("", &["log", &second]);
    assert!(
        log.contains(&format!("[{first}] declare")) && log.contains(&format!("[{second}] accept")),
        "{log}"
    );
}

/// f46qcnawn.g, s4rc762ft.a, bx4hdwv3s: `log` and `stats --history` read each commit under
/// the block it holds, so a law whose notes moved keeps its declaration and its remint.
#[test]
fn history_reads_each_commit_under_its_own_block() {
    let r = fresh(&[]);
    r.replace(
        "AGENTS.md",
        "<silcrow ",
        "<silcrow notes=\"old_notes/*.md\" ",
    );
    r.write("old_notes/x.md", "# X\n\n**§ +l1 First wording.**\n");
    r.write("src/lib.rs", "fn f() -> i32 {\n    // § +l1\n    1\n}\n");
    r.ok("", &["fix", "--write"]);
    let first = id_of(&r, "old_notes/x.md", "First wording.");
    r.commit("declare");
    r.replace("old_notes/x.md", "First wording.", "Second wording.");
    r.ok("", &["accept", &first, "--write"]);
    let second = id_of(&r, "old_notes/x.md", "Second wording.");
    r.commit("remint");
    r.write("docs/decisions/x.md", &r.read("old_notes/x.md"));
    std::fs::remove_file(r.path("old_notes/x.md")).unwrap();
    r.replace(
        "AGENTS.md",
        "<silcrow notes=\"old_notes/*.md\" ",
        "<silcrow ",
    );
    r.commit("move");
    let log = r.ok("", &["log", "--verbose", &second]);
    assert!(
        log.contains(&format!("[{first}] declare")) && log.contains(&format!("[{second}] accept")),
        "{log}"
    );
    let stats = r.ok("", &["stats", "--history"]);
    assert!(
        stats.contains("Never re-pinned: 0") && stats.contains(&format!("  {second}  ")),
        "{stats}"
    );
}

// ---------------------------------------------------------------------------------------------
// Writes that keep what a strike holds, and what a string or a fence shows

/// sh08cg85f.o, pxb8k3rpp.n, n78k6apjw.d: a published strike keeps the text and the cite paths it
/// was struck with when the note it cites moves and when the law it cites is reminted, the old id
/// staying as an anchor, so a comparing `check` passes with no restoring by hand.
#[test]
fn a_published_strike_keeps_its_cite_through_a_move_and_a_remint() {
    let r = fresh(&[]);
    let note = "docs/decisions/x.md";
    r.write(
        "docs/decisions/a.md",
        "# A\n\n**§ +cited A name is trimmed.**\n",
    );
    r.write(
        note,
        "# X\n\n**§ +old A law reads [+cited](a.md#+cited).**\n\n**§ +law A law stands.**\n\n- (a) A clause reads [+cited](a.md#+cited).\n- (b) A clause stands.\n",
    );
    r.write("src/lib.rs", "// § one +cited, +law.b\npub fn f() {}\n");
    r.ok("", &["fix", "--write"]);
    let cited = id_of(&r, "docs/decisions/a.md", "A name is trimmed.");
    let cite = format!("[{cited}](a.md#{cited})");
    r.strike_law(note, &format!("A law reads {cite}."));
    r.strike_clause(note, &format!("A clause reads {cite}."));
    r.commit("main");
    r.git(&["checkout", "-q", "-b", "br"]);
    let struck = r.read(note);
    std::fs::create_dir_all(r.path("docs/decisions/core")).unwrap();
    r.git(&["mv", "docs/decisions/a.md", "docs/decisions/core/a.md"]);
    r.ok("", &["fix", "--write"]);
    assert_eq!(r.read(note), struck);
    r.ok("", &["check", "--base", "main"]);
    let moved = "docs/decisions/core/a.md";
    r.replace(moved, "A name is trimmed.", "A name is cut.");
    r.ok("", &["accept", &cited, "--write"]);
    assert_eq!(r.read(note), struck);
    let anchor = format!("<a id=\"{cited}\"></a>");
    assert!(r.read(moved).contains(&anchor), "{}", r.read(moved));
    let o = r.ok("", &["check", "--base", "main"]);
    assert!(!o.contains("WRN"), "{o}");
}

/// b73qzqyt9.a, eh0rt4jyr: `fix` links an id and repairs a cite path in the prose of a note and in a
/// comment, and leaves both as written in a string, in inline code and in a `~~~` fence.
#[test]
fn fix_leaves_the_ids_and_paths_a_string_or_a_fence_shows() {
    let (r, tpl) = single();
    let id = tpl.id("law");
    let shown =
        format!("~~~\nSee {id} in [{id}](gone.md#{id}).\n~~~\n\nThe text `{id}` is shown.\n");
    r.append(NOTE, &format!("\n{shown}\nSee {id} here.\n"));
    let string = format!("TEXT = \"\"\"\nSee [{id}](gone.md#{id}).\n\"\"\"\n");
    r.write("src/m.py", &string);
    r.ok("", &["fix", "--write"]);
    let note = r.read(NOTE);
    assert!(note.contains(&shown), "{note}");
    assert!(note.contains(&format!("See [{id}](")), "{note}");
    assert_eq!(r.read("src/m.py"), string);
}

/// zrj8yeg6g: a head, an item or a row struck past its opening is a form error of every verb,
/// and a strike that opens a head or an item is followed by its reason.
#[test]
fn a_strike_of_a_part_is_a_form_error() {
    let r = fresh(&[]);
    let note = "docs/decisions/x.md";
    r.write(
        note,
        "# X\n\n**§ +head A head stands. And goes on.**\n\n**§ +law A law stands.**\n\n- (a) An item stands. And goes on.\n\n**§ +tbl A table stands.**\n\n| row | when | then |\n|---|---|---|\n| (a) | one | two |\n",
    );
    r.write(
        "src/lib.rs",
        "// § one +head, +law.a, +tbl.a\npub fn f() {}\n",
    );
    r.ok("", &["fix", "--write"]);
    r.commit("main");
    let whole = r.read(note);
    for (from, to) in [
        ("And goes on.**\n\n**§ ", "~~And goes on.~~**\n\n**§ "),
        (
            "An item stands. And goes on.",
            "An item stands. ~~And goes on.~~",
        ),
        ("| (a) | one |", "| (a) | ~~one~~ |"),
    ] {
        r.write(note, &whole);
        r.replace(note, from, to);
        for verb in [&["check"][..], &["fix", "--write"]] {
            let o = r.sx("", verb);
            assert!(o.text.contains("struck in part"), "{}", o.text);
        }
        assert!(!r.sx("", &["check"]).ok);
    }
    r.write(note, &whole);
    r.replace(
        note,
        "An item stands. And goes on.",
        "~~An item stands. And goes on.~~ Struck: an item moved to the table.",
    );
    let o = r.sx("", &["check"]);
    assert!(!o.text.contains("struck in part"), "{}", o.text);
    assert!(o.text.contains("struck"), "the marker names it: {}", o.text);
}

/// A conflict on a digest alone is resolved with the line breaks the file is written with.
#[test]
fn a_digest_conflict_in_a_crlf_file_stays_crlf() {
    let (r, tpl) = single();
    let id = tpl.id("other");
    let code = r.read("src/lib.rs");
    let pin = code.split(&format!("{id}@")).nth(1).unwrap()[..5].to_string();
    let line = |digest: &str| format!("// § {id}@{digest}\n");
    let conflict = format!(
        "<<<<<<< ours\n{}=======\n{}>>>>>>> theirs\n",
        line(&pin),
        line("zzzzz")
    );
    let code = code.replace(&line(&pin), &conflict).replace('\n', "\r\n");
    r.write("src/lib.rs", &code);
    let o = r.sx("", &["fix", "--write"]);
    assert!(o.text.contains("RESOLVE src/lib.rs"), "{}", o.text);
    let text = r.read("src/lib.rs");
    assert!(!text.contains("<<<<<<<"), "{text}");
    assert_eq!(text.matches('\n').count(), text.matches("\r\n").count());
}

/// A write the system refuses names the file it is refused on.
#[cfg(unix)]
#[test]
fn a_refused_write_names_its_file() {
    use std::os::unix::fs::PermissionsExt;
    let (r, _) = single();
    r.append(NOTE, "\n**§ +born A law born on the branch.**\n");
    let mode = |path: &str, mode| {
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(r.path(path), mode).unwrap();
    };
    mode(NOTE, 0o444);
    mode("docs/decisions", 0o555);
    let o = r.sx("", &["fix", "--write"]);
    mode("docs/decisions", 0o755);
    assert!(!o.ok && o.text.contains("cannot write"), "{}", o.text);
    assert!(o.text.contains("a.md"), "{}", o.text);
}

/// nk4k8tqpr: a head that cites a law minted in the same run hashes the id written there, whatever
/// the order of the two, so the graph is closed after one `fix`.
#[test]
fn a_head_mints_after_the_one_it_cites() {
    let r = fresh(&[]);
    r.write(
        "docs/decisions/x.md",
        "# X\n\n**§ +first A law reads [+second](x.md#+second).**\n\n**§ +second A name is trimmed.**\n",
    );
    r.write("src/lib.rs", "// § one +first, +second\npub fn f() {}\n");
    r.ok("", &["fix", "--write"]);
    r.ok("", &["check"]);
}
