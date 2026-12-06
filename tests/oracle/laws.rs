//! The text of a law or a clause, read from the decision notes, for failure reports.
use std::path::Path;

fn notes(dir: &Path, out: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            notes(&p, out);
        } else if p.extension().is_some_and(|x| x == "md") {
            out.push(std::fs::read_to_string(&p).unwrap_or_default());
        }
    }
}

/// `id` or `id.letter`, as the head sentence and the clause's line.
pub fn law_text(address: &str) -> String {
    let (id, letter) = address.split_once('.').unwrap_or((address, ""));
    let mut all = Vec::new();
    notes(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/decisions"),
        &mut all,
    );
    for text in all {
        let lines: Vec<&str> = text.lines().collect();
        let Some(at) = lines
            .iter()
            .position(|l| l.starts_with("**§") && l.contains(&format!("<a id=\"{id}\">{id}</a>")))
        else {
            continue;
        };
        let head = lines[at]
            .split(&format!("{id}</a> "))
            .nth(1)
            .unwrap_or(lines[at])
            .trim_end_matches("**");
        if letter.is_empty() {
            return format!("{address}: {head}");
        }
        let clause = lines[at + 1..]
            .iter()
            .take_while(|l| !l.starts_with("**§"))
            .find(|l| {
                let t = l.trim_start();
                t.starts_with(&format!("- ({letter})")) || t.starts_with(&format!("| ({letter})"))
            })
            .map_or("(letter not found)".to_string(), |l| l.trim().to_string());
        return format!("{address}: {head}\n      {clause}");
    }
    format!("{address}: (not found)")
}
