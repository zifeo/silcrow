//! Writes a `WorldSpec` out as a git repository through the binary, records every command as a
//! shell line for replay, and checks I1 and I2 around every verb it runs.
use std::collections::BTreeSet;
use std::path::Path;

use regex::Regex;
use std::sync::LazyLock;

use crate::repo::{Out, Repo};
use crate::spec::{Head, Landing, Layout, Step, WorldSpec};

pub const NOUNS: [&str; 32] = [
    "gateway",
    "worker",
    "scheduler",
    "cache",
    "router",
    "ledger",
    "mailer",
    "indexer",
    "uploader",
    "parser",
    "biller",
    "exporter",
    "importer",
    "resolver",
    "tracker",
    "notifier",
    "archiver",
    "renderer",
    "validator",
    "balancer",
    "collector",
    "dispatcher",
    "monitor",
    "signer",
    "encoder",
    "decoder",
    "crawler",
    "planner",
    "reporter",
    "syncer",
    "watcher",
    "builder",
];
const THINGS: [&str; 8] = [
    "request", "record", "file", "job", "message", "entry", "event", "batch",
];

pub fn sentence(n: usize) -> String {
    format!(
        "The {} accepts each {} it receives.",
        NOUNS[n % 32],
        THINGS[n / 32 % 8]
    )
}

fn twin(s: &str) -> String {
    s.replacen(" each ", " every ", 1)
}

/// A law as the worktree writes it.
#[derive(Debug, Clone)]
pub struct Law {
    /// `.` or the nested project's path.
    pub project: String,
    pub note: String,
    pub id: String,
    pub sentence: String,
    pub struck: bool,
    pub draft: bool,
    pub clauses: Vec<Clause>,
}

#[derive(Debug, Clone)]
pub struct Clause {
    pub letter: String,
    pub struck: bool,
    pub text: String,
}

impl Law {
    /// The address from the root.
    pub fn addr(&self) -> String {
        qualify(&self.project, &self.id)
    }
}

pub fn qualify(project: &str, local: &str) -> String {
    if project == "." {
        local.to_string()
    } else {
        format!("{project}:{local}")
    }
}

static HEAD_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^\*\*§(\??)!? (?:<a id="[0-9a-z]{9}"></a> )*<a id="([0-9a-z]{9})">([0-9a-z]{9})</a> (.*)\*\*$"#)
        .unwrap()
});
static CLAUSE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^- \(([a-z]+)\)\?? (.*)$").unwrap());

pub struct World {
    pub repo: Repo,
    pub spec: WorldSpec,
    pub default: &'static str,
    pub log: Vec<String>,
    /// Failures of I1 and I2 seen while building: `(invariant, step, detail)`.
    pub inv: Vec<(String, String, String)>,
    /// The verbs the build ran, by their arguments, and what they printed.
    pub verbs: Vec<(Vec<String>, Out)>,
    /// The directory of the one project when the world is nested under a root project of no
    /// law, row (s) of the model of context.
    pub base: Option<&'static str>,
    counter: usize,
}

impl World {
    pub fn root(&self) -> &Path {
        self.repo.root()
    }

    pub fn shq(s: &str) -> String {
        format!("'{}'", s.replace('\'', "'\\''"))
    }

    pub fn write(&mut self, rel: &str, text: &str) {
        self.log.push(format!(
            "mkdir -p \"$(dirname {0})\" && printf '%s' {1} > {0}",
            World::shq(rel),
            World::shq(text)
        ));
        self.repo.write(rel, text);
    }

    pub fn read(&self, rel: &str) -> String {
        self.repo.try_read(rel).unwrap_or_default()
    }

    pub fn git(&mut self, args: &[&str]) -> Out {
        self.log.push(format!(
            "git {}",
            args.iter()
                .map(|a| World::shq(a))
                .collect::<Vec<_>>()
                .join(" ")
        ));
        self.repo.git_with(Path::new(""), args, false)
    }

    pub fn git_ok(&mut self, args: &[&str]) -> String {
        let o = self.git(args);
        assert!(o.ok, "git {args:?}: {}", o.text);
        o.text
    }

    /// `silcrow` from the root.
    pub fn sx(&mut self, args: &[&str]) -> Out {
        self.log.push(format!(
            "silcrow {}",
            args.iter()
                .map(|a| World::shq(a))
                .collect::<Vec<_>>()
                .join(" ")
        ));
        let t = std::time::Instant::now();
        let o = self.repo.run(Path::new(""), args, &[], &[]);
        if std::env::var_os("SILCROW_ORACLE_TRACE").is_some() {
            eprintln!(
                "  build: silcrow {args:?} {:.2}s",
                t.elapsed().as_secs_f64()
            );
        }
        o
    }

    pub fn commit(&mut self, msg: &str) {
        self.git_ok(&["add", "-A"]);
        self.git_ok(&["commit", "-q", "--no-verify", "--allow-empty", "-m", msg]);
    }

    /// The projects of the worktree, `.` first.
    pub fn projects(&self) -> Vec<String> {
        if let Some(base) = self.base {
            return vec![base.to_string()];
        }
        let mut out = vec![".".to_string()];
        for sub in ["svc", "lib/core", "lib/svc", "core"] {
            if self.root().join(sub).join("AGENTS.md").is_file() {
                out.push(sub.to_string());
            }
        }
        out
    }

    pub fn nested(&self) -> Option<String> {
        self.projects().into_iter().nth(1)
    }

    pub fn note_of(project: &str) -> String {
        if project == "." {
            "docs/decisions/n.md".to_string()
        } else {
            format!("{project}/docs/decisions/n.md")
        }
    }

    pub fn in_project(project: &str, rel: &str) -> String {
        if project == "." {
            rel.to_string()
        } else {
            format!("{project}/{rel}")
        }
    }

    /// The laws the worktree's notes write, in note order.
    pub fn laws(&self) -> Vec<Law> {
        let mut out = Vec::new();
        for project in self.projects() {
            let note = World::note_of(&project);
            let text = self.read(&note);
            for line in text.lines() {
                if let Some(c) = HEAD_RE.captures(line) {
                    if c[2] != c[3] {
                        continue;
                    }
                    let sentence = c[4].to_string();
                    out.push(Law {
                        project: project.clone(),
                        note: note.clone(),
                        id: c[2].to_string(),
                        struck: sentence.starts_with("~~"),
                        sentence: sentence.trim_matches('~').to_string(),
                        draft: &c[1] == "?",
                        clauses: Vec::new(),
                    });
                } else if line.starts_with("**§") {
                    // A head the oracle does not read, such as an adoption.
                } else if let (Some(c), Some(law)) = (CLAUSE_RE.captures(line), out.last_mut()) {
                    if law.note == note {
                        law.clauses.push(Clause {
                            letter: c[1].to_string(),
                            struck: c[2].starts_with("~~"),
                            text: c[2].trim_matches('~').to_string(),
                        });
                    }
                }
            }
        }
        out
    }

    fn pick<'a>(laws: &'a [Law], k: u8, keep: impl Fn(&Law) -> bool) -> Option<&'a Law> {
        let pool: Vec<&Law> = laws.iter().filter(|l| keep(l)).collect();
        (!pool.is_empty()).then(|| pool[k as usize % pool.len()])
    }

    /// The code file whose marker names `id` unqualified, in the law's project.
    pub fn code_of(&self, law: &Law) -> Option<String> {
        let dir = World::in_project(&law.project, "src");
        let mut names: Vec<_> = std::fs::read_dir(self.root().join(&dir))
            .ok()?
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
            .into_iter()
            .map(|n| format!("{dir}/{n}"))
            .find(|rel| self.read(rel).contains(&format!("§ {}", law.id)))
    }

    /// Git that reads, unlogged, since the replay script needs only what writes.
    pub fn q(&self, args: &[&str]) -> Out {
        self.repo.git_with(Path::new(""), args, false)
    }

    pub fn on_default(&self) -> bool {
        let head = self.q(&["rev-parse", "HEAD"]).text;
        let tip = self.q(&["rev-parse", self.default]).text;
        let sym = self.q(&["symbolic-ref", "-q", "--short", "HEAD"]);
        (sym.ok && sym.text.trim() == self.default) || (!sym.ok && head == tip)
    }

    fn apply(&mut self, step: &Step) {
        let laws = self.laws();
        match step {
            Step::Declare {
                project,
                clauses,
                draft,
            } => {
                let projects = self.projects();
                let p = projects[*project as usize % projects.len()].clone();
                let n = self.counter;
                self.counter += 1;
                let note = World::note_of(&p);
                let mut text = self.read(&note);
                if text.is_empty() {
                    text = "# N\n".to_string();
                }
                let q = if *draft { "?" } else { "" };
                text.push_str(&format!("\n**§{q} +l{n} {}**\n", sentence(n)));
                let mut code = String::new();
                if !draft {
                    code.push_str(&format!("// § +l{n}\npub fn f{n}() {{}}\n"));
                }
                for j in 0..*clauses as usize {
                    let letter = (b'a' + j as u8) as char;
                    let c = self.counter;
                    self.counter += 1;
                    text.push_str(&format!("\n- (+) The {} logs step {c}.\n", NOUNS[n % 32]));
                    if !draft {
                        code.push_str(&format!(
                            "\n// § +l{n}.{letter}\npub fn f{n}_{letter}() {{}}\n"
                        ));
                    }
                }
                self.write(&note, &text);
                if !draft {
                    self.write(&World::in_project(&p, &format!("src/l{n}.rs")), &code);
                }
            }
            Step::AddClause { law } => {
                let Some(l) = World::pick(&laws, *law, |l| !l.struck && !l.draft).cloned() else {
                    return;
                };
                let Some(code) = self.code_of(&l) else { return };
                let c = self.counter;
                self.counter += 1;
                let line = format!("- (+) The clause logs step {c}.");
                let text = insert_after_law(&self.read(&l.note), &l.id, &line);
                self.write(&l.note, &text);
                self.sx(&["fix", "--all", "--write"]);
                let letter = self
                    .laws()
                    .into_iter()
                    .find(|x| x.id == l.id)
                    .and_then(|x| {
                        x.clauses
                            .iter()
                            .find(|k| k.text.ends_with(&format!("step {c}.")))
                            .map(|k| k.letter.clone())
                    });
                if let Some(letter) = letter {
                    let body = self.read(&code);
                    self.write(
                        &code,
                        &format!("{body}\n// § {}.{letter}\npub fn g{c}() {{}}\n", l.id),
                    );
                }
            }
            Step::StrikeLaw { law } => {
                if let Some(l) = World::pick(&laws, *law, |l| !l.struck) {
                    let (note, s) = (l.note.clone(), l.sentence.clone());
                    let text = self.read(&note).replacen(
                        &format!("</a> {s}**"),
                        &format!("</a> ~~{s}~~**"),
                        1,
                    );
                    self.write(&note, &text);
                }
            }
            Step::StrikeClause { law, clause } => {
                if let Some(l) = World::pick(&laws, *law, |l| {
                    !l.struck
                        && l.clauses
                            .iter()
                            .any(|c| !c.struck && c.text != "**Retired.**")
                }) {
                    let live: Vec<&Clause> = l
                        .clauses
                        .iter()
                        .filter(|c| !c.struck && c.text != "**Retired.**")
                        .collect();
                    let c = live[*clause as usize % live.len()];
                    let text = self.read(&l.note).replacen(
                        &format!(") {}\n", c.text),
                        &format!(") ~~{}~~\n", c.text),
                        1,
                    );
                    let note = l.note.clone();
                    self.write(&note, &text);
                }
            }
            Step::Unstrike { law } => {
                if let Some(l) = World::pick(&laws, *law, |l| l.struck) {
                    let (note, s) = (l.note.clone(), l.sentence.clone());
                    let text = self.read(&note).replacen(
                        &format!("</a> ~~{s}~~**"),
                        &format!("</a> {s}**"),
                        1,
                    );
                    self.write(&note, &text);
                }
            }
            Step::Reword { law } => {
                if let Some(l) =
                    World::pick(&laws, *law, |l| !l.struck && l.sentence.contains(" each "))
                {
                    let (note, s) = (l.note.clone(), l.sentence.clone());
                    let text = self.read(&note).replacen(
                        &format!("</a> {s}**"),
                        &format!("</a> {}**", twin(&s)),
                        1,
                    );
                    self.write(&note, &text);
                }
            }
            Step::EditMarked { law } => {
                if let Some(l) = World::pick(&laws, *law, |l| !l.draft) {
                    if let Some(code) = self.code_of(l) {
                        let body = self.read(&code);
                        let edited = match body.find("{}") {
                            Some(at) => {
                                format!("{}{{ let _ = 1; }}{}", &body[..at], &body[at + 2..])
                            }
                            None => body.replacen("let _ = ", "let _ = 1 + ", 1),
                        };
                        self.write(&code, &edited);
                    }
                }
            }
            Step::Mention {
                project,
                law,
                struck,
            } => {
                if let Some(l) = World::pick(&laws, *law, |_| true).cloned() {
                    let projects = self.projects();
                    let p = projects[*project as usize % projects.len()].clone();
                    let addr = if p == l.project {
                        l.id.clone()
                    } else {
                        qualify(&l.project, &l.id)
                    };
                    let guide = World::in_project(&p, "docs/guide.md");
                    let mut text = self.read(&guide);
                    if text.is_empty() {
                        text = "# Guide\n".to_string();
                    }
                    let mention = if *struck {
                        format!("~~§ {addr}~~")
                    } else {
                        format!("§ {addr}")
                    };
                    text.push_str(&format!("\nRead {mention}.\n"));
                    self.write(&guide, &text);
                }
            }
            Step::QualifiedMark { law } => {
                let projects = self.projects();
                if projects.len() < 2 {
                    return;
                }
                if let Some(l) = World::pick(&laws, *law, |l| !l.struck && !l.draft) {
                    let other = projects.iter().find(|p| **p != l.project).unwrap().clone();
                    let n = self.counter;
                    self.counter += 1;
                    let addr = qualify(&l.project, &l.id);
                    self.write(
                        &World::in_project(&other, &format!("src/q{n}.rs")),
                        &format!("// § {addr}\npub fn q{n}() {{}}\n"),
                    );
                }
            }
            Step::MoveNested => {
                if let Some(sub) = self.nested() {
                    let to = if sub == "svc" { "lib/svc" } else { "svc" };
                    if let Some(parent) =
                        Path::new(to).parent().filter(|p| !p.as_os_str().is_empty())
                    {
                        std::fs::create_dir_all(self.root().join(parent)).unwrap();
                        self.log.push(format!(
                            "mkdir -p {}",
                            World::shq(&parent.to_string_lossy())
                        ));
                    }
                    self.git_ok(&["add", "-A"]);
                    self.git_ok(&["mv", &sub, to]);
                }
            }
            verb => self.verb(verb, &laws),
        }
    }

    fn verb(&mut self, step: &Step, laws: &[Law]) {
        let on_default = self.on_default();
        let mut runs: Vec<Vec<String>> = Vec::new();
        match step {
            Step::Accept { laws: picks } => {
                if laws.is_empty() {
                    return;
                }
                let picked: Vec<&Law> = picks
                    .iter()
                    .map(|k| &laws[*k as usize % laws.len()])
                    .collect();
                runs.push(address_run("accept", &picked, &["--write"]));
            }
            Step::AcceptDrifted => {
                runs.push(vec![
                    "accept".into(),
                    "--drifted".into(),
                    "--all".into(),
                    "--write".into(),
                ]);
            }
            Step::Squash => {
                for p in self.projects() {
                    let mut args = vec!["-C".to_string(), p, "squash".into(), "--write".into()];
                    if on_default {
                        args.push("--on-default-branch".into());
                    }
                    runs.push(args);
                }
            }
            Step::Compress { law } => {
                let Some(l) = World::pick(laws, *law, |l| l.struck) else {
                    return;
                };
                let flags: &[&str] = if on_default {
                    &["--write", "--on-default-branch"]
                } else {
                    &["--write"]
                };
                runs.push(address_run("compress", &[l], flags));
            }
            _ => unreachable!(),
        }
        for args in runs {
            let t = std::time::Instant::now();
            let before = self.invariant_state();
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let out = self.sx(&refs);
            let after = self.invariant_state();
            self.check_invariants(&args, &before, &after);
            if std::env::var_os("SILCROW_ORACLE_TRACE").is_some() {
                eprintln!(
                    "  build: verb with invariants {:.2}s",
                    t.elapsed().as_secs_f64()
                );
            }
            self.verbs.push((args, out));
        }
    }

    /// The comparison point a verb of this checkout reads: `HEAD` on the default branch, and
    /// elsewhere the fork point.
    pub fn point(&self) -> Option<String> {
        if self.on_default() {
            return Some(self.q(&["rev-parse", "HEAD"]).text.trim().to_string());
        }
        let d = self.default;
        let o = self.q(&["merge-base", "HEAD", d]);
        o.ok.then(|| o.text.trim().to_string())
    }

    /// What I1 and I2 compare across one verb: the drifted addresses `check` names and the struck
    /// texts the point holds that the worktree writes.
    fn invariant_state(&mut self) -> (BTreeSet<String>, BTreeSet<String>, String) {
        let drifted = drifted(&self.repo);
        let mut struck = BTreeSet::new();
        if let Some(point) = self.point() {
            let files = self.q(&["ls-tree", "-r", "--name-only", &point]).text;
            let mut now = String::new();
            for p in self.projects() {
                now.push_str(&self.read(&World::note_of(&p)));
            }
            for f in files.lines().filter(|f| f.ends_with("docs/decisions/n.md")) {
                let text = self.q(&["show", &format!("{point}:{f}")]).text;
                for s in struck_runs(&text) {
                    if now.contains(&s) {
                        struck.insert(s);
                    }
                }
            }
        }
        let code = markers(&self.repo);
        (drifted, struck, code)
    }

    fn check_invariants(
        &mut self,
        args: &[String],
        before: &(BTreeSet<String>, BTreeSet<String>, String),
        after: &(BTreeSet<String>, BTreeSet<String>, String),
    ) {
        let verb = args
            .iter()
            .find(|a| !a.starts_with('-') && !self.projects().contains(a));
        let named: BTreeSet<&str> = args.iter().map(String::as_str).collect();
        let is_accept = verb.is_some_and(|v| v == "accept");
        for d in &before.0 {
            let local = d.rsplit(':').next().unwrap_or(d);
            let law = local.split('.').next().unwrap_or(local);
            let accepted = is_accept
                && (named.contains("--drifted")
                    || named.iter().any(|a| {
                        let a = a.rsplit(':').next().unwrap_or(a);
                        a == local || a == law
                    }));
            let marker_left = after.2.contains(&format!("§ {local}@"))
                || after.2.contains(&format!("§ {local}\n"));
            if !accepted && marker_left && !after.0.contains(d) {
                self.inv.push((
                    "I1".into(),
                    args.join(" "),
                    format!("the drifted pin {d} is no longer drifted"),
                ));
            }
        }
        // `squash` erases a struck law the default branch never held active (m2gcm2ckr.c), and
        // the point alone cannot tell that history.
        if verb.is_some_and(|v| v != "compress" && v != "squash") {
            for s in &before.1 {
                if !after.1.contains(s) {
                    let mut now = String::new();
                    for p in self.projects() {
                        now.push_str(&self.read(&World::note_of(&p)));
                    }
                    if !now.contains(s.as_str()) {
                        self.inv.push((
                            "I2".into(),
                            args.join(" "),
                            format!("the published struck text {s} is gone"),
                        ));
                    }
                }
            }
        }
    }
}

/// The arguments of `verb` on `laws`: from their project with local ids when they share one, as
/// a person in that project types them, and from the root with qualified addresses otherwise.
pub fn address_run(verb: &str, laws: &[&Law], flags: &[&str]) -> Vec<String> {
    let one = laws.iter().all(|l| l.project == laws[0].project);
    let mut args = if one {
        vec!["-C".to_string(), laws[0].project.clone(), verb.to_string()]
    } else {
        vec![verb.to_string()]
    };
    for l in laws {
        args.push(if one { l.id.clone() } else { l.addr() });
    }
    args.extend(flags.iter().map(|f| f.to_string()));
    args
}

/// Every struck run `~~...~~` of a note, the tildes kept.
pub fn struck_runs(text: &str) -> Vec<String> {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"~~[^~\n]+~~").unwrap());
    RE.find_iter(text).map(|m| m.as_str().to_string()).collect()
}

/// The addresses of the pins `check --all` names drifted, read from its JSON `address` and
/// `cause`.
pub fn drifted(repo: &Repo) -> BTreeSet<String> {
    let o = repo.run(Path::new(""), &["check", "--all", "--json"], &[], &[]);
    let Ok(json) = serde_json::from_str::<serde_json::Value>(o.text.lines().last().unwrap_or(""))
    else {
        return BTreeSet::new();
    };
    json["findings"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|f| {
                    f["cause"].is_string()
                        || f["text"].as_str().is_some_and(|t| t.contains("drifted"))
                })
                .filter_map(|f| f["address"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// The text of every code file, so a marker that left the tree is told from one re-pinned.
fn markers(repo: &Repo) -> String {
    let mut out = String::new();
    for (rel, text) in repo.tree() {
        if rel.ends_with(".rs") {
            out.push_str(&text);
            out.push('\n');
        }
    }
    out
}

fn insert_after_law(note: &str, id: &str, line: &str) -> String {
    let lines: Vec<&str> = note.lines().collect();
    let Some(at) = lines
        .iter()
        .position(|l| l.contains(&format!("id=\"{id}\">")))
    else {
        return note.to_string();
    };
    let end = lines[at + 1..]
        .iter()
        .position(|l| l.starts_with("**§"))
        .map_or(lines.len(), |p| at + 1 + p);
    let mut out: Vec<String> = lines[..end].iter().map(|s| s.to_string()).collect();
    while out.last().is_some_and(|l| l.is_empty()) {
        out.pop();
    }
    out.push(String::new());
    out.push(line.to_string());
    out.push(String::new());
    out.extend(lines[end..].iter().map(|s| s.to_string()));
    format!("{}\n", out.join("\n"))
}

/// Builds the world `spec` describes.
pub fn build(spec: &WorldSpec) -> World {
    build_in(spec, None)
}

/// Builds the world `spec` describes, its one project at `base` under a root project when given.
pub fn build_in(spec: &WorldSpec, base: Option<&'static str>) -> World {
    let default = if spec.trunk { "trunk" } else { "main" };
    let mut w = World {
        repo: Repo::empty(),
        spec: spec.clone(),
        default,
        log: Vec::new(),
        inv: Vec::new(),
        verbs: Vec::new(),
        base,
        counter: 0,
    };
    w.git_ok(&["init", "-q", "-b", default, "--template="]);
    let attr = if spec.trunk {
        " default-branch=\"trunk\""
    } else {
        ""
    };
    w.write(
        "AGENTS.md",
        &format!("<silcrow docs=\"docs/*.md\"{attr}>\n</silcrow>\n"),
    );
    let sub = match (base, spec.layout) {
        (Some(b), _) => Some(b),
        (None, Layout::Nested(sub)) => Some(sub),
        (None, Layout::Single) => None,
    };
    if let Some(sub) = sub {
        w.write(
            &format!("{sub}/AGENTS.md"),
            &format!("<silcrow docs=\"docs/*.md\"{attr}>\n</silcrow>\n"),
        );
    }
    for p in std::iter::once(".").chain(sub) {
        let o = w.sx(&["-C", p, "install", "--write"]);
        assert!(o.ok, "install in {p}: {}", o.text);
    }
    w.commit("init");
    let fork_at = spec
        .branch
        .as_ref()
        .map(|b| b.fork_at as usize % spec.main.len());
    for (i, steps) in spec.main.iter().enumerate() {
        w.commit_steps(steps, &format!("main {i}"));
        if Some(i) == fork_at {
            let b = spec.branch.as_ref().unwrap();
            w.git_ok(&["checkout", "-q", "-b", "work"]);
            for (j, steps) in b.commits.iter().enumerate() {
                w.commit_steps(steps, &format!("work {j}"));
            }
            w.git_ok(&["checkout", "-q", default]);
        }
    }
    if let Some(b) = &spec.branch {
        match b.landing {
            Landing::None => {}
            Landing::Merge => {
                if !w.git(&["merge", "-q", "--no-ff", "-m", "merge", "work"]).ok {
                    w.git_ok(&["merge", "--abort"]);
                }
            }
            Landing::SquashMerge => {
                if w.git(&["merge", "-q", "--squash", "work"]).ok {
                    w.commit("squash merge");
                } else {
                    w.git_ok(&["reset", "-q", "--hard"]);
                }
            }
        }
    }
    let has_branch = spec.branch.is_some();
    match (spec.head, has_branch) {
        (Head::Branch, true) => {
            w.git_ok(&["checkout", "-q", "work"]);
        }
        (Head::DetachedBranch, true) => {
            w.git_ok(&["checkout", "-q", "--detach", "work"]);
        }
        (Head::DetachedDefault, _) => {
            w.git_ok(&["checkout", "-q", "--detach", default]);
        }
        _ => {}
    }
    for step in spec.pending.clone() {
        w.apply(&step);
    }
    if spec.staged && !spec.pending.is_empty() {
        w.git_ok(&["add", "-A"]);
    }
    w
}

impl World {
    fn commit_steps(&mut self, steps: &[Step], msg: &str) {
        for step in steps {
            self.apply(step);
        }
        self.sx(&["fix", "--all", "--write"]);
        self.commit(msg);
    }

    /// The world as a shell script that rebuilds it, then `extra` lines.
    pub fn to_shell(&self, extra: &[String]) -> String {
        let mut out = vec![
            "#!/bin/bash".to_string(),
            "# Rebuilds an oracle world. Set SILCROW to the binary under test.".to_string(),
            "set -u".to_string(),
            "export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null HOME=\"$(mktemp -d)\"".to_string(),
            "export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.com GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.com".to_string(),
            "export GIT_AUTHOR_DATE=2026-01-01T00:00:00Z GIT_COMMITTER_DATE=2026-01-01T00:00:00Z".to_string(),
            "unset CI GITHUB_BASE_REF".to_string(),
            "silcrow() { \"${SILCROW:-silcrow}\" \"$@\"; }".to_string(),
            "git() { command git -c core.hooksPath=/dev/null -c commit.gpgsign=false \"$@\"; }".to_string(),
            "cd \"$(mktemp -d)\" && echo \"world: $PWD\"".to_string(),
        ];
        out.extend(self.log.iter().cloned());
        out.extend(extra.iter().cloned());
        format!("{}\n", out.join("\n"))
    }
}
