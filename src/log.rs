use anyhow::{bail, Result};
use regex::Regex;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::sync::LazyLock;

use crate::parse;

static ID_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"\b({})\b", crate::marker::ID)).expect("id regex"));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StepKind {
    Declare,
    Accept,
    Remint,
    Retire,
}

struct Step {
    commit: String,
    id: String,
    old: Option<String>,
    new: Option<String>,
    kind: StepKind,
    author: String,
    date: String,
    time: i64,
}

/// The log of the law `id` of the project at `root`, its current law read from `head`, the
/// project as `HEAD` holds it, `None` when `HEAD` holds none.
pub fn run(root: &Path, head: Option<&Path>, id: &str, verbose: bool) -> Result<()> {
    // § s4rc762ft.a@s6rsy
    if id.len() != 9 {
        bail!("log expects a 9-character law id");
    }
    let scan = match head {
        Some(head) => parse::scan_root(head)?,
        None => parse::Scan::default(),
    };
    let tree = head.unwrap_or(root);
    // § s4rc762ft.b@t703e
    // An alias anchor names the law that keeps it, so its log is that law's.
    let current_law = scan
        .laws
        .iter()
        .find(|law| law.id == *id || law.aliases.iter().any(|alias| alias == id));
    let id = current_law.map_or(id, |law| law.id.as_str());
    // § end s4rc762ft.b
    let git = History::new(root);
    let family = expand_family(&git, id)?;
    let steps = collect_steps(&git, &family, verbose)?;
    if current_law.is_none() && steps.is_empty() {
        bail!(
            "no law `{id}` in `HEAD` or in its history: `log` reads commits alone, so a law the worktree holds and no commit does has no log yet. Check the id with `silcrow list`."
        );
    }
    let current = current_law
        .map(|law| law.name.as_str())
        .unwrap_or("(unknown law)");
    println!("[{id}] {current}");
    if let Some(law) = current_law {
        // § pxmeee9ra.e@8x722
        let drafts: Vec<String> =
            std::iter::once((law.draft, law.id.clone()))
                .chain(law.clauses.iter().filter(|c| !c.struck).filter_map(|c| {
                    Some((c.draft, format!("{}.{}", law.id, c.letter.as_deref()?)))
                }))
                .filter_map(|(draft, address)| draft.then_some(address))
                .collect();
        if !drafts.is_empty() {
            println!(
                "  draft  {}  (not implemented, not pinned)",
                drafts.join(", ")
            );
        }
        // § end pxmeee9ra.e
        if law.public {
            println!("  public  a promise of the public docs, owes a documentation marker");
        }
    }
    // Each reads a different walk of the history, so they wait on git side by side.
    let (meta, rewrites) = std::thread::scope(|s| {
        let meta = s.spawn(|| crate::meta::for_id(root, tree, &scan, id, false));
        let rewrites = rewrites_in(&git, id);
        let meta = meta
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        (meta, rewrites)
    });
    if let Some(date) = &meta.declared_on {
        match &meta.age {
            Some(age) => println!("  declared  {date}  ({age})"),
            None => println!("  declared  {date}"),
        }
    }
    let rewrites = rewrites?;
    println!(
        "  markers  code {}  doc {}  remint {}  accept {}  re-pin {}",
        meta.markers.code,
        meta.markers.doc,
        rewrites.remints,
        rewrites.accepts,
        rewrites.repins.len()
    );
    if verbose {
        for repin in &rewrites.repins {
            print!("{}", render_repin(repin));
        }
    }

    if steps.is_empty() {
        println!("  (no commits touching § {id})");
        return Ok(());
    }

    for step in steps {
        print!("{}", render_step(&step));
    }
    Ok(())
}

fn render_step(step: &Step) -> String {
    // § s4rc762ft@5kf9r
    let kind = match step.kind {
        StepKind::Declare => "declare",
        StepKind::Accept => "accept",
        StepKind::Remint => "remint",
        StepKind::Retire => "retire",
    };
    let mut out = format!("[{}] {kind}, {}, {}\n", step.id, step.author, step.date);
    if let Some(old) = &step.old {
        out.push_str(&format!("  - {old}\n"));
    }
    if let Some(new) = &step.new {
        out.push_str(&format!("  + {new}\n"));
    }
    out
}

pub struct Rewrites {
    pub remints: usize,
    pub accepts: usize,
    pub repins: Vec<Repin>,
}

fn render_repin(repin: &Repin) -> String {
    // § s4rc762ft.b@yjdgh
    format!(
        "  re-pin  {}  {}, {}  {}\n",
        repin.sha,
        repin.author,
        repin.date,
        repin.addresses.join(", ")
    )
}

pub fn rewrite_counts(root: &Path, id: &str) -> Result<Rewrites> {
    rewrites_in(&History::new(root), id)
}

fn rewrites_in(git: &History<'_>, id: &str) -> Result<Rewrites> {
    // § s4rc762ft.a@6vwda
    let family = expand_family(git, id)?;
    let (steps, digests) = std::thread::scope(|s| {
        let digests = crate::par::spawn(s, || digest_changes(git.root, &family));
        let steps = collect_steps(git, &family, true);
        let digests = digests
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        (steps, digests)
    });
    let steps = steps?;
    let (repins, digest_remints) = digests?;
    let remints: BTreeSet<&str> = steps
        .iter()
        .filter(|step| step.kind == StepKind::Remint)
        .map(|step| step.commit.as_str())
        .chain(digest_remints.iter().map(String::as_str))
        .collect();
    let accepts = steps
        .iter()
        .filter(|step| step.kind == StepKind::Accept)
        .count();
    Ok(Rewrites {
        remints: remints.len(),
        accepts,
        repins,
    })
}

/// A commit that changed the digest of a marker of the law while the scheme stayed.
#[derive(Clone)]
pub struct Repin {
    pub sha: String,
    pub author: String,
    pub date: String,
    pub addresses: Vec<String>,
}

/// The commits that changed a marker digest of any id of the law's lineage `family`, at any
/// grain: the re-pins, oldest first, and the full hashes of those where the scheme changed,
/// which are remints.
fn digest_changes(root: &Path, family: &BTreeSet<String>) -> Result<(Vec<Repin>, Vec<String>)> {
    // § s4rc762ft.b@whgay
    let mut repins: BTreeMap<String, (i64, Repin)> = BTreeMap::new();
    let mut remints = BTreeSet::new();
    for id in family {
        let (found, reminted) = id_digest_changes(root, id)?;
        remints.extend(reminted);
        for (time, full, repin) in found {
            let entry = repins.entry(full).or_insert((
                time,
                Repin {
                    addresses: Vec::new(),
                    ..repin.clone()
                },
            ));
            entry.1.addresses.extend(repin.addresses);
            entry.1.addresses.sort();
            entry.1.addresses.dedup();
        }
    }
    let mut repins: Vec<(i64, Repin)> = repins.into_values().collect();
    repins.sort_by_key(|(time, _)| *time);
    Ok((
        repins.into_iter().map(|(_, repin)| repin).collect(),
        remints.into_iter().collect(),
    ))
}

/// A re-pin with its commit time and full hash.
type TimedRepin = (i64, String, Repin);

/// The re-pins of the markers of one id, each with its commit time and full hash, and the
/// full hashes of the remints.
fn id_digest_changes(root: &Path, id: &str) -> Result<(Vec<TimedRepin>, Vec<String>)> {
    let out = crate::git::git(root)
        .args([
            "-c",
            "core.quotePath=false",
            "log",
            "-G",
            id,
            "--format=%x01%H%x00%h%x00%an%x00%ad%x00%at",
            "--date=format:%-d %b %Y",
            "-p",
            "-U0",
            "--no-color",
            "--no-ext-diff",
            "--no-renames",
            "--src-prefix=a/",
            "--dst-prefix=b/",
        ])
        .output()?;
    if !out.status.success() {
        bail!(
            "git log -G {id} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut repins = Vec::new();
    let mut remints = Vec::new();
    for record in crate::meta::log_records(&stdout) {
        let (head, patch) = record.split_once('\n').unwrap_or((record, ""));
        let fields: Vec<&str> = head.split('\0').collect();
        let [full, sha, author, date, time] = fields[..] else {
            bail!("git log -G {id}: unexpected header `{head}`");
        };
        let addresses = repinned_addresses(patch, id, &|new, path| {
            let rev = if new {
                full.to_string()
            } else {
                format!("{full}^")
            };
            show(root, &rev, path)
        })?;
        if addresses.is_empty() {
            continue;
        }
        if is_scheme_remint(root, full)? {
            remints.push(full.to_string());
            continue;
        }
        repins.push((
            time.parse()?,
            full.to_string(),
            Repin {
                sha: sha.to_string(),
                author: author.to_string(),
                date: date.to_string(),
                addresses,
            },
        ));
    }
    Ok((repins, remints))
}

/// The addresses of `id` whose markers gained a digest the commit did not remove. A marker
/// pinned for the first time removed no digest, so it is not a re-pin. `file` reads a path of
/// the patch on its new side or its old one, so a changed line counts only where that file
/// holds a marker on it.
fn repinned_addresses(
    patch: &str,
    id: &str,
    file: &dyn Fn(bool, &str) -> Result<String>,
) -> Result<Vec<String>> {
    let mut removed: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut added: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut rows: HashMap<(bool, String), BTreeSet<usize>> = HashMap::new();
    let mut paths: [Option<String>; 2] = [None, None];
    let mut at = [0usize; 2];
    // A removed `-- §` line reads `--- §`, so a header line is read only before the first hunk.
    let mut header = false;
    for line in patch.lines() {
        if line.starts_with("diff --git ") {
            header = true;
            paths = [None, None];
            continue;
        }
        if header {
            if let Some(path) = line.strip_prefix("--- ") {
                paths[0] = patch_path(path, "a/")?;
            } else if let Some(path) = line.strip_prefix("+++ ") {
                paths[1] = patch_path(path, "b/")?;
            } else if let Some(range) = line.strip_prefix("@@ ") {
                header = false;
                at = hunk_starts(range)?;
            }
            continue;
        }
        if let Some(range) = line.strip_prefix("@@ ") {
            at = hunk_starts(range)?;
            continue;
        }
        let new = match line.as_bytes().first() {
            Some(b'-') => false,
            Some(b'+') => true,
            _ => continue,
        };
        let side = usize::from(new);
        let lineno = at[side];
        at[side] += 1;
        let markers: Vec<_> = crate::marker::markers_in_line(&line[1..])
            .into_iter()
            .filter(|m| m.id == id && m.digest.is_some())
            .collect();
        if markers.is_empty() {
            continue;
        }
        let Some(path) = &paths[side] else {
            bail!("git log -G {id}: a changed line outside any file: {line}");
        };
        let key = (new, path.clone());
        if !rows.contains_key(&key) {
            let text = file(new, path)?;
            let lines = crate::span::marker_rows(Path::new(path), &text, None)
                .into_iter()
                .map(|row| row.idx + 1)
                .collect();
            rows.insert(key.clone(), lines);
        }
        if !rows[&key].contains(&lineno) {
            continue;
        }
        let side = if new { &mut added } else { &mut removed };
        for marker in markers {
            let digest = marker.digest.clone().unwrap_or_default();
            side.entry(marker.display()).or_default().insert(digest);
        }
    }
    Ok(added
        .into_iter()
        .filter(|(addr, new)| {
            removed
                .get(addr)
                .is_some_and(|old| new.iter().any(|digest| !old.contains(digest)))
        })
        .map(|(addr, _)| addr)
        .collect())
}

/// The path a `---` or `+++` line of a patch names under `prefix`, `None` for `/dev/null`.
pub fn patch_path(field: &str, prefix: &str) -> Result<Option<String>> {
    if field == "/dev/null" {
        return Ok(None);
    }
    // Git closes a name that holds a space with a tab.
    match field
        .strip_suffix('\t')
        .unwrap_or(field)
        .strip_prefix(prefix)
    {
        Some(path) => Ok(Some(path.to_string())),
        None => bail!("git log: a patch names `{field}`, not a path under `{prefix}`"),
    }
}

/// The first 1-based line of each side of a hunk, read from `-a[,b] +c[,d] @@`.
pub fn hunk_starts(range: &str) -> Result<[usize; 2]> {
    let mut parts = range.split_whitespace();
    let mut start = |sign: char| -> Result<usize> {
        let part = parts.next().and_then(|p| p.strip_prefix(sign));
        let first = part.and_then(|p| p.split(',').next());
        match first.map(str::parse::<usize>) {
            Some(Ok(n)) => Ok(n),
            _ => bail!("git log: unreadable hunk header `@@ {range}`"),
        }
    };
    Ok([start('-')?, start('+')?])
}

/// The text of `path` at `rev`, the path read from the top of the repository.
fn show(root: &Path, rev: &str, path: &str) -> Result<String> {
    let out = crate::git::git(root)
        .args(["cat-file", "blob", &format!("{rev}:{path}")])
        .output()?;
    if !out.status.success() {
        bail!(
            "git cat-file {rev}:{path} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Whether `commit` is a scheme remint: against its first parent it changes the hashing scheme
/// the block of the project at `root` records, and nothing but minted tokens and that scheme.
/// Both are read from the trees, which every merge of the commit carries whole.
pub fn is_scheme_remint(root: &Path, commit: &str) -> Result<bool> {
    // § d1bc2zca5.f@7e9ka
    let parent = format!("{commit}^1");
    let born = crate::git::git(root)
        .args(["rev-parse", "--verify", "--quiet", &parent])
        .output()?;
    if !born.status.success() {
        return Ok(false);
    }
    // § s4rc762ft.b@ahw5h
    let after = crate::scheme::recorded_at(root, commit)?;
    if after.is_none() || crate::scheme::recorded_at(root, &parent)? == after {
        return Ok(false);
    }
    moves_only_tokens(root, &parent, commit)
    // § end s4rc762ft.b
}

/// Whether the patch `diff` moves only minted tokens: every line it removes reads as a line it
/// adds once digests and ids are blanked, alias anchors dropped and the `scheme` attribute of a
/// Silcrow block dropped.
fn only_minted_tokens(diff: &str) -> bool {
    static SCHEME_RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r#"^(<silcrow\b[^>]*?) scheme="[^"]*""#).expect("scheme attribute regex")
    });
    static TOKEN_RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(&format!(
            r#"<a id="{id}"></a>|@{digest}(?:{digest})?|\b{id}\b"#,
            id = crate::marker::ID,
            digest = crate::marker::DIGEST
        ))
        .expect("minted token regex")
    });
    let blank = |line: &str| {
        let line = SCHEME_RE.replace(line, "$1");
        TOKEN_RE
            .replace_all(
                &line,
                |caps: &regex::Captures| {
                    if caps[0].starts_with('<') {
                        ""
                    } else {
                        "~"
                    }
                },
            )
            .into_owned()
    };
    let (mut gone, mut came) = (Vec::new(), Vec::new());
    for line in diff.lines() {
        if line.starts_with("---") || line.starts_with("+++") {
            continue;
        }
        if let Some(rest) = line.strip_prefix('-') {
            gone.push(blank(rest));
        } else if let Some(rest) = line.strip_prefix('+') {
            came.push(blank(rest));
        }
    }
    gone.sort();
    came.sort();
    gone == came
}

/// Whether `commit` changes nothing against `parent` but digests, ids, alias anchors and the
/// scheme a block records, as a scheme remint does.
fn moves_only_tokens(root: &Path, parent: &str, commit: &str) -> Result<bool> {
    // § s4rc762ft.b@fzx0j
    let out = crate::git::git(root)
        .args([
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--no-renames",
            "-U0",
            parent,
            commit,
        ])
        .output()?;
    if !out.status.success() {
        bail!(
            "git diff {parent} {commit} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(only_minted_tokens(&String::from_utf8_lossy(&out.stdout)))
}

/// Lightweight pickaxe probe: true when `git log -S` finds any commit (including scheme remints).
pub fn can_trace(root: &Path, id: &str) -> Result<bool> {
    let out = crate::git::git(root)
        .args(["log", "-S", id, "--format=%H", "-1", "--", "."])
        .output()?;
    if !out.status.success() {
        bail!("git log -S failed");
    }
    Ok(!String::from_utf8_lossy(&out.stdout).trim().is_empty())
}

/// Verify pickaxe history for laws that existed before a rewrite. Returns (errors, warnings).
pub fn genealogy_check(
    root: &Path,
    ids: &[String],
    existed_before: &BTreeSet<String>,
) -> (Vec<String>, Vec<String>) {
    // § s4rc762ft.d@kz5w5
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    for id in ids {
        if !existed_before.contains(id) {
            continue;
        }
        match can_trace(root, id) {
            Ok(true) => {}
            Ok(false) => errors.push(format!(
                "genealogy: § {id} has no pickaxe history; post-rewrite may have broken `silcrow log`"
            )),
            Err(e) => warnings.push(format!("genealogy: § {id}: {e}")),
        }
    }
    (errors, warnings)
}

fn expand_family(git: &History<'_>, start: &str) -> Result<BTreeSet<String>> {
    // § s4rc762ft.a@d3yy7
    let mut family = BTreeSet::from([start.to_string()]);
    let mut changed = true;
    while changed {
        changed = false;
        for id in family.clone() {
            for (old, new) in accept_pairs(git, &id)? {
                if family.insert(old) {
                    changed = true;
                }
                if family.insert(new) {
                    changed = true;
                }
            }
        }
    }
    Ok(family)
}

fn accept_pairs(git: &History<'_>, id: &str) -> Result<Vec<(String, String)>> {
    // § s4rc762ft.a@c8shg
    let mut pairs = Vec::new();
    for hit in pickaxe_commits(git, id, true)? {
        let commit = hit.hash;
        let diff = git_show_decisions(git, &commit)?;
        for (old, new) in pairs_in_diff(&diff) {
            if old == *id || new == *id {
                pairs.push((old, new));
            }
        }
    }
    pairs.sort();
    pairs.dedup();
    Ok(pairs)
}

fn collect_steps(git: &History<'_>, family: &BTreeSet<String>, verbose: bool) -> Result<Vec<Step>> {
    let mut by_commit: BTreeMap<String, PickaxeHit> = BTreeMap::new();
    for id in family {
        for hit in pickaxe_commits(git, id, verbose)? {
            by_commit.entry(hit.hash.clone()).or_insert(hit);
        }
    }

    let mut steps = Vec::new();
    for (hash, hit) in by_commit {
        // § s4rc762ft.c@dysqr
        let diff = git_show_decisions(git, &hash)?;
        let step = if hit.remint {
            remint_step_from_diff(&diff, family, &hit.author, &hit.date)
        } else {
            step_from_diff(&diff, family, &hit.author, &hit.date)
        };
        if let Some(step) = step {
            steps.push(Step {
                commit: hash,
                time: hit.time,
                ..step
            });
        }
    }
    steps.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| b.id.cmp(&a.id)));
    steps.dedup_by(|a, b| a.id == b.id && a.date == b.date && a.kind == b.kind);
    Ok(steps)
}

fn remint_step_from_diff(
    diff: &str,
    family: &BTreeSet<String>,
    author: &str,
    date: &str,
) -> Option<Step> {
    for (old, new) in pairs_in_diff(diff) {
        if family.contains(&new) && family.contains(&old) {
            return Some(Step {
                commit: String::new(),
                old: carrying_in(diff, '-', &old),
                new: carrying_in(diff, '+', &new),
                id: new,
                kind: StepKind::Remint,
                author: author.to_string(),
                date: date.to_string(),
                time: 0,
            });
        }
    }
    None
}

fn step_from_diff(diff: &str, family: &BTreeSet<String>, author: &str, date: &str) -> Option<Step> {
    // § s4rc762ft@y2h9x
    for id in family {
        if struck_in(diff, '+', id) && !struck_in(diff, '-', id) {
            return Some(Step {
                commit: String::new(),
                id: id.clone(),
                old: carrying_in(diff, '-', id),
                new: None,
                kind: StepKind::Retire,
                author: author.to_string(),
                date: date.to_string(),
                time: 0,
            });
        }
    }
    if diff.contains("**Retire §") {
        for id in family {
            if diff.contains(&format!("**Retire § {id}")) {
                return Some(Step {
                    commit: String::new(),
                    id: id.clone(),
                    old: carrying_in(diff, '-', id),
                    new: None,
                    kind: StepKind::Retire,
                    author: author.to_string(),
                    date: date.to_string(),
                    time: 0,
                });
            }
        }
    }

    for (old, new) in pairs_in_diff(diff) {
        if family.contains(&new) && family.contains(&old) {
            return Some(Step {
                commit: String::new(),
                old: carrying_in(diff, '-', &old),
                new: carrying_in(diff, '+', &new),
                id: new,
                kind: StepKind::Accept,
                author: author.to_string(),
                date: date.to_string(),
                time: 0,
            });
        }
    }

    for id in family {
        let added = carrying_in(diff, '+', id);
        let declared = diff.contains(&format!("+§ {id}"))
            || (added.is_some() && carrying_in(diff, '-', id).is_none());
        if declared {
            return Some(Step {
                commit: String::new(),
                id: id.clone(),
                old: None,
                new: added,
                kind: StepKind::Declare,
                author: author.to_string(),
                date: date.to_string(),
                time: 0,
            });
        }
    }
    None
}

/// Whether the first `sign` line of a diff that carries the head of `id` strikes its sentence.
fn struck_in(diff: &str, sign: char, id: &str) -> bool {
    let anchored = format!("§ <a id=\"{id}\">{id}</a>");
    diff.lines()
        .filter(|line| line.starts_with(sign) && !line.starts_with(&sign.to_string().repeat(3)))
        .find_map(|line| line.find(&anchored).map(|at| &line[at + anchored.len()..]))
        .is_some_and(|after| crate::hash::strip_aliases(after).trim().starts_with("~~"))
}

/// The carrying sentence of `id` on the first `sign` line of a diff that carries it.
fn carrying_in(diff: &str, sign: char, id: &str) -> Option<String> {
    diff.lines()
        .filter(|line| line.starts_with(sign) && !line.starts_with(&sign.to_string().repeat(3)))
        .filter(|line| line.contains(id))
        .find_map(|line| declare_sentence(line[1..].trim(), id))
}

fn declare_sentence(line: &str, id: &str) -> Option<String> {
    let anchored = format!("§ <a id=\"{id}\">{id}</a>");
    let bare = format!("§ {id}");
    let (idx, len) = line
        .find(&anchored)
        .map(|i| (i, anchored.len()))
        .or_else(|| line.find(&bare).map(|i| (i, bare.len())))?;
    let before = line[..idx].trim();
    let after = crate::hash::strip_aliases(&line[idx + len..]);
    let after = after.trim();
    let mut text = before.to_string();
    if !after.is_empty() {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(after);
    }
    let text = text
        .trim_matches(|c: char| c == '~' || c == '*' || c == '_' || c == '`')
        .trim();
    if text.is_empty() {
        return None;
    }
    Some(text.to_string())
}

/// The pairs of an old law head removed and a new one added in the same hunk of `diff`, where
/// no added line keeps the old id but as an alias anchor and no removed line held the new one.
/// Only a head that carries its sentence unstruck counts, so a cite, a prose mention, or a
/// strike beside its successor is never a rename.
pub fn pairs_in_diff(diff: &str) -> Vec<(String, String)> {
    let ids_on = |sign: char| -> BTreeSet<String> {
        diff.lines()
            .filter(|line| line.starts_with(sign) && !line.starts_with(&sign.to_string().repeat(3)))
            .flat_map(|line| ids_in_line(&crate::hash::strip_aliases(&line[1..])))
            .collect()
    };
    let (removed, added) = (ids_on('-'), ids_on('+'));
    let mut pairs = Vec::new();
    let mut hunk_minus: Vec<(String, String)> = Vec::new();
    let mut hunk_plus: Vec<(String, String)> = Vec::new();
    let mut flush = |minus: &mut Vec<(String, String)>, plus: &mut Vec<(String, String)>| {
        pairs.extend(pairs_in_hunk(minus, plus));
        minus.clear();
        plus.clear();
    };
    for line in diff.lines() {
        if line.starts_with("@@") {
            flush(&mut hunk_minus, &mut hunk_plus);
            continue;
        }
        if line.starts_with("---") || line.starts_with("+++") {
            continue;
        }
        let sign = match line.chars().next() {
            Some(sign @ ('-' | '+')) => sign,
            _ => continue,
        };
        let Some((id, sentence)) = head_in(line[1..].trim()) else {
            continue;
        };
        if sign == '-' {
            hunk_minus.push((id, sentence));
        } else {
            hunk_plus.push((id, sentence));
        }
    }
    flush(&mut hunk_minus, &mut hunk_plus);
    // A remint leaves the old id as an alias anchor of the new head, so a head that gains the
    // anchor of a head the diff removes is its successor, even in another note.
    for line in diff
        .lines()
        .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
    {
        if let Some((new, _)) = head_in(line[1..].trim()) {
            for old in crate::hash::aliases_in(&line[1..]) {
                if old != new
                    && removed.contains(&old)
                    && !pairs.contains(&(old.clone(), new.clone()))
                {
                    pairs.push((old, new.clone()));
                }
            }
        }
    }
    pairs.retain(|(old, new)| !added.contains(old) && !removed.contains(new));
    pairs
}

/// The id and the carrying sentence of a law head, `**§ <id> sentence**` with or without its
/// anchor wrap, unless the sentence is struck.
fn head_in(line: &str) -> Option<(String, String)> {
    let rest = line.trim_start_matches('*').strip_prefix("§ ")?;
    let id = ids_in_line(rest).into_iter().next()?;
    let opens = rest.starts_with(&format!("<a id=\"{id}\">{id}</a>")) || rest.starts_with(&id);
    if !opens || struck_after(rest, &id) {
        return None;
    }
    Some((id.clone(), declare_sentence(line, &id)?))
}

fn struck_after(rest: &str, id: &str) -> bool {
    let anchored = format!("<a id=\"{id}\">{id}</a>");
    let after = rest
        .strip_prefix(&anchored)
        .or_else(|| rest.strip_prefix(id));
    after.is_some_and(|after| crate::hash::strip_aliases(after).trim().starts_with("~~"))
}

fn pairs_in_hunk(minus: &[(String, String)], plus: &[(String, String)]) -> Vec<(String, String)> {
    if minus.len() == 1 && plus.len() == 1 && minus[0].0 != plus[0].0 {
        return vec![(minus[0].0.clone(), plus[0].0.clone())];
    }
    let mut pairs = Vec::new();
    for (old, old_sent) in minus {
        for (new, new_sent) in plus {
            if old != new && old_sent == new_sent && !old_sent.is_empty() {
                pairs.push((old.clone(), new.clone()));
            }
        }
    }
    pairs
}

fn ids_in_line(line: &str) -> Vec<String> {
    ID_RE
        .captures_iter(line)
        .map(|c| c[1].to_string())
        .collect()
}

struct PickaxeHit {
    hash: String,
    author: String,
    date: String,
    time: i64,
    remint: bool,
}

/// The commits that change the count of `id` in the project, and those that edit a line of
/// its decision notes holding it, which a strike does without changing the count.
fn pickaxe_commits(git: &History<'_>, id: &str, verbose: bool) -> Result<Vec<PickaxeHit>> {
    // § s4rc762ft@qgwqc
    let decisions = decisions_paths(git.root)?.join("\n");
    let mut entries = Vec::new();
    for (pickaxe, paths) in [("-S", "."), ("-G", decisions.as_str())] {
        let out = git.read((pickaxe, id, paths), |root| {
            let out = crate::git::git(root)
                .args([
                    "log",
                    pickaxe,
                    id,
                    "--format=%H\t%an\t%ad\t%at\t%s",
                    "--date=format:%-d %b %Y",
                    "--",
                ])
                .args(paths.lines())
                .output()?;
            if !out.status.success() {
                bail!(
                    "git log {pickaxe} {id} failed: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                );
            }
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        })?;
        for line in out.lines() {
            // § d1bc2zca5.f@c0xhr
            if line.is_empty() {
                continue;
            }
            let parts: Vec<_> = line.split('\t').collect();
            if parts.len() < 5 {
                continue;
            }
            // § s4rc762ft.c@ays7x
            let remint = is_scheme_remint(git.root, parts[0])?;
            if !verbose && remint {
                continue;
            }
            // § end s4rc762ft.c
            entries.push(PickaxeHit {
                hash: parts[0].to_string(),
                author: parts[1].to_string(),
                date: parts[2].to_string(),
                time: parts[3].parse()?,
                remint,
            });
        }
    }
    entries.sort_by_key(|hit| hit.time);
    entries.dedup_by(|a, b| a.hash == b.hash);
    Ok(entries)
}

/// The directories under which the decision notes of the project at `root` lie, relative to
/// it, as pathspecs: those of the worktree's block and of every block its history committed, so
/// a note read under the block of its commit is never left out.
fn decisions_paths(root: &Path) -> Result<Vec<String>> {
    // § f46qcnawn.g@3xeh4
    let mut roots = Vec::new();
    // Each commit that changed the block, and each first commit, read before any block was.
    let out = crate::git::git(root)
        .args(["log", "--format=%H", "--", "AGENTS.md"])
        .output()?;
    let first = crate::git::git(root)
        .args(["rev-list", "--max-parents=0", "HEAD"])
        .output()?;
    if !out.status.success() {
        bail!(
            "git log of AGENTS.md failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    if !first.status.success() {
        bail!(
            "git rev-list of the first commits failed: {}",
            String::from_utf8_lossy(&first.stderr).trim()
        );
    }
    let commits = [out.stdout, first.stdout].concat();
    for sha in String::from_utf8_lossy(&commits).lines() {
        roots.extend(crate::walk::Project::at_commit(root, sha)?.notes.roots());
    }
    let mut paths: Vec<String> = roots
        .iter()
        .map(|dir| match dir.to_string_lossy().replace('\\', "/") {
            dir if dir.is_empty() => ".".to_string(),
            dir => dir,
        })
        .collect();
    paths.sort();
    paths.dedup();
    Ok(paths)
}

/// The patch `commit` makes to the decision notes of the project, each side read under the
/// block it holds, a file its `notes` list does not match left out.
fn git_show_decisions(git: &History<'_>, commit: &str) -> Result<String> {
    git.read(("show", commit, ""), |root| {
        let parent = crate::git::git(root)
            .args(["rev-parse", "--verify", "-q", &format!("{commit}^")])
            .output()?;
        let parent = String::from_utf8_lossy(&parent.stdout).trim().to_string();
        let projects = [
            match parent.is_empty() {
                true => None,
                false => Some(crate::walk::Project::at_commit(root, &parent)?),
            },
            Some(crate::walk::Project::at_commit(root, commit)?),
        ];
        let out = crate::git::git(root)
            .args(["show", "--relative", commit, "-U0", "--"])
            .args(decisions_paths(root)?)
            .output()?;
        if !out.status.success() {
            return Ok(String::new());
        }
        // A marked head reads as its law: adding or dropping a `?` or a `!` is no step of the lineage.
        let patch = notes_patch(&projects, &String::from_utf8_lossy(&out.stdout));
        Ok(parse::plain_heads(&patch))
    })
}

/// The file sections of `patch` whose old path is a decision note of the first of `projects`,
/// or whose new path is one of the second.
fn notes_patch(
    projects: &[Option<std::sync::Arc<crate::walk::Project>>; 2],
    patch: &str,
) -> String {
    let mut out = String::new();
    // The commit header before the first file section is kept.
    let mut keep = true;
    for line in patch.split_inclusive('\n') {
        if let Some(paths) = line.strip_prefix("diff --git ") {
            let note = |side: usize, rel: &str| {
                let rel = Path::new(rel.trim_matches('"'));
                projects[side]
                    .as_ref()
                    .is_some_and(|project| project.owns(rel) && project.is_note(rel))
            };
            // A path may hold spaces, so the header splits wherever ` b/` could start its second
            // path.
            let paths = paths.trim_end_matches('\n').trim_start_matches('"');
            keep = paths
                .match_indices(" b/")
                .chain(paths.match_indices(" \"b/"))
                .any(|(at, sep)| {
                    let old = paths[..at].strip_prefix("a/");
                    let new = &paths[at + sep.len()..];
                    old.is_some_and(|old| note(0, old)) || note(1, new)
                });
        }
        if keep {
            out.push_str(line);
        }
    }
    out
}

/// The git reads of one walk of a law's history, each made once: widening the family and
/// collecting its steps ask again for the same pickaxe and the same commit.
struct History<'a> {
    root: &'a Path,
    read: RefCell<HashMap<(String, String, String), String>>,
}

impl<'a> History<'a> {
    fn new(root: &'a Path) -> Self {
        Self {
            root,
            read: RefCell::default(),
        }
    }

    fn read(
        &self,
        (verb, arg, path): (&str, &str, &str),
        run: impl FnOnce(&Path) -> Result<String>,
    ) -> Result<String> {
        let key = (verb.to_string(), arg.to_string(), path.to_string());
        if let Some(out) = self.read.borrow().get(&key) {
            return Ok(out.clone());
        }
        let out = run(self.root)?;
        self.read.borrow_mut().insert(key, out.clone());
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn pairs_in_diff_finds_accept() {
        let diff = "\
--- a/docs/decisions/x.md
+++ b/docs/decisions/x.md
-§ k7m2x9p4a The old sentence.
+§ s4w9k2nab The new sentence.
";
        let pairs = pairs_in_diff(diff);
        assert!(pairs.contains(&("k7m2x9p4a".into(), "s4w9k2nab".into())));
    }

    #[test]
    fn pairs_in_diff_pairs_remint_by_sentence() {
        let diff = "\
--- a/docs/decisions/x.md
+++ b/docs/decisions/x.md
@@ -1,2 +1,2 @@
-§ aaaaaaaa1 Same carrying sentence.
-§ bbbbbbbb2 Other carrying sentence.
+§ cccccccc3 Same carrying sentence.
+§ dddddddd4 Other carrying sentence.
";
        let pairs = pairs_in_diff(diff);
        assert!(pairs.contains(&("aaaaaaaa1".into(), "cccccccc3".into())));
        assert!(pairs.contains(&("bbbbbbbb2".into(), "dddddddd4".into())));
        assert!(!pairs.contains(&("aaaaaaaa1".into(), "dddddddd4".into())));
    }

    #[test]
    fn only_a_head_that_leaves_for_another_is_a_rename() {
        let cite = "\
@@ -3 +3 @@
-See [aaaaaaaa1](x.md#aaaaaaaa1).
+See [cccccccc3](x.md#cccccccc3).
";
        assert!(pairs_in_diff(cite).is_empty());
        let successor = "\
@@ -1 +1,3 @@
-**§ <a id=\"aaaaaaaa1\">aaaaaaaa1</a> The graph fails open.**
+**§ <a id=\"aaaaaaaa1\">aaaaaaaa1</a> ~~The graph fails open.~~**
+**§ <a id=\"cccccccc3\">cccccccc3</a> The graph fails closed.**
";
        assert!(pairs_in_diff(successor).is_empty());
        let accept = "\
@@ -1 +1 @@
-**§ <a id=\"aaaaaaaa1\">aaaaaaaa1</a> The graph fail open.**
+**§ <a id=\"cccccccc3\">cccccccc3</a><a id=\"aaaaaaaa1\"></a> The graph fails open.**
";
        assert_eq!(
            pairs_in_diff(accept),
            vec![("aaaaaaaa1".to_string(), "cccccccc3".to_string())]
        );
    }

    #[test]
    fn a_remint_is_read_from_the_tree_not_the_message() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let init = crate::test_git()
            .args(["init", "-q", "--template="])
            .current_dir(root)
            .status()
            .unwrap();
        assert!(init.success());
        let block = |scheme: &str| {
            std::fs::write(
                root.join("AGENTS.md"),
                format!("<silcrow notes=\"docs/**/*.md\" scheme=\"{scheme}\">\nx\n</silcrow>\n"),
            )
            .unwrap();
        };
        let pin = |digest: &str, body: &str| {
            std::fs::write(
                root.join("a.rs"),
                format!("// § abcdefgh1@{digest}\nfn f() {{{body}}}\n"),
            )
            .unwrap();
        };
        block("1");
        pin("aaaaa", "");
        commit_all(root, 1, "pin");
        pin("bbbbb", "");
        commit_all(
            root,
            2,
            "scheme remint of digests\n\nSilcrow-Op: remint\nSilcrow-Scheme: 2",
        );
        assert!(!is_scheme_remint(root, "HEAD").unwrap());
        block("2");
        pin("ccccc", "");
        commit_all(root, 3, "squashed by a forge");
        assert!(is_scheme_remint(root, "HEAD").unwrap());
        block("3");
        pin("ddddd", " go(); ");
        commit_all(root, 4, "remint beside an edit");
        assert!(!is_scheme_remint(root, "HEAD").unwrap());
        assert!(!is_scheme_remint(root, "HEAD~3").unwrap());
    }

    #[test]
    fn declare_sentence_strips_marker() {
        let s = declare_sentence("§ k7m2x9p4a The graph fails open.", "k7m2x9p4a").unwrap();
        assert_eq!(s, "The graph fails open.");
    }

    #[test]
    fn remint_step_is_not_accept() {
        let diff = "\
--- a/docs/decisions/x.md
+++ b/docs/decisions/x.md
@@ -1 +1 @@
-§ aaaaaaaa1 Same carrying sentence.
+§ cccccccc3 Same carrying sentence.
";
        let family = BTreeSet::from(["aaaaaaaa1".into(), "cccccccc3".into()]);
        let remint = remint_step_from_diff(diff, &family, "Ada", "6 Sep 2026").unwrap();
        assert_eq!(remint.kind, StepKind::Remint);
        assert_eq!(remint.id, "cccccccc3");
        let force = step_from_diff(diff, &family, "Ada", "6 Sep 2026").unwrap();
        assert_eq!(force.kind, StepKind::Accept);
    }

    #[test]
    fn accept_step_is_not_a_remint() {
        let diff = "\
--- a/docs/decisions/x.md
+++ b/docs/decisions/x.md
-§ aaaaaaaa1 The graph fails open.
+§ cccccccc3 The graph fails closed.
";
        let family = BTreeSet::from(["aaaaaaaa1".into(), "cccccccc3".into()]);
        let step = step_from_diff(diff, &family, "Ada", "6 Sep 2026").unwrap();
        assert_eq!(step.kind, StepKind::Accept);
        assert_eq!(step.id, "cccccccc3");
    }

    #[test]
    fn a_step_prints_the_old_and_new_sentence_in_full() {
        let old = "Le système doit bloqué les accès hors des heures ouvrées, sauf pour les comptes de service.";
        let new = "Le système doit bloquer les accès hors des heures ouvrées, sauf pour les comptes de service.";
        let diff = format!(
            "--- a/docs/decisions/x.md\n+++ b/docs/decisions/x.md\n@@ -1 +1 @@\n\
-**§ <a id=\"aaaaaaaa1\">aaaaaaaa1</a> {old}**\n\
+**§ <a id=\"cccccccc3\">cccccccc3</a><a id=\"aaaaaaaa1\"></a> {new}**\n"
        );
        let family = BTreeSet::from(["aaaaaaaa1".into(), "cccccccc3".into()]);
        let step = step_from_diff(&diff, &family, "Alice", "2 Sep 2026").unwrap();
        assert_eq!(step.kind, StepKind::Accept);
        assert_eq!(
            render_step(&step),
            format!("[cccccccc3] accept, Alice, 2 Sep 2026\n  - {old}\n  + {new}\n")
        );
    }

    #[test]
    fn a_declaration_prints_only_the_new_sentence() {
        let diff = "--- a/docs/decisions/x.md\n+++ b/docs/decisions/x.md\n@@ -0,0 +1 @@\n\
+**§ <a id=\"aaaaaaaa1\">aaaaaaaa1</a> The graph fails closed.**\n";
        let family = BTreeSet::from(["aaaaaaaa1".into()]);
        let step = step_from_diff(diff, &family, "Bob", "14 May 2026").unwrap();
        assert_eq!(
            render_step(&step),
            "[aaaaaaaa1] declare, Bob, 14 May 2026\n  + The graph fails closed.\n"
        );
    }

    #[test]
    fn can_trace_finds_id_after_commit() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let init = crate::test_git()
            .args(["init", "-q", "--template="])
            .current_dir(root)
            .status()
            .unwrap();
        assert!(init.success());
        std::fs::create_dir_all(root.join("docs/decisions")).unwrap();
        std::fs::write(
            root.join("docs/decisions/x.md"),
            "**§ k7m2x9p4a The graph fails open.**\n",
        )
        .unwrap();
        commit_all(root, 1, "declare");
        assert!(can_trace(root, "k7m2x9p4a").unwrap());
        assert!(!can_trace(root, &unhistoried_id()).unwrap());
    }

    #[test]
    fn the_walk_reads_the_docs_base_and_code_outside_src() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let id = "abcdefgh1";
        crate::meta::tests::notes_tree(root, id);
        assert!(can_trace(root, id).unwrap());
        let steps = collect_steps(
            &History::new(root),
            &BTreeSet::from([id.to_string()]),
            false,
        )
        .unwrap();
        let kinds: Vec<_> = steps.iter().map(|s| s.kind).collect();
        assert_eq!(kinds, [StepKind::Declare]);
    }

    #[test]
    fn a_strike_is_a_retire_step() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let id = "abcdefgh1";
        crate::meta::tests::notes_tree(root, id);
        let note = root.join(crate::meta::tests::NOTE);
        let sentence = crate::meta::tests::SENTENCE;
        let text = crate::side::read_to_string(&note).unwrap();
        std::fs::write(&note, text.replace(sentence, &format!("~~{sentence}~~"))).unwrap();
        crate::meta::tests::commit(root, "2026-01-14T12:00:00Z", "strike");
        let steps = collect_steps(
            &History::new(root),
            &BTreeSet::from([id.to_string()]),
            false,
        )
        .unwrap();
        let rendered: String = steps.iter().map(render_step).collect();
        assert_eq!(
            rendered,
            format!(
                "[{id}] retire, t, 14 Jan 2026\n  - {sentence}\n[{id}] declare, t, 2 Jan 2026\n  + {sentence}\n"
            )
        );
    }

    #[test]
    fn genealogy_check_flags_missing_history() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let id = unhistoried_id();
        let ids = vec![id.clone()];
        let existed = BTreeSet::from([id.clone()]);
        let (errors, warnings) = genealogy_check(&root, &ids, &existed);
        assert!(warnings.is_empty());
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains(&id));
    }

    #[test]
    fn genealogy_check_skips_new_laws() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let ids = vec![unhistoried_id()];
        let (errors, warnings) = genealogy_check(&root, &ids, &BTreeSet::new());
        assert!(errors.is_empty());
        assert!(warnings.is_empty());
    }

    fn commit_all(dir: &Path, day: u32, msg: &str) {
        let date = format!("2026-01-{day:02}T12:00:00Z");
        for args in [
            vec!["add", "-A"],
            vec!["commit", "-q", "--no-verify", "-m", msg],
        ] {
            // The identity is set through the environment: an ambient `GIT_AUTHOR_NAME`
            // would override a `-c user.name`, and the test reads the author back.
            let out = crate::test_git()
                .args([
                    "-c",
                    "commit.gpgsign=false",
                    "-c",
                    "core.hooksPath=/dev/null",
                ])
                .args(&args)
                .env("GIT_AUTHOR_NAME", "Ada")
                .env("GIT_AUTHOR_EMAIL", "a@a")
                .env("GIT_COMMITTER_NAME", "Ada")
                .env("GIT_COMMITTER_EMAIL", "a@a")
                .env("GIT_AUTHOR_DATE", &date)
                .env("GIT_COMMITTER_DATE", &date)
                .current_dir(dir)
                .output()
                .unwrap();
            assert!(out.status.success(), "{out:?}");
        }
    }

    #[test]
    fn a_digest_change_is_a_repin_unless_the_scheme_changed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let init = crate::test_git()
            .args(["init", "-q", "--template="])
            .current_dir(root)
            .status()
            .unwrap();
        assert!(init.success());
        std::fs::create_dir_all(root.join("src")).unwrap();
        let write = |law: &str, a: &str, extra: &str| {
            std::fs::write(
                root.join("src/lib.rs"),
                format!(
                    "fn run() {{\n    // § abcdefgh1@{law}\n    // § abcdefgh1.a@{a}\n{extra}    // § zyxwvtsr1@{a}\n}}\n"
                ),
            )
            .unwrap();
        };
        let block = |scheme: &str| {
            std::fs::write(
                root.join("AGENTS.md"),
                format!("<silcrow notes=\"docs/**/*.md\" scheme=\"{scheme}\">\nx\n</silcrow>\n"),
            )
            .unwrap();
        };
        block("4");
        write("bbbbb", "aaaaa", "");
        commit_all(root, 1, "pin");
        write("bbbbb", "ccccc", "");
        commit_all(root, 2, "re-pin a letter");
        block("5");
        write("eeeee", "fffff", "");
        commit_all(root, 3, "scheme");
        write("ggggg", "fffff", "");
        commit_all(root, 4, "re-pin the law\n\nSilcrow-Op: remint");
        block("6");
        write("hhhhh", "fffff", "");
        commit_all(root, 5, "scheme");
        write("hhhhh", "fffff", "    // § abcdefgh1.b@ddddd\n");
        commit_all(root, 6, "first pin of a new letter");
        // A scheme change in a commit that changes code beside the digest.
        block("7");
        write("iiiii", "fffff", "    // § abcdefgh1.b@ddddd\n    go();\n");
        commit_all(root, 7, "code");

        let family = BTreeSet::from(["abcdefgh1".to_string()]);
        let (repins, remints) = digest_changes(root, &family).unwrap();
        let seen: Vec<_> = repins
            .iter()
            .map(|r| (r.date.as_str(), r.addresses.join(",")))
            .collect();
        assert_eq!(
            seen,
            vec![
                ("2 Jan 2026", "abcdefgh1.a".to_string()),
                ("4 Jan 2026", "abcdefgh1".to_string()),
                ("7 Jan 2026", "abcdefgh1".to_string())
            ]
        );
        assert_eq!(remints.len(), 2);
        let counts = rewrite_counts(root, "abcdefgh1").unwrap();
        assert_eq!((counts.remints, counts.repins.len()), (2, 3));
        let line = render_repin(&repins[0]);
        assert!(
            line.starts_with(&format!(
                "  re-pin  {}  Ada, 2 Jan 2026  abcdefgh1.a",
                repins[0].sha
            )),
            "{line}"
        );
        assert_eq!(repins[0].sha.len(), 7);
    }

    #[test]
    fn a_repin_counts_only_a_line_its_file_reads_as_a_marker() {
        let patch = "\ndiff --git a/src/lib.rs b/src/lib.rs\n--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -3 +3 @@\n-// § abcdefgh1.a@aaaaa\n+// § abcdefgh1.a@bbbbb\ndiff --git a/q.sql b/q.sql\n--- a/q.sql\n+++ b/q.sql\n@@ -1 +1 @@\n--- § abcdefgh1.b@ccccc\n+-- § abcdefgh1.b@ddddd\n";
        let files = |new: bool, path: &str| -> Result<String> {
            Ok(match (path, new) {
                ("src/lib.rs", false) => "fn f() {\n    r\"\n// § abcdefgh1.a@aaaaa\n\";\n}\n",
                ("src/lib.rs", true) => "fn f() {\n    r\"\n// § abcdefgh1.a@bbbbb\n\";\n}\n",
                ("q.sql", false) => "-- § abcdefgh1.b@ccccc\nselect 1;\n",
                ("q.sql", true) => "-- § abcdefgh1.b@ddddd\nselect 1;\n",
                _ => unreachable!("{path}"),
            }
            .to_string())
        };
        assert_eq!(
            repinned_addresses(patch, "abcdefgh1", &files).unwrap(),
            vec!["abcdefgh1.b"]
        );
    }

    /// Built at runtime: a literal id in this file would enter the pickaxe
    /// history on the commit that adds it, and the test would fail from then on.
    fn unhistoried_id() -> String {
        "vv3".repeat(3)
    }
}
