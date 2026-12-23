use anyhow::Result;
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
    // § dveb6b5vj@66n6z
    let root = ws.root.as_path();
    let parents = head_parents(root);
    if parents.len() < 2 {
        return Ok(MergeReport::default());
    }
    let base = crate::git::run(root, &["merge-base", &parents[0], &parents[1]])?;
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
    // § dveb6b5vj.a@p5n29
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
        let merged = scan_at_rev(root, "HEAD", &rel)?;
        let left = scan_at_rev(root, &parents[0], &rel)?;
        let right = scan_at_rev(root, &parents[1], &rel)?;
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

/// The keys the two sides hold otherwise.
fn moved_keys<V: PartialEq>([before, after]: &[BTreeMap<String, V>; 2]) -> BTreeSet<String> {
    let keys = before.keys().chain(after.keys());
    keys.filter(|key| before.get(*key) != after.get(*key))
        .cloned()
        .collect()
}

/// Law keys `<projectpath>:<id>`, the project being the one whose note changed. Each side is
/// read over all its changed notes, so a law moved whole to another note did not change.
fn changed_law_ids(
    ws: &Workspace,
    base: &str,
    rev: &str,
    changed: &BTreeSet<PathBuf>,
) -> Result<BTreeSet<String>> {
    // § dveb6b5vj.a@gvqgk
    let mut sides: [BTreeMap<String, LawSnapshot>; 2] = Default::default();
    for rel in changed {
        if !is_decision(ws, base, rel)? && !is_decision(ws, rev, rel)? {
            continue;
        }
        for (side, at) in sides.iter_mut().zip([base, rev]) {
            let project = project_at(ws, at, rel)?;
            let laws = law_map(&scan_at_rev(&ws.root, at, rel)?).into_iter();
            side.extend(laws.map(|(id, law)| (format!("{project}:{id}"), law)));
        }
    }
    Ok(moved_keys(&sides))
}

/// Marker keys `<projectpath>:<id>`: the qualifier, or else the project the marker sits in.
/// Each side is read over all its changed files, so a renamed file changed no marker.
fn changed_marker_ids(
    ws: &Workspace,
    base: &str,
    rev: &str,
    changed: &BTreeSet<PathBuf>,
) -> Result<BTreeSet<String>> {
    // § dveb6b5vj.a@d7yaq
    let mut sides: [BTreeMap<String, Vec<String>>; 2] = Default::default();
    for rel in changed {
        if is_decision(ws, base, rel)? || is_decision(ws, rev, rel)? {
            continue;
        }
        for (side, at) in sides.iter_mut().zip([base, rev]) {
            let text = text_at(&ws.root, at, rel)?;
            for (key, marks) in marker_marks_in_text(rel, &text, &project_at(ws, at, rel)?) {
                let held = side.entry(key).or_default();
                held.extend(marks);
                held.sort();
            }
        }
    }
    Ok(moved_keys(&sides))
}

/// Each marker of `text` by its project and id: its address and digest, and the first line of
/// code under it. Each marker counts, so a second marker of one address, or a marker moved to
/// other code, changes the marks even when it carries no pin.
fn marker_marks_in_text(rel: &Path, text: &str, project: &str) -> BTreeMap<String, Vec<String>> {
    // § dveb6b5vj@f9833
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
    // § f46qcnawn.g@9b923
    Ok(crate::published::projects_at(&ws.root, rev)?
        .into_iter()
        .filter(|dir| rel.starts_with(dir))
        .max_by_key(|dir| dir.components().count())
        .map_or_else(|| ".".to_string(), |dir| crate::walk::slashed(&dir)))
    // § end f46qcnawn.g
}

/// Whether `rel`, relative to the workspace root, is a decision note at `rev`, under the block
/// and the nested projects `rev` holds.
fn is_decision(ws: &Workspace, rev: &str, rel: &Path) -> Result<bool> {
    // § f46qcnawn.g@g9q8e
    let key = project_at(ws, rev, rel)?;
    let (dir, inner) = match key.as_str() {
        "." => (ws.root.clone(), rel),
        key => (ws.root.join(key), rel.strip_prefix(key).unwrap_or(rel)),
    };
    let at = walk::Project::at_commit(&dir, rev)?;
    Ok(at.owns(inner) && at.is_note(inner))
}

/// The text `rev` holds at `rel`, empty when it holds none there.
fn text_at(root: &Path, rev: &str, rel: &Path) -> Result<String> {
    let read = crate::published::blobs_at(root, rev, &[rel.to_path_buf()])?.pop();
    Ok(read.flatten().unwrap_or_default())
}

fn scan_at_rev(root: &Path, rev: &str, rel: &Path) -> Result<Scan> {
    Ok(parse::scan_text(rel, &text_at(root, rev, rel)?))
}

/// The paths `base` and `rev` hold otherwise, a renamed file under both of its names.
fn files_changed(root: &Path, base: &str, rev: &str) -> Result<BTreeSet<PathBuf>> {
    let changes = crate::git::changes(root, &["diff", "--no-renames", base, rev])?;
    let paths = changes.iter().map(|change| change.new.as_str());
    Ok(paths.map(PathBuf::from).collect())
}

fn head_parents(root: &Path) -> Vec<String> {
    let parents = crate::git::run(root, &["rev-parse", "HEAD^@"]).unwrap_or_default();
    parents.lines().map(str::to_string).collect()
}

fn short_rev(rev: &str) -> &str {
    rev.get(..7).unwrap_or(rev)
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
