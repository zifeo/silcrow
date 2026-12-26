//! Two markers never share one span, and a span guards the code that acts.

use predicates::prelude::*;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

mod common;

fn run(dir: &Path, args: &[&str]) -> assert_cmd::assert::Assert {
    let mut com = common::silcrow();
    com.env_remove("CI");
    com.current_dir(dir).args(args).assert()
}

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// A git repository at `dir` whose `AGENTS.md` block carries `attrs`, as `install` completes it.
fn install(dir: &Path, attrs: &str) {
    let status = std::process::Command::new("git")
        .args(["init", "-q", "-b", "main", "--template="])
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .status()
        .unwrap();
    assert!(status.success());
    write(dir, "AGENTS.md", &format!("<silcrow{attrs}>\n</silcrow>\n"));
    run(dir, &["install", "--write"]).success();
}

const NOTE: &str = "# Fees\n\n**§ +fee A fee is charged once.**\n\n- (+) The fee is one unit.\n\n- (+) A refund returns the fee.\n\n**§ +cap A total never exceeds the cap.**\n";

/// A project with the laws of `NOTE`, minted, and `code` as `src/lib.rs`, its markers naming
/// `fee` and `cap` by their ids.
fn tree(code: &str) -> (tempfile::TempDir, String, String) {
    let dir = tempdir().unwrap();
    install(dir.path(), "");
    write(dir.path(), "docs/decisions/fees.md", NOTE);
    run(dir.path(), &["fix", "--write"]);
    let note = fs::read_to_string(dir.path().join("docs/decisions/fees.md")).unwrap();
    let ids: Vec<String> = note
        .split("id=\"")
        .skip(1)
        .map(|s| s[..9].to_string())
        .collect();
    let (fee, cap) = (ids[0].clone(), ids[1].clone());
    write(
        dir.path(),
        "src/lib.rs",
        &code.replace("FEE", &fee).replace("CAP", &cap),
    );
    run(dir.path(), &["fix", "--write"]).success();
    (dir, fee, cap)
}

/// Every address of `NOTE` marked once in its own span, so only the span under test can fail.
const REST: &str = "\npub fn refund(total: u32) -> u32 {\n    // § FEE.b\n    total - 1\n}\n\npub fn capped(total: u32) -> u32 {\n    // § CAP\n    total.min(9)\n}\n\npub fn unit() -> u32 {\n    // § FEE.a\n    1\n}\n";

fn shared(dir: &Path, first: &str, second: &str) {
    run(dir, &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "src/lib.rs:2: § {first} and § {second} at line 3 share one span"
        )));
}

#[test]
fn two_markers_of_one_law_in_one_span_fail() {
    let (dir, fee, _) =
        tree(&format!("pub fn charge(total: u32) -> u32 {{\n    // § FEE.a\n    // § FEE.a\n    total + 1\n}}\n{REST}"));
    shared(dir.path(), &format!("{fee}.a"), &format!("{fee}.a"));
}

#[test]
fn a_law_and_its_own_clause_in_one_span_fail() {
    let (dir, fee, _) =
        tree(&format!("pub fn charge(total: u32) -> u32 {{\n    // § FEE\n    // § FEE.a\n    total + 1\n}}\n{REST}"));
    shared(dir.path(), &fee, &format!("{fee}.a"));
}

#[test]
fn two_clauses_in_one_span_fail() {
    let (dir, fee, _) =
        tree(&format!("pub fn charge(total: u32) -> u32 {{\n    // § FEE.a\n    // § FEE.b\n    total + 1\n}}\n{REST}"));
    shared(dir.path(), &format!("{fee}.a"), &format!("{fee}.b"));
}

#[test]
fn two_unrelated_laws_in_one_span_fail() {
    let (dir, fee, cap) =
        tree(&format!("pub fn charge(total: u32) -> u32 {{\n    // § FEE.a\n    // § CAP\n    total + 1\n}}\n{REST}"));
    shared(dir.path(), &format!("{fee}.a"), &cap);
}

#[test]
fn two_stretches_that_overlap_without_nesting_fail() {
    let (dir, fee, cap) = tree(&format!(
        "pub fn charge(total: u32) -> u32 {{\n    // § FEE\n    let base = total * 2;\n    // § CAP\n    let more = base + 1;\n    // § end FEE\n    let most = more * 3;\n    // § end CAP\n    most\n}}\n{REST}"
    ));
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "src/lib.rs:2: § {fee} and § {cap} at line 4 have spans that overlap without one holding the other"
        )));
}

#[test]
fn a_span_strictly_inside_another_passes() {
    let (dir, _, _) = tree(&format!(
        "pub fn charge(total: u32) -> u32 {{\n    // § FEE\n    let base = total * 2;\n    // § FEE.a\n    let more = base + 1;\n    // § end FEE.a\n    more\n}}\n{REST}"
    ));
    run(dir.path(), &["check"]).success();
}

/// rr512n5e2.s: a marker inside the `§ end` stretch of another address, whose construct reaches
/// past that stretch, spans the stretch, so its pin never reads code outside it nor loses the
/// code under it to the cut of rr512n5e2.c; `§ one` gives it the arm below.
#[test]
fn a_marker_in_a_stretch_whose_construct_reaches_past_it_spans_the_stretch() {
    let code = "pub fn route(kind: Option<u32>) -> u32 {\n    // § CAP\n    let g = match kind {\n        // § FEE.a\n        None => 0,\n        Some(p) => p,\n    };\n    // § end CAP\n    g + 1\n}\n";
    let (dir, fee, cap) = tree(&format!("{code}{REST}"));
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "src/lib.rs:2: § {cap} and § {fee}.a at line 4 share one span"
        )));
    let (dir, fee, _) = tree(&format!(
        "{}{REST}",
        code.replace("// § FEE.a", "// § one FEE.a")
    ));
    run(dir.path(), &["check"]).success();
    run(dir.path(), &["list", "--path", "src/lib.rs:9"])
        .success()
        .stdout(predicate::str::contains(format!("span src/lib.rs:4 {fee}.a")).not());
    run(dir.path(), &["list", "--path", "src/lib.rs:5"])
        .success()
        .stdout(predicate::str::contains(format!(
            "span src/lib.rs:4 {fee}.a"
        )));
}

const INERT: &str = "guards nothing: every statement of its span is a call its pin does not follow";

#[test]
fn a_span_whose_one_statement_is_a_followed_call_passes() {
    let (dir, _, _) = tree(&format!(
        "pub fn charge(total: &mut Vec<u32>) {{\n    // § FEE\n    record(total);\n}}\n\nfn record(total: &mut Vec<u32>) {{\n    total.push(1);\n}}\n{REST}"
    ));
    run(dir.path(), &["check"]).success();
}

#[test]
fn a_span_whose_one_statement_is_an_unfollowed_call_fails() {
    for call in [
        "total.unit();",
        "total.iter().unit();",
        "total.refund(total.unit());",
        "return total.unit();",
        "total.unit()",
    ] {
        let (dir, fee, _) = tree(&format!(
            "pub fn charge(total: &mut Vec<u32>) {{\n    // § FEE\n    {call}\n}}\n{REST}"
        ));
        run(dir.path(), &["check"])
            .failure()
            .stdout(predicate::str::contains(format!(
                "src/lib.rs:2: § {fee} {INERT}"
            )))
            .stdout(predicate::str::contains("silcrow:follow"));
    }
}

/// A call to a boundary whose own marker carries the law of the span is guarded by that
/// boundary's pin, so the span passes; a boundary of another law still leaves it guarding nothing.
#[test]
fn a_span_whose_one_statement_calls_a_boundary_of_its_own_law_passes() {
    let (dir, _, _) = tree(&format!(
        "pub fn charge() -> u32 {{\n    // § FEE\n    unit()\n}}\n{REST}"
    ));
    run(dir.path(), &["check"])
        .success()
        .stdout(predicate::str::contains(INERT).not());
    let (dir, _, _) = tree(&format!(
        "pub fn charge(total: u32) -> u32 {{\n    // § FEE\n    capped(total)\n}}\n{REST}"
    ));
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(INERT));
}

#[test]
fn an_unfollowed_call_beside_any_other_statement_passes() {
    for other in [
        "let n = total.len();",
        "if total.is_empty() { return; }",
        "assert!(total.len() < 9);",
    ] {
        let (dir, _, _) = tree(&format!(
            "pub fn charge(total: &mut Vec<u32>) {{\n    // § FEE\n    {other}\n    total.push(1);\n}}\n{REST}"
        ));
        run(dir.path(), &["check"]).success();
    }
}

#[test]
fn a_returned_unfollowed_call_of_a_project_name_fails() {
    let (dir, fee, _) = tree(&format!(
        "pub fn charge(total: &[u32]) -> u32 {{\n    // § FEE\n    total.iter().unit()\n}}\n{REST}"
    ));
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "src/lib.rs:2: § {fee} {INERT}"
        )));
}

#[test]
fn a_call_to_a_name_the_project_does_not_declare_passes_and_drifts_on_it() {
    for (call, swapped) in [
        ("total.clear();", "total.shrink_to_fit();"),
        ("Vec::clear(total);", "Vec::shrink_to_fit(total);"),
        ("total.iter().count();", "total.iter().min();"),
        ("return total.len();", "return total.capacity();"),
    ] {
        let (dir, fee, _) = tree(&format!(
            "pub fn charge(total: &mut Vec<u32>) {{\n    // § FEE\n    {call}\n}}\n{REST}"
        ));
        run(dir.path(), &["check"]).success();
        let lib = fs::read_to_string(dir.path().join("src/lib.rs")).unwrap();
        let renamed = lib
            .replace("total: &mut Vec<u32>", "items: &mut Vec<u32>")
            .replace(call, &call.replace("total", "items"));
        write(dir.path(), "src/lib.rs", &renamed);
        run(dir.path(), &["check"]).success();
        write(dir.path(), "src/lib.rs", &lib.replace(call, swapped));
        run(dir.path(), &["check"])
            .failure()
            .stdout(predicate::str::contains(format!(
                "§ {fee} changed since its pin"
            )));
    }
    let py = "def fee(amount, cap=10):\n    # § FEE\n    return min(amount, cap)\n";
    let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
    write(dir.path(), "src/fee.py", &py.replace("FEE", &fee));
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"]).success();
}

#[test]
fn an_unfollowed_call_whose_arguments_decide_passes_and_drifts_on_them() {
    for (call, swapped, renamed) in [
        (
            "ensure(total.len() > cap, \"over\")?;",
            "ensure(cap > total.len(), \"over\")?;",
            "ensure(total.len() > limit, \"over\")?;",
        ),
        (
            "total.push(cap + 1);",
            "total.push(cap - 1);",
            "total.push(limit + 1);",
        ),
        (
            "total.retain(|n| *n < cap);",
            "total.retain(|n| *n > cap);",
            "total.retain(|n| *n < limit);",
        ),
        ("total.push(7);", "total.push(8);", "total.push(7);"),
    ] {
        let body = |call: &str, cap: &str| {
            format!(
                "pub fn charge(total: &mut Vec<u32>, {cap}: u32) -> Result<(), String> {{\n    // § FEE\n    {call}\n    Ok(())\n}}\n{REST}"
            )
        };
        let (dir, fee, _) = tree(&body(call, "cap"));
        run(dir.path(), &["check"]).success();
        let pinned = fs::read_to_string(dir.path().join("src/lib.rs")).unwrap();
        let rewrite = |to: &str, cap: &str| {
            let text = pinned
                .replace(call, to)
                .replace("cap: u32", &format!("{cap}: u32"));
            write(dir.path(), "src/lib.rs", &text);
        };
        rewrite(renamed, "limit");
        run(dir.path(), &["check"]).success();
        rewrite(swapped, "cap");
        run(dir.path(), &["check"])
            .failure()
            .stdout(predicate::str::contains(format!(
                "§ {fee} changed since its pin"
            )));
    }
}

#[test]
fn an_unfollowed_call_that_reads_a_constant_passes() {
    let (dir, _, _) = tree(&format!(
        "const UNIT: u32 = 1;\n\npub fn charge(total: &mut Vec<u32>) {{\n    // § FEE\n    total.push(UNIT);\n}}\n{REST}"
    ));
    run(dir.path(), &["check"]).success();
}

#[test]
fn an_unfollowed_call_in_python_and_typescript_fails() {
    for (rel, code) in [
        (
            "src/fee.py",
            "def charge(total, unit):\n    # § FEE\n    total.record(unit)\n\n\nclass Ledger:\n    def record(self, unit):\n        self.units.append(unit)\n",
        ),
        (
            "src/fee.ts",
            "export async function charge(total: number[]) {\n  // § FEE\n  await store.save(total);\n}\n\nclass Store {\n  async save(total: number[]) {\n    this.rows.push(total);\n  }\n}\n",
        ),
        (
            "src/gate.ts",
            "export class Gate {\n  allows(r: Refund): boolean {\n    // § FEE\n    return this.policy.allows(r);\n  }\n}\n",
        ),
        (
            "src/gate.py",
            "class Gate:\n    async def allows(self, r):\n        # § FEE\n        return await self.policy.allows(r)\n",
        ),
    ] {
        let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
        let fee_code = code.replace("FEE", &fee);
        write(dir.path(), rel, &fee_code);
        run(dir.path(), &["fix", "--write"]).success();
        let line = 1 + code.lines().position(|l| l.contains("§ FEE")).unwrap();
        run(dir.path(), &["check"])
            .failure()
            .stdout(predicate::str::contains(format!(
                "{rel}:{line}: § {fee} {INERT}"
            )));
    }
}

#[test]
fn a_follow_mark_reads_through_a_plain_prefix_alias_of_tsconfig_or_deno() {
    for (config, json) in [
        (
            "web/tsconfig.json",
            "{\"compilerOptions\": {\"baseUrl\": \".\", \"paths\": {\"@/*\": [\"./*\"]}}}",
        ),
        ("web/deno.json", "{\"imports\": {\"@/\": \"./\"}}"),
        (
            "web/tsconfig.json",
            "{\"compilerOptions\": {\"paths\": {\"@/*\": [\"./*\", \"./vendor/*\"]}}}",
        ),
    ] {
        let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
        write(dir.path(), config, json);
        write(
            dir.path(),
            "web/lib/cap.ts",
            "export function cap(n: number): number {\n  return Math.min(n, 500);\n}\n",
        );
        write(
            dir.path(),
            "web/app/pay.ts",
            &format!("import {{ cap }} from \"@/lib/cap\";\n\nexport function pay(n: number): number {{\n  // § {fee}\n  // silcrow:follow\n  return cap(n);\n}}\n"),
        );
        let plain = !json.contains("vendor");
        run(dir.path(), &["fix", "--write"]);
        if !plain {
            run(dir.path(), &["check"])
                .failure()
                .stdout(predicate::str::contains(
                    "`silcrow:follow` marks `cap`, which names no single function",
                ));
            continue;
        }
        run(dir.path(), &["check"]).success();
        let cap = fs::read_to_string(dir.path().join("web/lib/cap.ts")).unwrap();
        write(dir.path(), "web/lib/cap.ts", &cap.replace("500", "5000"));
        run(dir.path(), &["check"])
            .failure()
            .stdout(predicate::str::contains(format!(
                "§ {fee} changed since its pin"
            )));
    }
}

#[test]
fn a_marker_in_a_jsx_child_spans_it_and_one_in_a_macro_spans_its_entry() {
    let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
    write(
        dir.path(),
        "src/v.tsx",
        &format!("export function V(p: {{ paid: boolean }}) {{\n  return (\n    <div>\n      {{/* § {fee} */}}\n      {{p.paid ? <span>Paid</span> : <span>Due</span>}}\n      <em>Thanks</em>\n    </div>\n  );\n}}\n"),
    );
    let select = |end: &str| {
        format!("pub async fn run(a: Rx, b: Rx) -> u32 {{\n    tokio::select! {{\n        // § {fee}\n        v = a.recv() => v + 1,\n{end}        w = b.recv() => w * 2,\n    }}\n}}\n")
    };
    write(dir.path(), "src/s.rs", &select(""));
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"]).success();
    let view = fs::read_to_string(dir.path().join("src/v.tsx")).unwrap();
    assert!(view.contains(&format!("{{/* § {fee}@")), "{view}");
    // A sibling after the child, a reformat of it and a JSX comment move nothing.
    write(dir.path(), "src/v.tsx", &view.replace("Thanks", "Bye"));
    run(dir.path(), &["check"]).success();
    write(
        dir.path(),
        "src/v.tsx",
        &view.replace(
            "{p.paid ? <span>Paid</span> : <span>Due</span>}",
            "{p.paid ? (\n        <span>Paid</span>\n      ) : (\n        <span>Due</span>\n      )}",
        ),
    );
    run(dir.path(), &["check"]).success();
    write(dir.path(), "src/v.tsx", &view.replace("Due", "Overdue"));
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "src/v.tsx:4: § {fee} changed since its pin"
        )));
    // A marker after other text on its line, or with no child below it, fails.
    write(
        dir.path(),
        "src/v.tsx",
        &view.replace(
            "<em>Thanks</em>",
            &format!("<em>Thanks</em>{{/* § {fee} */}}"),
        ),
    );
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(
            "src/v.tsx:6: this comment opens like a marker after other text on its line",
        ));
    write(
        dir.path(),
        "src/v.tsx",
        &view.replace(
            "<em>Thanks</em>\n",
            &format!("<em>Thanks</em>\n      {{/* § {fee} */}}\n"),
        ),
    );
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains("src/v.tsx:7"));
    fs::remove_file(dir.path().join("src/v.tsx")).unwrap();
    run(dir.path(), &["check"]).success();
    let pinned = fs::read_to_string(dir.path().join("src/s.rs")).unwrap();
    write(dir.path(), "src/s.rs", &pinned.replace("w * 2", "w * 3"));
    run(dir.path(), &["check"]).success();
    write(dir.path(), "src/s.rs", &pinned.replace("v + 1", "v + 2"));
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "§ {fee} changed since its pin"
        )));
    write(
        dir.path(),
        "src/s.rs",
        &select(&format!("        // § end {fee}\n")),
    );
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"]).success();
}

/// A file a name alone gives a grammar, `Dockerfile` with no extension, is walked: `fix` pins
/// its marker and `check` catches its drift.
#[test]
fn a_dockerfile_with_no_extension_is_read() {
    let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
    write(
        dir.path(),
        "Dockerfile",
        &format!("FROM alpine\n# § {fee}\nRUN apk add curl\n"),
    );
    run(dir.path(), &["fix", "--write"])
        .success()
        .stdout(predicate::str::contains("PIN Dockerfile"));
    run(dir.path(), &["check"]).success();
    let pinned = fs::read_to_string(dir.path().join("Dockerfile")).unwrap();
    write(dir.path(), "Dockerfile", &pinned.replace("curl", "wget"));
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "Dockerfile:2: § {fee} changed since its pin"
        )));
}

/// A `.tpl` partial under `templates` reads as a Helm template: a marker above a `define` whose
/// body renders no YAML entry pins its actions, and an edit inside it drifts.
#[test]
fn a_marker_above_a_define_of_a_tpl_partial_pins_its_actions() {
    let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
    let partial = format!(
        "# § {fee}\n{{{{- define \"shop.name\" -}}}}\n{{{{- .Chart.Name | trunc 63 }}}}\n{{{{- end }}}}\n"
    );
    write(dir.path(), "templates/_names.tpl", &partial);
    run(dir.path(), &["fix", "--write"])
        .success()
        .stdout(predicate::str::contains("PIN templates/_names.tpl"));
    run(dir.path(), &["check"]).success();
    let pinned = fs::read_to_string(dir.path().join("templates/_names.tpl")).unwrap();
    write(
        dir.path(),
        "templates/_names.tpl",
        &pinned.replace("trunc 63", "trunc 40"),
    );
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "templates/_names.tpl:1: § {fee} changed since its pin"
        )));
}

/// A `.tpl` file outside `templates` gets the fallback: with no `§ end`, its marker spans the
/// lines to the end of the file, where a Helm template would span the entry below it alone.
#[test]
fn a_tpl_file_outside_templates_reads_with_the_fallback() {
    let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
    write(
        dir.path(),
        "lib/_names.tpl",
        &format!("{{{{ define \"a\" }}}}\n# § {fee}\nvalue: 1\n{{{{ end }}}}\n"),
    );
    run(dir.path(), &["fix", "--write"])
        .success()
        .stdout(predicate::str::contains("PIN lib/_names.tpl"));
    run(dir.path(), &["check"]).success();
    let pinned = fs::read_to_string(dir.path().join("lib/_names.tpl")).unwrap();
    write(
        dir.path(),
        "lib/_names.tpl",
        &pinned.replace("{{ end }}", "{{ end }}\n{{ define \"b\" }}{{ end }}"),
    );
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "lib/_names.tpl:2: § {fee} changed since its pin"
        )));
}

/// The directory a checkout sits in picks no grammar: `fix` and `check` read one path alike.
#[test]
fn a_checkout_under_a_directory_named_templates_reads_as_any_other() {
    let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
    write(
        dir.path(),
        "conf/a.yaml",
        &format!("shop:\n  # § {fee}\n  cap: 5\n"),
    );
    write(dir.path(), "lib/a.tpl", &format!("# § {fee}\nvalue: 1\n"));
    let home = tempdir().unwrap();
    let root = home.path().join("templates");
    fs::rename(dir.path(), &root).unwrap();
    run(&root, &["fix", "--write"]).success();
    run(&root, &["check"]).success();
}

/// A KCL marker above a module-level assignment pins it, and one among the entries of a config
/// literal pins the entry below it. A pinned marker left with no entry below it is named, as a
/// bare one is, as outside every span with its repair.
#[test]
fn a_kcl_marker_pins_an_assignment_and_a_config_entry() {
    let (dir, fee, cap) = tree(&REST.replacen('\n', "", 1));
    write(
        dir.path(),
        "conf/shop.k",
        &format!("# § {cap}\nreplicas = 3\n\nshop = {{\n    # § {fee}\n    port = 8080\n    tier = \"web\"\n}}\n"),
    );
    run(dir.path(), &["fix", "--write"])
        .success()
        .stdout(predicate::str::contains("PIN conf/shop.k"));
    run(dir.path(), &["check"]).success();
    let pinned = fs::read_to_string(dir.path().join("conf/shop.k")).unwrap();
    write(
        dir.path(),
        "conf/shop.k",
        &pinned.replace("\"web\"", "\"api\""),
    );
    run(dir.path(), &["check"]).success();
    for (from, to, line, id) in [("8080", "8081", 5, &fee), ("= 3", "= 4", 1, &cap)] {
        write(dir.path(), "conf/shop.k", &pinned.replace(from, to));
        run(dir.path(), &["check"])
            .failure()
            .stdout(predicate::str::contains(format!(
                "conf/shop.k:{line}: § {id} changed since its pin"
            )));
    }
    let tail = pinned.replace("    port = 8080\n    tier = \"web\"\n", "");
    write(dir.path(), "conf/shop.k", &tail);
    let out = run(dir.path(), &["check"]).failure();
    let text = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    assert!(
        text.contains(&format!("conf/shop.k:5: § {fee}"))
            && text.contains("is outside every span, so it pins nothing"),
        "{text}"
    );
    assert!(!text.contains("could not delimit"), "{text}");
}

/// A TOML marker spans the pair below it: an edit of that pair, of its table header or a header
/// inserted above it drifts, one of its sibling does not, and a marker inside a multi-line array
/// spans nothing.
#[test]
fn a_toml_marker_spans_the_pair_below_it() {
    let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
    write(
        dir.path(),
        "shop.toml",
        &format!("[fees]\n# § {fee}\nrate = 2\nfloor = 1\n"),
    );
    run(dir.path(), &["fix", "--write"])
        .success()
        .stdout(predicate::str::contains("PIN shop.toml"));
    run(dir.path(), &["check"]).success();
    let pinned = fs::read_to_string(dir.path().join("shop.toml")).unwrap();
    write(
        dir.path(),
        "shop.toml",
        &pinned.replace("floor = 1", "floor = 0"),
    );
    run(dir.path(), &["check"]).success();
    write(
        dir.path(),
        "shop.toml",
        &pinned.replace("rate = 2", "rate = 3"),
    );
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "shop.toml:2: § {fee} changed since its pin"
        )));
    for moved in [
        pinned.replace("[fees]", "[refunds]"),
        pinned.replace("[fees]\n", "[fees]\n[fees.waived]\n"),
    ] {
        write(dir.path(), "shop.toml", &moved);
        run(dir.path(), &["check"])
            .failure()
            .stdout(predicate::str::contains(format!(
                "§ {fee} changed since its pin"
            )));
    }
    write(
        dir.path(),
        "shop.toml",
        &format!("rates = [\n  # § {fee}\n  2,\n]\n"),
    );
    run(dir.path(), &["fix", "--write"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "shop.toml:2: § {fee} is outside every span, so it pins nothing"
        )));
}

/// A systemd marker spans the directive below it through the lines its backslashes continue:
/// an edit of a continued line drifts, one of a sibling directive does not.
#[test]
fn a_systemd_marker_spans_the_directive_below_it() {
    let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
    write(
        dir.path(),
        "deploy/shop.service",
        &format!("[Service]\n# § {fee}\nExecStart=/usr/bin/shop \\\n  --fee 2\nRestart=always\n"),
    );
    run(dir.path(), &["fix", "--write"])
        .success()
        .stdout(predicate::str::contains("PIN deploy/shop.service"));
    run(dir.path(), &["check"]).success();
    let pinned = fs::read_to_string(dir.path().join("deploy/shop.service")).unwrap();
    write(
        dir.path(),
        "deploy/shop.service",
        &pinned.replace("Restart=always", "Restart=no"),
    );
    run(dir.path(), &["check"]).success();
    write(
        dir.path(),
        "deploy/shop.service",
        &pinned.replace("--fee 2", "--fee 3"),
    );
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "deploy/shop.service:2: § {fee} changed since its pin"
        )));
}

/// A KCL `§ one` marker spans the schema attribute below it and its pin reads the attributes
/// above it in its schema: an edit there drifts, one of an attribute after it does not.
#[test]
fn a_kcl_one_marker_spans_the_schema_attribute_below_it() {
    let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
    write(
        dir.path(),
        "conf/shop.k",
        &format!("schema Fee:\n    unit: int = 1\n    # § one {fee}\n    rate: int = 2\n    floor: int = 0\n"),
    );
    run(dir.path(), &["fix", "--write"])
        .success()
        .stdout(predicate::str::contains("PIN conf/shop.k"));
    run(dir.path(), &["check"]).success();
    let pinned = fs::read_to_string(dir.path().join("conf/shop.k")).unwrap();
    write(
        dir.path(),
        "conf/shop.k",
        &pinned.replace("int = 0", "int = 1"),
    );
    run(dir.path(), &["check"]).success();
    for (from, to) in [("int = 2", "int = 3"), ("unit: int = 1", "unit: int = 5")] {
        write(dir.path(), "conf/shop.k", &pinned.replace(from, to));
        run(dir.path(), &["check"])
            .failure()
            .stdout(predicate::str::contains(format!(
                "conf/shop.k:3: § {fee} changed since its pin"
            )));
    }
}

/// A KCL marker above a schema whose attributes carry decorators pins the schema with them: an
/// edit of a decorator's arguments drifts, as an exchange of two attributes' decorators does,
/// and an edit of another schema's decorator does not.
#[test]
fn a_kcl_marker_pins_a_schema_with_its_decorators() {
    let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
    write(
        dir.path(),
        "conf/config.k",
        &format!("schema Policy:\n    @info(polarity=\"widen\")\n    cedar: str\n\n# § {fee}\nschema Config:\n    @info(polarity=\"widen\")\n    network: Network\n    @info(polarity=\"mixed\", tags=['a', 'b'])\n    policies: {{str:Policy}}\n"),
    );
    run(dir.path(), &["fix", "--write"])
        .success()
        .stdout(predicate::str::contains("PIN conf/config.k"));
    run(dir.path(), &["check"]).success();
    let pinned = fs::read_to_string(dir.path().join("conf/config.k")).unwrap();
    write(
        dir.path(),
        "conf/config.k",
        &pinned.replacen("\"widen\"", "\"mixed\"", 1),
    );
    run(dir.path(), &["check"]).success();
    let swapped = pinned
        .replace(
            "@info(polarity=\"widen\")\n    network",
            "@info(polarity=\"mixed\", tags=['a', 'b'])\n    network",
        )
        .replace(
            "@info(polarity=\"mixed\", tags=['a', 'b'])\n    policies",
            "@info(polarity=\"widen\")\n    policies",
        );
    for edited in [
        pinned.replace("\"mixed\"", "\"narrow\""),
        pinned.replace("['a', 'b']", "['a']"),
        swapped,
    ] {
        write(dir.path(), "conf/config.k", &edited);
        run(dir.path(), &["check"])
            .failure()
            .stdout(predicate::str::contains(format!(
                "conf/config.k:5: § {fee} changed since its pin"
            )));
    }
}

/// A YAML marker after a nested block spans the member below it, and one with nothing below it
/// fails `fix` as it fails `check`, rather than leave a marker that pins nothing.
#[test]
fn a_yaml_marker_after_a_nested_block_is_pinned_and_one_with_nothing_below_fails_fix() {
    let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
    write(
        dir.path(),
        "ci/a.yaml",
        &format!("steps:\n  - run: make\n  # § {fee}\n  - run: test\n"),
    );
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"]).success();
    let pinned = fs::read_to_string(dir.path().join("ci/a.yaml")).unwrap();
    write(
        dir.path(),
        "ci/a.yaml",
        &pinned.replace("run: test", "run: lint"),
    );
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "§ {fee} changed since its pin"
        )));
    write(
        dir.path(),
        "ci/a.yaml",
        &format!("steps:\n  - run: make\n  # § {fee}\n"),
    );
    run(dir.path(), &["fix", "--write"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "ci/a.yaml:3: § {fee} is outside every span, so it pins nothing"
        )));
}

#[test]
fn a_marker_above_a_module_level_function_spans_that_function() {
    for (rel, code) in [
        (
            "src/a.ts",
            "const A = 1;\n\n// § FEE\nexport function fee(n: number): number {\n  return n + A;\n}\n\nexport function other(n: number): number {\n  return n * 2;\n}\n",
        ),
        (
            "src/b.py",
            "A = 1\n\n# § FEE\n@cached\ndef fee(n):\n    return n + A\n\n\ndef other(n):\n    return n * 2\n",
        ),
        (
            "src/c.rs",
            "const A: u32 = 1;\n\n// § FEE\n#[inline]\npub fn fee(n: u32) -> u32 {\n    n + A\n}\n\npub fn other(n: u32) -> u32 {\n    n * 2\n}\n",
        ),
    ] {
        let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
        write(dir.path(), rel, &code.replace("FEE", &fee));
        run(dir.path(), &["fix", "--write"]).success();
        run(dir.path(), &["check"]).success();
        let pinned = fs::read_to_string(dir.path().join(rel)).unwrap();
        write(dir.path(), rel, &pinned.replace("n * 2", "n * 3"));
        run(dir.path(), &["check"]).success();
        write(dir.path(), rel, &pinned.replace("n + A", "n - A"));
        run(dir.path(), &["check"])
            .failure()
            .stdout(predicate::str::contains(format!(
                "§ {fee} changed since its pin"
            )));
    }
    let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
    write(
        dir.path(),
        "src/d.ts",
        &format!("// § {fee}\nexport const A = 1;\n"),
    );
    run(dir.path(), &["fix", "--write"]);
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "src/d.ts:1: § {fee} is outside every span"
        )));
}

/// A marker with no `§ end` below statements or members of its construct spans that whole
/// construct, so where the code before a span on the code right below it would not read them, a
/// method above it in an `impl` or a class or an attribute above it in a Terraform block,
/// `check` warns, naming its line and their count. At the top of its construct, as a `§ one` or
/// with a `§ end`, it does not.
#[test]
fn a_marker_below_code_of_its_construct_warns() {
    let warn = |n: usize| {
        format!("spans the whole construct that holds it, and its pin reads the {n} statement(s) or member(s) above the marker only because that span holds them")
    };
    for (rel, code, line, above) in [
        (
            "src/c.rs",
            "pub struct Plan {\n    n: usize,\n}\n\nimpl Plan {\n    pub fn other(&self) -> usize {\n        self.n * 2\n    }\n\n    /// Drops what no write replaces.\n    // § FEE\n    pub fn fee<'k>(&mut self, own: impl Iterator<Item = &'k String>) {\n        self.n += own.count() + 1;\n    }\n}\n",
            11,
            1,
        ),
        (
            "src/a.ts",
            "export class Plan {\n  other(n: number): number {\n    return n * 2;\n  }\n\n  // § FEE\n  fee(n: number): number {\n    return n + 1;\n  }\n}\n",
            6,
            1,
        ),
        (
            "infra/main.tf",
            "resource \"plan\" \"fee\" {\n  other = 2\n  # § FEE\n  fee = 1\n}\n",
            3,
            1,
        ),
    ] {
        let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
        write(dir.path(), rel, &code.replace("FEE", &fee));
        run(dir.path(), &["fix", "--write"]).success();
        run(dir.path(), &["check"])
            .success()
            .stdout(predicate::str::contains(format!(
                "{rel}:{line}: § {fee} {}",
                warn(above)
            )));
        let pinned = fs::read_to_string(dir.path().join(rel)).unwrap();
        let marker = pinned.lines().nth(line - 1).unwrap();
        for quiet in [
            pinned.replace(marker, &marker.replace("§ ", "§ one ")),
            pinned.replacen(&format!("{marker}\n"), "", 1).replacen(
                "{\n",
                &format!("{{\n{marker}\n"),
                if rel == "src/c.rs" { 2 } else { 1 },
            ),
        ] {
            write(dir.path(), rel, &quiet);
            run(dir.path(), &["check"])
                .stdout(predicate::str::contains("spans the whole construct").not());
        }
    }
}

/// The code from the outermost function to a span, or with no function from the top-level
/// statement that holds it, is read wherever its marker sits, so a bare marker below statements
/// of a function body, a block or an object in it, a top-level object literal, a class
/// attribute or a constant of an `impl` passes with no warning.
#[test]
fn a_marker_below_code_inside_a_function_passes_quietly() {
    for (rel, code) in [
        (
            "src/d.rs",
            "pub fn fee(n: u32) -> u32 {\n    let a = n + 1;\n    let b = a * 2;\n    // § FEE\n    b - 1\n}\n",
        ),
        (
            "src/e.rs",
            "pub fn fee(n: u32) -> u32 {\n    let a = n + 1;\n    if a > 2 {\n        let b = a * 2;\n        // § FEE\n        return b - 1;\n    }\n    a\n}\n",
        ),
        (
            "src/f.ts",
            "export function fee(n: number): number {\n  const a = n + 1;\n  // § FEE\n  return a * 2;\n}\n",
        ),
        (
            "src/g.ts",
            "export const fee = (n: number) => {\n  const a = n + 1;\n  // § FEE\n  return a * 2;\n};\n",
        ),
        (
            "src/h.ts",
            "export function plan(n: number) {\n  return {\n    other: n,\n    // § FEE\n    fee: n + 1,\n  };\n}\n",
        ),
        (
            "src/i.py",
            "def fee(n):\n    a = n + 1\n    # § FEE\n    return a * 2\n",
        ),
        (
            "src/j.ts",
            "export const PLAN = {\n  other: 2,\n  // § FEE\n  fee: 1,\n};\n",
        ),
        (
            "src/k.py",
            "class Plan:\n    other = 2\n    # § FEE\n    fee = 1\n",
        ),
        (
            "src/l.rs",
            "pub struct Plan;\n\nimpl Plan {\n    const OTHER: u32 = 2;\n    // § FEE\n    const FEE: u32 = 1;\n}\n",
        ),
    ] {
        let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
        write(dir.path(), rel, &code.replace("FEE", &fee));
        run(dir.path(), &["fix", "--write"]).success();
        let out = run(dir.path(), &["check"]).success();
        let text = String::from_utf8_lossy(&out.get_output().stdout).to_string();
        assert!(!text.contains(&format!("{rel}:")), "{rel}: {text}");
    }
}

/// The docstring that opens a Python class, and a member a pinned span nested in the construct
/// already cuts out, are not counted above a marker: only the method in between is.
#[test]
fn a_marker_below_a_docstring_or_a_cut_member_counts_neither() {
    let code = "class Plan:\n    \"\"\"A plan.\"\"\"\n\n    # § one CAP\n    LIMIT = 5\n\n    def other(self):\n        return 2\n\n    # § FEE\n    def fee(self):\n        return self.LIMIT\n\n\nclass Top:\n    \"\"\"A plan.\"\"\"\n\n    # § FEE.b\n    def fee(self):\n        return 1\n";
    let (dir, fee, cap) = tree(&REST.replacen('\n', "", 1));
    let rel = "src/plan.py";
    write(
        dir.path(),
        rel,
        &code.replace("FEE", &fee).replace("CAP", &cap),
    );
    run(dir.path(), &["fix", "--write"]).success();
    let out = run(dir.path(), &["check"]).success();
    let text = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    let warn = format!("{rel}:10: § {fee} spans the whole construct that holds it, and its pin reads the 1 statement(s)");
    assert!(text.contains(&warn), "{text}");
    assert!(!text.contains(&format!("{rel}:18:")), "{text}");
}

/// A marker above the first key of a YAML document spans the whole document, as a manifest is
/// written, in each document of a stream; one above a later or nested entry spans that entry.
#[test]
fn a_marker_at_the_top_of_a_yaml_document_spans_the_document() {
    let manifest = "# § FEE\napiVersion: v1\nkind: Service\nspec:\n  replicas: 2\n---\nkind: Other\n# § CAP\nspec:\n  replicas: 3\n  # § FEE.b\n  port: 80\n  name: web\n";
    let (dir, fee, cap) = tree(&REST.replacen('\n', "", 1));
    let text = manifest.replace("FEE", &fee).replace("CAP", &cap);
    write(dir.path(), "deploy/svc.yaml", &text);
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"]).success();
    let pinned = fs::read_to_string(dir.path().join("deploy/svc.yaml")).unwrap();
    for (edit, moved, held) in [
        (("replicas: 2", "replicas: 4"), fee.clone(), cap.clone()),
        (("kind: Service", "kind: Pod"), fee.clone(), cap.clone()),
        (
            ("kind: Other", "kind: Else"),
            cap.clone(),
            format!("{fee} "),
        ),
        (
            ("replicas: 3", "replicas: 5"),
            cap.clone(),
            format!("{fee} "),
        ),
        (
            ("port: 80", "port: 81"),
            format!("{fee}.b"),
            format!("{fee} "),
        ),
    ] {
        write(
            dir.path(),
            "deploy/svc.yaml",
            &pinned.replace(edit.0, edit.1),
        );
        let out = run(dir.path(), &["check"]).failure();
        let text = String::from_utf8_lossy(&out.get_output().stdout).to_string();
        assert!(text.contains(&format!("§ {moved} changed")), "{text}");
        assert!(!text.contains(&format!("§ {held} changed")), "{text}");
    }
}

/// A pin that reads more than 64 KiB, or follows more than 64 bodies, warns with what it reads
/// and the largest body it follows; one just under both bounds does not.
#[test]
fn check_warns_on_a_pin_that_reads_far_more_than_the_bulk() {
    let helpers = |n: usize| -> String {
        (0..n)
            .map(|i| format!("fn h{i}() -> u32 {{\n    {i}\n}}\n"))
            .collect()
    };
    let calls = |n: usize| -> String { (0..n).map(|i| format!("h{i}() + ")).collect() };
    let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
    let wide = |n: usize| {
        format!(
            "{}pub fn fee() -> u32 {{\n    // § {fee}.a\n    {}0\n}}\n",
            helpers(n),
            calls(n)
        )
    };
    write(dir.path(), "src/wide.rs", &wide(64));
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"])
        .success()
        .stdout(predicate::str::contains("far more than the bulk").not());
    write(dir.path(), "src/wide.rs", &wide(65));
    run(dir.path(), &["fix", "--write"]);
    run(dir.path(), &["accept", &format!("{fee}.a"), "--write"]).success();
    run(dir.path(), &["check"])
        .success()
        .stdout(predicate::str::contains(format!(
            "src/wide.rs:197: § {fee}.a reads"
        )))
        .stdout(predicate::str::contains(
            "and follows 65 body(ies), far more than the bulk",
        ))
        .stdout(predicate::str::contains(
            "drifts it. The largest body it follows is `h10` in src/wide.rs, 26 byte(s). Narrow",
        ));
    let big = format!(
        "pub fn fee() -> u32 {{\n    // § {fee}.a\n    let s = \"{}\";\n    s.len() as u32\n}}\n",
        "x".repeat(70_000)
    );
    write(dir.path(), "src/wide.rs", &big);
    run(dir.path(), &["accept", &format!("{fee}.a"), "--write"]).success();
    run(dir.path(), &["check"])
        .success()
        .stdout(predicate::str::contains(
            "and follows 0 body(ies), far more than the bulk of pins: an edit in any of them drifts it. Narrow",
        ));
}

/// A `§ one` on a binding whose name the function reads again below passes with no warning:
/// whether it carries the decision is for the reviewer to judge.
#[test]
fn a_one_marker_on_a_binding_used_below_passes_quietly() {
    for (rel, code) in [
        (
            "src/a.rs",
            "pub fn fee(n: u32) -> u32 {\n    // § one FEE.a\n    let fee = n + 1;\n    fee * 2\n}\n",
        ),
        (
            "src/b.ts",
            "export function fee(n: number): number {\n  // § one FEE.a\n  const total = n + 1;\n  log(1);\n  return total * 2;\n}\n",
        ),
        (
            "src/c.py",
            "def fee(n):\n    # § one FEE.a\n    total = n + 1\n    return total * 2\n",
        ),
    ] {
        let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
        write(dir.path(), rel, &code.replace("FEE", &fee));
        run(dir.path(), &["fix", "--write"]).success();
        let out = run(dir.path(), &["check"]).success();
        let text = String::from_utf8_lossy(&out.get_output().stdout).to_string();
        assert!(!text.contains(&format!("{rel}:")), "{rel}: {text}");
    }
}

#[test]
fn a_method_chain_whose_arguments_decide_passes() {
    for (rel, code) in [
        (
            "src/db.ts",
            "export async function save(db: Db, n: number) {\n  // § FEE\n  await db.transaction().execute(async (trx) => trx.insert(n));\n}\n",
        ),
        (
            "src/head.ts",
            "export function secure(c: Ctx) {\n  // § FEE\n  c.header(\"X-Frame-Options\", \"DENY\");\n}\n",
        ),
        (
            "src/opt.rs",
            "pub fn need(opt: Option<u32>) -> Result<u32, String> {\n    // § FEE\n    opt.ok_or_else(|| \"missing\".to_string())\n}\n",
        ),
    ] {
        let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
        write(dir.path(), rel, &code.replace("FEE", &fee));
        run(dir.path(), &["fix", "--write"]).success();
        run(dir.path(), &["check"]).success();
    }
}

#[test]
fn a_follow_mark_on_a_method_call_reads_the_one_method_of_its_name() {
    let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
    let gate = |param: &str, rule: &str, twin: &str| {
        format!("export class Gate {{\n  constructor(private readonly policy: Policy) {{}}\n  allows({param}: Refund): boolean {{\n    // § {fee}\n    // silcrow:follow\n    return this.policy.allows({param});\n  }}\n}}\n\nexport class Policy {{\n  allows(r: Refund): boolean {{\n    return {rule};\n  }}\n}}\n{twin}")
    };
    let rule = "r.amount <= 500";
    write(dir.path(), "src/gate.ts", &gate("r", rule, ""));
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"]).success();
    let pinned = fs::read_to_string(dir.path().join("src/gate.ts")).unwrap();
    let marker = pinned.lines().nth(3).unwrap().to_string();
    let with = |text: String| {
        let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
        lines[3] = marker.clone();
        write(dir.path(), "src/gate.ts", &(lines.join("\n") + "\n"));
    };
    with(gate("req", rule, ""));
    run(dir.path(), &["check"]).success();
    with(gate("r", "r.amount <= 5000", ""));
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "§ {fee} changed since its pin"
        )));
    let twin = "\nexport class Audit {\n  allows(r: Refund): boolean {\n    return true;\n  }\n}\n";
    with(gate("r", rule, twin));
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(
            "`silcrow:follow` marks `this.policy.allows`, which names no single function, class or constant of the project, so nothing is followed: a method called on a value denotes the one method of its name, and the project declares 2, `Policy.allows`, `Audit.allows` (jncrstyg1.d). Give the method a name no other method of the project has, or remove the mark.",
        ));
}

#[test]
fn a_returned_call_whose_argument_decides_passes_in_typescript() {
    let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
    let code = "export class Gate {\n  allows(r: Refund): boolean {\n    // § FEE\n    return this.policy.allows(r, r.amount > 500);\n  }\n}\n";
    write(dir.path(), "src/gate.ts", &code.replace("FEE", &fee));
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"]).success();
}

#[test]
fn a_follow_mark_makes_the_call_guard_its_body() {
    let (dir, fee, _) = tree(&REST.replacen('\n', "", 1));
    write(
        dir.path(),
        "src/util.rs",
        "pub fn record(total: &mut Vec<u32>) {\n    total.push(1);\n}\n",
    );
    let charge = |mark: &str| {
        format!("pub fn charge(total: &mut Vec<u32>) {{\n    // § {fee}\n{mark}    crate::util::record(total);\n}}\n")
    };
    write(dir.path(), "src/pay/charge.rs", &charge(""));
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "src/pay/charge.rs:2: § {fee} {INERT}"
        )));
    write(
        dir.path(),
        "src/pay/charge.rs",
        &charge("    // silcrow:follow\n"),
    );
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"]).success();
}

#[test]
fn a_span_that_holds_only_the_hole_of_a_nested_span_is_empty() {
    let (dir, fee, _) = tree(&format!(
        "pub fn charge(total: &mut u32) {{\n    // § FEE\n    // § FEE.a\n    *total += 1;\n    // § end FEE.a\n}}\n{REST}"
    ));
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "src/lib.rs:2: § {fee} opens an empty span"
        )));
    let (dir, _, _) = tree(&format!(
        "pub fn charge(total: &mut u32) {{\n    // § FEE\n    // § FEE.a\n    *total += 1;\n    // § end FEE.a\n    *total *= 2;\n}}\n{REST}"
    ));
    run(dir.path(), &["check"]).success();
}

#[test]
fn a_recursive_self_call_is_a_followed_call_whether_or_not_its_function_is_a_boundary() {
    let (dir, _, _) = tree(&format!(
        "pub fn charge(total: u32) {{\n    // § FEE\n    charge(total);\n}}\n{REST}"
    ));
    run(dir.path(), &["check"]).success();
    let (dir, _, _) = tree(&format!(
        "pub fn charge(total: u32) {{\n    let _ = total;\n    // § FEE\n    charge(total);\n    // § end FEE\n}}\n{REST}"
    ));
    run(dir.path(), &["check"]).success();
}

#[test]
fn a_span_in_a_file_with_no_tested_grammar_that_holds_only_a_hole_is_empty() {
    let go = |tail: &str| {
        format!("package fee\n\nfunc Fee() int {{\n// § FEE\n// § FEE.a\nx := 1\n// § end FEE.a\n{tail}// § end FEE\nreturn x\n}}\n")
    };
    let (dir, fee, _) = tree(REST);
    write(dir.path(), "src/fee.go", &go("").replace("FEE", &fee));
    run(dir.path(), &["fix", "--write"]);
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "src/fee.go:4: § {fee} opens an empty span"
        )));
    write(
        dir.path(),
        "src/fee.go",
        &go("x = x + 1\n").replace("FEE", &fee),
    );
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"]).success();
}

#[test]
fn a_clause_pin_reads_the_lines_under_its_law_head() {
    let (dir, fee, _) = tree(REST.trim_start());
    let note_path = dir.path().join("docs/decisions/fees.md");
    let note = fs::read_to_string(&note_path).unwrap();
    let head_end = note.find(".**\n").unwrap() + ".**\n".len();
    let under = |lines: &str| format!("{}{lines}{}", &note[..head_end], &note[head_end..]);
    fs::write(&note_path, under("On Fridays it\nis waived.\n")).unwrap();
    for letter in ["a", "b"] {
        run(
            dir.path(),
            &["accept", &format!("{fee}.{letter}"), "--write"],
        )
        .success();
    }
    run(dir.path(), &["check"]).success();
    fs::write(&note_path, under("On Fridays it is waived.\n")).unwrap();
    run(dir.path(), &["check"]).success();
    fs::write(&note_path, under("On Mondays it is waived.\n")).unwrap();
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "§ {fee}.a changed since its pin"
        )))
        .stdout(predicate::str::contains(format!(
            "§ {fee}.b changed since its pin"
        )));
}

/// A SQL schema, as a host marks it: a marker reads its statement and a `§ one` its column, so
/// another table moves neither, and no warning asks for a grammar.
#[test]
fn sql_statements_and_columns_pin_with_their_grammar() {
    let (dir, fee, cap) = tree(REST.trim_start());
    let sql = "-- § FEE\nCREATE TABLE users (\n  id bigint PRIMARY KEY,\n  -- § one CAP\n  email text NOT NULL UNIQUE,\n  name text\n);\n\n-- § FEE.a\nCREATE POLICY own ON users USING (auth.uid() = id);\n\n-- § FEE.b\nCREATE FUNCTION f() RETURNS int LANGUAGE plpgsql AS $$\nBEGIN\n  RETURN 1;\nEND $$;\n\nCREATE TABLE orders (id bigint);\n";
    let sql = sql.replace("FEE", &fee).replace("CAP", &cap);
    write(dir.path(), "db/schema.sql", &sql);
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"])
        .success()
        .stdout(predicate::str::contains("no tested grammar").not());
    let sql = fs::read_to_string(dir.path().join("db/schema.sql")).unwrap();
    let edit = |from: &str, to: &str| {
        assert!(sql.contains(from), "{from}");
        write(dir.path(), "db/schema.sql", &sql.replace(from, to));
        run(dir.path(), &["check"])
    };
    edit("orders (id bigint)", "orders (id uuid, total int)").success();
    edit("  RETURN 1;", "  -- the default\n    RETURN 1;").success();
    edit(" UNIQUE", "")
        .failure()
        .stdout(predicate::str::contains(format!(
            "db/schema.sql:4: § {cap} changed"
        )))
        .stdout(predicate::str::contains(format!("§ {fee}.a changed")).not());
    edit("uid() = id", "uid() <> id")
        .failure()
        .stdout(predicate::str::contains(format!(
            "db/schema.sql:9: § {fee}.a changed"
        )))
        .stdout(predicate::str::contains(format!("§ {cap} changed")).not());
    edit("RETURN 1", "RETURN 2")
        .failure()
        .stdout(predicate::str::contains(format!(
            "db/schema.sql:12: § {fee}.b changed"
        )));
}

/// A Redis script's stretches, a protobuf law above `syntax` and a WIT law with a clause on its
/// package line, as a host marks them: each pins with a tested grammar and drifts on its own code.
#[test]
fn lua_protobuf_and_wit_spans_pin_with_their_grammars() {
    let (dir, fee, cap) = tree(REST.trim_start());
    let lua = "-- The create.\n-- § FEE\nlocal ms = tonumber(ARGV[5])\nif ms == 0 then\n  redis.call('INCR', KEYS[3])\n  -- § CAP\n  redis.call('SET', KEYS[1], ARGV[2], 'NX')\n  -- § end CAP\n  return 1\nend\n-- § end FEE\nreturn 0\n";
    let proto = "// The layout.\n// § FEE.a\nsyntax = \"proto3\";\n\npackage a.v1;\n\nmessage Start {\n  string workflow = 1;\n}\n";
    let wit = "// § CAP\n// § FEE.b\npackage a:wasm@0.1.0;\n// § end FEE.b\n\n/// The verbs.\ninterface context {\n    now: func() -> string;\n}\n";
    let named = |text: &str| text.replace("FEE", &fee).replace("CAP", &cap);
    write(dir.path(), "redis/create.lua", &named(lua));
    write(dir.path(), "proto/layout.proto", &named(proto));
    write(dir.path(), "wit/workflow.wit", &named(wit));
    run(dir.path(), &["fix", "--write"]).success();
    run(dir.path(), &["check"])
        .success()
        .stdout(predicate::str::contains("no tested grammar").not());
    let pinned = |rel: &str| fs::read_to_string(dir.path().join(rel)).unwrap();
    let (lua, proto, wit) = (
        pinned("redis/create.lua"),
        pinned("proto/layout.proto"),
        pinned("wit/workflow.wit"),
    );
    // After the stretch, a comment, and a doc comment move nothing.
    write(
        dir.path(),
        "redis/create.lua",
        &lua.replace("return 0", "return 2"),
    );
    write(
        dir.path(),
        "wit/workflow.wit",
        &wit.replace("/// The verbs.", "/// What the code calls."),
    );
    run(dir.path(), &["check"]).success();
    write(dir.path(), "wit/workflow.wit", &wit);
    write(dir.path(), "redis/create.lua", &lua.replace("'NX'", "'XX'"));
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "redis/create.lua:6: § {cap} changed since its pin"
        )))
        .stdout(predicate::str::contains(format!("redis/create.lua:2: § {fee} changed")).not());
    write(dir.path(), "redis/create.lua", &lua);
    write(
        dir.path(),
        "proto/layout.proto",
        &proto.replace("workflow = 1", "workflow = 2"),
    );
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "proto/layout.proto:2: § {fee}.a changed since its pin"
        )));
    write(dir.path(), "proto/layout.proto", &proto);
    write(
        dir.path(),
        "wit/workflow.wit",
        &wit.replace("-> string", "-> u64"),
    );
    run(dir.path(), &["check"])
        .failure()
        .stdout(predicate::str::contains(format!(
            "wit/workflow.wit:1: § {cap} changed since its pin"
        )))
        .stdout(predicate::str::contains(format!("§ {fee}.b changed")).not());
}
