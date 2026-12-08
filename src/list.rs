use anyhow::Result;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::list_tty;
use crate::meta::{self, LawMeta};
use crate::parse;
use crate::workspace::ProjectRef;

pub fn run(
    projects: &[&ProjectRef],
    all: bool,
    long: bool,
    json: bool,
    id: Option<String>,
) -> Result<()> {
    // § v0nc7pmm7@gz1t3
    let mut registers = Vec::new();
    for project in projects {
        let scan = parse::scan_root(&project.dir)?;
        for err in &scan.form_errors {
            eprintln!(
                "warning: {}:{}: {}",
                err.loc.path.display(),
                err.loc.line,
                err.message
            );
        }
        report_duplicate_ids(&scan);
        registers.push((*project, scan));
    }
    if let Some(id) = id {
        // § n71fgy5xw.a@9rxnd
        let id = crate::hash::normalise_id(&id);
        let (project, scan) = &registers[0];
        return print_one(&project.dir, scan, &retired_ids(scan), &id, json);
    }
    let shown: Vec<_> = registers
        .iter()
        .map(|(project, scan)| {
            let groups = group_live(scan, &retired_ids(scan));
            let metas = if long {
                let ids: Vec<&str> = groups
                    .iter()
                    .flat_map(|(_, laws)| laws.iter().map(|law| law.id.as_str()))
                    .collect();
                meta::for_ids(&project.dir, &project.dir, scan, &ids)
            } else {
                BTreeMap::new()
            };
            (*project, groups, metas)
        })
        .collect();
    if json {
        print_json(&shown, all);
        return Ok(());
    }
    let mut text = String::new();
    for (project, groups, metas) in &shown {
        if all {
            text.push_str(&format!("Project  {}\n", project.key));
        }
        if long {
            text.push_str(&dump_string(groups, metas));
        } else {
            text.push_str(&list_tty::compact_string(groups, list_tty::term_width())?);
        }
    }
    list_tty::page(&text)
}

fn print_one(
    root: &Path,
    scan: &parse::Scan,
    retired: &HashSet<String>,
    id: &str,
    json: bool,
) -> Result<()> {
    // § kf718b2g7@d3nqk
    if retired.contains(id) {
        anyhow::bail!("`{id}` is retired");
    }
    let Some(law) = scan.laws.iter().find(|law| law.id == id) else {
        anyhow::bail!("no live law `{id}`");
    };
    let meta = meta::for_id(root, root, scan, id, true);
    if json {
        println!("{}", law_object(law, Some(&meta), true));
        return Ok(());
    }
    println!("{}  {} {}", law.name, sign(law), law.id);
    for (letter, text, draft) in live_clauses(law) {
        println!("  {}.{letter}{}  {text}", law.id, mark(draft));
    }
    print_law_meta(&meta);
    Ok(())
}

type Register<'a> = (
    &'a ProjectRef,
    Vec<(PathBuf, Vec<&'a parse::Law>)>,
    BTreeMap<String, LawMeta>,
);

fn print_json(registers: &[Register<'_>], all: bool) {
    // § v0nc7pmm7@j4p61
    let groups: Vec<_> = registers
        .iter()
        .flat_map(|(project, groups, metas)| groups.iter().map(move |g| (*project, g, metas)))
        .collect();
    println!("{{");
    println!("  \"decisions\": [");
    for (i, (project, (path, laws), metas)) in groups.iter().enumerate() {
        let comma = if i + 1 == groups.len() { "" } else { "," };
        println!("    {{");
        if all {
            println!("      \"project\": {},", json_str(&project.key));
        }
        println!("      \"path\": {},", json_str(&path.display().to_string()));
        println!("      \"laws\": [");
        for (j, law) in laws.iter().enumerate() {
            let inner = if j + 1 == laws.len() { "" } else { "," };
            println!("{}{inner}", law_object(law, metas.get(&law.id), false));
        }
        println!("      ]");
        println!("    }}{comma}");
    }
    println!("  ]");
    println!("}}");
}

fn law_object(law: &parse::Law, meta: Option<&LawMeta>, full: bool) -> String {
    // § kf718b2g7@yrkth
    let mut s = format!(
        "        {{\"id\": {}, \"name\": {}, \"draft\": {}, \"public\": {}",
        json_str(&law.id),
        json_str(&law.name),
        law.draft,
        law.public
    );
    s.push_str(", \"clauses\": [");
    for (i, (letter, text, draft)) in live_clauses(law).into_iter().enumerate() {
        if i > 0 {
            s.push_str(", ");
        }
        s.push_str(&format!(
            "{{\"letter\": {}, \"text\": {}, \"draft\": {draft}}}",
            json_str(letter),
            json_str(text)
        ));
    }
    s.push(']');
    // § end kf718b2g7
    if let Some(meta) = meta {
        s.push_str(&format!(", {}", meta_json(meta, full)));
    }
    s.push('}');
    s
}

fn meta_json(meta: &LawMeta, full: bool) -> String {
    let mut s = String::from("\"meta\": {");
    if let Some(date) = &meta.declared_on {
        s.push_str(&format!("\"declared_on\": {}", json_str(date)));
        if let Some(age) = &meta.age {
            s.push_str(&format!(", \"age\": {}", json_str(age)));
        }
    } else {
        s.push_str("\"declared_on\": null");
    }
    s.push_str(&format!(
        ", \"markers\": {{\"code\": {}, \"doc\": {}}}",
        meta.markers.code, meta.markers.doc
    ));
    if full {
        s.push_str(&format!(
            ", \"remints\": {}, \"accepts\": {}, \"repins\": {}, \"past_paths\": {}",
            meta.remints, meta.accepts, meta.repins, meta.past_paths
        ));
    }
    s.push('}');
    s
}

fn json_str(value: &str) -> String {
    serde_json::Value::from(value).to_string()
}

/// The clauses of `law` that bind, by letter, each with whether it is a draft: a struck clause
/// or a tombstone binds nothing.
pub fn live_clauses(law: &parse::Law) -> Vec<(&str, &str, bool)> {
    // § kf718b2g7@q4rx0
    let mut clauses: Vec<_> = law
        .clauses
        .iter()
        .filter(|al| !al.struck)
        .filter_map(|al| Some((al.letter.as_deref()?, al.text.as_str(), al.draft)))
        .collect();
    clauses.sort();
    clauses
}

/// A draft address: a draft law, or an active clause that is a draft, its own or its law's.
pub struct Draft<'a> {
    pub law: &'a parse::Law,
    pub clause: Option<&'a parse::Clause>,
}

impl Draft<'_> {
    pub fn loc(&self) -> &crate::model::Location {
        self.clause.map_or(&self.law.loc, |c| &c.loc)
    }

    pub fn address(&self) -> String {
        match self.clause.and_then(|c| c.letter.as_deref()) {
            Some(letter) => format!("{}.{letter}", self.law.id),
            None => self.law.id.clone(),
        }
    }

    /// The sentence of the law, or the text of the clause.
    pub fn text(&self) -> &str {
        self.clause.map_or(&self.law.name, |c| &c.text)
    }

    /// The address and its text, `§ <id>[.<letter>] <text>`.
    pub fn line(&self) -> String {
        format!("§ {} {}", self.address(), self.text())
    }
}

/// The drafts of `laws`, each law before its clauses, a clause with no letter left out.
pub fn drafts<'a>(laws: impl IntoIterator<Item = &'a parse::Law>) -> Vec<Draft<'a>> {
    let mut out = Vec::new();
    for law in laws.into_iter().filter(|law| !law.struck) {
        if law.draft {
            out.push(Draft { law, clause: None });
        }
        for clause in law
            .clauses
            .iter()
            .filter(|c| c.draft && !c.struck && c.letter.is_some())
        {
            out.push(Draft {
                law,
                clause: Some(clause),
            });
        }
    }
    out
}

/// The sign a head opens with, `§!` for a public promise and `§?` for a draft, as the note
/// writes it.
pub fn sign(law: &parse::Law) -> &'static str {
    // § pxmeee9ra.e@7c68h
    match (law.public, law.draft) {
        (true, true) => "§!?",
        (true, false) => "§!",
        (false, true) => "§?",
        (false, false) => "§",
    }
}

/// The `?` a draft clause carries after its letter, as the note writes it.
pub fn mark(draft: bool) -> &'static str {
    // § pxmeee9ra.e@p2wh7
    if draft {
        "?"
    } else {
        ""
    }
}

fn print_law_meta(meta: &LawMeta) {
    if let Some(date) = &meta.declared_on {
        match &meta.age {
            Some(age) => println!("  declared  {date}  ({age})"),
            None => println!("  declared  {date}"),
        }
    }
    println!(
        "  markers  code {}  doc {}",
        meta.markers.code, meta.markers.doc
    );
    println!(
        "  rewrites  remint {}  accept {}  re-pin {}",
        meta.remints, meta.accepts, meta.repins
    );
    println!("  past paths  {}", meta.past_paths);
}

fn dump_string(
    groups: &[(PathBuf, Vec<&parse::Law>)],
    metas: &BTreeMap<String, LawMeta>,
) -> String {
    // § kf718b2g7@9wrr5
    let mut out = String::from("\nLaws:\n");
    for (path, laws) in groups {
        out.push_str(&format!("  {}\n", path.display()));
        for law in laws {
            let id = law_id(law);
            out.push_str(&format!("    {}  {} {}\n", law.name, sign(law), id));
            for (letter, text, draft) in live_clauses(law) {
                out.push_str(&format!("      {id}.{letter}{}  {text}\n", mark(draft)));
            }
            let meta = &metas[id];
            if let Some(date) = &meta.declared_on {
                match &meta.age {
                    Some(age) => out.push_str(&format!("      declared  {date}  ({age})\n")),
                    None => out.push_str(&format!("      declared  {date}\n")),
                }
            }
            out.push_str(&format!(
                "      markers  code {}  doc {}\n",
                meta.markers.code, meta.markers.doc
            ));
        }
    }
    out
}

fn report_duplicate_ids(scan: &parse::Scan) {
    // § cmx8g7zp2.a@pwmnj
    let mut seen: HashMap<&str, &crate::model::Location> = HashMap::new();
    for law in &scan.laws {
        if let Some(first) = seen.get(law.id.as_str()) {
            eprintln!(
                "warning: {}:{}: duplicate law id {}, first carried at {}:{}",
                law.loc.path.display(),
                law.loc.line,
                law.id,
                first.path.display(),
                first.line
            );
        } else {
            seen.insert(&law.id, &law.loc);
        }
    }
}

fn retired_ids(scan: &parse::Scan) -> HashSet<String> {
    // § sh08cg85f.f@7029m
    let mut ids: HashSet<String> = HashSet::new();
    for law in &scan.laws {
        if law.struck {
            ids.insert(law.id.clone());
        }
    }
    ids
}

fn law_id(law: &parse::Law) -> &str {
    &law.id
}

fn group_live<'a>(
    scan: &'a parse::Scan,
    retired: &HashSet<String>,
) -> Vec<(PathBuf, Vec<&'a parse::Law>)> {
    let mut groups: Vec<(PathBuf, Vec<&'a parse::Law>)> = Vec::new();
    for law in &scan.laws {
        let id = law_id(law);
        if retired.contains(id) {
            continue;
        }
        if let Some(last) = groups.last_mut() {
            if last.0 == law.loc.path {
                last.1.push(law);
                continue;
            }
        }
        groups.push((law.loc.path.clone(), vec![law]));
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_strings_escape_every_control_character() {
        let raw = "a\u{1}b\tc\"d\\e\nf\u{1f}";
        let parsed: String = serde_json::from_str(&json_str(raw)).unwrap();
        assert_eq!(parsed, raw);
    }

    #[test]
    fn the_long_register_groups_laws_by_file_with_each_id_and_its_clauses() {
        let a = parse::scan_text(
            Path::new("docs/decisions/a.md"),
            "**§ abcdefgh1 First law.**\n\n- (b) Second clause.\n\n- (a) First clause.\n",
        );
        let b = parse::scan_text(
            Path::new("docs/decisions/b.md"),
            "**§ abcdefgh2 Other law.**\n",
        );
        let groups = vec![
            (PathBuf::from("docs/decisions/a.md"), vec![&a.laws[0]]),
            (PathBuf::from("docs/decisions/b.md"), vec![&b.laws[0]]),
        ];
        let metas = ["abcdefgh1", "abcdefgh2"]
            .into_iter()
            .map(|id| {
                let meta = LawMeta {
                    declared_on: None,
                    age: None,
                    markers: meta::MarkerCounts { code: 1, doc: 0 },
                    remints: 0,
                    accepts: 0,
                    repins: 0,
                    past_paths: 0,
                };
                (id.to_string(), meta)
            })
            .collect();
        let text = dump_string(&groups, &metas);
        assert_eq!(
            text,
            "\nLaws:\n  docs/decisions/a.md\n    First law.  § abcdefgh1\n      abcdefgh1.a  First clause.\n      abcdefgh1.b  Second clause.\n      markers  code 1  doc 0\n  docs/decisions/b.md\n    Other law.  § abcdefgh2\n      markers  code 1  doc 0\n"
        );
    }

    #[test]
    fn the_register_writes_a_draft_as_its_note_does() {
        let scan = parse::scan_text(
            Path::new("docs/decisions/a.md"),
            "**§? abcdefgh1 First law.**\n\n- (a) One.\n\n**§ abcdefgh2 Other law.**\n\n- (a) Two.\n\n- (b)? Three.\n",
        );
        let groups = vec![(
            PathBuf::from("docs/decisions/a.md"),
            vec![&scan.laws[0], &scan.laws[1]],
        )];
        let compact = list_tty::compact_string(&groups, 80).unwrap();
        assert!(compact.contains("  §? abcdefgh1\n"), "{compact}");
        assert!(compact.contains("    (a)? One."), "{compact}");
        assert!(compact.contains("  § abcdefgh2\n"), "{compact}");
        assert!(compact.contains("    (a) Two."), "{compact}");
        assert!(compact.contains("    (b)? Three."), "{compact}");
        let metas = ["abcdefgh1", "abcdefgh2"]
            .into_iter()
            .map(|id| {
                let meta = LawMeta {
                    declared_on: None,
                    age: None,
                    markers: meta::MarkerCounts { code: 0, doc: 0 },
                    remints: 0,
                    accepts: 0,
                    repins: 0,
                    past_paths: 0,
                };
                (id.to_string(), meta)
            })
            .collect();
        let long = dump_string(&groups, &metas);
        assert!(long.contains("First law.  §? abcdefgh1\n"), "{long}");
        assert!(long.contains("abcdefgh1.a?  One.\n"), "{long}");
        assert!(long.contains("abcdefgh2.b?  Three.\n"), "{long}");
        assert!(long.contains("abcdefgh2.a  Two.\n"), "{long}");
    }

    #[test]
    fn the_register_shows_only_the_clauses_that_bind() {
        let scan = parse::scan_text(
            Path::new("docs/decisions/a.md"),
            "**§ abcdefgh1 First law.**\n\n- (a) Live clause.\n\n- (b) ~~Struck clause.~~\n\n- (c) **Retired.**\n",
        );
        let law = &scan.laws[0];
        assert_eq!(live_clauses(law), [("a", "Live clause.", false)]);
        let groups = vec![(PathBuf::from("docs/decisions/a.md"), vec![law])];
        let meta = LawMeta {
            declared_on: None,
            age: None,
            markers: meta::MarkerCounts { code: 1, doc: 0 },
            remints: 0,
            accepts: 0,
            repins: 0,
            past_paths: 0,
        };
        let metas = BTreeMap::from([("abcdefgh1".to_string(), meta)]);
        let long = dump_string(&groups, &metas);
        let compact = list_tty::compact_string(&groups, 72).unwrap();
        let json = law_object(law, None, false);
        for text in [&long, &compact, &json] {
            assert!(text.contains("Live clause."), "{text}");
            assert!(!text.contains("Struck clause"), "{text}");
            assert!(!text.contains("Retired"), "{text}");
        }
        assert!(compact.contains("    (a) Live clause."), "{compact}");
    }

    #[test]
    fn compact_register_caps_law_at_two_lines() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let scan = parse::scan_root(&root).unwrap();
        let retired = retired_ids(&scan);
        let groups = group_live(&scan, &retired);
        let text = list_tty::compact_string(&groups, 72).unwrap();
        let mut expect_body = false;
        for line in text.lines() {
            assert!(line.chars().count() <= 72, "{line}");
            if line.starts_with("  § ") || line.starts_with("> § ") {
                expect_body = true;
            } else if expect_body {
                expect_body = false;
            }
        }
    }
}
