use anyhow::{Context, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::model::Law;
use crate::parse::{self, Scan};
use crate::walk;
use crate::workspace::Workspace;

#[derive(Debug, Default)]
pub struct MergeReport {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

pub fn parent_conflicts(ws: &Workspace) -> Result<MergeReport> {
    // § dveb6b5vj@pqsrb
    let root = ws.root.as_path();
    let parents = head_parents(root)?;
    if parents.len() < 2 {
        return Ok(MergeReport::default());
    }
    let base = git_stdout(root, &["merge-base", &parents[0], &parents[1]])?;
    if base.is_empty() {
        return Ok(MergeReport::default());
    }

    let left_changed = files_changed(root, &base, &parents[0])?;
    let right_changed = files_changed(root, &base, &parents[1])?;
    let mut touched = left_changed.clone();
    touched.retain(|path| right_changed.contains(path));
    let mut notes = BTreeSet::new();
    for rel in touched {
        if is_decision(ws, &parents[0], &rel)? || is_decision(ws, &parents[1], &rel)? {
            notes.insert(rel);
        }
    }
    let touched = notes;

    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    // § dveb6b5vj.a@0jzt2
    let left_laws = changed_law_ids(ws, &base, &parents[0], &left_changed)?;
    let right_laws = changed_law_ids(ws, &base, &parents[1], &right_changed)?;
    let left_markers = changed_marker_ids(ws, &base, &parents[0], &left_changed)?;
    let right_markers = changed_marker_ids(ws, &base, &parents[1], &right_changed)?;
    for key in cross_file_collisions(&left_laws, &left_markers, &right_laws, &right_markers) {
        let id = key.strip_prefix(".:").unwrap_or(&key);
        errors.push(format!(
            "semantic collision: § {id}: one parent changed the law, the other changed a marker"
        ));
    }
    // § end dveb6b5vj.a
    for rel in touched {
        let merged = scan_at_rev(root, "HEAD", &rel);
        let left = scan_at_rev(root, &parents[0], &rel);
        let right = scan_at_rev(root, &parents[1], &rel);
        let mut ids = BTreeSet::new();
        for scan in [&merged, &left, &right] {
            for law in &scan.laws {
                ids.insert(law.id.clone());
            }
        }
        for id in ids {
            let fm = law_map(&merged).get(&id).cloned();
            let fl = law_map(&left).get(&id).cloned();
            let fr = law_map(&right).get(&id).cloned();
            match (fl, fr) {
                (Some(l), Some(r)) if l != r => {
                    if let Some(m) = fm {
                        if m != l && m != r {
                            errors.push(format!(
                                "semantic collision: § {id} in {} merges incompatible parent versions ({} vs {})",
                                rel.display(),
                                short_rev(&parents[0]),
                                short_rev(&parents[1])
                            ));
                        } else {
                            warnings.push(format!(
                                "merge: § {id} in {} differs between parents; merged tree matches {}, verify markers",
                                rel.display(),
                                if m == l { short_rev(&parents[0]) } else { short_rev(&parents[1]) }
                            ));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    Ok(MergeReport { errors, warnings })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LawSnapshot {
    carrying: String,
    clauses: BTreeMap<String, String>,
}

impl LawSnapshot {
    fn from_law(law: &Law) -> Self {
        let mut clauses = BTreeMap::new();
        for al in &law.clauses {
            if al.struck {
                continue;
            }
            if let Some(letter) = &al.letter {
                clauses.insert(letter.clone(), al.text.clone());
            }
        }
        Self {
            carrying: law.name.clone(),
            clauses,
        }
    }
}

/// Law keys `<projectpath>:<id>`, the project being the one whose note changed.
fn changed_law_ids(
    ws: &Workspace,
    base: &str,
    rev: &str,
    changed: &BTreeSet<PathBuf>,
) -> Result<BTreeSet<String>> {
    // § dveb6b5vj.a@wvhhm
    let root = ws.root.as_path();
    let mut ids = BTreeSet::new();
    for rel in changed {
        if !is_decision(ws, base, rel)? && !is_decision(ws, rev, rel)? {
            continue;
        }
        let keyed = |at: &str| -> Result<BTreeMap<String, LawSnapshot>> {
            let project = project_at(ws, at, rel)?;
            Ok(law_map(&scan_at_rev(root, at, rel))
                .into_iter()
                .map(|(id, law)| (format!("{project}:{id}"), law))
                .collect())
        };
        let before = keyed(base)?;
        let after = keyed(rev)?;
        let mut keys: BTreeSet<_> = before.keys().cloned().collect();
        keys.extend(after.keys().cloned());
        for key in keys {
            if before.get(&key) != after.get(&key) {
                ids.insert(key);
            }
        }
    }
    Ok(ids)
}

/// Marker keys `<projectpath>:<id>`: the qualifier, or else the project the marker sits in.
fn changed_marker_ids(
    ws: &Workspace,
    base: &str,
    rev: &str,
    changed: &BTreeSet<PathBuf>,
) -> Result<BTreeSet<String>> {
    // § dveb6b5vj.a@7er73
    let root = ws.root.as_path();
    let mut ids = BTreeSet::new();
    for rel in changed {
        if is_decision(ws, base, rel)? || is_decision(ws, rev, rel)? {
            continue;
        }
        let before = marker_marks_at(root, base, rel, &project_at(ws, base, rel)?);
        let after = marker_marks_at(root, rev, rel, &project_at(ws, rev, rel)?);
        let mut keys: BTreeSet<_> = before.keys().cloned().collect();
        keys.extend(after.keys().cloned());
        for id in keys {
            if before.get(&id) != after.get(&id) {
                ids.insert(id);
            }
        }
    }
    Ok(ids)
}

fn marker_marks_at(
    root: &Path,
    rev: &str,
    rel: &Path,
    project: &str,
) -> BTreeMap<String, Vec<String>> {
    let Some(text) = git_show(root, rev, rel) else {
        return BTreeMap::new();
    };
    marker_marks_in_text(rel, &text, project)
}

/// Each marker of `text` by its project and id: its address and digest, and the first line of
/// code under it. Each marker counts, so a second marker of one address, or a marker moved to
/// other code, changes the marks even when it carries no pin.
fn marker_marks_in_text(rel: &Path, text: &str, project: &str) -> BTreeMap<String, Vec<String>> {
    // § dveb6b5vj@m7gc7
    let lines: Vec<&str> = text.lines().collect();
    let rows = crate::span::marker_rows(rel, text, None);
    let marked: BTreeSet<usize> = rows.iter().map(|row| row.idx).collect();
    let mut by_id: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for row in rows {
        let code = lines[row.idx + 1..]
            .iter()
            .enumerate()
            .find(|(n, l)| !l.trim().is_empty() && !marked.contains(&(row.idx + 1 + n)))
            .map_or("", |(_, l)| l.trim());
        for addr in row.markers {
            let tok = addr
                .digest
                .as_ref()
                .map_or_else(String::new, |d| format!("@{d}"));
            let mark = format!(
                "{}.{}{tok} {code}",
                addr.id,
                addr.letter.as_deref().unwrap_or("")
            );
            let key = format!("{}:{}", addr.project.as_deref().unwrap_or(project), addr.id);
            by_id.entry(key).or_default().push(mark);
        }
    }
    for marks in by_id.values_mut() {
        marks.sort();
    }
    by_id
}

fn cross_file_collisions(
    laws_left: &BTreeSet<String>,
    markers_left: &BTreeSet<String>,
    laws_right: &BTreeSet<String>,
    markers_right: &BTreeSet<String>,
) -> BTreeSet<String> {
    // § dveb6b5vj@1pbb2
    let mut out = BTreeSet::new();
    for id in laws_left.intersection(markers_right) {
        out.insert(id.clone());
    }
    for id in laws_right.intersection(markers_left) {
        out.insert(id.clone());
    }
    out
}

fn law_map(scan: &Scan) -> BTreeMap<String, LawSnapshot> {
    scan.laws
        .iter()
        .map(|law| (law.id.clone(), LawSnapshot::from_law(law)))
        .collect()
}

/// The key of the project `rev` holds a workspace-relative path in: the deepest nested project
/// that revision holds above it, or the root.
fn project_at(ws: &Workspace, rev: &str, rel: &Path) -> Result<String> {
    // § f46qcnawn.g@4kjgn
    Ok(crate::published::projects_at(&ws.root, rev)?
        .into_iter()
        .filter(|dir| rel.starts_with(dir))
        .max_by_key(|dir| dir.components().count())
        .map_or_else(
            || ".".to_string(),
            |dir| dir.to_string_lossy().replace('\\', "/"),
        ))
    // § end f46qcnawn.g
}

/// Whether `rel`, relative to the workspace root, is a decision note at `rev`, under the block
/// and the nested projects `rev` holds.
fn is_decision(ws: &Workspace, rev: &str, rel: &Path) -> Result<bool> {
    // § f46qcnawn.g@zn6gj
    let key = project_at(ws, rev, rel)?;
    let (dir, inner) = match key.as_str() {
        "." => (ws.root.clone(), rel),
        key => (ws.root.join(key), rel.strip_prefix(key).unwrap_or(rel)),
    };
    let at = walk::Project::at_commit(&dir, rev)?;
    Ok(at.owns(inner) && at.is_note(inner))
}

fn scan_at_rev(root: &Path, rev: &str, rel: &Path) -> Scan {
    let Some(text) = git_show(root, rev, rel) else {
        return Scan::default();
    };
    parse::scan_text(rel, &text)
}

fn files_changed(root: &Path, base: &str, rev: &str) -> Result<BTreeSet<PathBuf>> {
    let out = git_stdout(root, &["diff", "--name-only", &format!("{base}..{rev}")])?;
    Ok(out
        .lines()
        .filter(|line| !line.is_empty())
        .map(PathBuf::from)
        .collect())
}

fn head_parents(root: &Path) -> Result<Vec<String>> {
    let out = crate::git::git(root)
        .args(["rev-parse", "HEAD^@"])
        .output()
        .context("git rev-parse HEAD^@")?;
    if !out.status.success() {
        return Ok(Vec::new());
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .map(str::to_string)
        .collect())
}

fn short_rev(rev: &str) -> &str {
    rev.get(..7).unwrap_or(rev)
}

fn git_show(root: &Path, rev: &str, rel: &Path) -> Option<String> {
    let spec = format!("{}:{}", rev, rel.to_string_lossy());
    let out = crate::git::git(root).args(["show", &spec]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

fn git_stdout(root: &Path, args: &[&str]) -> Result<String> {
    let out = crate::git::git(root)
        .args(args)
        .output()
        .with_context(|| format!("git {}", args.join(" ")))?;
    if !out.status.success() {
        anyhow::bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Clause, Location};

    fn law(id: &str, carrying: &str, clauses: &[(&str, &str)]) -> Law {
        Law {
            draft: false,
            body: String::new(),
            end: 1,
            context: String::new(),
            aliases: Vec::new(),
            id: id.into(),
            name: carrying.into(),
            loc: Location {
                path: PathBuf::from("docs/decisions/n.md"),
                line: 1,
            },
            struck: false,
            clauses: clauses
                .iter()
                .map(|(letter, text)| Clause {
                    draft: false,
                    body: String::new(),
                    header: String::new(),
                    end: 1,
                    stable_id: None,
                    letter: Some((*letter).into()),
                    text: (*text).into(),
                    struck: false,
                    loc: Location {
                        path: PathBuf::from("docs/decisions/n.md"),
                        line: 2,
                    },
                })
                .collect(),
            public: false,
        }
    }

    #[test]
    fn snapshots_differ_when_carrying_changes() {
        let a = LawSnapshot::from_law(&law("abcdefgh1", "First.", &[]));
        let b = LawSnapshot::from_law(&law("abcdefgh1", "Second.", &[]));
        assert_ne!(a, b);
    }

    #[test]
    fn snapshots_differ_when_clause_changes() {
        let a = LawSnapshot::from_law(&law("abcdefgh1", "Law.", &[("a", "one")]));
        let b = LawSnapshot::from_law(&law("abcdefgh1", "Law.", &[("a", "two")]));
        assert_ne!(a, b);
    }

    #[test]
    fn cross_file_join_finds_note_versus_marker() {
        let laws_left = BTreeSet::from(["abcdefgh1".into()]);
        let markers_left = BTreeSet::new();
        let laws_right = BTreeSet::new();
        let markers_right = BTreeSet::from(["abcdefgh1".into()]);
        let hits = cross_file_collisions(&laws_left, &markers_left, &laws_right, &markers_right);
        assert!(hits.contains("abcdefgh1"));
    }

    fn marks(text: &str, project: &str) -> BTreeMap<String, Vec<String>> {
        marker_marks_in_text(Path::new("src/a.rs"), text, project)
    }

    #[test]
    fn a_marker_line_inside_a_string_is_code() {
        let text =
            "fn f() {\n    // § abcdefgh1.a\n    let s = r\"\n// § abcdefgh1.a@aaaaa\n\";\n}\n";
        let marks = marks(text, ".");
        assert_eq!(
            marks.get(".:abcdefgh1").map(Vec::as_slice),
            Some(&["abcdefgh1.a let s = r\"".to_string()][..])
        );
    }

    #[test]
    fn a_pin_change_counts_as_a_marker_change() {
        let before = marks("// § abcdefgh1\n", ".");
        let after = marks("// § abcdefgh1@aaaaa\n", ".");
        assert_ne!(before.get(".:abcdefgh1"), after.get(".:abcdefgh1"));
        assert!(before.contains_key(".:abcdefgh1"));
        assert!(after.contains_key(".:abcdefgh1"));
    }

    #[test]
    fn a_second_or_moved_bare_marker_counts_as_a_marker_change() {
        let one = marks(
            "// § abcdefgh1.a\nconst X: u8 = 1;\n\nconst Y: u8 = 2;\n",
            ".",
        );
        let two = marks(
            "// § abcdefgh1.a\nconst X: u8 = 1;\n\n// § abcdefgh1.a\nconst Y: u8 = 2;\n",
            ".",
        );
        let moved = marks(
            "const X: u8 = 1;\n\n// § abcdefgh1.a\nconst Y: u8 = 2;\n",
            ".",
        );
        let shifted = marks("\n// § abcdefgh1.a\nconst X: u8 = 1;\n", ".");
        assert_ne!(one.get(".:abcdefgh1"), two.get(".:abcdefgh1"));
        assert_ne!(one.get(".:abcdefgh1"), moved.get(".:abcdefgh1"));
        assert_eq!(one.get(".:abcdefgh1"), shifted.get(".:abcdefgh1"));
    }

    #[test]
    fn a_qualified_marker_joins_on_its_origin_project() {
        let marks = marks("// § pkg:abcdefgh1\n// § abcdefgh2\n", "app");
        assert!(marks.contains_key("pkg:abcdefgh1"));
        assert!(marks.contains_key("app:abcdefgh2"));
    }

    #[test]
    fn frankenstein_merge_is_detected() {
        let left = LawSnapshot::from_law(&law("abcdefgh1", "Left.", &[("a", "L")]));
        let right = LawSnapshot::from_law(&law("abcdefgh1", "Right.", &[("a", "R")]));
        let merged = LawSnapshot::from_law(&law("abcdefgh1", "Mixed.", &[("a", "X")]));
        assert_ne!(left, right);
        assert_ne!(merged, left);
        assert_ne!(merged, right);
    }
}
