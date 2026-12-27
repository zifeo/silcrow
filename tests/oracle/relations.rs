//! The relations of the model of context, each a pair or a set of runs that must agree. A check
//! returns `None` when the world holds nothing it applies to, and otherwise the failures it saw.
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use crate::axes::{Class, AXES, ENVS, FORMS, SIGMAS};
use crate::build::{address_run, build_in, Law, World};
use crate::common;
use crate::delta::{git, Facts};
use crate::obs::{self, observe, state, Ctx, Obs};
use crate::repo::{actions, Out, Repo, Template};

#[derive(Debug, Clone)]
pub struct Failure {
    pub relation: &'static str,
    pub row: u8,
    pub address: &'static str,
    pub value: String,
    pub probe: String,
    pub laws: &'static [&'static str],
    pub category: &'static str,
    pub detail: String,
    /// Shell lines that reproduce the probe on the rebuilt world.
    pub repro: Vec<String>,
}

impl Failure {
    /// What tells two failures apart in the expected list: the relation, the row, the value
    /// varied and the verb probed.
    pub fn key(&self) -> String {
        format!(
            "{} | row {} | {} | {}",
            self.relation,
            self.row,
            self.value,
            verb_of(&self.probe)
        )
    }

    /// The key and the shape of the difference, ids, digests and numbers set aside, so worlds
    /// that fail for one cause fold into one entry.
    pub fn cause(&self) -> String {
        static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b[0-9a-z]{9}\b").unwrap());
        static NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+").unwrap());
        let first = self
            .detail
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("");
        let first = first.split(" world: ").next().unwrap_or(first);
        let sig = NUM
            .replace_all(&ID.replace_all(first, "<id>"), "N")
            .into_owned();
        let sig: String = sig.chars().take(140).collect();
        format!("{} | {sig}", self.key())
    }
}

pub fn verb_of(probe: &str) -> String {
    let words: Vec<&str> = probe.split_whitespace().collect();
    let mut i = 0;
    while i < words.len() {
        if words[i] == "-C" {
            i += 2;
            continue;
        }
        if !words[i].starts_with('-') {
            return words[i].to_string();
        }
        i += 1;
    }
    String::new()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Probe {
    Check,
    Fix,
    Squash,
    Compare,
    Diff,
    Log,
    History,
    NestedLog,
}

pub const PROBES: [Probe; 8] = [
    Probe::Check,
    Probe::Fix,
    Probe::Squash,
    Probe::Compare,
    Probe::Diff,
    Probe::Log,
    Probe::History,
    Probe::NestedLog,
];

impl Probe {
    pub fn classes(self) -> &'static [Class] {
        match self {
            Probe::Check | Probe::Fix => &[Class::Tree],
            Probe::Squash | Probe::Compare => &[Class::Tree, Class::Point],
            Probe::Diff | Probe::Log | Probe::History | Probe::NestedLog => &[Class::Revs],
        }
    }

    pub fn args(self, f: &Facts) -> Option<Vec<String>> {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        Some(match self {
            Probe::Check => s(&["check", "--all", "--json"]),
            Probe::Fix => s(&["fix", "--all", "--dry-run"]),
            Probe::Squash => {
                let mut a = s(&["squash", "--dry-run"]);
                if f.on_default {
                    a.push("--on-default-branch".into());
                }
                a
            }
            Probe::Compare => s(&["check", "--all", "--json", "--base", f.fork.as_deref()?]),
            Probe::Diff => s(&[
                "diff",
                &format!("{}..HEAD", f.start.as_deref()?),
                "--all",
                "--json",
            ]),
            Probe::Log => s(&["log", f.logged.as_deref()?]),
            Probe::History => s(&["stats", "--history", "--json"]),
            Probe::NestedLog => s(&["log", f.nested_logged.as_deref()?]),
        })
    }
}

/// One check a world can run. Every variant names a row of the model of context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Check {
    Hidden {
        axis: usize,
        delta: usize,
        probe: Probe,
    },
    Sigma {
        at: usize,
        probe: Probe,
    },
    Form {
        at: usize,
        verb: &'static str,
    },
    Bare {
        verb: &'static str,
    },
    Batch {
        verb: &'static str,
    },
    SquashTwice,
    SquashAroundMerge,
    FixCommit,
    DryWrite {
        writer: &'static str,
    },
    SquashCompare,
    Schemeless,
    AddrAgree,
    FixIdem,
    Hook,
    Push,
    Env {
        at: usize,
        verb: &'static str,
    },
    Repair,
}

pub const WRITERS: [&str; 8] = [
    "fix",
    "accept-drifted",
    "accept",
    "accept-across",
    "squash",
    "compress",
    "eject",
    "install",
];
const FORM_VERBS: [&str; 5] = ["diff-law", "log", "list", "accept", "compress"];
pub const ENV_VERBS: [&str; 15] = [
    "check",
    "check-all",
    "fix",
    "accept-drifted",
    "squash",
    "compress",
    "diff",
    "diff-range",
    "log",
    "stats",
    "history",
    "list",
    "list-id",
    "install",
    "eject",
];

/// A unit of coverage: the checks that reach one row, of which a world runs the first that
/// applies.
pub struct Unit {
    pub name: String,
    pub checks: Vec<Check>,
}

pub fn units() -> Vec<Unit> {
    let mut out = Vec::new();
    for (a, axis) in AXES.iter().enumerate() {
        if axis.deltas.is_empty() {
            continue;
        }
        let mut checks = Vec::new();
        for d in 0..axis.deltas.len() {
            for probe in PROBES {
                let whole = probe.classes().iter().all(|c| axis.hidden.contains(c))
                    && !crate::axes::VISIBLE_TO.contains(&(axis.address, probe));
                let projected = matches!(probe, Probe::Compare | Probe::Squash)
                    && axis.hidden.contains(&Class::Point)
                    && matches!(axis.row, 14 | 16 | 18 | 20);
                if whole || projected {
                    checks.push(Check::Hidden {
                        axis: a,
                        delta: d,
                        probe,
                    });
                }
            }
        }
        out.push(Unit {
            name: format!("MR1 row {}", axis.row),
            checks,
        });
    }
    for (at, s) in SIGMAS.iter().enumerate() {
        let probes: &[Probe] = match s.row {
            19 => &[
                Probe::Check,
                Probe::Fix,
                Probe::Squash,
                Probe::Diff,
                Probe::Log,
                Probe::History,
            ],
            49 => &[Probe::Diff, Probe::Log, Probe::History],
            // `stats --history` counts a nested project from the commit that moved it.
            51 => &[Probe::Squash, Probe::Diff, Probe::NestedLog],
            _ => &[Probe::Check, Probe::Fix, Probe::Squash],
        };
        out.push(Unit {
            name: format!("MR2 row {}", s.row),
            checks: probes
                .iter()
                .map(|&probe| Check::Sigma { at, probe })
                .collect(),
        });
    }
    for row in [23u8, 24] {
        let mut checks = Vec::new();
        for (at, f) in FORMS.iter().enumerate().filter(|(_, f)| f.row == row) {
            let _ = f;
            for verb in FORM_VERBS {
                checks.push(Check::Form { at, verb });
            }
        }
        out.push(Unit {
            name: format!("MR2 row {row}"),
            checks,
        });
    }
    out.push(Unit {
        name: "MR2 row 23 from a root that is no project".into(),
        checks: FORM_VERBS
            .iter()
            .map(|&verb| Check::Bare { verb })
            .collect(),
    });
    out.push(Unit {
        name: "MR3 (a) (b) rows 25 and 26".into(),
        checks: vec![
            Check::Batch { verb: "accept" },
            Check::Batch { verb: "compress" },
        ],
    });
    out.push(Unit {
        name: "MR3 (c) (d)".into(),
        checks: vec![
            Check::SquashTwice,
            Check::SquashAroundMerge,
            Check::FixCommit,
        ],
    });
    out.push(Unit {
        name: "MR4 row 27".into(),
        checks: WRITERS
            .iter()
            .map(|&writer| Check::DryWrite { writer })
            .collect(),
    });
    out.push(Unit {
        name: "MR5".into(),
        checks: vec![
            Check::SquashCompare,
            Check::Schemeless,
            Check::AddrAgree,
            Check::FixIdem,
        ],
    });
    out.push(Unit {
        name: "MR6 rows 29 and 30".into(),
        checks: vec![Check::Hook],
    });
    out.push(Unit {
        name: "MR6 row 29 pre-push".into(),
        checks: vec![Check::Push],
    });
    for (at, e) in ENVS.iter().enumerate() {
        out.push(Unit {
            name: format!("MR7 row {} {}", e.row, e.name),
            checks: ENV_VERBS
                .iter()
                .map(|&verb| Check::Env { at, verb })
                .collect(),
        });
    }
    out.push(Unit {
        name: "MR8".into(),
        checks: vec![Check::Repair],
    });
    out
}

fn law_rows(relation: &str) -> &'static [&'static str] {
    match relation {
        "MR3 (a)" => &["xnsbksxv6.k", "wt9yvd3gw"],
        "MR3 (b)" => &["wt9yvd3gw", "xnsbksxv6.k"],
        "MR3 (c)" => &["m2gcm2ckr", "m2gcm2ckr.c", "n78k6apjw.f", "n78k6apjw.h"],
        "MR3 (d)" => &["t01d8tt8q.b", "t01d8tt8q.c"],
        "MR4" => &["z50y8eyxx.a", "z50y8eyxx.c", "z50y8eyxx.e", "z50y8eyxx.h"],
        "MR5 (a)" => &["sh08cg85f.j", "m2gcm2ckr.c", "pxb8k3rpp.g", "j44p1s9z8.h"],
        "MR5 (c)" => &["sz5rb62rg.f", "qmvyyezgg.h"],
        "MR5 (d)" => &["szrkbrw70", "xn501ngys"],
        "MR5 (e)" => &["z0xqn70bp"],
        "MR6" => &[
            "pga7yfvm9",
            "pga7yfvm9.e",
            "pga7yfvm9.f",
            "gyhzk1qye.d",
            "z0xqn70bp",
        ],
        "MR7" => &["f46qcnawn", "z0xqn70bp"],
        "MR8" => &["z0xqn70bp"],
        "MR1 (a)" => &["f46qcnawn.g", "cme63msgx.b"],
        "MR1 (c)" => &["f46qcnawn"],
        "MR2" => &["h36xkjqaa", "szrkbrw70"],
        _ => &[],
    }
}

fn category(relation: &str) -> &'static str {
    match &relation[..3] {
        "MR1" => "B, wrong context source",
        "MR2" => "C, project namespace or form",
        "MR3" => "D, order or erased history",
        "MR4" => "A, one predicate, several copies",
        "MR5" => "A or G, verbs disagree",
        "MR6" => "B or E, hook context",
        "MR7" => "E, environment edge",
        _ => "F, advice",
    }
}

#[allow(clippy::too_many_arguments)]
fn fail(
    relation: &'static str,
    row: u8,
    address: &'static str,
    value: &str,
    probe: &[String],
    detail: String,
    repro: Vec<String>,
) -> Failure {
    Failure {
        relation,
        row,
        address,
        value: value.to_string(),
        probe: probe.join(" "),
        laws: law_rows(relation),
        category: category(relation),
        detail,
        repro,
    }
}

fn sx_line(cwd: &Path, ctx: &Ctx, args: &[String]) -> String {
    let env: String = ctx
        .env
        .iter()
        .map(|(k, v)| format!("{k}={} ", World::shq(v)))
        .collect();
    let cd = if cwd.as_os_str().is_empty() {
        String::new()
    } else {
        format!("(cd {} && ", World::shq(&cwd.to_string_lossy()))
    };
    let close = if cd.is_empty() { "" } else { ")" };
    format!(
        "{cd}{env}silcrow {}{close}",
        args.iter()
            .map(|a| World::shq(a))
            .collect::<Vec<_>>()
            .join(" ")
    )
}

/// The context a check reads: the built world, its snapshot and its facts.
pub struct Scene<'a> {
    pub world: &'a World,
    pub tpl: &'a Template,
    pub facts: &'a Facts,
}

impl Scene<'_> {
    fn copy(&self) -> Repo {
        Repo::from(self.tpl)
    }
}

pub fn run_check(s: &Scene, check: &Check) -> Option<Vec<Failure>> {
    match check {
        Check::Hidden { axis, delta, probe } => hidden(s, *axis, *delta, *probe),
        Check::Sigma { at, probe } => (SIGMAS[*at].run)(s, *at, *probe),
        Check::Form { at, verb } => form(s, *at, verb),
        Check::Bare { verb } => bare(s, verb),
        Check::Batch { verb } => batch(s, verb),
        Check::SquashTwice => squash_twice(s),
        Check::SquashAroundMerge => squash_around_merge(s),
        Check::FixCommit => fix_commit(s),
        Check::DryWrite { writer } => dry_write(s, writer),
        Check::SquashCompare => squash_compare(s),
        Check::Schemeless => schemeless(s),
        Check::AddrAgree => addr_agree(s),
        Check::FixIdem => fix_idem(s),
        Check::Hook => hook(s),
        Check::Push => push(s),
        Check::Env { at, verb } => env(s, *at, verb),
        Check::Repair => repair(s),
    }
}

/// MR1: two copies of the world that differ only in one input every class of the probe holds
/// hidden give one observation. An input one class of the probe sees (MR1 (b), a projection on
/// what the point held) is not compared: an edit of the change side moves the counts, the
/// refusals and the review's sections, so no projection told a defect from that edit.
fn hidden(s: &Scene, axis: usize, delta: usize, probe: Probe) -> Option<Vec<Failure>> {
    let ax = &AXES[axis];
    let (name, apply) = ax.deltas[delta];
    if !probe.classes().iter().all(|c| ax.hidden.contains(c)) {
        return None;
    }
    // Rows 5 and 43 write the block in the worktree, an edit row 14 shows to a comparing check.
    if matches!(ax.row, 5 | 43) && probe == Probe::Compare {
        return None;
    }
    let args = probe.args(&s.facts)?;
    let (r, p) = (s.copy(), s.copy());
    let (cr, cp) = apply(&s.facts, &r, &p)?;
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let (a, b) = (observe(&r, &cr, &refs), observe(&p, &cp, &refs));
    let relation = match probe.classes()[0] {
        Class::Revs => "MR1 (a)",
        _ => "MR1 (c)",
    };
    let Some(detail) = a.differs(&b) else {
        return Some(vec![]);
    };
    let cwd = cp
        .root
        .as_ref()
        .map(|_| PathBuf::from(".wt/linked"))
        .unwrap_or(cp.cwd.clone());
    Some(vec![fail(
        relation,
        ax.row,
        ax.address,
        name,
        &args,
        detail,
        vec![
            format!("# reference: {}", sx_line(&cr.cwd, &cr, &args)),
            format!("# perturbed by {name}: {}", sx_line(&cwd, &cp, &args)),
        ],
    )])
}

pub type SigmaRun = fn(&Scene, usize, Probe) -> Option<Vec<Failure>>;

fn sigma_compare(
    at: usize,
    probe: Probe,
    a: Obs,
    b: Obs,
    args: &[String],
    undo: &dyn Fn(&str) -> String,
) -> Option<Vec<Failure>> {
    let map = |o: Obs| Obs {
        ok: o.ok,
        lines: o.lines.iter().map(|l| undo(l)).collect(),
    };
    let Some(detail) = map(a).differs(&map(b)) else {
        return Some(vec![]);
    };
    let s = &SIGMAS[at];
    let _ = probe;
    Some(vec![fail(
        "MR2",
        s.row,
        s.address,
        s.name,
        args,
        detail,
        vec![],
    )])
}

static OWN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\|own=(true|false|null)\|").unwrap());

/// Row (s): the world built again with its one project nested under a root project of no law.
pub fn sigma_nest(s: &Scene, at: usize, probe: Probe) -> Option<Vec<Failure>> {
    if s.world.spec.layout != crate::spec::Layout::Single {
        return None;
    }
    let other = build_in(&s.world.spec, Some("svc"));
    let facts = Facts::of(&other);
    let (a_args, b_args) = (probe.args(&s.facts)?, probe.args(&facts)?);
    let local = |mut v: Vec<String>| {
        v.retain(|x| x != "--all");
        v
    };
    let a_args = local(a_args);
    let mut b = vec!["-C".to_string(), "svc".to_string()];
    b.extend(local(b_args));
    let ra: Vec<&str> = a_args.iter().map(String::as_str).collect();
    let rb: Vec<&str> = b.iter().map(String::as_str).collect();
    let oa = observe(&s.copy(), &Ctx::default(), &ra);
    let ob = observe(
        &Repo::from(&Template::snapshot(&other.repo)),
        &Ctx::default(),
        &rb,
    );
    let undo = |l: &str| {
        l.replace("svc/", "")
            .replace("[svc] ", "")
            .replace("svc:", "")
            .replace("[.] ", "")
            .replace("|svc|", "|.|")
            .replace("=\"svc\"", "=\".\"")
    };
    sigma_compare(at, probe, oa, ob, &a_args, &undo)
}

fn sigma_commit(repo: &Repo) {
    git(repo, &["add", "-A"]);
    let args = ["commit", "-q", "--no-verify", "--allow-empty", "-m"];
    git(repo, &[&args[..], &["sigma"]].concat());
}

fn sigma_committed(
    s: &Scene,
    at: usize,
    probe: Probe,
    change: &dyn Fn(&Repo) -> bool,
    undo: &dyn Fn(&str) -> String,
) -> Option<Vec<Failure>> {
    let args = probe.args(&s.facts)?;
    let (r, p) = (s.copy(), s.copy());
    if !change(&p) {
        return None;
    }
    sigma_commit(&r);
    sigma_commit(&p);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let (a, b) = (
        observe(&r, &Ctx::default(), &refs),
        observe(&p, &Ctx::default(), &refs),
    );
    let drop_own = |l: &str| OWN.replace_all(&undo(l), "|own=?|").into_owned();
    sigma_compare(at, probe, a, b, &args, &drop_own)
}

/// Row (m) of the run: every note and code file renamed with a space and a letter outside ASCII.
pub fn sigma_spaces(s: &Scene, at: usize, probe: Probe) -> Option<Vec<Failure>> {
    let change = |p: &Repo| renamed(p, " é x");
    let undo = |l: &str| l.replace("n é x.md", "n.md").replace(" é x.rs", ".rs");
    sigma_committed(s, at, probe, &change, &undo)
}

/// Every note and code file of the index renamed, `with` at the end of its stem.
fn renamed(p: &Repo, with: &str) -> bool {
    let mut moved = false;
    for (rel, _) in p.tree() {
        let to = if rel.ends_with("docs/decisions/n.md") {
            rel.replace("n.md", &format!("n{with}.md"))
        } else if rel.contains("src/") && rel.ends_with(".rs") {
            rel.replace(".rs", &format!("{with}.rs"))
        } else {
            continue;
        };
        moved |= git(p, &["mv", &rel, &to]);
    }
    moved
}

/// Row (+quoted) of the repository: every note and code file renamed in the last commit, to a
/// name git prints between quotes against one it prints as it is.
pub fn sigma_quoted(s: &Scene, at: usize, probe: Probe) -> Option<Vec<Failure>> {
    let args = probe.args(&s.facts)?;
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let side = |with: &str| {
        let repo = s.copy();
        renamed(&repo, with).then(|| {
            sigma_commit(&repo);
            observe(&repo, &Ctx::default(), &refs)
        })
    };
    let undo = |l: &str| l.replace("\\\"-x.", "--x.").replace("\"-x.", "--x.");
    sigma_compare(at, probe, side("--x")?, side("\"-x")?, &args, &undo)
}

/// Row (+moved) of the repository: the nested project's block names a new branch as its default
/// one in a commit of that branch, which moves the project too or leaves it where it is.
pub fn sigma_moved(s: &Scene, at: usize, probe: Probe) -> Option<Vec<Failure>> {
    let sub = s.facts.nested.as_deref()?;
    let mut args = probe.args(&s.facts)?;
    args.retain(|arg| !matches!(arg.as_str(), "--all" | "--on-default-branch"));
    let local = |arg: &String| arg.replace(&format!("{sub}:"), "");
    let args: Vec<String> = args.iter().map(local).collect();
    let side = |dir: &str| {
        let repo = s.copy();
        git(&repo, &["checkout", "-q", "-b", "oracle-moved"]).then_some(())?;
        for rel in ["AGENTS.md", &format!("{sub}/AGENTS.md")] {
            let text = repo
                .try_read(rel)?
                .replacen(" default-branch=\"trunk\"", "", 1);
            let named = "<silcrow default-branch=\"oracle-moved\"";
            repo.write(rel, &text.replacen("<silcrow", named, 1));
        }
        if dir != sub {
            git(&repo, &["mv", sub, dir]).then_some(())?;
        }
        sigma_commit(&repo);
        let mut run = vec!["-C", dir];
        run.extend(args.iter().map(String::as_str));
        Some(observe(&repo, &Ctx::default(), &run))
    };
    let undo = |l: &str| l.replace("oracle-dir", sub);
    sigma_compare(at, probe, side(sub)?, side("oracle-dir")?, &args, &undo)
}

/// Row (p) of the run: every text file written with CRLF line breaks.
pub fn sigma_crlf(s: &Scene, at: usize, probe: Probe) -> Option<Vec<Failure>> {
    let change = |p: &Repo| {
        let mut any = false;
        for (rel, text) in p.tree() {
            if rel.ends_with(".md") || rel.ends_with(".rs") {
                p.write(&rel, &text.replace('\n', "\r\n"));
                any = true;
            }
        }
        any
    };
    let undo = |l: &str| l.replace('\r', "");
    sigma_committed(s, at, probe, &change, &undo)
}

pub type Spell = fn(&Law) -> Option<(PathBuf, Vec<String>, String)>;

pub fn spell_dash_c(l: &Law) -> Option<(PathBuf, Vec<String>, String)> {
    Some((
        PathBuf::new(),
        vec!["-C".into(), l.project.clone()],
        l.id.clone(),
    ))
}

pub fn spell_cwd(l: &Law) -> Option<(PathBuf, Vec<String>, String)> {
    let dir = if l.project == "." {
        PathBuf::from("docs")
    } else {
        Path::new(&l.project).join("docs")
    };
    Some((dir, vec![], l.id.clone()))
}

pub fn spell_upper(l: &Law) -> Option<(PathBuf, Vec<String>, String)> {
    Some((
        PathBuf::new(),
        vec![],
        crate::build::qualify(&l.project, &l.id.to_uppercase()),
    ))
}

pub fn spell_homoglyph(l: &Law) -> Option<(PathBuf, Vec<String>, String)> {
    if !l.id.contains(['0', '1']) {
        return None;
    }
    let id = l.id.replace('0', "o").replace('1', "l");
    Some((
        PathBuf::new(),
        vec![],
        crate::build::qualify(&l.project, &id),
    ))
}

pub fn spell_self_qualified(l: &Law) -> Option<(PathBuf, Vec<String>, String)> {
    Some((
        PathBuf::new(),
        vec!["-C".into(), l.project.clone()],
        format!("{}:{}", l.project, l.id),
    ))
}

/// An id no law of a built world carries, which `form` writes as an alias anchor of the law.
const ALIAS: &str = "zzzzzzzzz";

pub fn spell_alias(l: &Law) -> Option<(PathBuf, Vec<String>, String)> {
    (l.id != ALIAS).then(|| {
        (
            PathBuf::new(),
            vec![],
            crate::build::qualify(&l.project, ALIAS),
        )
    })
}

/// The head of `law` in `repo` with `ALIAS` written as an alias anchor after its id.
fn write_alias(repo: &Repo, law: &Law) -> Option<()> {
    let text = repo.try_read(&law.note)?;
    let anchor = format!("<a id=\"{0}\">{0}</a>", law.id);
    text.contains(&anchor).then_some(())?;
    repo.write(
        &law.note,
        &text.replacen(&anchor, &format!("{anchor}<a id=\"{ALIAS}\"></a>"), 1),
    );
    Some(())
}

fn form_undo(l: &str, law: &Law, spelled: &str) -> String {
    let mut out = l.replace(spelled, &law.id);
    if law.project != "." {
        out = out
            .replace(&format!("{}/", law.project), "")
            .replace(&format!("[{}] ", law.project), "")
            .replace(&format!("{}:", law.project), "");
    }
    out.replace("[.] ", "").replace(".:", "").to_lowercase()
}

/// The arguments of `verb` on `addr`, after `pre`, with the flags its write needs.
fn form_args(verb: &str, pre: &[String], addr: &str, on_default: bool) -> Vec<String> {
    let mut args = pre.to_vec();
    args.push(if verb == "diff-law" { "diff" } else { verb }.into());
    if verb == "diff-law" {
        args.push("--law".into());
    }
    args.push(addr.into());
    if matches!(verb, "accept" | "compress") {
        args.push("--write".into());
        if verb == "compress" && on_default {
            args.push("--on-default-branch".into());
        }
    }
    args
}

fn form_law(world: &World, verb: &str) -> Option<Law> {
    world
        .laws()
        .into_iter()
        .filter(|l| {
            if verb == "compress" {
                l.struck
            } else {
                !l.draft
            }
        })
        .max_by_key(|l| (l.project != ".", l.id.contains(['0', '1'])))
}

/// One law, two runs: `ref_args` in `r` from the root and `args` in `p` from `cwd`, which give one
/// result once the spelling is undone.
struct FormRun<'a> {
    row: u8,
    address: &'static str,
    name: &'static str,
    law: &'a Law,
    spelled: &'a str,
    writes: bool,
}

fn form_judge(
    f: FormRun,
    (r, ref_args): (&Repo, &[String]),
    (p, cwd, args): (&Repo, &Path, &[String]),
) -> Vec<Failure> {
    let ref_ctx = Ctx::default();
    let ctx = Ctx {
        cwd: cwd.to_path_buf(),
        ..Ctx::default()
    };
    let a = observe(
        r,
        &ref_ctx,
        &ref_args.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    let b = observe(
        p,
        &ctx,
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    let mut detail = Vec::new();
    if a.ok != b.ok {
        detail.push(format!(
            "exit: `{}` ok={}, `{}` ok={}\n  reference: {}\n  form: {}",
            ref_args.join(" "),
            a.ok,
            args.join(" "),
            b.ok,
            a.lines.join(" / "),
            b.lines.join(" / ")
        ));
    } else if f.writes {
        let (sa, sb) = (state(r), state(p));
        if sa.files != sb.files {
            detail.push(format!(
                "the trees differ in {:?}",
                sa.changed(&sb).into_iter().take(5).collect::<Vec<_>>()
            ));
        }
    } else {
        let undo = |o: &Obs| Obs {
            ok: o.ok,
            lines: o
                .lines
                .iter()
                .map(|l| form_undo(l, f.law, f.spelled))
                .collect(),
        };
        if let Some(d) = undo(&a).differs(&undo(&b)) {
            detail.push(d);
        }
    }
    if detail.is_empty() {
        return vec![];
    }
    vec![fail(
        "MR2",
        f.row,
        f.address,
        f.name,
        args,
        detail.join("\n"),
        vec![
            format!(
                "# reference: {}",
                sx_line(Path::new(""), &ref_ctx, ref_args)
            ),
            format!("# form: {}", sx_line(cwd, &ctx, args)),
        ],
    )]
}

/// MR2 on rows (a) and (b) of the run: one law named by another spelling gives one result.
fn form(s: &Scene, at: usize, verb: &str) -> Option<Vec<Failure>> {
    let f = &FORMS[at];
    let law = form_law(s.world, verb)?;
    let (cwd, pre, spelled) = (f.spell)(&law)?;
    let on = s.facts.on_default;
    let ref_args = form_args(verb, &[], &law.addr(), on);
    let args = form_args(verb, &pre, &spelled, on);
    let (r, p) = (s.copy(), s.copy());
    if f.anchor {
        for repo in [&r, &p] {
            write_alias(repo, &law)?;
            // `log` reads the head `HEAD` holds, and the worktree is hidden to it (j38jtk0t2.c).
            if verb == "log" {
                repo.git(&[
                    "commit",
                    "-q",
                    "--no-verify",
                    "-m",
                    "alias",
                    "--",
                    &law.note,
                ]);
            }
        }
    }
    let run = FormRun {
        row: f.row,
        address: f.address,
        name: f.name,
        law: &law,
        spelled: &spelled,
        writes: matches!(verb, "accept" | "compress"),
    };
    Some(form_judge(run, (&r, &ref_args), (&p, &cwd, &args)))
}

/// MR2 on row (a) of the run: `svc:x` from a root that is no project names the law `x` names under
/// `-C svc`, the world built again with its one project nested under a root it then unblocks.
fn bare(s: &Scene, verb: &str) -> Option<Vec<Failure>> {
    if s.world.spec.layout != crate::spec::Layout::Single {
        return None;
    }
    let other = build_in(&s.world.spec, Some("svc"));
    let law = form_law(&other, verb)?;
    let tpl = Template::snapshot(&other.repo);
    let (r, p) = (Repo::from(&tpl), Repo::from(&tpl));
    let text = other.read("AGENTS.md");
    let (from, to) = (
        text.find("<silcrow")?,
        text.find("</silcrow>")? + "</silcrow>".len(),
    );
    let unblocked = format!("{}{}", &text[..from], &text[to..]);
    r.write("AGENTS.md", &unblocked);
    p.write("AGENTS.md", &unblocked);
    let on = Facts::of(&other).on_default;
    let pre = ["-C".to_string(), "svc".into()];
    let ref_args = form_args(verb, &pre, &law.id, on);
    let spelled = law.addr();
    let args = form_args(verb, &[], &spelled, on);
    let run = FormRun {
        row: 23,
        address: "d0ta3jafx.a",
        name: "the qualified id from a root that is no project",
        law: &law,
        spelled: &spelled,
        writes: matches!(verb, "accept" | "compress"),
    };
    Some(form_judge(run, (&r, &ref_args), (&p, Path::new(""), &args)))
}

fn sx(r: &Repo, args: &[String]) -> Out {
    r.run(
        Path::new(""),
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
        &[],
        &[],
    )
}

/// MR3 (a) and (b): a batch, its permutation, a duplicate and the sequential runs.
fn batch(s: &Scene, verb: &'static str) -> Option<Vec<Failure>> {
    let laws = s.world.laws();
    let pool: Vec<&Law> = laws
        .iter()
        .filter(|l| {
            if verb == "compress" {
                l.struck
            } else {
                !l.draft
            }
        })
        .collect();
    if pool.len() < 2 {
        return None;
    }
    // Struck and drifted laws first, the ones a batch acts on.
    let drifted = crate::build::drifted(&s.world.repo);
    let mut pool = pool;
    pool.sort_by_key(|l| (!l.struck, !drifted.iter().any(|d| d.contains(&l.id))));
    let (x, y) = (pool[0], pool[1]);
    let flags: Vec<&str> = if verb == "compress" && s.facts.on_default {
        vec!["--write", "--on-default-branch"]
    } else {
        vec!["--write"]
    };
    let runs = [
        ("A B", address_run(verb, &[x, y], &flags)),
        ("B A", address_run(verb, &[y, x], &flags)),
        ("A A B", address_run(verb, &[x, x, y], &flags)),
    ];
    let before = state(&s.world.repo);
    let mut results = Vec::new();
    for (name, args) in &runs {
        let r = s.copy();
        let o = sx(&r, args);
        results.push((*name, args.clone(), o, state(&r)));
    }
    let seq = s.copy();
    let one_a = sx(&seq, &address_run(verb, &[x], &flags));
    let one_b = sx(&seq, &address_run(verb, &[y], &flags));
    let seq_state = state(&seq);
    let relation = if verb == "accept" {
        "MR3 (a)"
    } else {
        "MR3 (b)"
    };
    let mut detail = Vec::new();
    let (_, ref_args, ref_out, ref_state) = &results[0];
    // § d0ta3jafx.c@nt464
    for (name, args, o, st) in &results[1..] {
        if o.ok != ref_out.ok || st.files != ref_state.files {
            detail.push(format!(
                "`{}` (ok={}) and `{}` (ok={}) leave different trees: {:?}",
                ref_args.join(" "),
                ref_out.ok,
                args.join(" "),
                o.ok,
                ref_state
                    .changed(st)
                    .into_iter()
                    .take(4)
                    .collect::<Vec<_>>()
            ));
            let _ = name;
        }
    }
    let dry = s.copy();
    let shown: Vec<(String, Obs)> = runs
        .iter()
        .map(|(_, args)| {
            let a: Vec<&str> = args
                .iter()
                .map(String::as_str)
                .filter(|x| *x != "--write")
                .collect();
            (a.join(" "), observe(&dry, &Ctx::default(), &a))
        })
        .collect();
    for (args, o) in &shown[1..] {
        if let Some(d) = shown[0].1.differs(o) {
            detail.push(format!(
                "the dry runs `{}` and `{args}` print differently:\n{d}",
                shown[0].0
            ));
        }
    }
    // § end d0ta3jafx.c
    if verb == "accept" && ref_out.ok && ref_out.text.contains("REMINT") {
        detail.push(format!(
            "`{}` reminted a law among several addresses, which xnsbksxv6.k accepts alone",
            ref_args.join(" ")
        ));
    }
    // § d0ta3jafx.d@bj723
    let reminted = |o: &Out| o.text.contains("MINT");
    if ref_out.ok
        && one_a.ok
        && one_b.ok
        && !reminted(ref_out)
        && !reminted(&one_a)
        && ref_state.files != seq_state.files
    {
        detail.push(format!(
            "`{}` and the two runs one address each leave different trees: {:?}",
            ref_args.join(" "),
            ref_state
                .changed(&seq_state)
                .into_iter()
                .take(4)
                .collect::<Vec<_>>()
        ));
    }
    if !ref_out.ok && ref_state.files != before.files {
        detail.push(format!(
            "`{}` failed and still wrote {:?}",
            ref_args.join(" "),
            before
                .changed(ref_state)
                .into_iter()
                .take(4)
                .collect::<Vec<_>>()
        ));
    }
    // § end d0ta3jafx.d
    let row = if detail.iter().any(|d| d.contains("one address each")) {
        26
    } else {
        25
    };
    let address = if row == 26 {
        "d0ta3jafx.d"
    } else {
        "d0ta3jafx.c"
    };
    Some(if detail.is_empty() {
        vec![]
    } else {
        vec![fail(
            relation,
            row,
            address,
            verb,
            ref_args,
            detail.join("\n"),
            vec![],
        )]
    })
}

fn squash_args(s: &Scene, on_default: bool) -> Vec<Vec<String>> {
    let projects = s.world.projects();
    projects
        .into_iter()
        .map(|p| {
            let mut a = vec!["-C".to_string(), p, "squash".into(), "--write".into()];
            if on_default {
                a.push("--on-default-branch".into());
            }
            a
        })
        .collect()
}

/// MR3 (c): a second `squash` leaves the tree of the first.
fn squash_twice(s: &Scene) -> Option<Vec<Failure>> {
    let r = s.copy();
    let runs = squash_args(s, s.facts.on_default);
    for a in &runs {
        sx(&r, a);
    }
    let first = state(&r);
    for a in &runs {
        sx(&r, a);
    }
    let second = state(&r);
    let changed = first.changed(&second);
    Some(if changed.is_empty() {
        vec![]
    } else {
        vec![fail(
            "MR3 (c)",
            25,
            "d0ta3jafx.c",
            "squash twice",
            &runs[0],
            format!("the second squash changed {changed:?}"),
            vec![],
        )]
    })
}

/// MR3 (c): `squash` before the merge and after it leave one tree.
fn squash_around_merge(s: &Scene) -> Option<Vec<Failure>> {
    let b = s.world.spec.branch.as_ref()?;
    if b.landing != crate::spec::Landing::None
        || s.facts.branch.as_deref() != Some("work")
        || s.facts.pending
    {
        return None;
    }
    let d = s.facts.default.clone();
    let before = s.copy();
    for a in squash_args(s, false) {
        sx(&before, &a);
    }
    git(&before, &["add", "-A"]);
    git(
        &before,
        &[
            "commit",
            "-q",
            "--no-verify",
            "--allow-empty",
            "-m",
            "squashed",
        ],
    );
    git(&before, &["checkout", "-q", &d]);
    if !git(&before, &["merge", "-q", "--no-ff", "-m", "merge", "work"]) {
        return None;
    }
    let after = s.copy();
    git(&after, &["checkout", "-q", &d]);
    if !git(&after, &["merge", "-q", "--no-ff", "-m", "merge", "work"]) {
        return None;
    }
    for a in squash_args(s, true) {
        sx(&after, &a);
    }
    let (x, y) = (state(&before), state(&after));
    let diff: Vec<String> = x
        .changed(&y)
        .into_iter()
        .filter(|f| !f.starts_with(".git") && !f.starts_with('<'))
        .collect();
    Some(if diff.is_empty() {
        vec![]
    } else {
        let detail = diff
            .iter()
            .take(3)
            .map(|f| {
                format!(
                    "{f}:\n--- squash, then merge\n{}\n--- merge, then squash\n{}",
                    String::from_utf8_lossy(x.files.get(f).map_or(&[][..], |v| v)),
                    String::from_utf8_lossy(y.files.get(f).map_or(&[][..], |v| v))
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        vec![fail(
            "MR3 (c)",
            25,
            "d0ta3jafx.c",
            "squash before the merge against after it",
            &["squash".to_string(), "--write".to_string()],
            detail,
            vec![
                "# path 1: silcrow squash --write; git commit -am squashed; git checkout <default>; git merge --no-ff work".into(),
                "# path 2: git checkout <default>; git merge --no-ff work; silcrow squash --write --on-default-branch".into(),
            ],
        )]
    })
}

/// MR3 (d): `fix; commit` and `commit; fix` give each pin one state.
fn fix_commit(s: &Scene) -> Option<Vec<Failure>> {
    if !s.facts.pending {
        return None;
    }
    let fix = vec!["fix".to_string(), "--all".into(), "--write".into()];
    let a = s.copy();
    let fa = sx(&a, &fix);
    git(&a, &["add", "-A"]);
    git(
        &a,
        &["commit", "-q", "--no-verify", "--allow-empty", "-m", "c"],
    );
    let b = s.copy();
    git(&b, &["add", "-A"]);
    git(
        &b,
        &["commit", "-q", "--no-verify", "--allow-empty", "-m", "c"],
    );
    let fb = sx(&b, &fix);
    let (x, y) = (state(&a), state(&b));
    let diff: Vec<String> = x
        .changed(&y)
        .into_iter()
        .filter(|f| !f.starts_with(".git") && !f.starts_with('<'))
        .collect();
    Some(if diff.is_empty() && fa.ok == fb.ok {
        vec![]
    } else {
        vec![fail(
            "MR3 (d)",
            25,
            "d0ta3jafx.c",
            "fix then commit against commit then fix",
            &fix,
            format!(
                "fix then commit ok={}, commit then fix ok={}; files differ: {diff:?}\n{}",
                fa.ok,
                fb.ok,
                diff.iter()
                    .take(2)
                    .map(|f| format!(
                        "{f}:\n--- fix; commit\n{}\n--- commit; fix\n{}",
                        String::from_utf8_lossy(x.files.get(f).map_or(&[][..], |v| v)),
                        String::from_utf8_lossy(y.files.get(f).map_or(&[][..], |v| v))
                    ))
                    .collect::<Vec<_>>()
                    .join("\n")
            ),
            vec![],
        )]
    })
}

fn writer_args(s: &Scene, writer: &str) -> Option<Vec<String>> {
    let laws = s.world.laws();
    let on = s.facts.on_default;
    let mut a: Vec<String> = match writer {
        "fix" => vec!["fix".into(), "--all".into()],
        "accept-drifted" => vec!["accept".into(), "--drifted".into(), "--all".into()],
        "accept" => {
            let l = laws
                .iter()
                .find(|l| l.struck)
                .or_else(|| laws.iter().find(|l| !l.draft))?;
            address_run("accept", &[l], &[])
        }
        "accept-across" => {
            let mut pool: Vec<&Law> = laws.iter().filter(|l| !l.draft).collect();
            pool.sort_by_key(|l| !l.struck);
            let first = *pool.first()?;
            let second = *pool.iter().find(|l| l.project != first.project)?;
            address_run("accept", &[first, second], &[])
        }
        "squash" => vec!["squash".into()],
        "compress" => {
            let l = laws.iter().find(|l| l.struck)?;
            address_run("compress", &[l], &[])
        }
        "eject" => vec!["eject".into(), "--all".into()],
        _ => vec!["install".into()],
    };
    if on && matches!(writer, "squash" | "compress") {
        a.push("--on-default-branch".into());
    }
    Some(a)
}

/// The paths a dry run shows, from its `--- a/` and `+++ b/` lines.
fn shown(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter_map(|l| {
            l.strip_prefix("+++ b/")
                .or_else(|| l.strip_prefix("--- a/"))
        })
        .map(str::to_string)
        .collect()
}

/// The new side of each hunk a dry run prints, by the path it shows.
fn hunks(text: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    let mut path = String::new();
    let mut cur: Option<Vec<String>> = None;
    for l in text.lines() {
        if let Some(p) = l.strip_prefix("+++ b/") {
            path = p.to_string();
            continue;
        }
        if l.starts_with("--- ") || l.starts_with("+++ ") {
            continue;
        }
        if l.starts_with("@@") {
            if let Some(h) = cur.take() {
                out.push((path.clone(), h));
            }
            cur = Some(Vec::new());
            continue;
        }
        if let Some(h) = cur.as_mut() {
            if let Some(rest) = l.strip_prefix('+').or_else(|| l.strip_prefix(' ')) {
                h.push(rest.to_string());
            } else if l.starts_with('-') {
            } else {
                out.push((path.clone(), cur.take().unwrap()));
            }
        }
    }
    if let Some(h) = cur {
        out.push((path, h));
    }
    out
}

/// MR4: the dry run is the write, shown.
pub fn dry_write(s: &Scene, writer: &'static str) -> Option<Vec<Failure>> {
    // § d0ta3jafx.e@rb7nx
    let args = writer_args(s, writer)?;
    let d = s.copy();
    let s0 = state(&d);
    let mut dry_args = args.clone();
    dry_args.push("--dry-run".into());
    let dry = sx(&d, &dry_args);
    let s1 = state(&d);
    let w = s.copy();
    let mut write_args = args.clone();
    write_args.push("--write".into());
    let wrote = sx(&w, &write_args);
    let s2 = state(&w);
    let mut detail = Vec::new();
    let left = s0.changed(&s1);
    if !left.is_empty() {
        detail.push(format!("the dry run changed {left:?}"));
    }
    if dry.ok != wrote.ok {
        detail.push(format!(
            "exit: dry run ok={}, write ok={}",
            dry.ok, wrote.ok
        ));
    }
    let (da, wa) = (actions(&dry.text), actions(&wrote.text));
    if da != wa {
        detail.push(format!(
            "steps differ:\n  dry run: {da:?}\n  write:   {wa:?}"
        ));
    }
    for l in dry.text.lines().filter(|l| l.starts_with("  ")) {
        let body = l.trim();
        let body = body
            .strip_prefix('[')
            .and_then(|r| r.split_once("] "))
            .map_or(body, |(_, r)| r);
        let word = body.split(' ').next().unwrap_or("");
        let is_step = |w: &str| w.len() > 2 && w.chars().all(|c| c.is_ascii_uppercase());
        // HASH is a warning both runs print alike, not a step.
        if is_step(word) && word != "HASH" {
            detail.push(format!("a dry-run step without `would`: {l}"));
        }
    }
    for l in wrote
        .text
        .lines()
        .filter(|l| l.trim_start().starts_with("would ") || l.contains("] would "))
    {
        detail.push(format!("a write step with `would`: {l}"));
    }
    if dry.ok {
        let changed: BTreeSet<String> = s0
            .changed(&s2)
            .into_iter()
            .filter(|f| {
                (!f.starts_with(".git") || f.starts_with(".git/hooks/")) && !f.starts_with('<')
            })
            .collect();
        // A dry run spells each path from the root of the project it writes, and prints the
        // hunks of several projects with no project prefix: a shown path stands for that path
        // under the root of a project of the tree, never for any file it is a suffix of.
        let roots: BTreeSet<String> = s0
            .files
            .keys()
            .chain(s2.files.keys())
            .filter_map(|k| k.strip_suffix("AGENTS.md"))
            .filter(|d| d.is_empty() || d.ends_with('/'))
            .map(str::to_string)
            .collect();
        let at = |sh: &str| -> Vec<String> { roots.iter().map(|r| format!("{r}{sh}")).collect() };
        let shown = shown(&dry.text);
        let unmatched_changed: Vec<&String> = changed
            .iter()
            .filter(|c| !shown.iter().any(|sh| at(sh).contains(c)))
            .collect();
        let unmatched_shown: Vec<&String> = shown
            .iter()
            .filter(|sh| !at(sh).iter().any(|p| changed.contains(p)))
            .collect();
        if !unmatched_changed.is_empty() || !unmatched_shown.is_empty() {
            detail.push(format!(
                "files the write changed but the dry run does not show: {unmatched_changed:?}; shown but unchanged: {unmatched_shown:?}"
            ));
        }
        for (path, new) in hunks(&dry.text) {
            let fulls: Vec<String> = at(&path)
                .iter()
                .filter_map(|p| s2.files.get(p))
                .map(|v| String::from_utf8_lossy(v).into_owned())
                .collect();
            if fulls.is_empty() {
                continue;
            }
            let found = new.is_empty()
                || fulls.iter().any(|full| {
                    let lines: Vec<&str> = full.lines().collect();
                    lines
                        .windows(new.len())
                        .any(|w| w.iter().zip(&new).all(|(a, b)| a == b))
                });
            if !found {
                detail.push(format!(
                    "a hunk of {path} is not what the write left: {new:?}"
                ));
            }
        }
    }
    // § end d0ta3jafx.e
    Some(if detail.is_empty() {
        vec![]
    } else {
        vec![fail(
            "MR4",
            27,
            "d0ta3jafx.e",
            writer,
            &args,
            detail.join("\n"),
            vec![
                format!(
                    "# dry run: {}",
                    sx_line(Path::new(""), &Ctx::default(), &dry_args)
                ),
                format!(
                    "# write: {}",
                    sx_line(Path::new(""), &Ctx::default(), &write_args)
                ),
            ],
        )]
    })
}

static LINE_NO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r":\d+(:\d+)?").unwrap());

fn errors(r: &Repo, args: &[&str]) -> (bool, BTreeSet<String>) {
    let o = observe(r, &Ctx::default(), args);
    let errs = o
        .lines
        .iter()
        .filter(|l| l.starts_with("finding error|"))
        .map(|l| LINE_NO.replace_all(l, "").into_owned())
        .collect();
    (o.ok, errs)
}

/// MR5 (a): `squash` at the point, then a comparing `check` at the same point, finds nothing
/// the squash made.
fn squash_compare(s: &Scene) -> Option<Vec<Failure>> {
    let fork = s.facts.fork.clone()?;
    let r = s.copy();
    let check = ["check", "--all", "--json", "--base", fork.as_str()];
    let (_, before) = errors(&r, &check);
    let runs = squash_args(s, s.facts.on_default);
    let mut outs = Vec::new();
    for a in &runs {
        outs.push(sx(&r, a));
    }
    if !outs.iter().any(|o| o.ok && o.text.contains("ERASE")) {
        return Some(vec![]);
    }
    let (_, after) = errors(&r, &check);
    let new: Vec<&String> = after.difference(&before).collect();
    Some(if new.is_empty() {
        vec![]
    } else {
        vec![fail(
            "MR5 (a)",
            2,
            "g4vqb5q5m.b",
            "squash, then the comparing check at its point",
            &runs[0],
            format!("errors squash made: {new:?}"),
            vec![format!("silcrow check --all --base {fork}")],
        )]
    })
}

/// MR5 (c): every writer of a digest refuses a block that records no scheme, as `check` does.
fn schemeless(s: &Scene) -> Option<Vec<Failure>> {
    let r = s.copy();
    for p in s.world.projects() {
        let dir = if p == "." {
            r.root().to_path_buf()
        } else {
            r.path(&p)
        };
        common::unrecord_scheme(&dir);
    }
    let laws = s.world.laws();
    let mut runs: Vec<Vec<String>> = vec![
        vec!["check".into(), "--all".into()],
        vec!["fix".into(), "--all".into(), "--write".into()],
        vec![
            "accept".into(),
            "--drifted".into(),
            "--all".into(),
            "--write".into(),
        ],
    ];
    if let Some(l) = laws.iter().find(|l| !l.draft) {
        runs.push(address_run("accept", &[l], &["--write"]));
    }
    if let Some(l) = laws.iter().find(|l| l.struck) {
        let mut a = address_run("compress", &[l], &["--write"]);
        if s.facts.on_default {
            a.push("--on-default-branch".into());
        }
        runs.push(a);
    }
    let before = state(&r);
    let mut detail = Vec::new();
    for a in &runs {
        let o = sx(&r, a);
        if o.ok || !o.text.contains("--remint") {
            detail.push(format!(
                "`{}` ok={} without naming `fix --remint`: {}",
                a.join(" "),
                o.ok,
                o.text
                    .lines()
                    .filter(|l| !l.starts_with("silcrow: "))
                    .take(2)
                    .collect::<Vec<_>>()
                    .join(" / ")
            ));
        }
    }
    let wrote = before.changed(&state(&r));
    if !wrote.is_empty() {
        detail.push(format!("the refusals wrote {wrote:?}"));
    }
    Some(if detail.is_empty() {
        vec![]
    } else {
        vec![fail(
            "MR5 (c)",
            2,
            "g4vqb5q5m.b",
            "a block that records no scheme",
            &runs[1],
            detail.join("\n"),
            vec![],
        )]
    })
}

/// MR5 (d): an address `diff --law` takes, `log` takes.
fn addr_agree(s: &Scene) -> Option<Vec<Failure>> {
    let laws = s.world.laws();
    let law = laws
        .iter()
        .filter(|l| !l.draft)
        .max_by_key(|l| l.project != ".")?;
    let r = s.copy();
    let mut detail = Vec::new();
    for (pre, addr) in [
        (vec![], law.addr()),
        (vec!["-C".to_string(), law.project.clone()], law.id.clone()),
    ] {
        let mut d = pre.clone();
        d.extend(["diff".into(), "--law".into(), addr.clone()]);
        let mut l = pre.clone();
        l.extend(["log".into(), addr.clone()]);
        let (od, ol) = (sx(&r, &d), sx(&r, &l));
        let unknown = |o: &Out| {
            !o.ok && {
                let t = o.text.to_lowercase();
                t.contains("no law")
                    || t.contains("unknown")
                    || t.contains("not a law")
                    || t.contains("names no")
            }
        };
        if unknown(&od) != unknown(&ol) {
            detail.push(format!(
                "`{}` resolves={} but `{}` resolves={}: {} / {}",
                d.join(" "),
                !unknown(&od),
                l.join(" "),
                !unknown(&ol),
                od.text.lines().last().unwrap_or(""),
                ol.text.lines().last().unwrap_or("")
            ));
        }
    }
    Some(if detail.is_empty() {
        vec![]
    } else {
        vec![fail(
            "MR5 (d)",
            23,
            "d0ta3jafx.a",
            "diff --law against log",
            &["log".to_string()],
            detail.join("\n"),
            vec![],
        )]
    })
}

/// MR5 (e): after `fix --write`, `fix` announces nothing and `check` names no repair by `fix`.
fn fix_idem(s: &Scene) -> Option<Vec<Failure>> {
    let r = s.copy();
    let fix = vec!["fix".to_string(), "--all".into(), "--write".into()];
    if !sx(&r, &fix).ok {
        return Some(vec![]);
    }
    let again = sx(&r, &["fix".to_string(), "--all".into(), "--dry-run".into()]);
    let mut detail = Vec::new();
    let steps: Vec<String> = actions(&again.text)
        .into_iter()
        .filter(|a| !a.starts_with("HASH ") && !a.contains("] HASH "))
        .collect();
    if !steps.is_empty() {
        detail.push(format!("a second fix still plans {steps:?}"));
    }
    let o = observe(&r, &Ctx::default(), &["check", "--all", "--json"]);
    for l in o
        .lines
        .iter()
        .filter(|l| l.contains("`silcrow fix`") || l.contains("`silcrow fix --all`"))
    {
        detail.push(format!("check still names fix: {l}"));
    }
    Some(if detail.is_empty() {
        vec![]
    } else {
        vec![fail(
            "MR5 (e)",
            2,
            "g4vqb5q5m.b",
            "fix --write twice",
            &fix,
            detail.join("\n"),
            vec![],
        )]
    })
}

/// MR6 on `pre-push`: a push to the default branch passes exactly when `check --all` passes on a
/// clean clone of the commit it pushes, a code file moved under a tracked build directory first,
/// which the walk skips outside git alone.
pub fn push(s: &Scene) -> Option<Vec<Failure>> {
    // § d0ta3jafx.ga@p7yyp
    let a = s.copy();
    let (rel, _) = a.tree().into_iter().find(|(rel, text)| {
        !rel.contains("docs/") && !rel.ends_with(".md") && text.contains("§ ")
    })?;
    let moved = format!("target/{}", rel.replace('/', "-"));
    git(&a, &["add", "-A"]);
    std::fs::create_dir_all(a.path("target")).ok()?;
    git(&a, &["mv", &rel, &moved]).then_some(())?;
    git(&a, &["commit", "-q", "--no-verify", "-m", "moved"]).then_some(())?;
    let b = Repo::empty();
    let url = format!("file://{}", a.root().display());
    b.git_with(Path::new(""), &["clone", "-q", &url, "."], false)
        .ok
        .then_some(())?;
    let check = b.run(Path::new(""), &["check", "--all"], &[], &[]);
    // A graph broken before the move fails both runs alike and tells no reader from another.
    check.ok.then_some(())?;
    let remote = Repo::empty();
    git(&remote, &["init", "-q", "--bare"]).then_some(())?;
    git(
        &a,
        &[
            "remote",
            "add",
            "oracle",
            &remote.root().display().to_string(),
        ],
    )
    .then_some(())?;
    let target = format!("HEAD:refs/heads/{}", s.facts.default);
    let o = a.git_with(Path::new(""), &["push", "-q", "oracle", &target], true);
    // § end d0ta3jafx.ga
    Some(if o.ok == check.ok {
        vec![]
    } else {
        vec![fail(
            "MR6",
            29,
            "d0ta3jafx.g",
            "pre-push",
            &["git".to_string(), "push".into()],
            format!(
                "pre-push ok={}, check --all on a clean clone ok={}\n  hook: {}\n  check: {}",
                o.ok,
                check.ok,
                o.text.lines().take(4).collect::<Vec<_>>().join(" / "),
                check
                    .text
                    .lines()
                    .rev()
                    .take(2)
                    .collect::<Vec<_>>()
                    .join(" / ")
            ),
            vec![],
        )]
    })
}

/// Whether a text names a path outside the workspace or the hook's temporary index.
pub fn leaks_temp_path(text: &str) -> Option<String> {
    // § d0ta3jafx.h@j6a2p
    text.lines()
        .find(|l| {
            l.contains("silcrow-index")
                || l.contains("/var/folders/")
                || l.contains("/private/var/")
                || l.contains("/tmp/")
        })
        .map(str::to_string)
}

/// MR6: `pre-commit` passes exactly when the branch is unshared or `check --all` passes on a
/// clean checkout of the commit it would record, and records that tree.
pub fn hook(s: &Scene) -> Option<Vec<Failure>> {
    // § d0ta3jafx.ga@wkggz
    let f = &s.facts;
    let shared = f.on_default
        || f.branch.is_none()
        || f.branch.as_ref().is_some_and(|b| {
            let refs = s
                .world
                .q(&["for-each-ref", "--format=%(refname)", "refs/remotes"])
                .text;
            refs.lines().any(|r| r.ends_with(&format!("/{b}")))
        });
    let a = s.copy();
    git(&a, &["add", "-A"]);
    if a.git_with(Path::new(""), &["diff", "--cached", "--quiet"], false)
        .ok
    {
        // Nothing staged: change one note so the hook has a commit to judge.
        a.append("docs/decisions/n.md", "\nA line of context.\n");
        git(&a, &["add", "-A"]);
    }
    let staged = Template::snapshot(&a);
    let before = state(&a);
    let o = a.git_with(Path::new(""), &["commit", "-q", "-m", "hooked"], true);
    let b = Repo::from(&staged);
    git(&b, &["commit", "-q", "--no-verify", "-m", "hooked"]);
    git(&b, &["checkout", "-q", "--", "."]);
    git(&b, &["clean", "-q", "-fd"]);
    b.run(Path::new(""), &["fix", "--all", "--write"], &[], &[]);
    let check = b.run(Path::new(""), &["check", "--all"], &[], &[]);
    let mut detail = Vec::new();
    let expect = !shared || check.ok;
    if o.ok != expect {
        detail.push(format!(
            "pre-commit ok={} on a {} branch, check --all on the clean checkout ok={}\n  hook: {}\n  check: {}",
            o.ok,
            if shared { "shared" } else { "unshared" },
            check.ok,
            o.text.lines().take(4).collect::<Vec<_>>().join(" / "),
            check.text.lines().rev().take(2).collect::<Vec<_>>().join(" / ")
        ));
    }
    if !o.ok {
        let after = state(&a);
        let changed: Vec<String> = before
            .changed(&after)
            .into_iter()
            .filter(|f| !f.starts_with(".git/"))
            .collect();
        if !changed.is_empty() {
            detail.push(format!("the refused commit left {changed:?} changed"));
        }
    } else if shared {
        let tree = |r: &Repo| {
            r.git_with(Path::new(""), &["ls-tree", "-r", "HEAD"], false)
                .text
        };
        git(&b, &["add", "-A"]);
        git(
            &b,
            &[
                "commit",
                "-q",
                "--no-verify",
                "--allow-empty",
                "-m",
                "fixed",
            ],
        );
        let (ta, tb) = (tree(&a), tree(&b));
        if ta != tb {
            let la: BTreeSet<&str> = ta.lines().collect();
            let lb: BTreeSet<&str> = tb.lines().collect();
            detail.push(format!(
                "the recorded tree is not the fixed checkout: only hooked {:?}, only fixed {:?}",
                la.difference(&lb).take(3).collect::<Vec<_>>(),
                lb.difference(&la).take(3).collect::<Vec<_>>()
            ));
        }
    }
    let text = obs::normalise_text(
        &o.text,
        &[a.root().to_path_buf(), a.home().to_path_buf()],
        &[],
    );
    if let Some(l) = leaks_temp_path(&text) {
        detail.push(format!("the hook names a path outside the tree: {l}"));
    }
    // § end d0ta3jafx.ga
    Some(if detail.is_empty() {
        vec![]
    } else {
        let row = if detail.iter().all(|d| d.contains("outside the tree")) {
            30
        } else {
            29
        };
        vec![fail(
            "MR6",
            row,
            if row == 30 { "d0ta3jafx.h" } else { "d0ta3jafx.g" },
            if shared { "shared branch" } else { "unshared branch" },
            &["git".to_string(), "commit".into()],
            detail.join("\n"),
            vec![
                "git add -A && command git -c commit.gpgsign=false commit -q -m hooked  # with silcrow on PATH".into(),
            ],
        )]
    })
}

/// An environment: the repo a verb runs in, the variables it runs with, and the arguments that
/// replace the verb's own.
pub struct EnvRun {
    pub repo: Repo,
    pub env: Vec<(String, String)>,
    pub only: Option<&'static [&'static str]>,
    pub base: Option<String>,
    /// Whether the row's failing classes hold this run.
    pub fails: bool,
    /// The same tree with its whole history, for rows (y) and (z) of the run: a plain `check`
    /// passes or fails there as here unless the tree holds what only history judges.
    pub full: Option<Repo>,
}

pub type EnvMake = fn(&Facts, Repo) -> Option<EnvRun>;

fn plain(repo: Repo) -> Option<EnvRun> {
    Some(EnvRun {
        repo,
        env: vec![],
        only: None,
        base: None,
        fails: true,
        full: None,
    })
}

/// Row (g) as f46qcnawn reads it: on the default branch the point is `HEAD` itself, so no verb
/// reads the default branch's tip there.
fn off_default(f: &Facts, run: Option<EnvRun>) -> Option<EnvRun> {
    run.map(|e| EnvRun {
        fails: !f.on_default,
        ..e
    })
}

pub fn env_default_absent(f: &Facts, r: Repo) -> Option<EnvRun> {
    let run = git(&r, &["branch", "-q", "-m", &f.default, "oracle-gone"]).then(|| plain(r))?;
    off_default(f, run)
}

pub fn env_diverged(f: &Facts, r: Repo) -> Option<EnvRun> {
    let parent = format!("{}^", f.default);
    let o = r.git_with(
        Path::new(""),
        &[
            "commit-tree",
            &format!("{}^{{tree}}", f.default),
            "-p",
            &parent,
            "-m",
            "diverged",
        ],
        false,
    );
    if !o.ok {
        return None;
    }
    let hash = o.text.trim().to_string();
    git(
        &r,
        &[
            "update-ref",
            &format!("refs/remotes/origin/{}", f.default),
            &hash,
        ],
    )
    .then(|| off_default(f, plain(r)))?
}

pub fn env_one_commit(f: &Facts, r: Repo) -> Option<EnvRun> {
    if !f.on_default || f.pending || f.branch.is_none() {
        return None;
    }
    let root = r
        .git_with(
            Path::new(""),
            &["rev-list", "--max-parents=0", "HEAD"],
            false,
        )
        .text;
    let root = root.lines().next()?.to_string();
    let ok = git(&r, &["reset", "-q", "--soft", &root])
        && git(
            &r,
            &[
                "commit",
                "-q",
                "--no-verify",
                "--amend",
                "--allow-empty",
                "-m",
                "one",
            ],
        );
    ok.then(|| plain(r))?
}

pub fn env_no_git(_: &Facts, r: Repo) -> Option<EnvRun> {
    let full = Repo::from(&Template::snapshot(&r));
    std::fs::remove_dir_all(r.path(".git")).ok()?;
    Some(EnvRun {
        full: Some(full),
        ..plain(r)?
    })
}

pub fn env_unborn(f: &Facts, r: Repo) -> Option<EnvRun> {
    std::fs::remove_dir_all(r.path(".git")).ok()?;
    git(&r, &["init", "-q", "-b", &f.default, "--template="]).then(|| plain(r))?
}

pub fn env_shallow(_: &Facts, r: Repo) -> Option<EnvRun> {
    let url = format!("file://{}", r.root().display());
    let clone = |depth: &[&str]| {
        let c = Repo::empty();
        let args = [&["clone", "-q"], depth, &[url.as_str(), "."]].concat();
        c.git_with(Path::new(""), &args, false).ok.then_some(c)
    };
    let (c, full) = (clone(&["--depth", "1"])?, clone(&[])?);
    Some(EnvRun {
        full: Some(full),
        ..plain(c)?
    })
}

pub fn env_conflict(_: &Facts, r: Repo) -> Option<EnvRun> {
    r.write("conflict.txt", "base\n");
    let ok = git(&r, &["add", "conflict.txt"])
        && git(&r, &["commit", "-q", "--no-verify", "-m", "c0"])
        && git(&r, &["branch", "oracle-c"])
        && {
            r.write("conflict.txt", "ours\n");
            git(&r, &["commit", "-q", "--no-verify", "-am", "c1"])
        }
        && git(&r, &["checkout", "-q", "oracle-c"])
        && {
            r.write("conflict.txt", "theirs\n");
            git(&r, &["commit", "-q", "--no-verify", "-am", "c2"])
        }
        && git(&r, &["checkout", "-q", "-"]);
    if !ok {
        return None;
    }
    git(&r, &["merge", "-q", "oracle-c"]);
    plain(r)
}

/// A conflict block whose two sides differ only in one marker's digest, staged, which `fix`
/// resolves.
pub fn env_digest_conflict(_: &Facts, r: Repo) -> Option<EnvRun> {
    let digest = Regex::new(r"^(\s*(?://|#) § ([0-9a-z]{9}(?:\.[a-z]+)?)@)[0-9a-z]{5}$").unwrap();
    // A pin that already drifted is written bare by the resolution and then fails `fix` as a
    // drifted bare marker, as fcknw57x1.c and z0xqn70bp ask: no world without the conflict
    // compares to that.
    let checked = sx(&r, &["check".to_string()]).text;
    let held = |l: &str| {
        digest
            .captures(l)
            .is_some_and(|c| !checked.contains(&format!("§ {} changed since its pin", &c[2])))
    };
    let (rel, text) = r
        .tree()
        .into_iter()
        .filter(|(rel, _)| !rel.contains("docs/"))
        .find(|(_, text)| text.lines().any(held))?;
    let line = text.lines().find(|l| held(l))?;
    let other = digest.replace(line, "${1}zzzzz").into_owned();
    let block = format!("<<<<<<< HEAD\n{line}\n=======\n{other}\n>>>>>>> other");
    r.write(&rel, &text.replacen(line, &block, 1));
    git(&r, &["add", &rel]).then(|| plain(r))?
}

pub fn env_bad_project(_: &Facts, r: Repo) -> Option<EnvRun> {
    r.write("bad dir/AGENTS.md", "<silcrow>\n</silcrow>\n");
    plain(r)
}

pub fn env_non_utf8_content(_: &Facts, r: Repo) -> Option<EnvRun> {
    std::fs::create_dir_all(r.path("src")).ok()?;
    std::fs::write(
        r.path("src/latin.rs"),
        b"// caf\xe9 \xa7 note\npub fn latin() {}\n",
    )
    .ok()?;
    plain(r)
}

pub fn env_missing_base(_: &Facts, r: Repo) -> Option<EnvRun> {
    Some(EnvRun {
        repo: r,
        env: vec![],
        only: Some(&["check", "check-all", "diff", "diff-range"]),
        base: Some("oracle-nosuch".into()),
        fails: true,
        full: None,
    })
}

pub fn env_ci_missing_target(_: &Facts, r: Repo) -> Option<EnvRun> {
    Some(EnvRun {
        repo: r,
        env: vec![
            ("CI".into(), "true".into()),
            ("GITHUB_BASE_REF".into(), "oracle-nosuch".into()),
        ],
        only: Some(&["check", "check-all"]),
        base: None,
        fails: true,
        full: None,
    })
}

pub fn env_malformed_attr(_: &Facts, r: Repo) -> Option<EnvRun> {
    let text = r.try_read("AGENTS.md")?;
    r.write(
        "AGENTS.md",
        &text.replacen("<silcrow", "<silcrow bogus=\"1\"", 1),
    );
    plain(r)
}

static RAW: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"fatal:|panicked at|\(os error \d+\)|usage: git|RUST_BACKTRACE|error: unexpected argument|thread 'main'").unwrap()
});

fn env_verb_args(verb: &str, f: &Facts, base: Option<&str>) -> Option<Vec<String>> {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let on: &[&str] = if f.on_default {
        &["--on-default-branch"]
    } else {
        &[]
    };
    Some(match verb {
        "check" => match base {
            Some(b) => s(&["check", "--base", b]),
            None => s(&["check"]),
        },
        "check-all" => match base {
            Some(b) => s(&["check", "--all", "--json", "--base", b]),
            None => s(&["check", "--all", "--json"]),
        },
        "fix" => s(&["fix", "--all", "--write"]),
        "accept-drifted" => s(&["accept", "--drifted", "--all", "--write"]),
        "squash" => [s(&["squash", "--write"]), s(on)].concat(),
        "compress" => [s(&["compress", f.logged.as_deref()?, "--write"]), s(on)].concat(),
        "diff" => match base {
            Some(b) => s(&["diff", b]),
            None => s(&["diff"]),
        },
        "diff-range" => s(&[
            "diff",
            &format!("{}..HEAD", base.or(f.start.as_deref())?),
            "--all",
        ]),
        "log" => s(&["log", f.logged.as_deref()?]),
        "stats" => s(&["stats"]),
        "history" => s(&["stats", "--history"]),
        "list" => s(&["list"]),
        "list-id" => s(&["list", f.logged.as_deref()?]),
        "install" => s(&["install", "--write"]),
        _ => s(&["eject", "--all", "--write"]),
    })
}

static HEAD_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^\*\*§.*<a id="([0-9a-z]{9})">"#).unwrap());
static LETTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^- \(([a-z])\)").unwrap());
static MENTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"~~§ (?:[^ :~]+:)?([0-9a-z]{9})(?:\.([a-z]+))?~~").unwrap());

/// Whether the notes of `repo` hold a letter gap, or a struck mention of an id or a letter they
/// lack, which f46qcnawn.h judges from history alone.
fn history_judges(repo: &Repo) -> bool {
    let mut letters: BTreeMap<String, BTreeSet<char>> = BTreeMap::new();
    let mut mentions = Vec::new();
    for (rel, text) in repo.tree() {
        if !rel.contains("docs/") || !rel.ends_with(".md") {
            continue;
        }
        let mut law = None;
        for line in text.lines() {
            if let Some(c) = HEAD_ID.captures(line) {
                law = Some(c[1].to_string());
                letters.entry(c[1].to_string()).or_default();
            } else if let (Some(c), Some(id)) = (LETTER.captures(line), &law) {
                letters
                    .entry(id.clone())
                    .or_default()
                    .insert(c[1].chars().next().unwrap());
            }
            for m in MENTION.captures_iter(line) {
                mentions.push((m[1].to_string(), m.get(2).map(|l| l.as_str().to_string())));
            }
        }
    }
    let gap = letters.values().any(|held| {
        held.iter()
            .last()
            .is_some_and(|&max| ('a'..max).any(|l| !held.contains(&l)))
    });
    gap || mentions
        .iter()
        .any(|(id, letter)| match (letters.get(id), letter) {
            (None, _) => true,
            (Some(held), Some(l)) => l.len() != 1 || !held.contains(&l.chars().next().unwrap()),
            (Some(_), None) => false,
        })
}

/// The classes an `ENV_VERBS` run reads, as the model of context lists the verbs of each.
fn env_classes(verb: &str, base: bool) -> &'static [Class] {
    match verb {
        "check" | "check-all" if base => &[Class::Tree, Class::Point],
        // `accept` reads the point only to remint or to keep an alias, which a re-pin needs not.
        "squash" | "compress" | "diff" => &[Class::Tree, Class::Point],
        "diff-range" | "log" | "history" => &[Class::Revs],
        "list-id" => &[Class::Tree, Class::Revs],
        _ => &[Class::Tree],
    }
}

/// MR7: a verb in an environment edge works, or fails with one named error and writes nothing,
/// and fails when it reads a class the row fails.
fn env(s: &Scene, at: usize, verb: &str) -> Option<Vec<Failure>> {
    let e = &ENVS[at];
    let run = (e.make)(&s.facts, s.copy())?;
    if run.only.is_some_and(|o| !o.contains(&verb)) {
        return None;
    }
    let args = env_verb_args(verb, &s.facts, run.base.as_deref())?;
    let before = state(&run.repo);
    let o = run.repo.run(
        Path::new(""),
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
        &run.env,
        &[],
    );
    let after = state(&run.repo);
    let mut detail = Vec::new();
    // § d0ta3jafx.e@3jct0
    if args.iter().any(|a| a == "--write") {
        let shown = (e.make)(&s.facts, s.copy())?;
        let dry_args: Vec<&str> = args
            .iter()
            .map(|a| {
                if a == "--write" {
                    "--dry-run"
                } else {
                    a.as_str()
                }
            })
            .collect();
        let before = state(&shown.repo);
        let d = shown.repo.run(Path::new(""), &dry_args, &shown.env, &[]);
        let steps = |r: &Repo, text: &str| {
            let roots = [r.root().to_path_buf(), r.home().to_path_buf()];
            actions(&obs::normalise_text(text, &roots, &[]))
        };
        let (ds, ws) = (steps(&shown.repo, &d.text), steps(&run.repo, &o.text));
        if d.ok != o.ok {
            detail.push(format!("dry run ok={}, write ok={}", d.ok, o.ok));
        } else if ds != ws {
            detail.push(format!(
                "steps differ:\n  dry run: {ds:?}\n  write:   {ws:?}"
            ));
        }
        let left = before.changed(&state(&shown.repo));
        if !left.is_empty() {
            detail.push(format!("the dry run changed {left:?}"));
        }
    }
    // § end d0ta3jafx.e
    let reads = env_classes(verb, run.base.is_some());
    if o.ok && run.fails {
        if let Some(c) = reads.iter().find(|c| e.fails.contains(c)) {
            detail.push(format!("passed, while the row fails {c:?}"));
        }
    }
    // § d0ta3jafx.z@jkg6n
    if let (Some(full), true) = (&run.full, matches!(verb, "check" | "check-all")) {
        let whole = full.run(
            Path::new(""),
            &args.iter().map(String::as_str).collect::<Vec<_>>(),
            &run.env,
            &[],
        );
        if history_judges(&run.repo) {
            if o.ok {
                detail.push(
                    "passed, while the tree holds a letter gap or a struck mention only history judges"
                        .into(),
                );
            }
        } else if o.ok != whole.ok {
            detail.push(format!(
                "ok={} here and ok={} with the whole history, while the tree holds nothing only history judges",
                o.ok, whole.ok
            ));
        }
    }
    // § end d0ta3jafx.z
    if let Some(m) = RAW.find(&o.text) {
        let line = o
            .text
            .lines()
            .find(|l| l.contains(m.as_str()))
            .unwrap_or("");
        detail.push(format!("raw error text, ok={}: {line}", o.ok));
    }
    if !o.ok {
        if o.text.trim().is_empty() {
            detail.push("failed with no message".into());
        }
        let changed: Vec<String> = before
            .changed(&after)
            .into_iter()
            .filter(|f| !f.starts_with(".git/") || f.starts_with(".git/hooks"))
            .collect();
        if !changed.is_empty() {
            detail.push(format!("failed and wrote {changed:?}"));
        }
    }
    let leak = obs::normalise_text(
        &o.text,
        &[run.repo.root().to_path_buf(), run.repo.home().to_path_buf()],
        &[],
    );
    if let Some(l) = leaks_temp_path(&leak) {
        detail.push(format!("names a path outside the tree: {l}"));
    }
    Some(if detail.is_empty() {
        vec![]
    } else {
        vec![fail(
            "MR7",
            e.row,
            e.address,
            e.name,
            &args,
            format!(
                "{}\n  output: {}",
                detail.join("\n"),
                o.text
                    .lines()
                    .filter(|l| !l.starts_with("silcrow: "))
                    .take(3)
                    .collect::<Vec<_>>()
                    .join(" / ")
            ),
            vec![
                format!("# environment: {}", e.name),
                sx_line(
                    Path::new(""),
                    &Ctx {
                        env: run.env.clone(),
                        ..Ctx::default()
                    },
                    &args,
                ),
            ],
        )]
    })
}

static COMMAND: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"`silcrow ([^`]+)`").unwrap());

/// MR8: every command a finding names removes the finding, or fails naming why, and no finding
/// comes back.
fn repair(s: &Scene) -> Option<Vec<Failure>> {
    let r = s.copy();
    let findings = |r: &Repo| -> BTreeMap<String, String> {
        let o = observe(r, &Ctx::default(), &["check", "--all", "--json"]);
        o.lines
            .iter()
            .filter(|l| l.starts_with("finding error|") || l.starts_with("finding warning|"))
            .map(|l| {
                let text = l.rsplit('|').next().unwrap_or("").to_string();
                (LINE_NO.replace_all(&text, "").into_owned(), text)
            })
            .collect()
    };
    let writers = ["fix", "accept", "squash", "compress", "install"];
    let mut detail = Vec::new();
    let mut repaired: BTreeSet<String> = BTreeSet::new();
    let mut ran = 0;
    for round in 0..3 {
        let now = findings(&r);
        for k in now.keys() {
            if repaired.contains(k) {
                detail.push(format!(
                    "round {round}: a finding came back after its repair: {k}"
                ));
            }
        }
        let mut commands: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (k, text) in &now {
            if let Some(c) = COMMAND.captures(text) {
                let cmd = c[1].to_string();
                if cmd.contains('<') || cmd.contains('…') {
                    continue;
                }
                commands.entry(cmd).or_default().push(k.clone());
            }
        }
        if commands.is_empty() {
            break;
        }
        // Advice that reads runs before advice that writes, so each reads the tree its finding
        // named: an `accept` that remints makes the `diff --law` of the old id name nothing.
        let mut commands: Vec<(String, Vec<String>)> = commands.into_iter().collect();
        commands.sort_by_key(|(cmd, _)| writers.contains(&verb_of(cmd).as_str()));
        for (cmd, keys) in commands {
            let mut args: Vec<String> = cmd.split_whitespace().map(str::to_string).collect();
            let verb = verb_of(&cmd);
            let writes = writers.contains(&verb.as_str());
            if writes && !args.iter().any(|a| a == "--write" || a == "--dry-run") {
                args.push("--write".into());
            }
            ran += 1;
            let o = sx(&r, &args);
            if let Some(m) = RAW.find(&o.text) {
                detail.push(format!(
                    "`silcrow {cmd}` prints raw error text: {}",
                    m.as_str()
                ));
            }
            // § d0ta3jafx.a@9kqf2
            let unknown = [
                "no declared law carries",
                "names no law",
                "is in no Silcrow project",
            ];
            if !o.ok && unknown.iter().any(|u| o.text.contains(u)) {
                detail.push(format!(
                    "the advice `silcrow {cmd}` names nothing from where the run started: {}",
                    o.text.lines().find(|l| l.contains("Error")).unwrap_or("")
                ));
            }
            // § end d0ta3jafx.a
            if !writes {
                if !o.ok && (o.text.contains("Usage:") || o.text.contains("unexpected argument")) {
                    detail.push(format!(
                        "the advice `silcrow {cmd}` does not run: {}",
                        o.text.lines().next().unwrap_or("")
                    ));
                }
                continue;
            }
            if !o.ok {
                continue;
            }
            let after = findings(&r);
            for k in keys {
                if after.contains_key(&k) {
                    detail.push(format!("`silcrow {cmd}` succeeded and left: {k}"));
                }
                repaired.insert(k);
            }
        }
    }
    let _ = ran;
    Some(if detail.is_empty() {
        vec![]
    } else {
        detail.sort();
        detail.dedup();
        vec![fail(
            "MR8",
            0,
            "z0xqn70bp",
            "repair closure",
            &["check".to_string(), "--all".into()],
            detail.join("\n"),
            vec![],
        )]
    })
}

/// I1 and I2, seen while the world was built.
pub fn invariants(w: &World) -> Vec<Failure> {
    w.inv
        .iter()
        .map(|(inv, args, detail)| {
            let (relation, laws): (&'static str, &'static [&'static str]) = if inv == "I1" {
                ("I1", &["t01d8tt8q", "t01d8tt8q.k", "t01d8tt8q.e"])
            } else {
                ("I2", &["sh08cg85f.o", "m2gcm2ckr.c", "sh08cg85f.j"])
            };
            Failure {
                relation,
                row: 0,
                address: if inv == "I1" {
                    "t01d8tt8q"
                } else {
                    "sh08cg85f"
                },
                value: verb_of(args),
                probe: args.clone(),
                laws,
                category: if inv == "I1" {
                    "D, erased history"
                } else {
                    "B, published base"
                },
                detail: detail.clone(),
                repro: vec![],
            }
        })
        .collect()
}
