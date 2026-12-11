use anyhow::{bail, Context, Result};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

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
    // § fxas3vhge.c@5mxdf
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
            // § sh08cg85f.p@0ar15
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
    // § tavfa9ps9.f@nrmcf
    let qualified: Vec<(&String, BTreeMap<&String, &String>)> = scans
        .scans
        .iter()
        .map(|(key, theirs)| {
            let current = theirs
                .laws
                .iter()
                .filter(|law| !hash::is_provisional_id(&law.id))
                .flat_map(|law| law.aliases.iter().map(move |a| (a, &law.id)))
                .collect();
            (key, current)
        })
        .filter(|(_, current): &(_, BTreeMap<_, _>)| !current.is_empty())
        .collect();
    // § end tavfa9ps9.f
    let one_line = aliases.as_ref().map(|(re, _)| on_one_line(re));
    let scope: Vec<PathBuf> = decision_paths_for_scope(root, staged_only)?
        .into_iter()
        .map(|p| p.strip_prefix(root).unwrap_or(&p).to_path_buf())
        .collect();
    let declared_paths = build_id_to_path(&scan, &BTreeMap::new());
    let mut name_heads: BTreeMap<&str, String> = BTreeMap::new();
    for law in &scan.laws {
        // The head mints the id. A cite of `§ +name` elsewhere carries no sentence.
        let Some(name) = law.id.strip_prefix('+') else {
            continue;
        };
        if !scope.contains(&law.loc.path) {
            continue;
        }
        // § fxas3vhge.a@y7nv5
        let here = format!("{}:{}", law.loc.path.display(), law.loc.line);
        if let Some(first) = name_heads.get(name) {
            bail!(
                "{here}: § +{name} is also the provisional name of the head at {first}: a name is unique within the change. Rename one of the two."
            );
        }
        name_heads.insert(name, here.clone());
        // § end fxas3vhge.a
        // The cite is rewritten to the current id below, so the id hashes the sentence as written.
        // § nth5nbchz.d@ye8bq
        let carrying = link_bare_ids(
            &current_ids(&law.name.replace(&format!("§ +{name}"), ""), &aliases),
            &law.loc.path,
            &declared_paths,
            &BTreeSet::new(),
        );
        // § end nth5nbchz.d
        if hash::canonicalise(&carrying).is_empty() {
            bail!(
                "{}:{}: provisional § +{name} has no carrying sentence",
                law.loc.path.display(),
                law.loc.line
            );
        }
        // § sh08cg85f.b@qhjpk
        let id = hash::mint_id(&carrying);
        // § one cmx8g7zp2.a@v3d3h, n78k6apjw.b@tq4st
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
        if let (Some((re, current)), Some(one)) = (&aliases, &one_line) {
            let minted: BTreeSet<&String> = name_to_id.values().collect();
            let mut lines = Vec::new();
            // § one tavfa9ps9.f@693p8, b73qzqyt9.b@pnnx3
            for (idx, line) in next.split('\n').enumerate() {
                let re = match crate::marker::opens_one(line) {
                    true => one,
                    false => re,
                };
                let head = HEAD_RE
                    .captures(line)
                    .and_then(|c| c.get(1).or(c.get(3)))
                    .map(|m| m.as_str().to_string())
                    .filter(|id| !minted.contains(id));
                // A struck law keeps the text it was minted for, the cite of an alias included.
                if head.is_some() && parse::mask_inline_code(line).contains("~~") {
                    lines.push(line.to_string());
                    continue;
                }
                if let (Some(id), Some(caps)) = (&head, re.captures(line)) {
                    warnings.push(format!(
                        "ALIAS {}:{}: the carrying sentence of § {id} cites {}, an alias of § {}. Rewriting it would remint § {id}: edit the cite, then run `silcrow accept {id}`.",
                        rel.display(),
                        idx + 1,
                        &caps[2],
                        current[&caps[2]]
                    ));
                    lines.push(line.to_string());
                    continue;
                }
                let rewritten = re.replace_all(line, |caps: &regex::Captures| {
                    let id = &current[&caps[2]];
                    actions.push(format!("CURRENT {} -> {id} in {}", &caps[2], rel.display()));
                    format!("{}{id}", &caps[1])
                });
                lines.push(rewritten.into_owned());
            }
            next = lines.join("\n");
        }
        if !qualified.is_empty() {
            // § tavfa9ps9.f@380eb
            let mut lines = Vec::new();
            for (idx, line) in next.split('\n').enumerate() {
                let head = HEAD_RE
                    .captures(line)
                    .and_then(|c| c.get(1).or(c.get(3)))
                    .map(|m| m.as_str().to_string());
                // A struck law keeps the text it was minted for, the cite of an alias included.
                if head.is_some() && parse::mask_inline_code(line).contains("~~") {
                    lines.push(line.to_string());
                    continue;
                }
                let mut out = line.to_string();
                for (key, current) in &qualified {
                    for (alias, id) in current {
                        if !out.contains(&format!("{key}:{alias}")) {
                            continue;
                        }
                        let moved = rewrite_qualified(key, &out, alias, id);
                        if moved == out {
                            continue;
                        }
                        if let Some(head) = &head {
                            warnings.push(format!(
                                "ALIAS {}:{}: the carrying sentence of § {head} cites {key}:{alias}, an alias of § {key}:{id}. Rewriting it would remint § {head}: edit the cite, then run `silcrow accept {head}`.",
                                rel.display(),
                                idx + 1,
                            ));
                            continue;
                        }
                        actions.push(format!(
                            "CURRENT {key}:{alias} -> {key}:{id} in {}",
                            rel.display()
                        ));
                        out = moved;
                    }
                }
                lines.push(out);
            }
            next = lines.join("\n");
            // § end tavfa9ps9.f
        }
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

/// The draft state each law head or clause line of a note takes once a marker of the project
/// names its draft, by note and 1-based line, with its address: a named address drops its `?`,
/// and a draft law that drops its own keeps each clause no marker names a draft.
type DraftLines = BTreeMap<PathBuf, BTreeMap<usize, (bool, String)>>;

fn named_drafts(scan: &parse::Scan, own: &str) -> DraftLines {
    // § t4mm4dk9z@drdsx
    let aliases: BTreeMap<&str, &str> = scan
        .laws
        .iter()
        .flat_map(|law| law.aliases.iter().map(|a| (a.as_str(), law.id.as_str())))
        .collect();
    let named: BTreeSet<(&str, Option<&str>)> = scan
        .pointers
        .iter()
        .filter(|p| p.kind == parse::PointerKind::Implements)
        .filter(|p| p.project.as_deref().is_none_or(|key| key == own))
        .filter_map(|p| match &p.target {
            parse::Target::Stable { id, letter } => Some((
                aliases.get(id.as_str()).copied().unwrap_or(id.as_str()),
                letter.as_deref(),
            )),
            parse::Target::Display { .. } => None,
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
        // § one sh08cg85f.c@q9f1m
        if law.draft {
            if !named.contains(&(law.id.as_str(), None)) && !clauses.iter().any(|c| c.2) {
                continue;
            }
            lines.insert(law.loc.line, (false, law.id.clone()));
        }
        // § one t4mm4dk9z.a@zt892, pxb8k3rpp.c@8kvev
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

// § one cmx8g7zp2.d@4q93m, n78k6apjw.i@qg514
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

// § one cmx8g7zp2.b@f8chq, n78k6apjw.g@v1nqn, n78k6apjw.h@w6ygj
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

/// An active clause written by hand on a letter the comparison point holds struck or as a
/// tombstone, or that the history of the default branch wrote up to the point and the point no
/// longer does, is refused as a taken id is: the letter would name a second obligation. A
/// shallow clone cuts that history, so there the comparing `check` judges the letter.
fn refuse_burned_letters(ws: &Workspace, root: &Path, scan: &parse::Scan) -> Result<()> {
    // § pxb8k3rpp.o@vk2mp
    if crate::side::is_shallow(root) {
        return Ok(());
    }
    let head = crate::git::git(root)
        .args(["rev-parse", "--verify", "-q", "HEAD"])
        .output()?;
    // With no lettered active clause no letter is judged, and the point and its history, which
    // a shallow clone cuts, go unread.
    let lettered = scan
        .laws
        .iter()
        .flat_map(|law| &law.clauses)
        .any(|c| !c.struck && c.letter.is_some());
    if !head.status.success() || !lettered {
        return Ok(());
    }
    let Some(base) = crate::base::published(ws)? else {
        return Ok(());
    };
    let published = crate::published::at(root, &base)?;
    // Up to the point alone: a letter the default branch wrote after it is new to this
    // branch, not deleted, and a merge brings it in unchanged.
    let history = crate::published::held_letters(root, &ws.held_point(&base)?)?;
    let mut burned = Vec::new();
    for law in &scan.laws {
        let Some(then) = published.law_of(law) else {
            continue;
        };
        for clause in law.clauses.iter().filter(|c| !c.struck) {
            let Some(letter) = &clause.letter else {
                continue;
            };
            let taken = match then
                .clauses
                .iter()
                .find(|c| c.letter.as_ref() == Some(letter))
            {
                Some(was) => was.struck,
                None => std::iter::once(&then.id)
                    .chain(&then.aliases)
                    .any(|id| history.get(id).is_some_and(|held| held.contains(letter))),
            };
            if taken {
                burned.push(format!(
                    "{}:{}: § {}.{letter}",
                    clause.loc.path.display(),
                    clause.loc.line,
                    law.id
                ));
            }
        }
    }
    if !burned.is_empty() {
        bail!(
            "{}: an active clause on a letter the default branch held struck, as a tombstone or since deleted, and a letter never takes another meaning. Write it struck or as the tombstone `- (<letter>) **Retired.**` again, and give the new clause the letter `(+)`.",
            burned.join(", ")
        );
    }
    // § end pxb8k3rpp.o
    Ok(())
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
    let mut cites = Vec::new();
    for (name, id) in name_to_id {
        // § fxas3vhge.b@kc8ej
        // A cite's link text takes the bare id, never the anchored head that `§ +name` takes
        // in a note, and its anchor names the id whether it was written `#+name` or `#name`.
        let cite = Regex::new(&format!(
            r"\[(§\s*)?\+{name}((?:\.[a-z]+)?)\]\(([^)#]*)#\+?{name}\)",
            name = regex::escape(name)
        ))?;
        cites.push((cite, format!("[${{1}}{id}${{2}}](${{3}}#{id})")));
    }
    let named = name_to_id
        .keys()
        .any(|name| next.contains(&format!("+{name}")));
    if named {
        next = outside_literals(rel, &next, |mut code: String| {
            for (cite, to) in &cites {
                code = cite.replace_all(&code, to.as_str()).into_owned();
            }
            for (name, id) in name_to_id {
                for (from, to) in replacement_pairs(name, id, anchor) {
                    if code.contains(&from) {
                        code = replace_name(&code, &from, &to);
                    }
                }
            }
            // § fxas3vhge.c@t6mcd
            code.split_inclusive('\n')
                .map(|line| match crate::marker::opens_one(line.trim_end()) {
                    true => name_to_id
                        .iter()
                        .fold(line.to_string(), |line, (name, id)| {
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
    let rewritten = rewrite_cite_paths(&next, rel, id_to_path);
    if rewritten != next {
        next = rewritten;
    }
    next = rewrite_qualified_cite_paths(&next, rel, around);
    if anchor {
        let minted: BTreeSet<&String> = name_to_id.values().collect();
        next = link_bare_ids(&next, rel, id_to_path, &minted);
    }
    if anchor {
        // § dvd9ggj68@xj1mq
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
    // § x2btw6k6f.b@j988c
    let mut actions = Vec::new();
    let mut out = Vec::new();
    let markdown = crate::marker::is_markdown(rel);
    let fenced = crate::cache::memo(rel, body, &"fenced lines", || {
        crate::marker::fenced_lines(markdown, body)
    });
    for (idx, line) in body.split('\n').enumerate() {
        // A fence and an inline code span quote a reference, they do not make one.
        if fenced.get(idx).copied().unwrap_or(false) {
            out.push(line.to_string());
            continue;
        }
        let adoption = ADOPT_LINE_RE.is_match(line);
        let mut failure = None;
        let (qref, uref): (&Regex, &Regex) = match crate::marker::opens_one(line) {
            true => (&QREF_ONE_RE, &UREF_ONE_RE),
            false => (&QREF_RE, &UREF_RE),
        };
        let next = replace_outside_code(markdown, line, qref, |caps: &regex::Captures| {
            let (lead, project, id) = (&caps[1], &caps[2], &caps[3]);
            // § x2btw6k6f.a@6nvx0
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
        if let Some(message) = failure {
            bail!(message);
        }
        let next = replace_outside_code(markdown, &next, uref, |caps: &regex::Captures| {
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
        out.push(next);
    }
    Ok((out.join("\n"), actions))
}

/// `line` with each match of `re` written by `with`, except a match inside an inline code
/// span of a markdown line.
fn replace_outside_code(
    markdown: bool,
    line: &str,
    re: &Regex,
    mut with: impl FnMut(&regex::Captures) -> String,
) -> String {
    let masked = if markdown {
        parse::mask_inline_code(line)
    } else {
        line.to_string()
    };
    let mut out = String::with_capacity(line.len());
    let mut last = 0;
    for caps in re.captures_iter(&masked) {
        let m = caps.get(0).expect("whole match");
        out.push_str(&line[last..m.start()]);
        out.push_str(&with(&caps));
        last = m.end();
    }
    out.push_str(&line[last..]);
    out
}

/// The path of a qualified cite follows the note of its project, as an unqualified one does.
fn rewrite_qualified_cite_paths(body: &str, source_rel: &Path, around: &Around<'_>) -> String {
    // § eh0rt4jyr@na171
    let source = workspace::in_workspace(around.own, source_rel);
    CITE_LINK_RE
        .replace_all(body, |caps: &regex::Captures| {
            let Some(q) = QCITE_RE.captures(caps[1].trim()) else {
                return caps[0].to_string();
            };
            let (project, id) = (&q[1], &q[2]);
            if id != &caps[4] {
                return caps[0].to_string();
            }
            let Some(target) = around.others.get(project).and_then(|ids| ids.get(id)) else {
                return caps[0].to_string();
            };
            let current = relative_link_path(&source, &workspace::in_workspace(project, target));
            if caps[2].trim() == current {
                return caps[0].to_string();
            }
            let anchor = caps.get(3).map(|m| m.as_str()).unwrap_or("");
            format!("[{}]({current}{anchor})", &caps[1])
        })
        .into_owned()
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
    // § k6rfj5k37.e@2eezf
    for notice in crate::span::fallback_notices(root)? {
        crate::say!("  WRN {notice}");
    }
    Ok(())
}

pub fn resolve_staged(
    ws: &Workspace,
    project: &ProjectRef,
    staged: &[PathBuf],
    dry_run: bool,
) -> Result<Option<Vec<PathBuf>>> {
    let root = project.dir.as_path();
    print_fallback_logs(root)?;
    let plan = plan_scoped(ws, project, Some(staged))?;
    apply_planned(ws, project, staged, dry_run, plan)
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
            let notes = walk::Project::at(&project.dir).ok()?;
            let own = plan
                .writes
                .writes
                .iter()
                .all(|(rel, _)| !notes.is_note(rel));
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
    dry_run: bool,
    plan: ResolvePlan,
) -> Result<Option<Vec<PathBuf>>> {
    print_fallback_logs(&project.dir)?;
    apply_planned(ws, project, staged, dry_run, plan)
}

fn apply_planned(
    ws: &Workspace,
    project: &ProjectRef,
    staged: &[PathBuf],
    dry_run: bool,
    plan: ResolvePlan,
) -> Result<Option<Vec<PathBuf>>> {
    let root = project.dir.as_path();
    for action in &plan.actions {
        crate::say!("  {}", crate::out::step(dry_run, action));
    }
    for warn in &plan.warnings {
        crate::say!("  {}", warning_line(dry_run, warn));
    }
    write::apply(&plan.writes, root, dry_run)?;
    let texts = project_pin_texts(ws, project)?;
    let pins = crate::span::pin_bare(root, &texts, Some(staged))?;
    let drifted = crate::span::drifted_bare(root, &pins)?;
    let (pins, drifted) = leave_drifted_bare(root, pins, drifted)?;
    let pins = repin_punched(root, root, &texts, pins, Some(staged), dry_run)?;
    write::apply(&pins, root, dry_run)?;
    fail_on_drifted_bare(drifted)?;
    let rewritten: Vec<PathBuf> = plan
        .writes
        .writes
        .iter()
        .chain(&pins.writes)
        .map(|(rel, _)| rel.clone())
        .collect();
    if dry_run || rewritten.is_empty() {
        Ok(None)
    } else {
        Ok(Some(rewritten))
    }
}

/// `pins` with each bare marker that drifted since `HEAD` left bare, named for `accept`, since
/// a deleted digest is no approval, and how many there are.
fn leave_drifted_bare(
    root: &Path,
    pins: write::WritePlan,
    drifted: Vec<crate::span::DriftedBare>,
) -> Result<(write::WritePlan, usize)> {
    // § jed5hb8sa.d@d3gc6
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

/// `pins`, the pins `fix` writes in the project at `dir`, with the digest rewritten of each pin
/// of a file of `only`, or of any file, that only the pinned spans nested in it moved since
/// `HEAD` held it, read on the tree `pins` leaves. `root` is the project whose git holds `HEAD`.
fn repin_punched(
    root: &Path,
    dir: &Path,
    texts: &crate::span::PinTexts,
    pins: WritePlan,
    only: Option<&[PathBuf]>,
    dry_run: bool,
) -> Result<WritePlan> {
    // § t01d8tt8q.l@441bh
    let head = crate::git::git(root)
        .args(["ls-tree", "-r", "-z", "HEAD", "--", "."])
        .output()?;
    if !head.status.success() {
        return Ok(pins);
    }
    let blobs: BTreeMap<PathBuf, String> = String::from_utf8_lossy(&head.stdout)
        .split('\0')
        .filter_map(|entry| {
            let (meta, path) = entry.split_once('\t')?;
            Some((PathBuf::from(path), meta.split(' ').nth(2)?.to_string()))
        })
        .collect();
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
        .flat_map(|file| {
            crate::span::verify_file_follow(file, crate::scheme::SERIALIZATION, &follow, texts)
                .drifts
        })
        .collect();
    if drifts.is_empty() {
        return Ok(pins);
    }
    let now = crate::diff::Tree::of(code, follow, &[]);
    let then = crate::diff::Tree::at_reusing(root, "HEAD", Some(&now))?;
    let punched = crate::check::punch_only_drifts(root, &then, &now, texts, &drifts)?;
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
    // § jed5hb8sa@3az1r
    let root = project.dir.as_path();
    print_fallback_logs(root)?;
    // § jed5hb8sa.a@gmv4h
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
        // § jed5hb8sa.a@zfk5f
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

// § one sz5rb62rg.a@e0k6w, qmvyyezgg.g@2z0z8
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
    for action in &plan.actions {
        crate::say!("  {}", crate::out::step(dry_run, action));
    }
    for warn in &plan.warnings {
        crate::say!("  {}", warning_line(dry_run, warn));
    }
    // § z50y8eyxx.e@x9vya
    // A dry run that writes before it pins runs every step on a copy, so the pins it shows are
    // the ones `--write` writes. What git holds is still read from the tree.
    let sandbox = match dry_run && !(plan.writes.writes.is_empty() && plan.others.is_empty()) {
        true => Some(write::Sandbox::of(ws)?),
        false => None,
    };
    let target = sandbox.as_ref().map_or(ws, |s| &s.ws);
    let in_target = |p: &ProjectRef| -> Result<ProjectRef> {
        Ok(match &sandbox {
            Some(s) => s.project(p)?.clone(),
            None => p.clone(),
        })
    };
    let here = in_target(project)?;
    // A pin hashes the id it names: the pins of a reminted law that held before the remint
    // re-pin with it, since nothing they bind but the id moved.
    // § xnsbksxv6.e@fpkg1
    let reminted: BTreeSet<String> = if scheme_remint && !plan.writes.writes.is_empty() {
        parse::scan_root(root)?
            .laws
            .iter()
            .filter(|law| !hash::is_provisional_id(&law.id) && hash::mint_id(&law.name) != law.id)
            .map(|law| law.id.clone())
            .collect()
    } else {
        BTreeSet::new()
    };
    let (held, held_others) = if reminted.is_empty() {
        (BTreeSet::new(), Vec::new())
    } else {
        let scan = parse::scan_root(root)?;
        let old = crate::accept::head_sentences(
            root,
            scan.laws.iter().filter(|law| reminted.contains(&law.id)),
        )?;
        let own = crate::accept::sentence_held(ws, project, project, &old, &|p| {
            p.project.is_none() && reminted.contains(&p.id)
        })?;
        let mut theirs = Vec::new();
        for (other, _) in &plan.others {
            let at = crate::accept::sentence_held(ws, project, other, &old, &|p| {
                p.project.as_deref() == Some(project.key.as_str()) && reminted.contains(&p.id)
            })?;
            theirs.push((other, at));
        }
        (own, theirs)
    };
    let steps_dry = dry_run && sandbox.is_none();
    write::apply(&plan.writes, &here.dir, steps_dry)?;
    for (other, writes) in &plan.others {
        for (rel, _) in &writes.writes {
            crate::say!(
                "  [{}] {} {}",
                other.key,
                crate::out::step(dry_run, "REWRITE"),
                rel.display()
            );
        }
        write::apply(writes, &in_target(other)?.dir, steps_dry)?;
    }
    if !steps_dry && !held.is_empty() {
        let repins =
            crate::span::repin_at(&here.dir, project_pin_texts(target, &here)?, &held, &|p| {
                p.project.is_none()
            })?;
        for (rel, _) in &repins.writes {
            crate::say!(
                "  {} {}: the id it names was reminted",
                crate::out::step(dry_run, "REPIN"),
                rel.display()
            );
        }
        write::apply(&repins, &here.dir, false)?;
    }
    for (other, at) in held_others.iter().filter(|_| !steps_dry) {
        let there = in_target(other)?;
        let repins =
            crate::span::repin_at(&there.dir, project_pin_texts(target, &there)?, at, &|p| {
                p.project.as_deref() == Some(project.key.as_str())
            })?;
        for (rel, _) in &repins.writes {
            crate::say!(
                "  [{}] {} {}: the id it names was reminted",
                other.key,
                crate::out::step(dry_run, "REPIN"),
                rel.display()
            );
        }
        write::apply(&repins, &there.dir, false)?;
    }
    // § end xnsbksxv6.e
    let texts = project_pin_texts(target, &here)?;
    let pins = crate::span::pin_bare(&here.dir, &texts, None)?;
    let drifted = crate::span::drifted_bare(root, &pins)?;
    let (pins, drifted) = leave_drifted_bare(&here.dir, pins, drifted)?;
    let pins = repin_punched(root, &here.dir, &texts, pins, None, dry_run)?;
    for (rel, _) in &pins.writes {
        crate::say!("  {} {}", crate::out::step(dry_run, "PIN"), rel.display());
    }
    write::apply(&pins, &here.dir, steps_dry)?;
    if let Some(sandbox) = &sandbox {
        sandbox.show(ws)?;
    }
    // § end z50y8eyxx.e
    fail_on_drifted_bare(drifted)?;
    // § d1bc2zca5.c@b1375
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
    // § rr512n5e2.e@6fya2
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

fn run_remint_digests(
    ws: &Workspace,
    project: &ProjectRef,
    dry_run: bool,
    recorded: Option<crate::scheme::Scheme>,
) -> Result<()> {
    // § jed5hb8sa.a@ap9zt
    let root = project.dir.as_path();
    let binary = crate::scheme::Scheme::binary();
    if let Some(recorded) = &recorded {
        crate::say!(
            "  The hashing scheme moved for {}: only the pins that read a part that moved are reminted.",
            crate::scheme::describe(&recorded.moved_all(&binary))
        );
    }
    // § jed5hb8sa.c@g7x9g
    let reads_moved = |rel: &Path| {
        recorded.as_ref().is_none_or(|recorded| {
            !recorded
                .moved(&binary, &crate::scheme::parts_of(rel))
                .is_empty()
        })
    };
    let scan = parse::scan_root(root)?;
    let scans = ws.law_scans(&project.key)?;
    let now =
        crate::span::TreeTokens::new(root, crate::span::PinTexts::for_project(&scan, &scans))?;
    // No reader of the recorded scheme is kept, and `HEAD` may not have passed `check` under
    // it: a commit with `--no-verify`, a cherry-pick or `git am` runs no hook. A pin's digest
    // held at `HEAD` when no file it reads changed after the commit that wrote that digest, and
    // a pin whose inputs are unchanged since `HEAD` then changed scheme and nothing else.
    crate::side::require_history(&ws.root)?;
    let head = tempfile::tempdir()?;
    crate::published::write_tree(&ws.root, "HEAD", head.path())?;
    let head_ws = Workspace::at(head.path().to_path_buf())?;
    let head_root = head.path().join(root.strip_prefix(&ws.root)?);
    let mut head_scans = scans;
    for (key, scan) in head_ws.law_scans(&project.key)?.scans {
        head_scans.scans.insert(key, scan);
    }
    let head_scan = parse::scan_root(&head_root)?;
    let at_head = crate::span::TreeTokens::new(
        &head_root,
        crate::span::PinTexts::for_project(&head_scan, &head_scans),
    )?;
    let note_of = |addr: &str| -> Option<PathBuf> {
        let (key, local) = match addr.split_once(':') {
            Some((key, local)) => (key, local),
            None => (project.key.as_str(), addr),
        };
        let id = local.split('.').next()?;
        let scan = match key == project.key {
            true => &head_scan,
            false => head_scans.scans.get(key)?,
        };
        let law = scan
            .laws
            .iter()
            .find(|law| law.id == id || law.aliases.iter().any(|a| a == id))?;
        Some(crate::workspace::in_workspace(key, &law.loc.path))
    };
    // § t01d8tt8q.g@ev0rn
    let held_since = |rel: &Path, addr: &str, written: &str, followed: &BTreeSet<PathBuf>| {
        let Some(note) = note_of(addr) else {
            return Ok(false);
        };
        let mut reads: Vec<PathBuf> = std::iter::once(rel)
            .chain(followed.iter().map(PathBuf::as_path))
            .map(|path| crate::workspace::in_workspace(&project.key, path))
            .collect();
        reads.push(note);
        crate::published::written_last(&ws.root, &reads, &format!("{addr}@{written}"))
    };
    let keyed_at_head = match recorded.as_ref().is_some_and(|r| r.keys_own_laws()) {
        true => Some(crate::span::TreeTokens::new(
            &head_root,
            crate::span::PinTexts::under(&head_scan, &head_scans, true),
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
        &held_since,
    )?;
    // § end t01d8tt8q.g
    // § end jed5hb8sa.c
    let scheme = match &recorded {
        Some(recorded) => format!("scheme {recorded}"),
        None => "another scheme".to_string(),
    };
    // § z0xqn70bp.g@72bb5
    for (pin, _, moved) in &drifted {
        match moved {
            true => crate::say!(
                "  DRIFT {pin}: what it reads changed since HEAD, its span, a callee or its clause, which no remint settles: it keeps its digest."
            ),
            false => crate::say!(
                "  DRIFT {pin}: the last commit that changed a file it reads did not write its digest, so nothing shows that {scheme} pinned it as it stands, and no remint settles a pin it cannot show held: it keeps its digest."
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
    // § d1bc2zca5.i@83ax1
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

/// `text` with `rewrite` applied to each stretch outside a string, a heredoc or a template, so
/// a `§ +name` the program holds as a value is no pointer and stays as written.
fn outside_literals(rel: &Path, text: &str, rewrite: impl Fn(String) -> String) -> String {
    // § fxas3vhge.d@w7cvr
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (start, end) in crate::span::literal_ranges(rel, text) {
        if start < at {
            continue;
        }
        out.push_str(&rewrite(text[at..start].to_string()));
        out.push_str(&text[start..end]);
        at = end;
    }
    out.push_str(&rewrite(text[at..].to_string()));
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
    // § p3d0xmb3t.b@qdhp8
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

// § one pxb8k3rpp.b@5m7jb, p3d0xmb3t.b@a5b6q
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

fn rewrite_cite_paths(
    body: &str,
    source_rel: &Path,
    id_to_path: &BTreeMap<String, PathBuf>,
) -> String {
    CITE_LINK_RE
        .replace_all(body, |caps: &regex::Captures| {
            let text = &caps[1];
            let link_path = caps[2].trim();
            let anchor = caps.get(3).map(|m| m.as_str()).unwrap_or("");
            let id = &caps[4];
            if QCITE_RE.is_match(text.trim()) {
                return caps[0].to_string();
            }
            let Some(target) = id_to_path.get(id) else {
                return caps[0].to_string();
            };
            let current = relative_link_path(source_rel, target);
            if link_path.is_empty() {
                if normalize_path(source_rel) == normalize_path(target) {
                    return caps[0].to_string();
                }
                return format!("[{text}]({current}{anchor})");
            }
            let resolved = resolve_link_path(source_rel, link_path);
            if normalize_path(&resolved) == normalize_path(target) && link_path == current {
                return caps[0].to_string();
            }
            format!("[{text}]({current}{anchor})")
        })
        .into_owned()
}

/// A bare id a reader cannot follow becomes a link to its law. Only ids the tree
/// declares are touched, so an ordinary nine-letter word is never rewritten. The carrying
/// sentence of a law minted before this run, not in `minted`, is left as written: the link
/// would remint it.
fn link_bare_ids(
    body: &str,
    source_rel: &Path,
    id_to_path: &BTreeMap<String, PathBuf>,
    minted: &BTreeSet<&String>,
) -> String {
    // § nth5nbchz.d@4ba2c
    let ended_nl = body.ends_with('\n');
    let mut in_fence = false;
    let mut out = Vec::new();
    for line in body.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
        }
        let settled = HEAD_RE
            .captures(line)
            .and_then(|c| c.get(1).or(c.get(3)))
            .is_some_and(|id| !minted.contains(&id.as_str().to_string()));
        if in_fence || settled || line.trim_start().starts_with("```") {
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
            let path = if normalize_path(source_rel) == normalize_path(target) {
                String::new()
            } else {
                relative_link_path(source_rel, target)
            };
            next.push_str(&line[last..m.start()]);
            next.push_str(&format!("[{id}{}]({path}#{id})", &caps[2]));
            last = m.end();
        }
        next.push_str(&line[last..]);
        out.push(next);
    }
    let mut text = out.join("\n");
    if ended_nl {
        text.push('\n');
    }
    text
}

fn resolve_link_path(source_rel: &Path, link_path: &str) -> PathBuf {
    let base = source_rel.parent().unwrap_or_else(|| Path::new(""));
    normalize_path(&base.join(link_path))
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(part) => out.push(part),
            Component::RootDir | Component::Prefix(_) => out.push(comp.as_os_str()),
        }
    }
    out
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
    rel.to_string_lossy().replace('\\', "/")
}

/// Why a law the base holds struck cannot take a new id: its strike is terminal, so its text
/// reads as the base wrote it, and only a scheme change may move its id.
pub(crate) fn struck_text_moved(held: &parse::Law, law: &parse::Law) -> Option<String> {
    // § sh08cg85f.o@gewq9
    if !held.struck {
        return None;
    }
    let at = format!("{}:{}: § {}", law.loc.path.display(), law.loc.line, law.id);
    // The same fate and repair as a comparing `check` names.
    if !law.struck {
        return Some(format!(
            "{at} is active, and the base holds it struck: a published strike is terminal. Strike it again, and write the reversal as a successor law, reworded."
        ));
    }
    (hash::pin_canon(&law.pin_text()) != hash::pin_canon(&held.pin_text())).then(|| {
        format!(
            "{at}, which the base holds struck, reads otherwise between its tildes or in what its head holds below it: a published strike keeps its text. Restore the struck text as the base wrote it."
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
    // § d1bc2zca5.f@zq8tc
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
    // § cmx8g7zp2.a@frcna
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
        if let Some(refusal) = held.and_then(|held| struck_text_moved(held, law)) {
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
    // § one tavfa9ps9.g@ctbbv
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
    // § cmx8g7zp2.d@d2c0z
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
    // § n78k6apjw.g@wr71x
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
        // § b73qzqyt9@1s1pf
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
        // § n78k6apjw.e@jk4tm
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
    // § b73qzqyt9.c@zg7yw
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
    let all = |text: &str| {
        if !chained {
            return remap
                .iter()
                .fold(text.to_string(), |acc, (old, new)| rewrite(&acc, old, new));
        }
        let held = hops.iter().fold(text.to_string(), |acc, (old, hop, _)| {
            rewrite(&acc, old, hop)
        });
        hops.iter()
            .fold(held, |acc, (_, hop, new)| rewrite(&acc, hop, new))
    };
    let project = walk::Project::at(root)?;
    for rel in collect_rewrite_paths(root)? {
        let Ok(body) = crate::side::read_to_string(root.join(&rel)) else {
            continue;
        };
        let markdown = crate::marker::is_markdown(&rel);
        let fenced = crate::marker::fenced_lines(markdown, &body);
        let literal = if markdown {
            Vec::new()
        } else {
            crate::span::unmarked_lines(&rel, &body, None)
        };
        let heads: BTreeMap<usize, String> = if project.is_note(&rel) {
            parse::scan_text(&rel, &body)
                .laws
                .into_iter()
                .map(|law| (law.loc.line - 1, law.id))
                .collect()
        } else {
            BTreeMap::new()
        };
        let mut lines = Vec::new();
        for (idx, line) in body.split('\n').enumerate() {
            let Some(law) = heads.get(&idx) else {
                // § xnsbksxv6.a@pjvmx
                let pointer = if markdown {
                    !fenced.get(idx).copied().unwrap_or(false)
                } else {
                    // § xs2e8kj86.a@b1azv
                    // A marker that names a provisional law is shaped as one, and its mint
                    // rewrites it.
                    !literal.get(idx).copied().unwrap_or(false)
                        && (crate::marker::is_pointer_line(line)
                            || crate::marker::shaped_as_marker(line))
                };
                lines.push(if pointer {
                    outside_inline_code(line, &all)
                } else {
                    line.to_string()
                });
                continue;
            };
            let split = HEAD_PREFIX_RE.find(line).map_or(0, |m| m.end());
            let (head, sentence) = line.split_at(split);
            for (old, new) in remap {
                if rewrite(sentence, old, new) != sentence {
                    kept.insert(old.clone());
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

/// `line` with `rewrite` applied to each stretch outside inline code: backticks escape an id
/// that must not move.
fn outside_inline_code(line: &str, rewrite: &dyn Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(line.len());
    let mut prose = 0;
    for span in parse::code_spans(line) {
        out.push_str(&rewrite(&line[prose..span.start]));
        out.push_str(&line[span.clone()]);
        prose = span.end;
    }
    out.push_str(&rewrite(&line[prose..]));
    out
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

// § one z75jh6fxe@xxt17, tavfa9ps9.g@bg8d0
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
    let project = regex::escape(origin);
    // A provisional name opens with `+`, which a pattern reads as a repeat.
    let old_re = regex::escape(old);
    let cite = Regex::new(&format!(
        r"\[((?:§\s*)?){project}:{old_re}((?:\.[a-z]+)?)\]\(([^)#]*)#{old_re}\b"
    ))
    .expect("qualified cite regex");
    let text = cite.replace_all(text, format!("[${{1}}{origin}:{new}${{2}}](${{3}}#{new}"));
    // A longer project path that ends in `origin`, `corelib:` for `lib:`, is another project.
    // § one zrsmexfjm.e@wk3w6
    replace_token(
        &text,
        &format!("{origin}:{old}"),
        &format!("{origin}:{new}"),
        |c| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '/' | '-')),
    )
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

    #[test]
    fn qualifier_repair_skips_inline_code_and_fences() {
        let around = Around {
            own: ".",
            own_ids: BTreeSet::from(["abcdefgh1".to_string()]),
            others: BTreeMap::from([(
                "lib".to_string(),
                BTreeMap::from([(
                    "zzzzzzzz1".to_string(),
                    PathBuf::from("docs/decisions/n.md"),
                )]),
            )]),
        };
        let body = "See § zzzzzzzz1 and § .:abcdefgh1, not `§ zzzzzzzz1` or `§ .:abcdefgh1`.\n\n```\n§ zzzzzzzz1 § .:abcdefgh1\n```\n";
        let (out, actions) = repair_qualifiers(Path::new("docs/guide.md"), body, &around).unwrap();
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
            link_bare_ids(body, &source, &id_to_path, &BTreeSet::new()),
            "See [abcdefgh1.a](cli/list.md#abcdefgh1) and `abcdefgh1`, [abcdefgh1](cli/list.md#abcdefgh1), § abcdefgh1, standards.\n"
        );
        let head = "**§ <a id=\"abcdefgh2\">abcdefgh2</a> It logs abcdefgh1.**\n";
        assert_eq!(
            link_bare_ids(head, &source, &id_to_path, &BTreeSet::new()),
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
        let out = rewrite_cite_paths(&body, &source, &id_to_path);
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
        let out = rewrite_cite_paths(&body, &source, &id_to_path);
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
