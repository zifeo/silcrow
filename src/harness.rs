use anyhow::Result;
use std::path::{Path, PathBuf};

/// Whether `rel`, from a project root, is the block's `AGENTS.md`, a harness file: no law
/// governs it, so no count of the code a law governs reads it.
pub fn writes(rel: &Path) -> bool {
    rel == Path::new("AGENTS.md")
}

fn read_if_present(path: &Path) -> Result<Option<String>> {
    match crate::side::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(anyhow::Error::new(err).context(format!("read {}", path.display()))),
    }
}

/// Writes one harness file, or in a dry run prints the diff of what it would write.
pub fn write_file(root: &Path, path: &Path, old: &str, body: &str, dry_run: bool) -> Result<()> {
    // § z50y8eyxx.a@hzp37
    eprintln!(
        "  {} {}",
        crate::out::step(dry_run, "WRITE"),
        path.display()
    );
    if dry_run {
        crate::write::print_diff(path.strip_prefix(root).unwrap_or(path), old, body);
        return Ok(());
    }
    crate::walk::forget();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, body)?;
    Ok(())
}

// § yymjgaqr0.n@thpnf
const OPEN_TAG: &str = "<silcrow";
const CLOSE_TAG: &str = "</silcrow>";
// § end yymjgaqr0.n

/// A component that differs from what this binary writes. Git versions the `AGENTS.md` block;
/// hooks are local to one clone.
pub struct Drift {
    pub path: PathBuf,
    pub versioned: bool,
    /// A hook another tool wrote, which `install` leaves and only `install` names.
    pub foreign: bool,
    /// The main checkout whose `install` writes this hook, read from a linked worktree.
    pub install_in: Option<PathBuf>,
    /// What manages the hooks, where `install` writes none, with the line to add to this one.
    pub manager: Option<(String, String)>,
    /// A hook that holds a script Silcrow wrote, an older one or one git does not run.
    pub ours: bool,
}

// § one jktfe2atw@w3v2d, qmvyyezgg.f@9k7ex
/// The `AGENTS.md` block of one project, when it differs. Reads and writes nothing else.
pub fn project_drift(project: &Path) -> Result<Option<Drift>> {
    let Some(branch) = default_branch_attr(project) else {
        return Ok(Some(Drift {
            path: project.join("AGENTS.md"),
            versioned: true,
            foreign: false,
            install_in: None,
            manager: None,
            ours: false,
        }));
    };
    Ok(
        agents_restore(project, &branch, false)?.map(|(path, _)| Drift {
            path,
            versioned: true,
            foreign: false,
            install_in: None,
            manager: None,
            ours: false,
        }),
    )
}

/// The `default-branch` the block of `project` reads, its default when it omits it. `None`
/// when the project holds no block.
fn default_branch_attr(project: &Path) -> Option<String> {
    let text = crate::side::read_to_string(project.join("AGENTS.md")).ok()?;
    crate::policy::attr_or_default(&text, "default-branch")
}

/// How a drifted component reads: absent, or present and different.
pub fn drift_label(d: &Drift) -> String {
    if !d.versioned && crate::hook::is_retired(&d.path) {
        // § nvvzsjhp1.f@qd9gr
        format!(
            "{} is a hook an older release of Silcrow wrote for an event this binary runs none of",
            d.path.display()
        )
    } else if crate::side::exists(&d.path) {
        format!("{} differs from this binary", d.path.display())
    } else {
        format!("{} is missing", d.path.display())
    }
}

/// A drifted component and what fixes it.
pub fn drift_text(d: &Drift) -> String {
    // § nvvzsjhp1.d@tffk9
    if let Some((manager, line)) = &d.manager {
        // § nvvzsjhp1.e@wqwwr
        let state = match (crate::side::exists(&d.path), d.ours) {
            (false, _) => "is missing",
            (true, true) => "holds a Silcrow script that differs from this binary's",
            (true, false) => "runs no Silcrow script of its own",
        };
        return format!(
            "{} {state}: {manager} manages this repository's git hooks, so `silcrow install` writes none. Add `{line}` to that hook where {manager} runs it.",
            d.path.display()
        );
    }
    match &d.install_in {
        Some(main) => format!(
            "{}. Run `silcrow install` in the main checkout {}, whose hooks this worktree runs.",
            drift_label(d),
            main.display()
        ),
        None => format!("{}. Run `silcrow install`.", drift_label(d)),
    }
}

/// The hooks, which live once at the workspace root.
pub fn workspace_drift(ws_root: &Path) -> Result<Vec<Drift>> {
    // § jktfe2atw.a@11s66
    let mut out = Vec::new();
    let hooks = crate::hook::drift(ws_root)?;
    let (install_in, manager) = match hooks.is_empty() {
        true => (None, None),
        false => (
            crate::hook::main_checkout(ws_root)?,
            crate::hook::hook_manager(ws_root)?,
        ),
    };
    for (path, add) in hooks {
        // § nvvzsjhp1.e@yj45t
        let event = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let manager = manager
            .clone()
            .filter(|_| !crate::hook::is_retired(&path))
            .map(|m| (m, crate::hook::call_line(ws_root, event)));
        let ours = add.is_none() && crate::side::exists(&path);
        out.push(Drift {
            path,
            versioned: false,
            foreign: add.is_some() && manager.is_none(),
            install_in: install_in.clone(),
            manager,
            ours,
        });
    }
    // § end jktfe2atw.a
    Ok(out)
}

/// What the probe of `check` reads of `workspace_drift`: not a hook another tool wrote, which
/// the user cannot clear, and not the hooks in a CI job, which has none, or in a workspace whose
/// git root is no project, whose hooks belong to the repository that holds its projects.
pub fn probe_drift(ws_root: &Path) -> Result<Vec<Drift>> {
    // § jktfe2atw.d@0975h
    let ci = std::env::var("CI").ok();
    // § jktfe2atw.f@3h0v5
    let own_hooks = crate::walk::is_project(ws_root);
    probe_drift_in(ws_root, crate::notice::ci_job(ci.as_deref()) || !own_hooks)
    // § end jktfe2atw.f
}

/// `workspace_drift` without a hook another tool wrote, and nothing when `no_hooks`.
fn probe_drift_in(ws_root: &Path, no_hooks: bool) -> Result<Vec<Drift>> {
    // § jktfe2atw.e@bp4g6
    if no_hooks {
        return Ok(Vec::new());
    }
    let mut drift = workspace_drift(ws_root)?;
    drift.retain(|d| !d.foreign);
    Ok(drift)
}

/// Prints the drift of the `AGENTS.md` block for a command that is not `check`, never a git
/// hook. The exit code is unchanged.
pub fn report_drift(project: &Path) -> Result<()> {
    // § jktfe2atw.c@p0yxk
    let Some(d) = project_drift(project)? else {
        return Ok(());
    };
    eprintln!("{}", drift_label(&d));
    eprintln!("run `silcrow install` to write them");
    Ok(())
}

/// The default branch `install` writes into the block of `project`, read before any write, so a
/// branch it cannot name leaves every file as it was.
pub fn install_branch(ws_root: &Path, project: &Path) -> Result<String> {
    // § yymjgaqr0.k@9cbbm
    Ok(match default_branch_attr(project) {
        Some(branch) => branch,
        // § one qmvyyezgg.a@3066k
        None => crate::published::default_branch(ws_root)?,
    })
    // § end yymjgaqr0.k
}

/// The `AGENTS.md` block and the git hooks, written by `silcrow install`.
pub fn install_block_and_hooks(
    ws_root: &Path,
    project: &Path,
    branch: &str,
    dry_run: bool,
) -> Result<()> {
    // § gyhzk1qye.a@mjgg1
    // A `.git` that names no git directory fails here with its own cause, before the walk that
    // looks for a pin would fail on it inside git.
    crate::hook::hooks_dir(ws_root)?;
    ensure_agents(ws_root, project, branch, dry_run)?;
    crate::hook::install(ws_root, dry_run)
}

/// The path and the text `AGENTS.md` should hold, when it differs. `record` writes this binary's
/// scheme in a block that records none while the project holds no pin, which no scheme wrote.
fn agents_restore(root: &Path, branch: &str, record: bool) -> Result<Option<(PathBuf, String)>> {
    // § yymjgaqr0.j@q70an
    let path = root.join("AGENTS.md");
    let notes = agents_notes(&path);
    let policy = match crate::policy::ProjectPolicy::from_root(root) {
        Ok(policy) => policy,
        Err(_) if crate::side::is_file(&path) => return Ok(None),
        Err(_) => crate::policy::ProjectPolicy::defaults(),
    };
    // § qmvyyezgg.b@phz84
    let current = read_if_present(&path)?;
    let written = current
        .as_deref()
        .map(crate::scheme::attr_names)
        .unwrap_or_default();
    // § end qmvyyezgg.b
    // § one sz5rb62rg.b@0etsx, qmvyyezgg.b@xtnwm
    let scheme = match current.and_then(|text| crate::scheme::attr_from_agents(&text, "scheme")) {
        Some(found) => Some(found),
        None if record && !holds_a_pin(root)? => Some(crate::scheme::Scheme::binary().to_string()),
        None => None,
    };
    let canonical = canonical_block(&notes, branch, &policy, &written, scheme.as_deref());
    // § one qmvyyezgg.a@685t2
    if !crate::side::is_file(&path) {
        return Ok(Some((path, format!("{canonical}\n"))));
    }
    // The block is compared as written with LF endings, which a write of it keeps.
    let text = crate::side::read_to_string(&path)?.replace("\r\n", "\n");
    Ok(restore_agents_text(&text, &canonical).map(|restored| (path, restored)))
}

fn ensure_agents(ws_root: &Path, root: &Path, branch: &str, dry_run: bool) -> Result<()> {
    let Some((path, restored)) = agents_restore(root, branch, true)? else {
        return Ok(());
    };
    let old = read_if_present(&path)?.unwrap_or_default();
    let restored = crate::write::keep_line_endings(&old, &restored);
    if restored == old {
        return Ok(());
    }
    write_file(ws_root, &path, &old, &restored, dry_run)
}

/// The `notes` list the block at `path` writes, its words joined by one space, or the
/// default list when it writes none.
fn agents_notes(path: &Path) -> String {
    crate::side::read_to_string(path)
        .ok()
        .and_then(|text| crate::scheme::attr_from_agents(&text, "notes"))
        .map_or_else(
            || crate::walk::DEFAULT_NOTES.to_string(),
            |list| list.split_whitespace().collect::<Vec<_>>().join(" "),
        )
}

pub(crate) fn block_range(text: &str) -> Option<(usize, usize)> {
    let start = text.find(OPEN_TAG)?;
    let end = start + text[start..].find(CLOSE_TAG)? + CLOSE_TAG.len();
    Some((start, end))
}

/// `AGENTS.md` without its Silcrow block and the blank line `install` puts after it.
pub fn strip_block(text: &str) -> Option<String> {
    let (start, mut end) = block_range(text)?;
    for _ in 0..2 {
        if text[end..].starts_with("\r\n") {
            end += 2;
        } else if text[end..].starts_with('\n') {
            end += 1;
        }
    }
    Some(format!("{}{}", &text[..start], &text[end..]))
}

fn block_is_well_formed(text: &str, canonical: &str) -> bool {
    let Some((start, end)) = block_range(text) else {
        return false;
    };
    &text[start..end] == canonical
}

fn restore_agents_text(text: &str, canonical: &str) -> Option<String> {
    // § yymjgaqr0.f@s6xzn
    if block_is_well_formed(text, canonical) {
        return None;
    }
    if let Some((start, end)) = block_range(text) {
        let mut out = String::new();
        out.push_str(&text[..start]);
        out.push_str(canonical);
        out.push_str(&text[end..]);
        return Some(out);
    }
    if text.trim().is_empty() {
        return Some(format!("{canonical}\n"));
    }
    Some(format!("{canonical}\n\n{text}"))
}

// § one yymjgaqr0.e@scts0
const PRINCIPLES: &str = "Engineering principles:\n\
    - Locality: keep behavior, data, and decisions close to where they are used, and fix a shared defect once at its source.\n\
    - Explicitness: make inputs, outputs, dependencies, and failure modes visible.\n\
    - Economy: use the smallest mechanism that completely solves the problem, reusing existing code before adding any, and finish every caller, test, and fixture it touches.\n\
    - Stability: preserve observable behavior, including error handling and validation, across refactors unless a law changes it.\n\
    - Decisions: state each law as a business decision, in plain and abstract words a person can reason about and steer behavior with, never as a restatement of the code, and leave out any value or detail with no reason behind it.\n\
    - Verifiability: prefer deterministic behavior that can be checked directly, leave a test for new non-trivial logic, and name what was skipped or left unchecked.\n\
    - Order: make it work, then make it right, then make it fast only when a measured need or a law demands it.\n";

/// Whether a file of the project at `root` holds a pin, a marker with a digest.
fn holds_a_pin(root: &Path) -> Result<bool> {
    for path in crate::walk::code_files(root)? {
        let text = crate::side::read_to_string(&path)?;
        let rel = path.strip_prefix(root).unwrap_or(&path);
        let rows = crate::span::marker_rows(rel, &text, None);
        if rows
            .iter()
            .any(|row| row.markers.iter().any(|marker| marker.digest.is_some()))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The block for `policy`: each attribute the block in place writes, and each other one whose
/// value is not its default, then the hashing scheme it records.
fn canonical_block(
    notes: &str,
    branch: &str,
    policy: &crate::policy::ProjectPolicy,
    written: &[String],
    scheme: Option<&str>,
) -> String {
    let (tests, words) = (policy.tests_attr(), policy.note_words_attr());
    // § one qmvyyezgg.a@vgjh5, qmvyyezgg.b@f6kzw, yymjgaqr0.n@hhk5a
    let mut kept: Vec<(&str, &str)> = [
        ("notes", notes),
        ("default-branch", branch),
        ("code", policy.code_attr()),
        ("docs", policy.docs_attr()),
        ("tests", tests.as_str()),
        ("test-markers", policy.test_markers.attr()),
        ("note-words", words.as_str()),
        ("drafts", policy.drafts.attr()),
    ]
    .into_iter()
    .filter(|(attr, value)| {
        written.iter().any(|w| w == attr) || *value != crate::policy::default_of(attr)
    })
    .chain(scheme.map(|scheme| ("scheme", scheme)))
    .collect();
    // § qmvyyezgg.d@edvwf
    // The order a block writes its attributes in sets no policy, so the block keeps it, and an
    // attribute it does not write yet goes after them in the order above.
    kept.sort_by_key(|(attr, _)| written.iter().position(|w| w == attr).unwrap_or(usize::MAX));
    // § end qmvyyezgg.d
    let attrs: String = kept
        .into_iter()
        .map(|(attr, value)| format!(" {attr}=\"{value}\""))
        .collect();
    // The text names the `notes` list without writing it, so a change of the list leaves the
    // block current.
    // § one yymjgaqr0.m@4z195, ptdmqhab4.a@6m25b
    format!(
        "<silcrow{attrs}>\n\
         This repo follows [Silcrow](https://github.com/zifeo/silcrow).\n\
         Decisions: the notes the `notes` list matches, `{}` by default. Before any change, run `silcrow agent` and follow its output.\n\
         {PRINCIPLES}</silcrow>",
        crate::policy::default_of("notes")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_writing_defaults_in_another_order_is_current() {
        let dir = tempfile::tempdir().unwrap();
        ensure_agents(dir.path(), dir.path(), "main", false).unwrap();
        let path = dir.path().join("AGENTS.md");
        let text = crate::side::read_to_string(&path).unwrap();
        let reordered = text.replacen(
            "<silcrow ",
            "<silcrow note-words=\"error:3000\" test-markers=\"error\" ",
            1,
        );
        assert_ne!(reordered, text);
        std::fs::write(&path, &reordered).unwrap();
        assert!(agents_restore(dir.path(), "main", false).unwrap().is_none());
        assert!(project_drift(dir.path()).unwrap().is_none());
    }

    #[test]
    fn restores_missing_agents_file() {
        let dir = tempfile::tempdir().unwrap();
        ensure_agents(dir.path(), dir.path(), "main", false).unwrap();
        let text = crate::side::read_to_string(dir.path().join("AGENTS.md")).unwrap();
        let binary = crate::scheme::Scheme::binary().to_string();
        assert!(block_is_well_formed(
            &text,
            &canonical_block(
                crate::walk::DEFAULT_NOTES,
                "main",
                &crate::policy::ProjectPolicy::defaults(),
                &[],
                Some(&binary),
            )
        ));
        assert!(
            text.starts_with(&format!("<silcrow scheme=\"{binary}\">")),
            "{text}"
        );
    }

    #[test]
    fn a_new_block_writes_only_what_is_not_its_default() {
        // § yymjgaqr0.k@67cb4
        let block = canonical_block(
            crate::walk::DEFAULT_NOTES,
            "master",
            &crate::policy::ProjectPolicy::defaults(),
            &[],
            Some("25"),
        );
        assert!(
            block.starts_with("<silcrow default-branch=\"master\" scheme=\"25\">"),
            "{block}"
        );
    }

    /// `install` records this binary's scheme only where no pin was written under any scheme,
    /// and keeps the scheme a block records.
    #[test]
    fn install_records_the_scheme_only_for_a_project_with_no_pin() {
        let dir = tempfile::tempdir().unwrap();
        let block = "<silcrow notes=\"docs/decisions/**/*.md\">\nx\n</silcrow>\n";
        std::fs::write(dir.path().join("AGENTS.md"), block).unwrap();
        std::fs::write(
            dir.path().join("a.rs"),
            "fn f() {\n    // § abcdefgh1\n    go();\n}\n",
        )
        .unwrap();
        let (_, text) = agents_restore(dir.path(), "main", true).unwrap().unwrap();
        let binary = crate::scheme::Scheme::binary();
        assert_eq!(
            crate::scheme::recorded(&text).unwrap(),
            Some(binary.clone())
        );
        let (_, probed) = agents_restore(dir.path(), "main", false).unwrap().unwrap();
        assert_eq!(crate::scheme::recorded(&probed).unwrap(), None);
        crate::walk::forget();
        std::fs::write(
            dir.path().join("a.rs"),
            "fn f() {\n    // § abcdefgh1@aaaaa\n    go();\n}\n",
        )
        .unwrap();
        let (_, text) = agents_restore(dir.path(), "main", true).unwrap().unwrap();
        assert_eq!(crate::scheme::recorded(&text).unwrap(), None);
        let older = block.replace("\">", "\" scheme=\"24\">");
        std::fs::write(dir.path().join("AGENTS.md"), older).unwrap();
        let (_, text) = agents_restore(dir.path(), "main", true).unwrap().unwrap();
        assert!(
            text.starts_with("<silcrow notes=\"docs/decisions/**/*.md\" scheme=\"24\">"),
            "{text}"
        );
        std::fs::write(dir.path().join("AGENTS.md"), &text).unwrap();
        assert_eq!(agents_restore(dir.path(), "main", true).unwrap(), None);
    }

    #[test]
    fn install_keeps_a_tests_list_the_block_writes() {
        let dir = tempfile::tempdir().unwrap();
        let block = "<silcrow notes=\"docs/decisions/**/*.md\" default-branch=\"main\" code=\"**/*\" docs=\"\" tests=\"spec/**\">\nx\n</silcrow>\n";
        std::fs::write(dir.path().join("AGENTS.md"), block).unwrap();
        let (_, text) = agents_restore(dir.path(), "main", false).unwrap().unwrap();
        assert!(text.contains(" docs=\"\" tests=\"spec/**\">"), "{text}");
        std::fs::write(dir.path().join("AGENTS.md"), &text).unwrap();
        assert_eq!(agents_restore(dir.path(), "main", false).unwrap(), None);
    }

    #[test]
    fn install_keeps_each_attribute_a_block_writes_and_adds_none_at_its_default() {
        let dir = tempfile::tempdir().unwrap();
        let block = "<silcrow notes=\"docs/decisions/**/*.md\" default-branch=\"main\" docs=\"\" test-markers=\"warn\">\nx\n</silcrow>\n";
        std::fs::write(dir.path().join("AGENTS.md"), block).unwrap();
        let (_, text) = agents_restore(dir.path(), "main", false).unwrap().unwrap();
        assert!(
            text.starts_with("<silcrow notes=\"docs/decisions/**/*.md\" default-branch=\"main\" docs=\"\" test-markers=\"warn\">"),
            "{text}"
        );
        std::fs::write(dir.path().join("AGENTS.md"), &text).unwrap();
        assert_eq!(agents_restore(dir.path(), "main", false).unwrap(), None);
    }

    #[test]
    fn install_leaves_a_block_with_doc_or_pin_alone() {
        for original in [
            "<silcrow doc=\"optional\">\nx\n</silcrow>\n",
            "<silcrow notes=\"docs/decisions/**/*.md\" pin=\"optional\">\nx\n</silcrow>\n",
        ] {
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(dir.path().join("AGENTS.md"), original).unwrap();
            assert_eq!(agents_restore(dir.path(), "main", false).unwrap(), None);
        }
    }

    #[test]
    fn a_custom_decisions_list_is_kept_with_its_words_joined() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("AGENTS.md"),
            "<silcrow notes=\"docs/**/*.md   !docs/archive/**\">\nx\n</silcrow>\n",
        )
        .unwrap();
        let (_, text) = agents_restore(dir.path(), "main", false).unwrap().unwrap();
        assert!(
            text.starts_with("<silcrow notes=\"docs/**/*.md !docs/archive/**\">"),
            "{text}"
        );
        assert!(
            text.contains("Decisions: the notes the `notes` list matches"),
            "{text}"
        );
    }

    #[test]
    fn restores_missing_block() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("AGENTS.md"), "# hi\n").unwrap();
        ensure_agents(dir.path(), dir.path(), "main", false).unwrap();
        let text = crate::side::read_to_string(dir.path().join("AGENTS.md")).unwrap();
        assert!(text.contains(
            "Decisions: the notes the `notes` list matches, `docs/decisions/**/*.md` by default."
        ));
        assert!(text.contains("# hi"));
    }

    #[test]
    fn accepts_present_block() {
        let dir = tempfile::tempdir().unwrap();
        let block = canonical_block(
            crate::walk::DEFAULT_NOTES,
            "main",
            &crate::policy::ProjectPolicy::defaults(),
            &[],
            Some("25"),
        );
        std::fs::write(dir.path().join("AGENTS.md"), format!("{block}\n")).unwrap();
        assert!(ensure_agents(dir.path(), dir.path(), "main", false).is_ok());
        let text = crate::side::read_to_string(dir.path().join("AGENTS.md")).unwrap();
        assert_eq!(text, format!("{block}\n"));
    }

    #[test]
    fn dry_run_does_not_write() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!crate::side::exists(dir.path().join("AGENTS.md")));
        ensure_agents(dir.path(), dir.path(), "main", true).unwrap();
        assert!(!crate::side::exists(dir.path().join("AGENTS.md")));
    }

    #[test]
    fn leaves_unknown_policy_value_alone() {
        let dir = tempfile::tempdir().unwrap();
        let original = "<silcrow test-markers=\"maybe\">\nGraph: silcrow check.\n</silcrow>\n";
        std::fs::write(dir.path().join("AGENTS.md"), original).unwrap();
        ensure_agents(dir.path(), dir.path(), "main", false).unwrap();
        let text = crate::side::read_to_string(dir.path().join("AGENTS.md")).unwrap();
        assert_eq!(text, original);
    }
}
