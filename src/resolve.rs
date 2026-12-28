use anyhow::{bail, Context, Result};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use crate::accept::head_sentences;
use crate::conserve;
use crate::hash;
use crate::marker::{DIGEST, ID, PROJECTPATH};
use crate::parse;
use crate::walk;
use crate::workspace::{self, LawScans, ProjectRef, Workspace};
use crate::write::{self, WritePlan};

/// A qualified reference as any form writes it: a marker or an end, an adoption, or the text of
/// a cite link.
static QREF_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(§\s*(?:end\s+)?|\[(?:§\s*)?)({PROJECTPATH}):({ID})\b"
    ))
    .expect("qualified reference")
});

/// An unqualified reference in the same forms. Group 3 holds the colon of a qualified one, which
/// `QREF_RE` reads instead.
static UREF_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"(§\s*(?:end\s+)?|\[(?:§\s*)?)({ID})\b(:?)"))
        .expect("unqualified reference")
});

static QREF_ONE_RE: LazyLock<Regex> = LazyLock::new(|| on_one_line(&QREF_RE));

static UREF_ONE_RE: LazyLock<Regex> = LazyLock::new(|| on_one_line(&UREF_RE));

/// `re` as it reads a `§ one` line, where an entry also opens after `§ one` or a comma.
fn on_one_line(re: &Regex) -> Regex {
    let lead = r"§\s*(?:end\s+)?|";
    assert!(
        re.as_str().contains(lead),
        "a pointer regex opens with a marker lead"
    );
    Regex::new(
        &re.as_str()
            .replacen(lead, r"§\s*(?:end\s+|one\s+)?|,\s*|", 1),
    )
    .expect("one-line pointer regex")
}

static QCITE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"^(?:§\s*)?({PROJECTPATH}):({ID})")).expect("qualified cite text")
});

static ADOPT_LINE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^\s*\*\*§\s*{PROJECTPATH}:{ID}(?:\.[a-z]+)?\*\*\s*$"
    ))
    .expect("adoption line")
});

/// What `fix` knows of the workspace around the project it rewrites.
pub struct Around<'a> {
    pub own: &'a str,
    /// Ids and alias anchors of the laws of the current project.
    pub own_ids: BTreeSet<String>,
    /// The 0-based lines of the struck text of each note of the current project.
    struck: BTreeMap<PathBuf, BTreeSet<usize>>,
    /// Laws of every other project: project path, then id, then the note relative to that project.
    pub others: BTreeMap<String, BTreeMap<String, PathBuf>>,
}

impl<'a> Around<'a> {
    fn new(own: &'a str, scan: &parse::Scan, scans: &LawScans) -> Self {
        Self {
            own,
            own_ids: scan
                .laws
                .iter()
                .flat_map(|law| std::iter::once(&law.id).chain(&law.aliases))
                .cloned()
                .collect(),
            struck: struck_lines(&scan.laws),
            others: scans
                .scans
                .iter()
                .map(|(key, scan)| {
                    let ids = scan
                        .laws
                        .iter()
                        .map(|law| (law.id.clone(), law.loc.path.clone()))
                        .collect();
                    (key.clone(), ids)
                })
                .collect(),
        }
    }

    /// The byte ranges of `text`, the file at `rel`, where no pointer is rewritten: what quotes
    /// one, and struck text.
    fn quotes(&self, rel: &Path, text: &str) -> Vec<(usize, usize)> {
        let mut out = quotes(rel, text);
        if let Some(struck) = self.struck.get(rel) {
            for (idx, (start, line)) in lines_at(text).enumerate() {
                if struck.contains(&idx) {
                    out.push((start, start + line.len()));
                }
            }
            out.sort();
        }
        out
    }

    fn declaring(&self, id: &str) -> Vec<&str> {
        let mut projects: Vec<&str> = self
            .others
            .iter()
            .filter(|(_, ids)| ids.contains_key(id))
            .map(|(key, _)| key.as_str())
            .collect();
        if self.own_ids.contains(id) {
            projects.push(self.own);
        }
        projects.sort();
        projects
    }
}

static CITE_LINK_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"\[([^\]]*)\]\(([^)#]*)(#({ID})(?:\.([a-z]+))?(?:@{DIGEST})?)\)"
    ))
    .expect("cite link regex")
});

static BARE_ID_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"\b({ID})((?:\.[a-z]+)?)\b")).expect("bare id"));

/// Spans where an id is already a reference form: code, links, anchors, `§ id`.
/// Each is matched on its own, so overlapping spans all mask.
static NOT_BARE_RES: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"`[^`]*`",
        r"\[[^\]]*\]\([^)]*\)",
        r"<a\s[^>]*>[^<]*</a>",
        r"<[^>]+>",
        r"§\s*\S+",
    ]
    .iter()
    .map(|re| Regex::new(re).expect("not bare"))
    .collect()
});

/// The head of a law up to its carrying sentence: the sign, the id or its anchor wrap, and
/// the alias anchors after it.
static HEAD_PREFIX_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r#"^\s*\*\*§!?\??\s*(?:<a\s+id="{ID}">{ID}</a>|{ID}\b)(?:<a\s+id="{ID}"></a>)*"#
    ))
    .expect("head prefix regex")
});

static HEAD_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r#"^\s*\*\*§!?\??\s*(?:<a\s+id="({ID})">|(\+[a-z0-9-]+)|({ID})\b)"#
    ))
    .expect("law head")
});

static PROVISIONAL_CLAUSE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\s*(?:[-*+]\s+|\d+\.\s+)?)\(\+\)(\??)(\s+)").expect("provisional clause")
});

/// A row of a lettered table whose first cell opens with `(+)`.
static PROVISIONAL_ROW_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\s*\|\s*)\(\+\)(\??)(\s+)").expect("provisional row"));

static LETTERED_ROW_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*\|\s*\((?:[a-z]+|\+)\)\??(?:\s|$)").expect("lettered row"));

static LETTERED_ITEM_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*- \([a-z]+\)\??(?:\s|$)").expect("lettered item"));

static SECTION_BREAK_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^##\s+").expect("section break"));

pub struct ResolvePlan {
    pub writes: WritePlan,
    pub actions: Vec<String>,
    pub warnings: Vec<String>,
    /// The writes of a remint in each other project whose qualified pointers name a reminted id.
    pub others: Vec<(ProjectRef, WritePlan)>,
}

impl ResolvePlan {
    /// Whether it writes a decision note of `project`, whose laws the pins of any project hash.
    fn writes_notes(&self, project: &ProjectRef) -> Result<bool> {
        let paths = walk::Project::at(&project.dir)?;
        Ok(self.writes.writes.iter().any(|(rel, _)| paths.is_note(rel)))
    }
}

/// A warning of a plan as a run prints it: a rewrite is a step, which a dry run would take.
pub fn warning_line(dry_run: bool, warn: &str) -> String {
    match warn.starts_with("REWRITE ") {
        true => crate::out::step(dry_run, warn),
        false => warn.to_string(),
    }
}

pub fn plan(ws: &Workspace, project: &ProjectRef, scheme_remint: bool) -> Result<ResolvePlan> {
    if scheme_remint {
        let base = crate::base::published_if_any(ws)?;
        return plan_scheme_remint(ws, project, base.as_deref());
    }
    plan_scoped(ws, project, None)
}

/// When `staged_only` is set, provisional declarations are discovered only in those
/// decision paths, the staged files of `pre-commit`. Pointer rewrites still scan the tree.
pub fn plan_scoped(
    ws: &Workspace,
    project: &ProjectRef,
    staged_only: Option<&[PathBuf]>,
) -> Result<ResolvePlan> {
    // § fxas3vhge.c@akgyb
    let mut actions = Vec::new();
    let mut warnings = Vec::new();
    let mut name_to_id: BTreeMap<String, String> = BTreeMap::new();

    let root = project.dir.as_path();
    let scan = parse::scan_root(root)?;
    let scans = ws.law_scans(&project.key)?;
    let around = Around::new(&project.key, &scan, &scans);
    let mut id_owners: BTreeMap<String, String> = BTreeMap::new();
    for law in &scan.laws {
        if hash::is_provisional_id(&law.id) {
            continue;
        }
        if let Some(first) = id_owners.get(&law.id) {
            bail!(
                "duplicate id {}: first at {}, also at {}:{}",
                law.id,
                first,
                law.loc.path.display(),
                law.loc.line
            );
        }
        id_owners.insert(
            law.id.clone(),
            format!("{}:{}", law.loc.path.display(), law.loc.line),
        );
        if !hash::verify_id(&law.name, &law.id) {
            // § sh08cg85f.p@kp6wr
            let repair = match law.struck {
                true => "a struck law keeps the text it was minted for: restore it, and write the new wording as a successor law",
                false => "use accept",
            };
            warnings.push(format!(
                "HASH {} at {}:{} does not match its carrying sentence ({repair})",
                law.id,
                law.loc.path.display(),
                law.loc.line
            ));
        }
    }

    let aliases = alias_pointer_re(&scan)?;
    // § tavfa9ps9.f@s0s9c
    let qualified: Vec<(&String, &String, &String)> = scans
        .scans
        .iter()
        .flat_map(|(key, theirs)| theirs.laws.iter().map(move |law| (key, law)))
        .filter(|(_, law)| !hash::is_provisional_id(&law.id))
        .flat_map(|(key, law)| law.aliases.iter().map(move |alias| (key, alias, &law.id)))
        .collect();
    // § end tavfa9ps9.f
    let one_line = aliases.as_ref().map(|(re, _)| on_one_line(re));
    let scope: Vec<PathBuf> = decision_paths_for_scope(root, staged_only)?
        .into_iter()
        .map(|p| p.strip_prefix(root).unwrap_or(&p).to_path_buf())
        .collect();
    let declared_paths = build_id_to_path(&scan, &BTreeMap::new());
    let mut name_heads: BTreeMap<&str, String> = BTreeMap::new();
    // The head mints the id. A cite of `§ +name` elsewhere carries no sentence.
    let mut heads: Vec<&parse::Law> = scan
        .laws
        .iter()
        .filter(|law| law.id.starts_with('+') && scope.contains(&law.loc.path))
        .collect();
    let cites = |law: &parse::Law, name: &str| replace_name(&law.name, name, "") != law.name;
    while !heads.is_empty() {
        // A sentence that cites a name hashes the id written there, so the cited head mints first.
        let next = heads.iter().position(|law| {
            let mut others = heads.iter().filter(|other| other.id != law.id);
            !others.any(|other| cites(law, &other.id))
        });
        let law = heads.remove(next.unwrap_or(0));
        let name = &law.id[1..];
        // § fxas3vhge.a@k8yx3
        let here = format!("{}:{}", law.loc.path.display(), law.loc.line);
        if let Some(first) = name_heads.get(name) {
            bail!(
                "{here}: § +{name} is also the provisional name of the head at {first}: a name is unique within the change. Rename one of the two."
            );
        }
        name_heads.insert(name, here.clone());
        // § end fxas3vhge.a
        // The cite is rewritten to the current id below, so the id hashes the sentence as written.
        // § nth5nbchz.d@ndx04
        let mut written = law.name.replace(&format!("§ +{name}"), "");
        for (name, id) in &name_to_id {
            if written.contains(&format!("+{name}")) {
                written = resolve_name(&written, &name_cite(name)?, name, id, true);
            }
        }
        let carrying = link_bare_ids(
            &current_ids(&written, &aliases),
            &law.loc.path,
            &declared_paths,
            &BTreeSet::new(),
            &[],
        );
        // § end nth5nbchz.d
        if hash::canonicalise(&carrying).is_empty() {
            bail!(
                "{}:{}: provisional § +{name} has no carrying sentence",
                law.loc.path.display(),
                law.loc.line
            );
        }
        // § sh08cg85f.b@5ze9m
        let id = hash::mint_id(&carrying);
        // § one cmx8g7zp2.a@m7tfq, n78k6apjw.b@yyxeh
        if let Some(first) = id_owners.get(&id) {
            bail!(
                "{here}: § +{name} mints {id}, which the law at {first} already carries: a duplicate id is refused. Reword one of the two carrying sentences."
            );
        }
        id_owners.insert(id.clone(), here);
        actions.push(format!("MINT +{name} -> {id}"));
        name_to_id.insert(name.to_string(), id);
        // § end sh08cg85f.b
    }

    let labels: BTreeMap<String, String> = name_to_id
        .iter()
        .map(|(name, id)| (format!("§ +{name}"), id.clone()))
        .collect();
    refuse_taken_ids(ws, root, &scan, &labels)?;
    refuse_burned_letters(ws, root, &scan)?;
    let id_to_path = build_id_to_path(&scan, &name_to_id);
    let mut letters = letters_per_law(&scan, &name_to_id);
    if has_provisional_clause(root)? {
        burn_published_letters(ws, root, &scan, &mut letters)?;
    }
    let paths = collect_rewrite_paths(root)?;
    let paths_of = walk::Project::at(root)?;
    let implemented = named_drafts(&scan, &project.key);
    let mut writes = Vec::new();
    let bodies = crate::par::map_many(paths.iter().collect(), |rel| {
        let body = crate::side::read_to_string(root.join(rel)).ok()?;
        crate::cache::preload(rel, &body);
        Some(body)
    });
    for (rel, body) in paths.iter().zip(bodies) {
        let Some(body) = body else {
            continue;
        };
        let note = paths_of.is_note(rel);
        let drafted = match implemented.get(rel).filter(|_| note && scope.contains(rel)) {
            Some(lines) => implement_drafts(&body, lines, &mut actions),
            None => body.clone(),
        };
        let (mut next, file_actions) = rewrite_file(
            rel,
            note,
            &drafted,
            &name_to_id,
            &id_to_path,
            &mut letters,
            &around,
        )?;
        let cited = aliases
            .as_ref()
            .filter(|(_, current)| current.keys().any(|alias| next.contains(alias)));
        if let (Some((re, current)), Some(one)) = (cited, &one_line) {
            let minted: BTreeSet<&String> = name_to_id.values().collect();
            // § one tavfa9ps9.f@f3vss, b73qzqyt9.b@p3e19
            next = rewrite_prose(&next, &around.quotes(rel, &next), |line, idx, prose| {
                let head = minted_head(line).filter(|id| !minted.contains(id));
                if let (Some(head), Some(caps)) = (head, re.captures(prose)) {
                    let alias = &caps[2];
                    warnings.push(warn_alias(rel, idx, &head, alias, &current[alias]));
                    return prose.to_string();
                }
                let re = match crate::marker::opens_one(line) {
                    true => one,
                    false => re,
                };
                let rewritten = re.replace_all(prose, |caps: &regex::Captures| {
                    let id = &current[&caps[2]];
                    actions.push(format!("CURRENT {} -> {id} in {}", &caps[2], rel.display()));
                    format!("{}{id}", &caps[1])
                });
                rewritten.into_owned()
            });
        }
        // § tavfa9ps9.f@kwc7v
        for (key, alias, id) in &qualified {
            let (named, current) = (format!("{key}:{alias}"), format!("{key}:{id}"));
            if !next.contains(&named) {
                continue;
            }
            next = rewrite_prose(&next, &around.quotes(rel, &next), |line, idx, prose| {
                let moved = rewrite_qualified(key, prose, alias, id);
                if moved == prose {
                    return moved;
                }
                if let Some(head) = minted_head(line) {
                    warnings.push(warn_alias(rel, idx, &head, &named, &current));
                    return prose.to_string();
                }
                actions.push(format!("CURRENT {named} -> {current} in {}", rel.display()));
                moved
            });
        }
        // § end tavfa9ps9.f
        actions.extend(file_actions);
        if crate::write::changes(&body, &next) {
            writes.push((rel.clone(), next));
            warnings.push(format!("REWRITE {}", rel.display()));
        }
    }
    let lettered = |err: &parse::FormError| {
        parse::names_provisional_letter(&err.message)
            && writes
                .iter()
                .find(|(rel, _)| *rel == err.loc.path)
                .is_some_and(|(_, next)| {
                    next.split('\n').nth(err.loc.line - 1).is_some_and(|line| {
                        !PROVISIONAL_CLAUSE_RE.is_match(line) && !PROVISIONAL_ROW_RE.is_match(line)
                    })
                })
    };
    let form: Vec<String> = scan
        .form_errors
        .iter()
        .filter(|err| !lettered(err))
        .map(|err| {
            format!(
                "FORM {}:{}: {}",
                err.loc.path.display(),
                err.loc.line,
                err.message
            )
        })
        .collect();
    warnings.splice(0..0, form);
    // Another project names a provisional law of this one by its qualified name, which the mint
    // rewrites there too.
    let mut others = Vec::new();
    if !name_to_id.is_empty() {
        let minted: BTreeMap<String, String> = name_to_id
            .iter()
            .map(|(name, id)| (format!("+{name}"), id.clone()))
            .collect();
        for other in ws.local().into_iter().filter(|o| o.key != project.key) {
            let theirs = plan_remap_qualified(&other.dir, &project.key, &minted)?;
            if !theirs.plan.writes.writes.is_empty() {
                others.push((other.clone(), theirs.plan.writes));
            }
        }
    }

    Ok(ResolvePlan {
        writes: WritePlan { writes },
        actions,
        warnings,
        others,
    })
}

/// The warning owed when the carrying sentence of the law `head`, on 0-based line `idx`, cites an
/// alias of the law `id`.
fn warn_alias(rel: &Path, idx: usize, head: &str, alias: &str, id: &str) -> String {
    format!(
        "ALIAS {}:{}: the carrying sentence of § {head} cites {alias}, an alias of § {id}. Rewriting it would remint § {head}: edit the cite, then run `silcrow accept {head}`.",
        rel.display(),
        idx + 1,
    )
}

/// The draft state each law head or clause line of a note takes once a marker of the project
/// names its draft, by note and 1-based line, with its address: a named address drops its `?`,
/// and a draft law that drops its own keeps each clause no marker names a draft.
type DraftLines = BTreeMap<PathBuf, BTreeMap<usize, (bool, String)>>;

fn named_drafts(scan: &parse::Scan, own: &str) -> DraftLines {
    // § t4mm4dk9z@t83dr
    let aliases = crate::squash::alias_map(scan);
    let named: BTreeSet<(&str, Option<&str>)> = scan
        .pointers
        .iter()
        .filter(|p| p.kind == parse::PointerKind::Implements)
        .filter(|p| p.project.as_deref().is_none_or(|key| key == own))
        .map(|p| {
            let parse::Target::Stable { id, letter } = &p.target;
            (
                aliases.get(id.as_str()).copied().unwrap_or(id.as_str()),
                letter.as_deref(),
            )
        })
        .collect();
    let mut out = DraftLines::new();
    for law in scan.laws.iter().filter(|law| !law.struck) {
        let clauses: Vec<(&parse::Clause, &str, bool)> = law
            .clauses
            .iter()
            .filter(|c| !c.struck)
            .filter_map(|c| {
                let letter = c.letter.as_deref()?;
                Some((c, letter, named.contains(&(law.id.as_str(), Some(letter)))))
            })
            .collect();
        let lines = out.entry(law.loc.path.clone()).or_default();
        // § one sh08cg85f.c@mrv5s
        if law.draft {
            if !named.contains(&(law.id.as_str(), None)) && !clauses.iter().any(|c| c.2) {
                continue;
            }
            lines.insert(law.loc.line, (false, law.id.clone()));
        }
        // § one t4mm4dk9z.a@9c0zs, pxb8k3rpp.c@8pkxn
        for (clause, letter, named) in clauses {
            if clause.draft && (named || law.draft) {
                lines.insert(clause.loc.line, (!named, format!("{}.{letter}", law.id)));
            }
        }
    }
    out
}

// § one t4mm4dk9z@2qcvq, sh08cg85f.c@tqj0j, pxb8k3rpp.c@78b86
/// `body` with each line of `lines` written with or without its draft `?`, as it wants.
fn implement_drafts(
    body: &str,
    lines: &BTreeMap<usize, (bool, String)>,
    actions: &mut Vec<String>,
) -> String {
    let mut out: Vec<String> = Vec::new();
    for (idx, line) in body.split('\n').enumerate() {
        let next = match (lines.get(&(idx + 1)), parse::undraft(line)) {
            (Some((false, address)), Some(plain)) => {
                actions.push(format!("IMPLEMENT {address}"));
                plain
            }
            (Some((true, address)), None) => {
                actions.push(format!("DRAFT {address}"));
                parse::redraft(line)
            }
            _ => line.to_string(),
        };
        out.push(next);
    }
    out.join("\n")
}

// § one cmx8g7zp2.d@1h67p, n78k6apjw.i@qchnc
/// A minted id that an alias anchor keeps names the law that keeps it.
fn refuse_alias_anchors(scan: &parse::Scan, minting: &BTreeMap<String, String>) -> Result<()> {
    let keepers: BTreeMap<&String, &parse::Law> = scan
        .laws
        .iter()
        .flat_map(|law| law.aliases.iter().map(move |alias| (alias, law)))
        .collect();
    let taken: Vec<String> = minting
        .iter()
        .filter_map(|(label, id)| {
            let keeper = keepers.get(id)?;
            Some(format!(
                "{label} mints {id}, an alias anchor of § {} at {}:{}",
                keeper.id,
                keeper.loc.path.display(),
                keeper.loc.line
            ))
        })
        .collect();
    if !taken.is_empty() {
        bail!(
            "{}: an alias anchor is a taken id, and a marker or a cite of it resolves to the law that keeps it. Reword the carrying sentence.",
            taken.join(", ")
        );
    }
    Ok(())
}

// § one cmx8g7zp2.b@jmapv, n78k6apjw.g@9zyan, n78k6apjw.h@4m2hp
/// An id a removed law carried, minted or written by hand, would bring that law back with
/// another meaning, and an alias anchor is refused as `refuse_alias_anchors` says.
fn refuse_taken_ids(
    ws: &Workspace,
    root: &Path,
    scan: &parse::Scan,
    minting: &BTreeMap<String, String>,
) -> Result<()> {
    refuse_alias_anchors(scan, minting)?;
    let minted: BTreeSet<String> = minting.values().cloned().collect();
    let declared: BTreeSet<String> = scan
        .laws
        .iter()
        .map(|law| law.id.clone())
        .filter(|id| !hash::is_provisional_id(id))
        .collect();
    let frozen = ws.frozen(root, &minted.union(&declared).cloned().collect())?;
    if !frozen.is_empty() {
        let mut named: Vec<String> = minting
            .iter()
            .filter(|(_, id)| frozen.contains(*id))
            .map(|(label, id)| format!("{label} mints {id}"))
            .collect();
        named.extend(
            scan.laws
                .iter()
                .filter(|law| frozen.contains(&law.id))
                .map(|law| {
                    format!(
                        "{}:{}: § {} is declared",
                        law.loc.path.display(),
                        law.loc.line,
                        law.id
                    )
                }),
        );
        bail!(
            "{}: a removed law carried that id in the published history, and an id never comes back with another meaning. Reword the carrying sentence.",
            named.join(", ")
        );
    }
    Ok(())
}

/// Whether `letter` is spent for `then`, a law as the comparison point holds it: held there struck
/// or as a tombstone, or gone from it once `history` wrote it.
pub(crate) fn burned(
    then: &parse::Law,
    history: &BTreeMap<String, BTreeSet<String>>,
    letter: &String,
) -> bool {
    let mut clauses = then.clauses.iter();
    match clauses.find(|c| c.letter.as_ref() == Some(letter)) {
        Some(was) => was.struck,
        None => std::iter::once(&then.id)
            .chain(&then.aliases)
            .any(|id| history.get(id).is_some_and(|held| held.contains(letter))),
    }
}

/// An active clause written by hand on a letter the comparison point holds struck or as a
/// tombstone, or that the history of the default branch wrote up to the point and the point no
/// longer does, is refused as a taken id is: the letter would name a second obligation. A
/// shallow clone cuts that history, so there the comparing `check` judges the letter.
fn refuse_burned_letters(ws: &Workspace, root: &Path, scan: &parse::Scan) -> Result<()> {
    // § pxb8k3rpp.o@t6fhx
    if crate::side::is_shallow(root) {
        return Ok(());
    }
    // With no lettered active clause no letter is judged, and the point and its history, which
    // a shallow clone cuts, go unread.
    let lettered = scan
        .laws
        .iter()
        .flat_map(|law| &law.clauses)
        .any(|c| !c.struck && c.letter.is_some());
    if !lettered || !crate::side::has_commit(root) {
        return Ok(());
    }
    let Some(base) = crate::base::published(ws)? else {
        return Ok(());
    };
    let published = crate::published::at(root, &base)?;
    // Up to the point alone: a letter the default branch wrote after it is new to this
    // branch, not deleted, and a merge brings it in unchanged.
    let history = crate::published::held_letters(root, &ws.held_point(&base)?)?;
    let mut spent = Vec::new();
    for law in &scan.laws {
        let Some(then) = published.law_of(law) else {
            continue;
        };
        for clause in law.clauses.iter().filter(|c| !c.struck) {
            let Some(letter) = &clause.letter else {
                continue;
            };
            if burned(then, &history, letter) {
                spent.push(format!(
                    "{}:{}: § {}.{letter}",
                    clause.loc.path.display(),
                    clause.loc.line,
                    law.id
                ));
            }
        }
    }
    if !spent.is_empty() {
        bail!(
            "{}: an active clause on a letter the default branch held struck, as a tombstone or since deleted, and a letter never takes another meaning. Write it struck or as the tombstone `- (<letter>) **Retired.**` again, and give the new clause the letter `(+)`.",
            spent.join(", ")
        );
    }
    // § end pxb8k3rpp.o
    Ok(())
}

/// A cite of the provisional law `name`, its link text and its path captured.
fn name_cite(name: &str) -> Result<Regex> {
    Ok(Regex::new(&format!(
        r"\[(§\s*)?\+{name}((?:\.[a-z]+)?)\]\(([^)#]*)#\+?{name}\)",
        name = regex::escape(name)
    ))?)
}

/// `code` with each reference to the provisional law `name`, whose cites are `cite`, naming `id`.
fn resolve_name(code: &str, cite: &Regex, name: &str, id: &str, anchor: bool) -> String {
    // § fxas3vhge.b@qqfw8
    // A cite's link text takes the bare id, never the anchored head that `§ +name` takes
    // in a note, and its anchor names the id whether it was written `#+name` or `#name`.
    let to = format!("[${{1}}{id}${{2}}](${{3}}#{id})");
    let mut code = cite.replace_all(code, to.as_str()).into_owned();
    for (from, to) in replacement_pairs(name, id, anchor) {
        if code.contains(&from) {
            code = replace_name(&code, &from, &to);
        }
    }
    code
}

fn rewrite_file(
    rel: &Path,
    anchor: bool,
    body: &str,
    name_to_id: &BTreeMap<String, String>,
    id_to_path: &BTreeMap<String, PathBuf>,
    letters: &mut BTreeMap<String, BTreeSet<String>>,
    around: &Around<'_>,
) -> Result<(String, Vec<String>)> {
    let mut actions = Vec::new();
    let body = if anchor {
        body.to_string()
    } else {
        crate::cache::memo(rel, body, &"canonical pointers", || {
            parse::canonical_pointers(crate::marker::is_markdown(rel), body)
        })
    };
    let (mut next, qualifier_actions) = repair_qualifiers(rel, &body, around)?;
    actions.extend(qualifier_actions);
    // Only the names the file holds: an adoption mints hundreds, and a regex for each in every
    // file is most of its run.
    let cites = name_to_id
        .iter()
        .filter(|(name, _)| next.contains(&format!("+{name}")))
        .map(|(name, id)| Ok((name_cite(name)?, name, id)))
        .collect::<Result<Vec<_>>>()?;
    if !cites.is_empty() {
        // § fxas3vhge.d@9yxsy
        // A `§ +name` the program holds as a value is no pointer and stays as written.
        next = rewrite_outside(&next, 0, &crate::span::literal_ranges(rel, &next), |code| {
            let mut code = code.to_string();
            for (cite, name, id) in &cites {
                code = resolve_name(&code, cite, name, id, anchor);
            }
            // § fxas3vhge.c@26wzm
            code.split_inclusive('\n')
                .map(|line| match crate::marker::opens_one(line.trim_end()) {
                    true => cites.iter().fold(line.to_string(), |line, (_, name, id)| {
                        replace_name(&line, &format!("+{name}"), id)
                    }),
                    false => line.to_string(),
                })
                .collect()
            // § end fxas3vhge.c
        });
    }
    if anchor {
        let (assigned, letter_actions) =
            assign_provisional_letters(rel, &next, name_to_id, letters)?;
        next = assigned;
        actions.extend(letter_actions);
    }
    next = rewrite_cite_paths(&next, rel, id_to_path, around);
    if anchor {
        let minted: BTreeSet<&String> = name_to_id.values().collect();
        next = link_bare_ids(&next, rel, id_to_path, &minted, &around.quotes(rel, &next));
    }
    if anchor {
        // § dvd9ggj68@3n0cd
        let formed = parse::rewrite_parse_form(&next);
        if formed != next {
            next = formed;
        }
    }
    Ok((next, actions))
}

/// A qualifier that names the current project is stripped. One that names no project is
/// rewritten to the one project that declares the id, which is the repair after a project moved.
/// An adoption keeps its qualifier: stripped, it would read as a declaration. An unqualified id
/// the current project does not declare is qualified with the one other project that does.
fn repair_qualifiers(rel: &Path, body: &str, around: &Around<'_>) -> Result<(String, Vec<String>)> {
    // § x2btw6k6f.b@102sw
    let mut actions = Vec::new();
    let mut failure = None;
    if !(QREF_ONE_RE.is_match(body) || UREF_ONE_RE.is_match(body)) {
        return Ok((body.to_string(), actions));
    }
    let next = rewrite_prose(body, &around.quotes(rel, body), |line, idx, prose| {
        let adoption = ADOPT_LINE_RE.is_match(line);
        let (qref, uref): (&Regex, &Regex) = match crate::marker::opens_one(line) {
            true => (&QREF_ONE_RE, &UREF_ONE_RE),
            false => (&QREF_RE, &UREF_RE),
        };
        let next = qref.replace_all(prose, |caps: &regex::Captures| {
            let (lead, project, id) = (&caps[1], &caps[2], &caps[3]);
            // § x2btw6k6f.a@9fz2b
            if project == around.own {
                if !adoption && around.own_ids.contains(id) {
                    actions.push(format!("STRIP {project}:{id} in {}", rel.display()));
                    return format!("{lead}{id}");
                }
                return caps[0].to_string();
            }
            // § end x2btw6k6f.a
            if around.others.contains_key(project) {
                return caps[0].to_string();
            }
            match around.declaring(id)[..] {
                [] => caps[0].to_string(),
                [found] if found == around.own && adoption => caps[0].to_string(),
                [found] if found == around.own => {
                    actions.push(format!("STRIP {project}:{id} in {}", rel.display()));
                    format!("{lead}{id}")
                }
                [found] => {
                    actions.push(format!(
                        "RELOCATE {project}:{id} -> {found}:{id} in {}",
                        rel.display()
                    ));
                    format!("{lead}{found}:{id}")
                }
                ref several => {
                    failure = Some(format!(
                        "{}:{}: `{project}:{id}` names no project, and the id is declared in several: {}. Write the project path by hand.",
                        rel.display(),
                        idx + 1,
                        several
                            .iter()
                            .map(|k| format!("`{k}`"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                    caps[0].to_string()
                }
            }
        });
        let next = uref.replace_all(&next, |caps: &regex::Captures| {
            let (lead, id) = (&caps[1], &caps[2]);
            if !caps[3].is_empty() || around.own_ids.contains(id) {
                return caps[0].to_string();
            }
            match around.declaring(id)[..] {
                [found] => {
                    actions.push(format!("QUALIFY {id} -> {found}:{id} in {}", rel.display()));
                    format!("{lead}{found}:{id}")
                }
                _ => caps[0].to_string(),
            }
        });
        next.into_owned()
    });
    match failure {
        Some(message) => bail!(message),
        None => Ok((next, actions)),
    }
}

fn decision_paths_for_scope(root: &Path, staged_only: Option<&[PathBuf]>) -> Result<Vec<PathBuf>> {
    match staged_only {
        None => walk::decision_files(root),
        Some(staged) => {
            let project = walk::Project::at(root)?;
            Ok(staged
                .iter()
                .filter(|rel| project.is_note(rel) && crate::side::is_file(root.join(rel)))
                .map(|rel| root.join(rel))
                .collect())
        }
    }
}

fn print_fallback_logs(root: &Path) -> Result<()> {
    // § k6rfj5k37.e@4bxed
    for notice in crate::span::fallback_notices(root)? {
        crate::say!("  WRN {notice}");
    }
    Ok(())
}

/// `fix` on the staged paths of a project of the index copy, and the paths it rewrote, from the
/// workspace root.
pub fn resolve_staged(
    ws: &Workspace,
    project: &ProjectRef,
    staged: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    let plan = plan_scoped(ws, project, Some(staged))?;
    resolve_planned(ws, project, staged, plan)
}

/// What `plan_scoped` plans for the staged change of each of `projects`, when no plan writes a
/// decision note: then no project rewrites what another reads, and each may run beside the
/// others. None when one does, or when one cannot be planned.
pub fn independent_plans(
    ws: &Workspace,
    projects: &[(&ProjectRef, Option<Vec<PathBuf>>)],
) -> Option<Vec<ResolvePlan>> {
    let plans = crate::par::map(
        projects.iter().collect(),
        |_| 1,
        |(project, staged)| {
            let plan = plan_scoped(ws, project, staged.as_deref()).ok()?;
            let own = !plan.writes_notes(project).ok()?;
            own.then_some(plan)
        },
    );
    plans.into_iter().collect()
}

/// `resolve_staged` with its plan already made.
pub fn resolve_planned(
    ws: &Workspace,
    project: &ProjectRef,
    staged: &[PathBuf],
    plan: ResolvePlan,
) -> Result<Vec<PathBuf>> {
    print_fallback_logs(&project.dir)?;
    let root = project.dir.as_path();
    say_plan(&plan, false);
    let mut rewritten = write_plan(ws, ws, project, &plan, &BTreeMap::new(), false)?;
    let texts = project_pin_texts(ws, project)?;
    let pins = crate::span::pin_bare(root, &texts, Some(staged))?;
    let drifted = crate::span::drifted_bare(root, &pins)?;
    let (pins, drifted) = leave_drifted_bare(root, pins, drifted)?;
    let pins = repin_punched(root, ws, project, &texts, pins, Some(staged), false)?;
    write::apply(&pins, root, false)?;
    fail_on_drifted_bare(drifted)?;
    let pinned = pins.writes.into_iter().map(|(rel, _)| rel);
    rewritten.extend(pinned.map(|rel| workspace::in_workspace(&project.key, &rel)));
    Ok(rewritten)
}

fn say_plan(plan: &ResolvePlan, dry_run: bool) {
    for action in &plan.actions {
        crate::say!("  {}", crate::out::step(dry_run, action));
    }
    for warn in &plan.warnings {
        crate::say!("  {}", warning_line(dry_run, warn));
    }
}

/// Writes `plan`, made on the tree of `ws`, on the tree of `target`, `ws` itself or its copy,
/// then re-pins the pins it alone moved. A pin that held under the sentences `reworded` keeps
/// of the laws the plan remints holds too. Gives the paths written, from the workspace root.
fn write_plan(
    ws: &Workspace,
    target: &Workspace,
    project: &ProjectRef,
    plan: &ResolvePlan,
    reworded: &BTreeMap<String, String>,
    dry_run: bool,
) -> Result<Vec<PathBuf>> {
    if plan.writes.writes.is_empty() && plan.others.is_empty() {
        return Ok(Vec::new());
    }
    // A plan that writes no note moves the pins of its own project alone.
    let moves = match plan.others.is_empty() && !plan.writes_notes(project)? {
        true => vec![project],
        false => ws.local(),
    };
    let held = conserve::Held::before(
        ws,
        &moves,
        (!reworded.is_empty())
            .then_some(&conserve::sentences(&project.key, reworded) as conserve::ReadAs),
    )?;
    let there = |p: &ProjectRef| target.get(&p.key).context("a project of the workspace");
    write::apply(&plan.writes, &there(project)?.dir, false)?;
    let own = plan.writes.writes.iter();
    let mut out: Vec<PathBuf> = own
        .map(|(rel, _)| workspace::in_workspace(&project.key, rel))
        .collect();
    for (other, writes) in &plan.others {
        for (rel, _) in &writes.writes {
            let line = format!("[{}] REWRITE {}", other.key, rel.display());
            crate::say!("  {}", crate::out::step(dry_run, &line));
            out.push(workspace::in_workspace(&other.key, rel));
        }
        write::apply(writes, &there(other)?.dir, false)?;
    }
    let reads = held.reads(target, &conserve::in_place)?;
    let repinned = conserve::repin(target, reads, dry_run, &|_, _| {
        ": it held, and only this rewrite moved what it reads".to_string()
    })?;
    out.extend(
        repinned
            .iter()
            .map(|(key, rel)| workspace::in_workspace(key, rel)),
    );
    Ok(out)
}

/// `pins` with each bare marker that drifted since `HEAD` left bare, named for `accept`, since
/// a deleted digest is no approval, and how many there are.
fn leave_drifted_bare(
    root: &Path,
    pins: write::WritePlan,
    drifted: Vec<crate::span::DriftedBare>,
) -> Result<(write::WritePlan, usize)> {
    // § jed5hb8sa.d@msabb
    if drifted.is_empty() {
        return Ok((pins, 0));
    }
    for d in &drifted {
        crate::say!(
            "  ERR {}:{}: § {} carried {} at {}, and its span hashes to @{} now: it drifted, and `fix` pins no drift. Read it against its law or clause with `silcrow diff --law {}`, then accept it with the other drifts you read, in one `silcrow accept {}...`.",
            d.rel.display(),
            d.line,
            d.addr.display(),
            d.held_digests(),
            d.at,
            d.now,
            d.addr.display(),
            d.addr.placeholder()
        );
    }
    let addrs: Vec<String> = drifted.iter().map(|d| d.addr.display()).collect();
    crate::say!("{}", one_accept(&addrs));
    Ok((
        crate::span::leave_bare(root, pins, &drifted)?,
        drifted.len(),
    ))
}

/// `pins`, the pins `fix` writes in `project` of `ws`, with the digest rewritten of each pin of a
/// file of `only`, or of any file, that only the pinned spans nested in it moved since `HEAD`
/// held it, or that `pins` alone moves, read on the tree `pins` leaves. `root` is the project
/// whose git holds `HEAD`.
fn repin_punched(
    root: &Path,
    ws: &Workspace,
    project: &ProjectRef,
    texts: &crate::span::PinTexts,
    pins: WritePlan,
    only: Option<&[PathBuf]>,
    dry_run: bool,
) -> Result<WritePlan> {
    // § t01d8tt8q.l@1spt0
    let (dir, born) = (project.dir.as_path(), crate::side::has_commit(root));
    let blobs: BTreeMap<PathBuf, String> = match born {
        true => crate::diff::listed_at(root, "HEAD")?
            .into_iter()
            .map(|(blob, rel)| (rel, blob))
            .collect(),
        false => BTreeMap::new(),
    };
    let planned: BTreeMap<&Path, &str> = pins
        .writes
        .iter()
        .map(|(rel, text)| (rel.as_path(), text.as_str()))
        .collect();
    // A pin `HEAD` held moved only in a file that reads otherwise than `HEAD` holds it.
    let mut sources = Vec::new();
    let mut moved = BTreeSet::new();
    for path in walk::code_files(dir)? {
        let rel = path.strip_prefix(dir).unwrap_or(&path).to_path_buf();
        let text = match planned.get(rel.as_path()) {
            Some(text) => text.to_string(),
            None => crate::side::read_to_string(&path)?,
        };
        if text.contains('§')
            && only.is_none_or(|only| only.contains(&rel))
            && blobs.get(&rel) != Some(&workspace::blob_id(text.as_bytes()))
        {
            moved.insert(rel.clone());
        }
        sources.push((rel, text));
    }
    if moved.is_empty() {
        return Ok(pins);
    }
    let code: Vec<crate::span::CodeFile> = crate::par::map(
        sources,
        |(_, text)| text.len(),
        |(rel, text)| crate::span::CodeFile::new(rel, text),
    );
    let follow = crate::follow::FollowIndex::from_files(&code, &crate::policy::TestPaths::at(dir)?);
    let drifts: Vec<crate::span::Drift> = code
        .iter()
        .filter(|file| moved.contains(&file.rel) && file.too_deep().is_none())
        .flat_map(|file| crate::span::verify_file_follow(file, &follow, texts).drifts)
        .collect();
    if drifts.is_empty() {
        return Ok(pins);
    }
    let now = crate::diff::Tree::of(code, follow, &[]);
    let mut punched = match born {
        true => {
            let then = crate::diff::Tree::at_reusing(root, "HEAD", Some(&now))?;
            crate::check::punch_only_drifts(root, &then, &now, texts, &drifts)?
        }
        false => vec![false; drifts.len()],
    };
    // § pzfzza8xe@ym1gc
    // A pin that held until the pins written now cut their spans out of it holds still, though
    // `HEAD` never held it.
    let cut = |(d, punched): (&crate::span::Drift, &bool)| {
        !punched && planned.contains_key(d.path.as_path())
    };
    if drifts.iter().zip(&punched).any(cut) {
        let held = conserve::Held::before(ws, &[project], None)?;
        for (d, punched) in drifts.iter().zip(&mut punched) {
            let digest = d.pin.digest.clone().unwrap_or_default();
            *punched |= held.holds(&project.key, &(d.path.clone(), d.line - 1, digest));
        }
    }
    // § end pzfzza8xe
    let mut digests: BTreeMap<PathBuf, BTreeMap<(usize, String), String>> = BTreeMap::new();
    for (d, _) in drifts.iter().zip(punched).filter(|(_, punched)| *punched) {
        let digest = now
            .file(&d.path)
            .zip(texts.of(&d.pin))
            .and_then(|(file, text)| {
                crate::span::digest_at(file, d.line - 1, text, now.follow(), false)
            });
        let digest = digest.with_context(|| {
            format!(
                "{}:{}: § {} cannot be hashed",
                d.path.display(),
                d.line,
                d.pin.display()
            )
        })?;
        crate::say!(
            "  {} {}:{}: § {}: only the pinned spans cut out of it moved",
            crate::out::step(dry_run, "REPIN"),
            d.path.display(),
            d.line,
            d.pin.display()
        );
        digests
            .entry(d.path.clone())
            .or_default()
            .insert((d.line - 1, d.pin.display()), digest);
    }
    let mut writes = pins.writes;
    for (rel, digests) in digests {
        let text = now.text(&rel).context("a file the tree read")?;
        let Some(next) = crate::span::rewrite_digests(text, &digests) else {
            continue;
        };
        match writes.iter_mut().find(|(at, _)| *at == rel) {
            Some(write) => write.1 = next,
            None => writes.push((rel, next)),
        }
    }
    Ok(WritePlan { writes })
}

fn fail_on_drifted_bare(drifted: usize) -> Result<()> {
    if drifted > 0 {
        bail!("{drifted} bare marker(s) drifted since the last commit that pinned them and stay bare: run `silcrow accept` on each address above");
    }
    Ok(())
}

/// The texts a project's pins hash, its own and those of every other project.
pub fn project_pin_texts(ws: &Workspace, project: &ProjectRef) -> Result<crate::span::PinTexts> {
    let scan = parse::scan_root(&project.dir)?;
    Ok(crate::span::PinTexts::for_project(
        &scan,
        &ws.law_scans(&project.key)?.without_drafts(),
    ))
}

pub fn run(ws: &Workspace, project: &ProjectRef, dry_run: bool, scheme_remint: bool) -> Result<()> {
    // § jed5hb8sa@vpymb
    let root = project.dir.as_path();
    print_fallback_logs(root)?;
    // § jed5hb8sa.a@rechg
    // The pins in the tree were written under the scheme the block of their project records.
    let recorded = match scheme_remint {
        true => crate::scheme::recorded_in(root)?,
        false => None,
    };
    let has_history = crate::side::has_commit(&ws.root);
    if scheme_remint {
        // With no scheme recorded, which scheme wrote the pins is unknown, and a pin whose inputs
        // held since the commit that wrote its digest proves another scheme wrote it.
        if let Some(recorded) = recorded
            .as_ref()
            .filter(|n| **n != crate::scheme::Scheme::binary())
        {
            // Outside git no commit shows a pin held: the scheme is recorded as for a block
            // that records none, and each pin that moved is a drift `check` names.
            if has_history {
                return run_remint_digests(ws, project, dry_run, Some(recorded.clone()));
            }
        }
        if recorded.is_none() && has_history && plan(ws, project, true)?.writes.writes.is_empty() {
            return run_remint_digests(ws, project, dry_run, None);
        }
    }
    // § end jed5hb8sa.a
    let plan = plan(ws, project, scheme_remint)?;
    run_plan(ws, project, dry_run, scheme_remint, plan)?;
    let unrecorded = recorded.is_none() || !has_history;
    match (scheme_remint && unrecorded, has_history) {
        (false, _) => Ok(()),
        // § jed5hb8sa.a@39t02
        // Without history no commit can show a pin held, so every pin that does not hold under
        // this binary's scheme is named for `accept`, as a drift `check` names.
        (true, false) => {
            let drifted = crate::check::drifted_pins(ws, project)?;
            for (drift, _) in &drifted {
                crate::say!(
                    "  DRIFT {}:{}: § {}: no commit shows it held under the recorded scheme, so no remint settles it: it keeps its digest.",
                    drift.path.display(),
                    drift.line,
                    drift.pin.display()
                );
            }
            record_scheme(root, dry_run)?;
            if !drifted.is_empty() {
                let addrs: Vec<String> = drifted
                    .iter()
                    .map(|(drift, _)| {
                        crate::marker::MarkerAddr {
                            digest: None,
                            ..drift.pin.clone()
                        }
                        .display()
                    })
                    .collect();
                crate::say!("\n{}", one_accept(&addrs));
            }
            Ok(())
        }
        // § end jed5hb8sa.a
        (true, true) => {
            crate::say!(
                "\nThe block records no hashing scheme, and the digests are reminted only once the ids are: commit this remint, then run `silcrow fix --remint` again, which remints the digests and records the scheme."
            );
            Ok(())
        }
    }
}

// § one sz5rb62rg.a@vqwmh, qmvyyezgg.g@9jc33
/// Writes this binary's hashing scheme in the block of the project at `root`, which then records
/// that every pin of the project was written under it or is a drift to read.
fn record_scheme(root: &Path, dry_run: bool) -> Result<()> {
    let binary = crate::scheme::Scheme::binary();
    let text = crate::side::read_to_string(root.join("AGENTS.md"))?;
    let Some(next) = crate::scheme::with_recorded(&text, &binary) else {
        bail!(
            "{}: no Silcrow block records the hashing scheme",
            root.join("AGENTS.md").display()
        );
    };
    if next == text {
        return Ok(());
    }
    crate::say!(
        "  {} AGENTS.md records hashing scheme {binary}",
        crate::out::step(dry_run, "SCHEME")
    );
    write::apply(
        &WritePlan {
            writes: vec![(PathBuf::from("AGENTS.md"), next)],
        },
        root,
        dry_run,
    )?;
    Ok(())
}

/// `run` with no scheme remint and its plan already made.
pub fn run_planned(
    ws: &Workspace,
    project: &ProjectRef,
    dry_run: bool,
    plan: ResolvePlan,
) -> Result<()> {
    print_fallback_logs(&project.dir)?;
    run_plan(ws, project, dry_run, false, plan)
}

fn run_plan(
    ws: &Workspace,
    project: &ProjectRef,
    dry_run: bool,
    scheme_remint: bool,
    plan: ResolvePlan,
) -> Result<()> {
    let root = project.dir.as_path();
    say_plan(&plan, dry_run);
    // § z50y8eyxx.e@x9dnf
    // A dry run that writes before it pins runs every step on a copy, so the pins it shows are
    // the ones `--write` writes. What git holds is still read from the tree.
    let sandbox = match dry_run && !(plan.writes.writes.is_empty() && plan.others.is_empty()) {
        true => Some(write::Sandbox::of(ws)?),
        false => None,
    };
    let target = sandbox.as_ref().map_or(ws, |s| &s.ws);
    let here = match &sandbox {
        Some(s) => s.project(project)?.clone(),
        None => project.clone(),
    };
    // A pin hashes the id it names: the pins of a reminted law that held before the remint
    // re-pin with it, since nothing they bind but the id moved.
    // § xnsbksxv6.e@v9ht8
    let reworded = match scheme_remint && !plan.writes.writes.is_empty() {
        true => head_sentences(
            root,
            parse::scan_root(root)?.laws.iter().filter(|law| {
                !hash::is_provisional_id(&law.id) && hash::mint_id(&law.name) != law.id
            }),
        )?,
        false => BTreeMap::new(),
    };
    write_plan(ws, target, project, &plan, &reworded, dry_run)?;
    // § end xnsbksxv6.e
    let texts = project_pin_texts(target, &here)?;
    let pins = crate::span::pin_bare(&here.dir, &texts, None)?;
    let drifted = crate::span::drifted_bare(root, &pins)?;
    let (pins, drifted) = leave_drifted_bare(&here.dir, pins, drifted)?;
    let pins = repin_punched(root, target, &here, &texts, pins, None, dry_run)?;
    for (rel, _) in &pins.writes {
        crate::say!("  {} {}", crate::out::step(dry_run, "PIN"), rel.display());
    }
    write::apply(&pins, &here.dir, dry_run && sandbox.is_none())?;
    if let Some(sandbox) = &sandbox {
        sandbox.show(ws)?;
    }
    // § end z50y8eyxx.e
    fail_on_drifted_bare(drifted)?;
    // § d1bc2zca5.c@dnvtn
    let unhashable = crate::span::unhashable(root, &|_| true)?;
    if !unhashable.is_empty() {
        for err in &unhashable {
            crate::say!("  {err}");
        }
        bail!(
            "{} pin(s) cannot be hashed: write the code each line above names so the grammar parses it, then run `silcrow fix` again",
            unhashable.len()
        );
    }
    // § end d1bc2zca5.c
    // § rr512n5e2.e@8ye9r
    let spanless = crate::span::spanless(root)?;
    if !spanless.is_empty() {
        for err in &spanless {
            crate::say!("  {err}");
        }
        bail!(
            "{} marker(s) pin nothing: move each above the construct it carries, then run `silcrow fix` again",
            spanless.len()
        );
    }
    // § end rr512n5e2.e
    let wrote =
        !(plan.writes.writes.is_empty() && plan.others.is_empty() && pins.writes.is_empty());
    if !wrote {
        crate::say!("\n✓ Nothing to fix.");
    } else if dry_run {
        crate::say!("\nRun with --write to apply.");
    } else {
        crate::say!("\n✓ Fixed. Run `silcrow check`.");
    }
    Ok(())
}

/// The claims of `HEAD` among `claims` whose digest stood for the same token at the first commit
/// that wrote it, under any address: a remint of ids or a person may carry the digest of a drifted
/// pin to another one.
fn held_since_written(
    ws: &Workspace,
    project: &ProjectRef,
    claims: BTreeSet<crate::span::Claim>,
) -> Result<BTreeSet<crate::span::Claim>> {
    // `fix --remint --all` reads each project dry before it writes any, then asks the same again.
    type Answers = BTreeMap<(PathBuf, BTreeSet<crate::span::Claim>), BTreeSet<crate::span::Claim>>;
    static READ: std::sync::Mutex<Answers> = std::sync::Mutex::new(BTreeMap::new());
    let asked = (project.dir.clone(), claims.clone());
    if let Some(held) = READ.lock().expect("held claims").get(&asked) {
        return Ok(held.clone());
    }
    // § jed5hb8sa.e@znswr
    // No reader of the recorded scheme is kept, and `HEAD` may not have passed `check` under it: a
    // commit with `--no-verify`, a cherry-pick or `git am` runs no hook. A later commit may write
    // the digest again over other code: a revert of an `accept`, or a copy of the marker.
    let pins: Vec<_> = claims
        .iter()
        .map(|(_, written, _)| Some(format!("@{written}")))
        .collect();
    let writers = crate::check::digest_writers(&ws.root, &pins)?;
    let mut by_commit: BTreeMap<String, BTreeSet<crate::span::Claim>> = BTreeMap::new();
    for (claim, writers) in claims.into_iter().zip(writers) {
        if let Some(writers) = writers {
            by_commit.entry(writers.first).or_default().insert(claim);
        }
    }
    let mut held = BTreeSet::new();
    let scans = ws.law_scans(&project.key)?;
    let mut copy: Option<crate::published::ProjectCopy> = None;
    for rev in crate::git::by_date(&ws.root, by_commit.keys())? {
        let claims = by_commit.remove(&rev).unwrap_or_default();
        let Some(dir) = crate::published::locate(&project.dir, &rev)?.dir else {
            continue;
        };
        let dir = Path::new(&dir);
        let tree = match copy.take().filter(|copy| copy.is_of(dir)) {
            Some(tree) => copy.insert(tree),
            None => copy.insert(crate::published::ProjectCopy::of(dir)?),
        };
        tree.move_to(&ws.root, &rev)?;
        let root = tree.path().join(dir);
        // An old commit may hold a tree this binary cannot read, which shows nothing held.
        let Ok(tokens) = Workspace::at(tree.path().to_path_buf())
            .and_then(|then| crate::check::tokens_then(&scans, &then, project, &root, false))
        else {
            continue;
        };
        let mut then = BTreeSet::new();
        for path in crate::walk::code_files(&root)? {
            let rel = path.strip_prefix(&root)?;
            let text = crate::side::read_to_string(&path)?;
            if claims.iter().any(|(_, written, _)| text.contains(written)) {
                let read = crate::span::claims(&text, &tokens.tokens(rel, &text));
                then.extend(read.into_iter().map(|(_, written, token)| (written, token)));
            }
        }
        let same = |claim: &crate::span::Claim| then.contains(&(claim.1.clone(), claim.2.clone()));
        held.extend(claims.into_iter().filter(same));
    }
    READ.lock()
        .expect("held claims")
        .insert(asked, held.clone());
    Ok(held)
}

fn run_remint_digests(
    ws: &Workspace,
    project: &ProjectRef,
    dry_run: bool,
    recorded: Option<crate::scheme::Scheme>,
) -> Result<()> {
    // § jed5hb8sa.a@ca8rb
    let root = project.dir.as_path();
    let binary = crate::scheme::Scheme::binary();
    if let Some(recorded) = &recorded {
        crate::say!(
            "  The hashing scheme moved for {}: only the pins that read a part that moved are reminted.",
            crate::scheme::describe(&recorded.moved_all(&binary))
        );
    }
    // § jed5hb8sa.c@gtkcd
    let reads_moved = |rel: &Path| {
        recorded.as_ref().is_none_or(|recorded| {
            let text = crate::side::read_to_string(root.join(rel)).ok();
            !recorded
                .moved(&binary, &crate::scheme::parts_of(rel, text.as_deref()))
                .is_empty()
        })
    };
    let scan = parse::scan_root(root)?;
    let scans = ws.law_scans(&project.key)?;
    let now =
        crate::span::TreeTokens::new(root, crate::span::PinTexts::for_project(&scan, &scans))?;
    crate::side::require_history(&ws.root)?;
    let head = tempfile::tempdir()?;
    let dir = root.strip_prefix(&ws.root)?;
    crate::published::write_project_tree(&ws.root, "HEAD", dir, head.path())?;
    let head_ws = Workspace::at(head.path().to_path_buf())?;
    let head_root = head.path().join(dir);
    let at_head = crate::check::tokens_then(&scans, &head_ws, project, &head_root, false)?;
    // § t01d8tt8q.g@pfpec
    let keyed_at_head = match recorded.as_ref().is_some_and(|r| r.keys_own_laws()) {
        true => Some(crate::check::tokens_then(
            &scans, &head_ws, project, &head_root, true,
        )?),
        false => None,
    };
    let (plan, drifted, reminted) = crate::span::remint_digests(
        root,
        &head_root,
        &at_head,
        keyed_at_head.as_ref(),
        &now,
        &reads_moved,
        &|claims| held_since_written(ws, project, claims),
    )?;
    // § end t01d8tt8q.g
    // § end jed5hb8sa.c
    let scheme = match &recorded {
        Some(recorded) => format!("scheme {recorded}"),
        None => "another scheme".to_string(),
    };
    // § z0xqn70bp.g@xp89t
    for (pin, _, moved) in &drifted {
        match moved {
            true => crate::say!(
                "  DRIFT {pin}: what it reads changed since HEAD, its span, a callee or its clause, which no remint settles: it keeps its digest."
            ),
            false => crate::say!(
                "  DRIFT {pin}: what it reads changed before HEAD with its digest as it was, or no commit wrote that digest, so nothing shows that {scheme} pinned it as it stands, and no remint settles a pin it cannot show held: it keeps its digest."
            ),
        }
    }
    let addrs: Vec<String> = drifted.iter().map(|(_, addr, _)| addr.clone()).collect();
    let next = match addrs.is_empty() {
        true => String::new(),
        false => format!("\n{}", one_accept(&addrs)),
    };
    if plan.writes.is_empty() {
        record_scheme(root, dry_run)?;
        match addrs.is_empty() {
            true => crate::say!("\n✓ No pinned span digests to remint."),
            false => crate::say!(
                "\nNo digest to remint: no pin above is shown to have held under {scheme}.{next}"
            ),
        }
        return Ok(());
    }
    // § end z0xqn70bp.g
    for (rel, _) in &plan.writes {
        crate::say!(
            "  {} {}",
            crate::out::step(dry_run, "REMINT-DIGEST"),
            rel.display()
        );
    }
    // § d1bc2zca5.i@b4atm
    for line in &reminted {
        crate::say!("  {} {line}", crate::out::step(dry_run, "REMINT"));
    }
    // § end d1bc2zca5.i
    write::apply(&plan, root, dry_run)?;
    record_scheme(root, dry_run)?;
    if dry_run {
        crate::say!("\nRun with --write to apply.{next}");
    } else {
        crate::say!("\n✓ Span digest remint complete.{next}");
    }
    Ok(())
}

/// The next step for `addrs`, drifts no `fix` settles: read each, then one `accept` of them all.
pub fn one_accept(addrs: &[String]) -> String {
    // § z0xqn70bp.b@mjch2
    let mut seen = BTreeSet::new();
    let once: Vec<&str> = addrs
        .iter()
        .map(String::as_str)
        .filter(|addr| seen.insert(*addr))
        .collect();
    format!(
        "Read each with `silcrow diff --law <address>`, then accept them in one call: `silcrow accept {}`, or `silcrow accept --drifted` once every drift is read.",
        once.join(" ")
    )
}

/// `text` with every pointer to an alias anchor naming the id its law carries now.
fn current_ids(text: &str, aliases: &Option<(Regex, BTreeMap<String, String>)>) -> String {
    let Some((re, current)) = aliases else {
        return text.to_string();
    };
    re.replace_all(text, |caps: &regex::Captures| {
        format!("{}{}", &caps[1], current[&caps[2]])
    })
    .into_owned()
}

/// Every pointer form that names an alias anchor, the id cut out as group 2, and each alias
/// to the id its law carries now. `None` when no head keeps an alias.
fn alias_pointer_re(scan: &parse::Scan) -> Result<Option<(Regex, BTreeMap<String, String>)>> {
    let current: BTreeMap<String, String> = scan
        .laws
        .iter()
        .filter(|law| !hash::is_provisional_id(&law.id))
        .flat_map(|law| law.aliases.iter().map(|a| (a.clone(), law.id.clone())))
        .collect();
    if current.is_empty() {
        return Ok(None);
    }
    let ids: Vec<String> = current.keys().map(|a| regex::escape(a)).collect();
    let re = Regex::new(&format!(
        r"(\[§\s*|\[|§\s*(?:end\s+)?|\]\([^)#\s]*#)({})\b",
        ids.join("|")
    ))?;
    Ok(Some((re, current)))
}

fn anchored_marker(id: &str) -> String {
    format!("§ <a id=\"{id}\">{id}</a>")
}

fn replacement_pairs(name: &str, id: &str, anchor: bool) -> Vec<(String, String)> {
    // § fxas3vhge.b@7bdqx
    let (declare, declare_tight) = if anchor {
        (anchored_marker(id), format!("§<a id=\"{id}\">{id}</a>"))
    } else {
        (format!("§ {id}"), format!("§{id}"))
    };
    vec![
        (format!("§? +{name}"), declare.replacen('§', "§?", 1)),
        (format!("§!? +{name}"), declare.replacen('§', "§!?", 1)),
        (format!("§?! +{name}"), declare.replacen('§', "§!?", 1)),
        (format!("§! +{name}"), declare.replacen('§', "§!", 1)),
        (format!("§ +{name}"), declare),
        (format!("§+{name}"), declare_tight),
        (format!("// § +{name}"), format!("// § {id}")),
        (format!("<!-- § +{name}"), format!("<!-- § {id}")),
        (format!("§ end +{name}"), format!("§ end {id}")),
        (format!("#+{name}"), format!("#{id}")),
        (format!("[+{name}"), format!("[{id}")),
    ]
}

/// The byte ranges of `text`, the file at `rel`, that quote a reference and make none: a string,
/// a heredoc or a template of code, a fence or an inline code span of Markdown.
fn quotes(rel: &Path, text: &str) -> Vec<(usize, usize)> {
    // § one xs2e8kj86.a@1x0g6
    if !crate::marker::is_markdown(rel) {
        return crate::cache::memo(rel, text, &"literal ranges", || {
            crate::span::literal_ranges(rel, text)
        });
    }
    let fenced = crate::marker::fenced_lines(true, text);
    let mut out = Vec::new();
    for (idx, (start, line)) in lines_at(text).enumerate() {
        if fenced.get(idx).copied().unwrap_or(false) {
            out.push((start, start + line.len()));
            continue;
        }
        let spans = parse::code_spans(line).into_iter();
        out.extend(spans.map(|span| (start + span.start, start + span.end)));
    }
    out
}

/// Each line of `text` without its break, after the byte it starts at.
fn lines_at(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut at = 0;
    text.split('\n').map(move |line| {
        let start = at;
        at += line.len() + 1;
        (start, line)
    })
}

/// `text`, which starts at byte `start` of its file, with `rewrite` applied to each stretch
/// outside `quotes`, byte ranges of that file in order.
fn rewrite_outside(
    text: &str,
    start: usize,
    quotes: &[(usize, usize)],
    mut rewrite: impl FnMut(&str) -> String,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for &(from, to) in quotes {
        let from = from.saturating_sub(start).max(at);
        let to = to.saturating_sub(start).min(text.len());
        if from >= to {
            continue;
        }
        out.push_str(&rewrite(&text[at..from]));
        out.push_str(&text[from..to]);
        at = to;
    }
    out.push_str(&rewrite(&text[at..]));
    out
}

/// `text` with `rewrite` applied to each stretch of each line outside `quotes`, given the line
/// and its 0-based index too.
fn rewrite_prose(
    text: &str,
    quotes: &[(usize, usize)],
    mut rewrite: impl FnMut(&str, usize, &str) -> String,
) -> String {
    let lines: Vec<String> = lines_at(text)
        .enumerate()
        .map(|(idx, (start, line))| {
            rewrite_outside(line, start, quotes, |prose| rewrite(line, idx, prose))
        })
        .collect();
    lines.join("\n")
}

/// The id of the law whose minted head `line` is.
fn minted_head(line: &str) -> Option<String> {
    let caps = HEAD_RE.captures(line)?;
    caps.get(1)
        .or(caps.get(3))
        .map(|id| id.as_str().to_string())
}

// § one sh08cg85f.o@8fpgh, pxb8k3rpp.n@4668f, b73qzqyt9.f@367rm
/// The 0-based lines of the text of each struck law and clause of `laws`, by note: a strike keeps
/// the words it was written with, so no rewrite of a pointer reaches them, and an alias anchor
/// keeps each cite they hold resolving.
pub(crate) fn struck_lines(laws: &[parse::Law]) -> BTreeMap<PathBuf, BTreeSet<usize>> {
    let mut out: BTreeMap<PathBuf, BTreeSet<usize>> = BTreeMap::new();
    for law in laws.iter().filter(|law| !hash::is_provisional_id(&law.id)) {
        let head = law.struck.then_some((&law.loc, law.end));
        let clauses = law
            .clauses
            .iter()
            .filter(|c| (law.struck || c.struck) && c.letter.is_some())
            .map(|c| (&c.loc, c.end));
        for (loc, end) in head.into_iter().chain(clauses) {
            let lines = out.entry(loc.path.clone()).or_default();
            lines.extend(loc.line - 1..end);
        }
    }
    out
}

/// Replaces `from` only where the provisional name it ends with stops, so `+p1` is never
/// rewritten inside `+p10` or `+cache` inside `+cache-ttl`.
fn replace_name(text: &str, from: &str, to: &str) -> String {
    let is_name = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    let bounded = from.ends_with(is_name);
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (start, _) in text.match_indices(from) {
        let end = start + from.len();
        if bounded && text[end..].starts_with(is_name) {
            continue;
        }
        out.push_str(&text[at..start]);
        out.push_str(to);
        at = end;
    }
    out.push_str(&text[at..]);
    out
}

fn build_id_to_path(
    scan: &parse::Scan,
    name_to_id: &BTreeMap<String, String>,
) -> BTreeMap<String, PathBuf> {
    let mut map = BTreeMap::new();
    for law in &scan.laws {
        let id = resolve_law_id(&law.id, name_to_id);
        if hash::is_provisional_id(&id) {
            continue;
        }
        map.insert(id, law.loc.path.clone());
    }
    map
}

fn letters_per_law(
    scan: &parse::Scan,
    name_to_id: &BTreeMap<String, String>,
) -> BTreeMap<String, BTreeSet<String>> {
    // § p3d0xmb3t.b@hvjnz
    let mut map = BTreeMap::new();
    for law in &scan.laws {
        let id = resolve_law_id(&law.id, name_to_id);
        let entry = map.entry(id).or_insert_with(BTreeSet::new);
        for al in &law.clauses {
            if let Some(letter) = &al.letter {
                entry.insert(letter.clone());
            }
        }
    }
    map
}

fn has_provisional_clause(root: &Path) -> Result<bool> {
    for path in walk::decision_files(root)? {
        let text = crate::side::read_to_string(&path)?;
        let lines: Vec<&str> = text.lines().collect();
        let fence = parse::fence_mask(&lines);
        if lines.iter().zip(fence).any(|(line, fenced)| {
            !fenced && (PROVISIONAL_CLAUSE_RE.is_match(line) || PROVISIONAL_ROW_RE.is_match(line))
        }) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Every letter the first-parent history of the default branch held for a law is burned
/// there, struck or since deleted, tombstone included, so a stale marker of it on another branch
/// would name a new obligation. The fork point counts too. With no commit yet nothing is
/// published.
fn burn_published_letters(
    ws: &Workspace,
    root: &Path,
    scan: &parse::Scan,
    letters: &mut BTreeMap<String, BTreeSet<String>>,
) -> Result<()> {
    // § p3d0xmb3t.b@rpexz
    let held = crate::base::published(ws).and_then(|base| match base {
        Some(base) => Ok(Some((
            crate::published::at(root, &base)?,
            ws.held_letters(root)?,
        ))),
        None => Ok(None),
    });
    let held = held.context(
        "`fix` gives a `(+)` clause a letter the published history never held for its law, so it reads that history",
    )?;
    let Some((published, history)) = held else {
        return Ok(());
    };
    for law in &scan.laws {
        let used = letters.entry(law.id.clone()).or_default();
        if let Some(burned) = published.letters_of(law) {
            used.extend(burned);
        }
        for id in std::iter::once(&law.id).chain(&law.aliases) {
            used.extend(history.get(id).into_iter().flatten().cloned());
        }
    }
    Ok(())
}

fn resolve_law_id(token: &str, name_to_id: &BTreeMap<String, String>) -> String {
    if let Some(name) = token.strip_prefix('+') {
        name_to_id
            .get(name)
            .cloned()
            .unwrap_or_else(|| format!("+{name}"))
    } else {
        token.to_string()
    }
}

/// The single letter after the last one the law writes or burned, so a `(+)` written last
/// lands in letter order and a letter left free by a deleted clause is never given again. A
/// compound letter is a child of its prefix, so `(aa)` after `(z)` would read as nested under
/// `(a)`: past `(z)` there is none.
pub fn next_free_letter(used: &BTreeSet<String>) -> Option<String> {
    let last = used.iter().filter_map(|l| l.bytes().next()).max();
    let first = last.map_or(b'a', |b| b + 1);
    (first..=b'z').next().map(|b| (b as char).to_string())
}

// § one pxb8k3rpp.b@1075h, p3d0xmb3t.b@r2wd0
fn assign_provisional_letters(
    rel: &Path,
    body: &str,
    name_to_id: &BTreeMap<String, String>,
    letters: &mut BTreeMap<String, BTreeSet<String>>,
) -> Result<(String, Vec<String>)> {
    let mut actions = Vec::new();
    let mut current_law: Option<String> = None;
    let ended_nl = body.ends_with('\n');
    let mut out: Vec<String> = Vec::new();
    let lines: Vec<&str> = body.lines().collect();
    let fence = parse::fence_mask(&lines);
    // Whether the lines read so far still attach to the head of the law, as the parser reads
    // them, so a table opening here letters its rows, and whether the table being read does.
    let mut head_owned = false;
    let mut rows_letter: Option<bool> = None;
    let mut prev_blank = false;
    for (idx, line) in lines.into_iter().enumerate() {
        if fence[idx] {
            out.push(line.to_string());
            continue;
        }
        if SECTION_BREAK_RE.is_match(line) {
            current_law = None;
            out.push(line.to_string());
            continue;
        }
        if let Some(caps) = HEAD_RE.captures(line) {
            let token = caps
                .get(1)
                .or(caps.get(2))
                .or(caps.get(3))
                .unwrap()
                .as_str();
            current_law = Some(resolve_law_id(token, name_to_id));
            (head_owned, rows_letter, prev_blank) = (true, None, false);
            out.push(line.to_string());
            continue;
        }
        let row = line.trim_start().starts_with('|');
        if !row {
            rows_letter = None;
        }
        let item = PROVISIONAL_CLAUSE_RE.is_match(line) || LETTERED_ITEM_RE.is_match(line);
        let letters_rows = row && *rows_letter.get_or_insert(head_owned);
        if line.trim().is_empty() {
            prev_blank = true;
        } else {
            let indent = line.len() - line.trim_start().len();
            let lettering = item || (letters_rows && LETTERED_ROW_RE.is_match(line));
            if lettering || line.starts_with('#') || (prev_blank && !row && indent < 2) {
                head_owned = false;
            }
            prev_blank = false;
        }
        let provisional = if letters_rows {
            PROVISIONAL_ROW_RE.captures(line)
        } else if row {
            None
        } else {
            PROVISIONAL_CLAUSE_RE.captures(line)
        };
        if let Some(target) = &current_law {
            if let Some(caps) = provisional {
                let used = letters.entry(target.clone()).or_default();
                let Some(letter) = next_free_letter(used) else {
                    bail!(
                        "{}:{}: § {target} has no single letter left for a `(+)` clause: it writes or burned (z), and a `(+)` takes the letter after the last. Declare a successor law, or write the clause as a compound under the letter it narrows.",
                        rel.display(),
                        idx + 1
                    );
                };
                used.insert(letter.clone());
                actions.push(format!("LETTER {target}.{letter}"));
                let prefix = caps.get(1).map(|m| m.as_str()).unwrap_or("");
                let (draft, space) = (&caps[2], caps.get(3).map(|m| m.as_str()).unwrap_or(" "));
                let rest = line[caps.get(0).unwrap().end()..].trim_start();
                out.push(format!("{prefix}({letter}){draft}{space}{rest}"));
                continue;
            }
        }
        out.push(line.to_string());
    }
    let mut text = out.join("\n");
    if ended_nl {
        text.push('\n');
    }
    Ok((text, actions))
}

/// `body` with the path of each cite written from `source_rel` to the note that declares its law,
/// a qualified one to the note of its project, but in a carrying sentence, whose id hashes its
/// link paths, and where `Around::quotes` says no pointer is rewritten.
fn rewrite_cite_paths(
    body: &str,
    source_rel: &Path,
    id_to_path: &BTreeMap<String, PathBuf>,
    around: &Around<'_>,
) -> String {
    // § eh0rt4jyr@4nwh2
    let in_ws = |key: &str, rel: &Path| workspace::in_workspace(key, rel);
    let mut kept: Option<Vec<(usize, usize)>> = None;
    let mut out = String::with_capacity(body.len());
    let mut last = 0;
    for caps in CITE_LINK_RE.captures_iter(body) {
        let current = match QCITE_RE.captures(caps[1].trim()) {
            Some(q) if q[2] != caps[4] => None,
            Some(q) => around
                .others
                .get(&q[1])
                .and_then(|ids| ids.get(&q[2]))
                .map(|to| relative_link_path(&in_ws(around.own, source_rel), &in_ws(&q[1], to))),
            None => id_to_path
                .get(&caps[4])
                .filter(|to| !(caps[2].trim().is_empty() && *to == source_rel))
                .map(|to| relative_link_path(source_rel, to)),
        };
        let (Some(current), Some(path)) = (current, caps.get(2)) else {
            continue;
        };
        if path.as_str().trim() == current {
            continue;
        }
        let kept = kept.get_or_insert_with(|| {
            let mut kept = around.quotes(source_rel, body);
            let heads = lines_at(body).filter(|(_, line)| HEAD_RE.is_match(line));
            kept.extend(heads.map(|(start, line)| (start, start + line.len())));
            kept
        });
        let whole = caps.get(0).expect("whole match");
        let ends = [whole.start(), whole.end() - 1];
        if kept
            .iter()
            .any(|(from, to)| ends.iter().any(|at| (from..to).contains(&at)))
        {
            continue;
        }
        out.push_str(&body[last..path.start()]);
        out.push_str(&current);
        last = path.end();
    }
    out.push_str(&body[last..]);
    out
}

/// A bare id a reader cannot follow becomes a link to its law. Only ids the tree
/// declares are touched, so an ordinary nine-letter word is never rewritten. The carrying
/// sentence of a law minted before this run, not in `minted`, is left as written: the link
/// would remint it. So is each line `quotes` holds whole.
fn link_bare_ids(
    body: &str,
    source_rel: &Path,
    id_to_path: &BTreeMap<String, PathBuf>,
    minted: &BTreeSet<&String>,
    quotes: &[(usize, usize)],
) -> String {
    // § nth5nbchz.d@amnm6
    let mut out = Vec::new();
    for (start, line) in lines_at(body) {
        let settled = minted_head(line).is_some_and(|id| !minted.contains(&id));
        if settled || quotes.contains(&(start, start + line.len())) {
            out.push(line.to_string());
            continue;
        }
        let masked: Vec<(usize, usize)> = NOT_BARE_RES
            .iter()
            .flat_map(|re| re.find_iter(line).map(|m| (m.start(), m.end())))
            .collect();
        let mut next = String::with_capacity(line.len());
        let mut last = 0;
        for caps in BARE_ID_RE.captures_iter(line) {
            let m = caps.get(0).unwrap();
            if masked.iter().any(|(a, b)| m.start() < *b && m.end() > *a) {
                continue;
            }
            let id = &caps[1];
            let Some(target) = id_to_path.get(id) else {
                continue;
            };
            let path = match source_rel == target {
                true => String::new(),
                false => relative_link_path(source_rel, target),
            };
            next.push_str(&line[last..m.start()]);
            next.push_str(&format!("[{id}{}]({path}#{id})", &caps[2]));
            last = m.end();
        }
        next.push_str(&line[last..]);
        out.push(next);
    }
    out.join("\n")
}

fn relative_link_path(from_file: &Path, to_file: &Path) -> String {
    let from_dir = from_file.parent().unwrap_or_else(|| Path::new(""));
    let from = from_dir.components().collect::<Vec<_>>();
    let to = to_file.components().collect::<Vec<_>>();
    let mut common = 0usize;
    while common < from.len() && common < to.len() && from[common] == to[common] {
        common += 1;
    }
    let mut rel = PathBuf::new();
    for _ in common..from.len() {
        rel.push("..");
    }
    for comp in to.iter().skip(common) {
        rel.push(comp.as_os_str());
    }
    crate::walk::slashed(&rel)
}

/// Why `law`, which `base` holds as `held`, fails a comparing `check` and takes no new id when it
/// is struck there: its strike is terminal, so its text reads as `base` wrote it, and only a
/// scheme change may move its id.
pub(crate) fn struck_text_moved(held: &parse::Law, law: &parse::Law, base: &str) -> Option<String> {
    // § sh08cg85f.o@wkg9s
    if !held.struck {
        return None;
    }
    let at = format!("{}:{}: § {}", law.loc.path.display(), law.loc.line, law.id);
    if !law.struck {
        return Some(format!(
            "{at} is active, and {base} holds it struck: a published strike is terminal. Strike it again, and write the reversal as a successor law, reworded."
        ));
    }
    (hash::pin_canon(&law.pin_text()) != hash::pin_canon(&held.pin_text())).then(|| {
        format!(
            "{at}, which {base} holds struck, reads otherwise between its tildes or in what its head holds below it: a published strike keeps its text. Restore the struck text as {base} wrote it."
        )
    })
}

/// Why a struck law whose sentence no longer hashes its id takes no new id: it was reworded as
/// it was struck, unless the base holds the same text, which only a scheme change re-mints.
pub(crate) fn struck_reworded(held: Option<&parse::Law>, law: &parse::Law) -> Option<String> {
    // § sh08cg85f.p@rr2fs
    if !law.struck || hash::verify_id(&law.name, &law.id) {
        return None;
    }
    let same = held.is_some_and(|held| hash::mint_id(&held.name) == hash::mint_id(&law.name));
    (!same).then(|| {
        format!(
            "{}:{}: § {} is struck, and its sentence no longer hashes its id: a struck law keeps the text it was minted for. Restore that text, strike it as written, and write the new wording as a successor law.",
            law.loc.path.display(),
            law.loc.line,
            law.id
        )
    })
}

fn plan_scheme_remint(
    ws: &Workspace,
    project: &ProjectRef,
    base: Option<&str>,
) -> Result<ResolvePlan> {
    // § d1bc2zca5.f@pdpph
    let root = project.dir.as_path();
    let scan = parse::scan_root(root)?;
    let base_tree = base
        .map(|base| crate::published::at(root, base))
        .transpose()?;
    let published = base_tree
        .as_ref()
        .map_or_else(BTreeSet::new, |tree| tree.keys());
    let mut actions = Vec::new();
    let warnings = Vec::new();
    let mut remap: BTreeMap<String, String> = BTreeMap::new();
    // § cmx8g7zp2.a@r1n26
    // A law that keeps its id owns it, so a remint onto it is a duplicate.
    let mut owners: BTreeMap<String, String> = scan
        .laws
        .iter()
        .filter(|law| !hash::is_provisional_id(&law.id) && hash::mint_id(&law.name) == law.id)
        .map(|law| {
            (
                law.id.clone(),
                format!("{}:{}", law.loc.path.display(), law.loc.line),
            )
        })
        .collect();
    // § end cmx8g7zp2.a

    for law in &scan.laws {
        if hash::is_provisional_id(&law.id) {
            continue;
        }
        let held = base_tree.as_ref().and_then(|tree| tree.law_of(law));
        if let Some(refusal) = held.and_then(|held| struck_text_moved(held, law, "the base")) {
            bail!("{refusal}");
        }
        let new_id = hash::mint_id(&law.name);
        if new_id == law.id {
            continue;
        }
        if let Some(refusal) = struck_reworded(held, law) {
            bail!("{refusal}");
        }
        if let Some(loc) = owners.get(&new_id) {
            bail!(
                "§ {} at {}:{} would remint to {new_id}, which the law at {loc} carries or mints too: a duplicate id is refused. Reword one of the two carrying sentences.",
                law.id,
                law.loc.path.display(),
                law.loc.line
            );
        }
        owners.insert(
            new_id.clone(),
            format!("{}:{}", law.loc.path.display(), law.loc.line),
        );
        actions.push(format!("REMINT {} -> {new_id} ({})", law.id, law.name));
        remap.insert(law.id.clone(), new_id);
    }

    if remap.is_empty() {
        return Ok(ResolvePlan {
            writes: WritePlan { writes: Vec::new() },
            actions,
            warnings,
            others: Vec::new(),
        });
    }
    let Remap { mut plan, mut kept } = plan_remap(root, remap.clone())?;
    let mut warnings = warnings;
    // § one tavfa9ps9.g@zjfrt
    for other in ws.local().into_iter().filter(|o| o.key != project.key) {
        let theirs = plan_remap_qualified(&other.dir, &project.key, &remap)?;
        kept.extend(theirs.kept);
        warnings.extend(
            theirs
                .plan
                .warnings
                .iter()
                .filter(|w| w.starts_with("CITE "))
                .map(|w| format!("[{}] {w}", other.key)),
        );
        if !theirs.plan.writes.writes.is_empty() {
            plan.others.push((other.clone(), theirs.plan.writes));
        }
    }
    warnings.extend(
        plan.warnings
            .iter()
            .filter(|w| w.starts_with("CITE "))
            .cloned(),
    );
    // § cmx8g7zp2.d@hzgmv
    let keeps = |id: &String| published.contains(id) || kept.contains(id);
    let anchored: Vec<String> = scan
        .laws
        .iter()
        .filter_map(|law| {
            let new_id = remap.get(&law.id)?;
            let keeper = scan
                .laws
                .iter()
                .find(|other| other.id == *new_id && remap.contains_key(new_id) && keeps(new_id))?;
            Some(format!(
                "§ {} at {}:{} would remint to {new_id}, which § {} at {}:{} keeps as an alias anchor once reminted",
                law.id,
                law.loc.path.display(),
                law.loc.line,
                keeper.id,
                keeper.loc.path.display(),
                keeper.loc.line
            ))
        })
        .collect();
    if !anchored.is_empty() {
        bail!(
            "{}: an alias anchor is a taken id, and a marker or a cite of it resolves to the law that keeps it. Reword the carrying sentence.",
            anchored.join(", ")
        );
    }
    // § end cmx8g7zp2.d
    // § n78k6apjw.g@87cbf
    let minting: BTreeMap<String, String> = scan
        .laws
        .iter()
        .filter_map(|law| {
            let new_id = remap.get(&law.id)?;
            (!law.aliases.contains(new_id)).then(|| (format!("§ {}", law.id), new_id.clone()))
        })
        .collect();
    refuse_taken_ids(ws, root, &scan, &minting)?;
    // § end n78k6apjw.g
    for law in &scan.laws {
        // § b73qzqyt9@j5jt6
        let Some(new_id) = remap.get(&law.id) else {
            continue;
        };
        let keep = published.contains(&law.id) || kept.contains(&law.id);
        let back = law.aliases.contains(new_id);
        if !keep && !back {
            continue;
        }
        let Some((_, text)) = plan
            .writes
            .writes
            .iter_mut()
            .find(|(rel, _)| *rel == law.loc.path)
        else {
            bail!(
                "{}: the remint of § {} rewrote no head",
                law.loc.path.display(),
                law.id
            );
        };
        // § n78k6apjw.e@fexds
        if back {
            *text = crate::accept::drop_alias(text, law.loc.line, new_id)?;
        }
        // § end n78k6apjw.e
        if !keep {
            continue;
        }
        *text = crate::accept::add_alias(text, law.loc.line, new_id, &law.id)?;
        actions.push(format!(
            "ALIAS {} keeps #{}",
            law.loc.path.display(),
            law.id
        ));
    }
    plan.actions = actions;
    plan.warnings = warnings;
    Ok(plan)
}

// § one xnsbksxv6.a@z6sqe, tavfa9ps9.g@drhpp
pub fn plan_remap(root: &Path, remap: BTreeMap<String, String>) -> Result<Remap> {
    let mut actions: Vec<String> = remap
        .iter()
        .map(|(old, new)| format!("REMAP {old} -> {new}"))
        .collect();
    actions.sort();
    // An id qualified by a project path names that project's law, not this one.
    let mut remap = rewrite_project(root, &remap, &|text: &str, old: &str, new: &str| {
        replace_token(text, old, new, |c| c != ':')
    })?;
    remap.plan.actions = actions;
    Ok(remap)
}

/// A remap and the old ids it left in a carrying sentence of another law.
pub struct Remap {
    pub plan: ResolvePlan,
    /// Each reminted id a carrying sentence still cites: its law keeps it as an alias anchor
    /// so the cite resolves.
    pub kept: BTreeSet<String>,
}

type Rewrite<'a> = &'a dyn Fn(&str, &str, &str) -> String;

/// Every file of the project with each old id of `remap` written new by `rewrite`, except in
/// the carrying sentence of a law, whose words its id hashes: there only the head before the
/// sentence is rewritten, and each old id the sentence cites is named and kept.
fn rewrite_project(
    root: &Path,
    remap: &BTreeMap<String, String>,
    rewrite: Rewrite<'_>,
) -> Result<Remap> {
    // § b73qzqyt9.c@zjs34
    let mut writes = Vec::new();
    let mut warnings = Vec::new();
    let mut kept = BTreeSet::new();
    // A remint may give one law the id another leaves in the same run, so every pair moves at
    // once: through a stand-in token first whenever a new id is also an old one.
    let chained = remap.values().any(|new| remap.contains_key(new));
    let hops: Vec<(String, String, String)> = remap
        .iter()
        .enumerate()
        .map(|(n, (old, new))| (old.clone(), format!("silcrowremap{n}x{old}"), new.clone()))
        .collect();
    // One name may open another, so the search reads overlapping matches.
    let finder = aho_corasick::AhoCorasick::new(hops.iter().map(|(old, _, _)| old))?;
    let project = walk::Project::at(root)?;
    for rel in collect_rewrite_paths(root)? {
        let Ok(body) = crate::side::read_to_string(root.join(&rel)) else {
            continue;
        };
        // An id the file does not hold rewrites nothing in it, and a remint in a monorepo reads
        // every file of every project.
        let held: BTreeSet<usize> = finder
            .find_overlapping_iter(&body)
            .map(|hit| hit.pattern().as_usize())
            .collect();
        if held.is_empty() {
            continue;
        }
        let hops: Vec<_> = held.iter().map(|&at| &hops[at]).collect();
        let all = |text: &str| {
            if !chained {
                return hops.iter().fold(text.to_string(), |acc, (old, _, new)| {
                    rewrite(&acc, old, new)
                });
            }
            let held = hops.iter().fold(text.to_string(), |acc, (old, hop, _)| {
                rewrite(&acc, old, hop)
            });
            hops.iter()
                .fold(held, |acc, (_, hop, new)| rewrite(&acc, hop, new))
        };
        let markdown = crate::marker::is_markdown(&rel);
        let fenced = crate::marker::fenced_lines(markdown, &body);
        let literal = if markdown {
            Vec::new()
        } else {
            crate::span::unmarked_lines(&rel, &body, None)
        };
        let laws = match project.is_note(&rel) {
            true => parse::scan_text(&rel, &body).laws,
            false => Vec::new(),
        };
        // A provisional name is gone once it is minted, so struck text takes the id it gets.
        let struck = match remap.keys().any(|old| hash::is_provisional_id(old)) {
            true => BTreeSet::new(),
            false => struck_lines(&laws).remove(&rel).unwrap_or_default(),
        };
        let heads: BTreeMap<usize, String> = laws
            .into_iter()
            .map(|law| (law.loc.line - 1, law.id))
            .collect();
        let cited = |text: &str| -> Vec<(&String, &String)> {
            let named = hops.iter().map(|(old, _, new)| (old, new));
            named
                .filter(|(old, new)| rewrite(text, old, new) != text)
                .collect()
        };
        let mut lines = Vec::new();
        for (idx, line) in body.split('\n').enumerate() {
            let Some(law) = heads.get(&idx) else {
                if struck.contains(&idx) {
                    kept.extend(cited(line).into_iter().map(|(old, _)| old.clone()));
                    lines.push(line.to_string());
                    continue;
                }
                // § xnsbksxv6.a@v0tf4
                let pointer = if markdown {
                    !fenced.get(idx).copied().unwrap_or(false)
                } else {
                    // § xs2e8kj86.a@693pb
                    // A marker that names a provisional law is shaped as one, and its mint
                    // rewrites it.
                    !literal.get(idx).copied().unwrap_or(false)
                        && (crate::marker::is_pointer_line(line)
                            || crate::marker::shaped_as_marker(line))
                };
                lines.push(if pointer {
                    // Backticks escape an id that must not move.
                    let spans = parse::code_spans(line).into_iter();
                    let spans: Vec<_> = spans.map(|span| (span.start, span.end)).collect();
                    rewrite_outside(line, 0, &spans, &all)
                } else {
                    line.to_string()
                });
                continue;
            };
            let split = HEAD_PREFIX_RE.find(line).map_or(0, |m| m.end());
            let (head, sentence) = line.split_at(split);
            for (old, new) in cited(sentence) {
                kept.insert(old.clone());
                if !struck.contains(&idx) {
                    warnings.push(format!(
                        "CITE {}:{}: the carrying sentence of § {law} cites {old}, left as written: rewriting it would remint § {law}. The law now § {new} keeps #{old} as an alias anchor: edit the cite, then run `silcrow accept {law}`.",
                        rel.display(),
                        idx + 1,
                    ));
                }
            }
            lines.push(format!("{}{sentence}", all(head)));
        }
        let next = lines.join("\n");
        if crate::write::changes(&body, &next) {
            warnings.push(format!("REWRITE {}", rel.display()));
            writes.push((rel, next));
        }
    }
    Ok(Remap {
        plan: ResolvePlan {
            writes: WritePlan { writes },
            actions: Vec::new(),
            warnings,
            others: Vec::new(),
        },
        kept,
    })
}

/// `text` with each `from` that stands as a whole token, after a character `before` admits,
/// written `to`.
fn replace_token(text: &str, from: &str, to: &str, before: impl Fn(char) -> bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (at, _) in text.match_indices(from) {
        let prev = text[..at].chars().next_back();
        let next = text[at + from.len()..].chars().next();
        let whole = prev.is_none_or(|c| !c.is_ascii_alphanumeric() && before(c))
            && next.is_none_or(|c| !c.is_ascii_alphanumeric());
        if whole && at >= last {
            out.push_str(&text[last..at]);
            out.push_str(to);
            last = at + from.len();
        }
    }
    out.push_str(&text[last..]);
    out
}

// § one z75jh6fxe@jptrj, tavfa9ps9.g@3kea2
/// In a project other than the one that declares them, only the pointers qualified with the
/// declaring project's path name its ids, the cite anchor included.
pub fn plan_remap_qualified(
    root: &Path,
    origin: &str,
    remap: &BTreeMap<String, String>,
) -> Result<Remap> {
    let rewrite = |text: &str, old: &str, new: &str| rewrite_qualified(origin, text, old, new);
    // silcrow:follow
    rewrite_project(root, remap, &rewrite)
}

/// `text` with each pointer qualified by project `origin` that names `old` written `new`, the
/// anchor of a cite included.
fn rewrite_qualified(origin: &str, text: &str, old: &str, new: &str) -> String {
    // Each form below holds the qualified id, and most lines hold none: no pattern to build.
    let qualified = format!("{origin}:{old}");
    if !text.contains(&qualified) {
        return text.to_string();
    }
    let project = regex::escape(origin);
    // A provisional name opens with `+`, which a pattern reads as a repeat.
    let old_re = regex::escape(old);
    let cite = Regex::new(&format!(
        r"\[((?:§\s*)?){project}:{old_re}((?:\.[a-z]+)?)\]\(([^)#]*)#{old_re}\b"
    ))
    .expect("qualified cite regex");
    let text = cite.replace_all(text, format!("[${{1}}{origin}:{new}${{2}}](${{3}}#{new}"));
    // A longer project path that ends in `origin`, `corelib:` for `lib:`, is another project.
    // § one zrsmexfjm.e@eekf8
    replace_token(&text, &qualified, &format!("{origin}:{new}"), |c| {
        !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '/' | '-'))
    })
}

pub fn collect_rewrite_paths(root: &Path) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for path in walk::decision_files(root)? {
        paths.push(path.strip_prefix(root).unwrap_or(&path).to_path_buf());
    }
    for path in walk::code_files(root)? {
        paths.push(path.strip_prefix(root).unwrap_or(&path).to_path_buf());
    }
    for path in walk::doc_files(root)? {
        paths.push(path.strip_prefix(root).unwrap_or(&path).to_path_buf());
    }
    if crate::side::is_file(root.join("AGENTS.md")) {
        paths.push(PathBuf::from("AGENTS.md"));
    }
    paths.sort();
    paths.dedup();
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_remap_rewrites_pointer_positions_only() {
        let x = hash::mint_id("Rule x holds.");
        let new = hash::mint_id("Rule x holds now.");
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("AGENTS.md"),
            "<silcrow notes=\"docs/decisions/**/*.md\">\n</silcrow>\n",
        )
        .unwrap();
        std::fs::create_dir_all(dir.path().join("docs/decisions")).unwrap();
        let note = format!(
            "# N\n\n**§ <a id=\"{x}\">{x}</a> Rule x holds now.**\n\n- (a) See [{x}](#{x}), not `{x}`.\n\n```\n// § {x}.a\n```\n"
        );
        std::fs::write(dir.path().join("docs/decisions/n.md"), &note).unwrap();
        std::fs::write(
            dir.path().join("lib.rs"),
            format!(
                "fn f() {{\n    // § {x}.a\n    log(\"REJECT {x} now\");\n    // § end {x}.a\n}}\n"
            ),
        )
        .unwrap();
        std::fs::write(
            dir.path().join("guide.md"),
            format!("Read § {x}, written `§ {x}`.\n\n<!-- § {x} -->\n"),
        )
        .unwrap();
        let remap = BTreeMap::from([(x.clone(), new.clone())]);
        let Remap { plan, .. } = plan_remap(dir.path(), remap).unwrap();
        let written: BTreeMap<_, _> = plan.writes.writes.into_iter().collect();
        assert_eq!(
            written[Path::new("docs/decisions/n.md")],
            format!(
                "# N\n\n**§ <a id=\"{new}\">{new}</a> Rule x holds now.**\n\n- (a) See [{new}](#{new}), not `{x}`.\n\n```\n// § {x}.a\n```\n"
            )
        );
        assert_eq!(
            written[Path::new("lib.rs")],
            format!("fn f() {{\n    // § {new}.a\n    log(\"REJECT {x} now\");\n    // § end {new}.a\n}}\n")
        );
        assert_eq!(
            written[Path::new("guide.md")],
            format!("Read § {new}, written `§ {x}`.\n\n<!-- § {new} -->\n")
        );
    }

    #[test]
    fn a_remap_moves_every_pair_at_once() {
        let [a, b, c] = ["A holds.", "B holds.", "C holds."].map(hash::mint_id);
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("AGENTS.md"),
            "<silcrow notes=\"docs/decisions/**/*.md\">\n</silcrow>\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("lib.rs"),
            format!("// § {a}\n// § {b}.a\n// § {c}\n"),
        )
        .unwrap();
        // Both orders of the ids: a chain read in map order and a swap.
        for remap in [
            BTreeMap::from([(a.clone(), b.clone()), (b.clone(), c.clone())]),
            BTreeMap::from([(c.clone(), b.clone()), (b.clone(), a.clone())]),
            BTreeMap::from([(a.clone(), c.clone()), (c.clone(), a.clone())]),
        ] {
            let Remap { plan, .. } = plan_remap(dir.path(), remap.clone()).unwrap();
            let moved = |id: &String| remap.get(id).unwrap_or(id).clone();
            assert_eq!(
                plan.writes.writes[0].1,
                format!(
                    "// § {}\n// § {}.a\n// § {}\n",
                    moved(&a),
                    moved(&b),
                    moved(&c)
                )
            );
        }
    }

    #[test]
    fn a_remap_leaves_other_carrying_sentences_valid() {
        let x = hash::mint_id("Rule x holds.");
        let new = hash::mint_id("Rule x holds now.");
        let y_sentence = format!("Rule y builds on {x}.");
        let y = hash::mint_id(&y_sentence);
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("AGENTS.md"),
            "<silcrow notes=\"docs/decisions/**/*.md\">\n</silcrow>\n",
        )
        .unwrap();
        std::fs::create_dir_all(dir.path().join("docs/decisions")).unwrap();
        let note = format!(
            "# N\n\n**§ <a id=\"{x}\">{x}</a> Rule x holds now.**\n\n**§ <a id=\"{y}\">{y}</a> {y_sentence}**\n\n- (a) See [{x}](#{x}).\n"
        );
        std::fs::write(dir.path().join("docs/decisions/n.md"), &note).unwrap();
        std::fs::write(
            dir.path().join("lib.rs"),
            format!("// § {x}\n// § lib:{x}\n"),
        )
        .unwrap();
        let remap = BTreeMap::from([(x.clone(), new.clone())]);
        let Remap { plan, kept } = plan_remap(dir.path(), remap).unwrap();
        assert_eq!(kept, BTreeSet::from([x.clone()]));
        let written: BTreeMap<_, _> = plan.writes.writes.into_iter().collect();
        let note = &written[Path::new("docs/decisions/n.md")];
        let scan = parse::scan_text(Path::new("docs/decisions/n.md"), note);
        for law in &scan.laws {
            assert_eq!(hash::mint_id(&law.name), law.id, "{note}");
        }
        assert!(note.contains(&format!("See [{new}](#{new})")), "{note}");
        assert!(
            plan.warnings.iter().any(|w| w.starts_with("CITE ")),
            "{:?}",
            plan.warnings
        );
        assert_eq!(
            written[Path::new("lib.rs")],
            format!("// § {new}\n// § lib:{x}\n"),
            "a qualified pointer names another project"
        );
    }

    fn around() -> Around<'static> {
        Around {
            own: ".",
            own_ids: BTreeSet::from(["abcdefgh1".to_string()]),
            others: BTreeMap::from([(
                "lib".to_string(),
                BTreeMap::from([(
                    "zzzzzzzz1".to_string(),
                    PathBuf::from("docs/decisions/n.md"),
                )]),
            )]),
            struck: BTreeMap::new(),
        }
    }

    #[test]
    fn qualifier_repair_skips_inline_code_and_fences() {
        let body = "See § zzzzzzzz1 and § .:abcdefgh1, not `§ zzzzzzzz1` or `§ .:abcdefgh1`.\n\n```\n§ zzzzzzzz1 § .:abcdefgh1\n```\n";
        let (out, actions) =
            repair_qualifiers(Path::new("docs/guide.md"), body, &around()).unwrap();
        assert_eq!(
            out,
            "See § lib:zzzzzzzz1 and § abcdefgh1, not `§ zzzzzzzz1` or `§ .:abcdefgh1`.\n\n```\n§ zzzzzzzz1 § .:abcdefgh1\n```\n"
        );
        assert_eq!(actions.len(), 2, "{actions:?}");
    }

    #[test]
    fn a_qualified_remap_rewrites_only_that_project_path() {
        let out = replace_token(
            "§ lib:abcdefgh1 § corelib:abcdefgh1 § a/lib:abcdefgh1 (§ lib:abcdefgh1)",
            "lib:abcdefgh1",
            "lib:zzzzzzzz1",
            |c| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '/' | '-')),
        );
        assert_eq!(
            out,
            "§ lib:zzzzzzzz1 § corelib:abcdefgh1 § a/lib:abcdefgh1 (§ lib:zzzzzzzz1)"
        );
    }

    #[test]
    fn replacement_pairs_cover_markers() {
        let pairs = replacement_pairs("runtime", "abcdefgh1", false);
        let marker = pairs
            .iter()
            .find(|(from, _)| from.starts_with("// "))
            .map(|(f, _)| f.as_str())
            .unwrap();
        assert!(marker.contains("+runtime"));
        assert!(!marker.contains("abcdefgh1"));
    }

    #[test]
    fn replacement_pairs_cover_explicit_ends() {
        let pairs = replacement_pairs("runtime", "abcdefgh1", false);
        assert!(pairs.contains(&("§ end +runtime".into(), "§ end abcdefgh1".into())));
    }

    #[test]
    fn replacement_pairs_use_anchor_in_decisions() {
        let pairs = replacement_pairs("runtime", "abcdefgh1", true);
        let declare = pairs
            .iter()
            .find(|(from, _)| from == "§ +runtime")
            .map(|(_, to)| to.clone())
            .unwrap();
        assert!(declare.contains("<a id=\"abcdefgh1\">"));
    }

    #[test]
    fn rewrite_stops_at_the_end_of_a_name() {
        let names = BTreeMap::from([
            ("p1".to_string(), "aaaaaaaa1".to_string()),
            ("p10".to_string(), "bbbbbbbb1".to_string()),
            ("cache".to_string(), "cccccccc1".to_string()),
            ("cache-ttl".to_string(), "dddddddd1".to_string()),
        ]);
        let body = "fn f() {\n    // § +p1.a\n    // § +p10.a\n    // § +cache\n    // § +cache-ttl\n    // § end +p1.a\n    // § end +p10.a\n}\n";
        let mut next = body.to_string();
        for (name, id) in &names {
            for (from, to) in replacement_pairs(name, id, false) {
                next = replace_name(&next, &from, &to);
            }
        }
        assert_eq!(
            next,
            "fn f() {\n    // § aaaaaaaa1.a\n    // § bbbbbbbb1.a\n    // § cccccccc1\n    // § dddddddd1\n    // § end aaaaaaaa1.a\n    // § end bbbbbbbb1.a\n}\n"
        );
        let note = "**§ +p1 One.**\n\n**§ +p10 Ten, see [+p1.a](#+p1) and [+p10](#+p10).**\n\n**§ +cache Cache.**\n\n**§ +cache-ttl Ttl.**\n";
        let mut next = note.to_string();
        for (name, id) in &names {
            for (from, to) in replacement_pairs(name, id, true) {
                next = replace_name(&next, &from, &to);
            }
        }
        assert_eq!(
            next,
            "**§ <a id=\"aaaaaaaa1\">aaaaaaaa1</a> One.**\n\n**§ <a id=\"bbbbbbbb1\">bbbbbbbb1</a> Ten, see [aaaaaaaa1.a](#aaaaaaaa1) and [bbbbbbbb1](#bbbbbbbb1).**\n\n**§ <a id=\"cccccccc1\">cccccccc1</a> Cache.**\n\n**§ <a id=\"dddddddd1\">dddddddd1</a> Ttl.**\n"
        );
    }

    #[test]
    fn next_free_letter_skips_used() {
        let used = BTreeSet::from(["a".into(), "aa".into(), "b".into(), "c".into()]);
        assert_eq!(next_free_letter(&used).as_deref(), Some("d"));
    }

    #[test]
    fn next_free_letter_never_fills_a_gap() {
        let used = BTreeSet::from(["a".into(), "c".into(), "f".into()]);
        assert_eq!(next_free_letter(&used).as_deref(), Some("g"));
        assert_eq!(next_free_letter(&BTreeSet::new()).as_deref(), Some("a"));
    }

    #[test]
    fn no_letter_is_free_after_z() {
        let used: BTreeSet<String> = (b'a'..=b'z').map(|b| (b as char).to_string()).collect();
        assert_eq!(next_free_letter(&used), None);
        let mut letters = BTreeMap::from([("abcdefgh1".to_string(), used)]);
        let body = "**§ abcdefgh1 A law.**\n\n- (+) New obligation.\n";
        let err =
            assign_provisional_letters(Path::new("n.md"), body, &BTreeMap::new(), &mut letters)
                .unwrap_err();
        assert!(err.to_string().contains("no single letter left"), "{err}");
    }

    #[test]
    fn a_provisional_clause_in_a_fence_is_not_lettered() {
        let mut letters = BTreeMap::new();
        let body = "**§ abcdefgh1 A law.**\n\n```\n- (+) Example.\n```\n\n- (+) Real.\n";
        let (out, actions) =
            assign_provisional_letters(Path::new("n.md"), body, &BTreeMap::new(), &mut letters)
                .unwrap();
        assert!(out.contains("```\n- (+) Example.\n```"), "{out}");
        assert!(out.contains("- (a) Real."), "{out}");
        assert_eq!(actions.len(), 1, "{actions:?}");
    }

    #[test]
    fn bare_id_becomes_a_link() {
        let id_to_path = BTreeMap::from([(
            "abcdefgh1".to_string(),
            PathBuf::from("docs/decisions/cli/list.md"),
        )]);
        let source = PathBuf::from("docs/decisions/verbs.md");
        let body = "See abcdefgh1.a and `abcdefgh1`, [abcdefgh1](cli/list.md#abcdefgh1), § abcdefgh1, standards.\n";
        assert_eq!(
            link_bare_ids(body, &source, &id_to_path, &BTreeSet::new(), &[]),
            "See [abcdefgh1.a](cli/list.md#abcdefgh1) and `abcdefgh1`, [abcdefgh1](cli/list.md#abcdefgh1), § abcdefgh1, standards.\n"
        );
        let head = "**§ <a id=\"abcdefgh2\">abcdefgh2</a> It logs abcdefgh1.**\n";
        assert_eq!(
            link_bare_ids(head, &source, &id_to_path, &BTreeSet::new(), &[]),
            head
        );
    }

    #[test]
    fn rewrite_cite_paths_updates_stale_location() {
        let id = "abcdefgh1";
        let id_to_path = BTreeMap::from([(
            id.to_string(),
            PathBuf::from("docs/decisions/cli/resolve.md"),
        )]);
        let source = PathBuf::from("docs/decisions/silcrow-design.md");
        let body = format!("[resolve](old/resolve.md#{id})");
        let out = rewrite_cite_paths(&body, &source, &id_to_path, &around());
        assert!(out.contains("cli/resolve.md#abcdefgh1"));
        assert!(!out.contains("old/resolve.md"));
    }

    #[test]
    fn rewrite_cite_paths_leaves_correct_path() {
        let id = "abcdefgh1";
        let id_to_path = BTreeMap::from([(
            id.to_string(),
            PathBuf::from("docs/decisions/cli/resolve.md"),
        )]);
        let source = PathBuf::from("docs/decisions/silcrow-design.md");
        let body = format!("[resolve](cli/resolve.md#{id})");
        let out = rewrite_cite_paths(&body, &source, &id_to_path, &around());
        assert_eq!(out, body);
    }

    #[test]
    fn a_provisional_row_of_a_lettered_table_is_lettered_and_a_label_row_is_not() {
        let mut letters = BTreeMap::from([("abcdefgh1".to_string(), BTreeSet::from(["a".into()]))]);
        let body = "**§ abcdefgh1 A law.**\n\n| Clause | Rule |\n| --- | --- |\n| (a) | One. |\n| (+) | Refunds below 10 are free. |\n\n- (+) An item.\n\n  | Row | Text |\n  | --- | --- |\n  | (+) | A label. |\n";
        let (out, actions) =
            assign_provisional_letters(Path::new("n.md"), body, &BTreeMap::new(), &mut letters)
                .unwrap();
        assert!(
            out.contains("| (b) | Refunds below 10 are free. |"),
            "{out}"
        );
        assert!(out.contains("- (c) An item."), "{out}");
        assert!(out.contains("| (+) | A label. |"), "{out}");
        assert_eq!(actions.len(), 2, "{actions:?}");
        let scan = parse::scan_text(Path::new("n.md"), &out);
        assert!(
            scan.laws[0]
                .clauses
                .iter()
                .any(|c| c.letter.as_deref() == Some("b") && c.text.contains("Refunds below 10")),
            "{:?}",
            scan.laws[0].clauses
        );
        assert!(scan.form_errors.is_empty(), "{:?}", scan.form_errors);
        let left = parse::scan_text(Path::new("n.md"), body);
        let lines: Vec<usize> = left.form_errors.iter().map(|e| e.loc.line).collect();
        assert_eq!(lines, [6, 8], "{:?}", left.form_errors);
    }

    #[test]
    fn assign_provisional_letters_under_the_law() {
        let mut letters = BTreeMap::from([(
            "abcdefgh1".to_string(),
            BTreeSet::from(["a".into(), "b".into()]),
        )]);
        let body = "**§ abcdefgh1 A law.**\n\n- (a) One.\n\n- (+) New obligation.\n";
        let (out, actions) =
            assign_provisional_letters(Path::new("n.md"), body, &BTreeMap::new(), &mut letters)
                .unwrap();
        assert!(out.contains("(c) New obligation."));
        assert!(actions.iter().any(|a| a.contains("abcdefgh1.c")));
    }

    mod props {
        use super::super::*;
        use crate::note_gen;
        use proptest::prelude::*;

        const NOTE: &str = "docs/decisions/note.md";

        fn prop_project(text: &str) -> tempfile::TempDir {
            let dir = tempfile::tempdir().unwrap();
            std::fs::create_dir_all(dir.path().join("docs/decisions")).unwrap();
            std::fs::write(
                dir.path().join("AGENTS.md"),
                "<silcrow notes=\"docs/decisions/**/*.md\">\nGraph: silcrow check.\n</silcrow>\n",
            )
            .unwrap();
            std::fs::write(dir.path().join(NOTE), text).unwrap();
            dir
        }

        /// One `fix` pass on the notes, applied, and the writes it planned.
        fn prop_fix(dir: &Path) -> Vec<(PathBuf, String)> {
            let ws = Workspace::discover(dir).unwrap();
            let project = ws.get(".").unwrap();
            let plan = plan_scoped(&ws, project, None).unwrap();
            for (rel, text) in &plan.writes.writes {
                std::fs::write(dir.join(rel), text).unwrap();
            }
            plan.writes.writes
        }

        fn prop_sentence(law: &parse::Law) -> String {
            let name = if hash::is_provisional_id(&law.id) {
                law.name.replace(&format!("§ {}", law.id), "")
            } else {
                law.name.clone()
            };
            hash::canonicalise(&name)
        }

        type PinTexts = Vec<(String, String, bool, Vec<(String, String, bool)>)>;

        fn prop_texts(text: &str) -> PinTexts {
            parse::scan_text(Path::new(NOTE), text)
                .laws
                .iter()
                .map(|law| {
                    let clauses = law
                        .clauses
                        .iter()
                        .map(|al| {
                            (
                                al.letter.clone().unwrap(),
                                hash::pin_canon(&al.pin_body()),
                                al.struck,
                            )
                        })
                        .collect();
                    (
                        prop_sentence(law),
                        hash::pin_canon(&law.body),
                        law.struck,
                        clauses,
                    )
                })
                .collect()
        }

        proptest! {
            #![proptest_config(ProptestConfig {
                cases: 64,
                failure_persistence: None,
                ..ProptestConfig::default()
            })]

            #[test]
            fn fix_is_idempotent(note in note_gen::gen_note(true, false)) {
                let dir = prop_project(&note.render().text);
                prop_fix(dir.path());
                let again = prop_fix(dir.path());
                prop_assert!(again.is_empty(), "second pass rewrote {:?}", again);
            }

            #[test]
            fn fix_keeps_canonical_clause_text(note in note_gen::gen_note(true, false)) {
                let text = note.render().text;
                let dir = prop_project(&text);
                prop_fix(dir.path());
                let fixed = crate::side::read_to_string(dir.path().join(NOTE)).unwrap();
                prop_assert_eq!(prop_texts(&fixed), prop_texts(&text), "\n{}\n---\n{}", text, fixed);
            }
        }
    }
}
