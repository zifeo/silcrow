//! The one reading of an address a person types, `[projectpath:]id[.letter]`: every verb that
//! takes one resolves it here, so `svc:x` from the root, `x` under `-C svc` or from a directory
//! of `svc`, `svc:x` under `-C svc`, and an alias anchor its head keeps name one project, one
//! law and one letter (d0ta3jafx.a, d0ta3jafx.b).

use anyhow::{bail, Result};

use crate::workspace::{ProjectRef, Workspace};

/// An address resolved against the workspace: the project that declares it, its id read as a
/// marker reads one, and its letter lowercase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address<'a> {
    pub project: &'a ProjectRef,
    pub id: String,
    pub letter: Option<String>,
}

impl Address<'_> {
    /// `id[.letter]`, as its own project writes it.
    pub fn local(&self) -> String {
        match &self.letter {
            Some(letter) => format!("{}.{letter}", self.id),
            None => self.id.clone(),
        }
    }

    /// The address as a marker of project `from` writes it: unqualified in its own project.
    pub fn from(&self, from: &ProjectRef) -> String {
        match self.project.key == from.key {
            true => self.local(),
            false => format!("{}:{}", self.project.key, self.local()),
        }
    }

    /// The address as it reads from the workspace root, where the root project is unqualified.
    pub fn rooted(&self) -> String {
        match self.project.key.as_str() {
            "." => self.local(),
            key => format!("{key}:{}", self.local()),
        }
    }
}

/// Resolves `raw` as typed in `here`, the project the run is in: a qualifier names a project of
/// the workspace, `.` the root one, and an unqualified address is `here`'s.
pub fn resolve<'a>(
    ws: &'a Workspace,
    here: Option<&'a ProjectRef>,
    raw: &str,
) -> Result<Address<'a>> {
    // § n71fgy5xw.a@ybnnw
    let (project, local) = match raw.rsplit_once(':') {
        Some((key, local)) => match ws.get(key) {
            Some(project) => (project, local),
            None => bail!(
                "§ {raw}: `{key}` is no project of the workspace, which holds {}",
                ws.list()
            ),
        },
        None => match here {
            Some(here) => (here, raw),
            None => bail!(
                "§ {raw} is unqualified and the run is in no project. Projects: {}. Qualify it, `<projectpath>:{raw}`, or run from its project.",
                ws.list()
            ),
        },
    };
    let (id, letter) = match local.split_once('.') {
        Some((id, letter)) => (id, Some(letter.to_lowercase())),
        None => (local, None),
    };
    let id = match id.len() {
        9 => crate::hash::normalise_id(id),
        _ => id.to_string(),
    };
    // § one d0ta3jafx.a@vydw3, b73qzqyt9.b@fbvne
    let id = kept_by(project, &id)?.unwrap_or(id);
    Ok(Address {
        project,
        id,
        letter,
    })
}

/// The id of the law of `project` whose head keeps `id` as an alias anchor, when no law of it
/// carries `id` itself.
fn kept_by(project: &ProjectRef, id: &str) -> Result<Option<String>> {
    let scan = crate::parse::scan_root(&project.dir)?;
    if scan.laws.iter().any(|law| law.id == id) {
        return Ok(None);
    }
    Ok(scan
        .laws
        .iter()
        .find(|law| law.aliases.iter().any(|alias| alias == id))
        .map(|law| law.id.clone()))
}

/// Resolves every address of `raws`, each once, and the one project they all name: a verb that
/// writes one project at a time refuses addresses of several.
pub fn resolve_one_project<'a>(
    ws: &'a Workspace,
    here: Option<&'a ProjectRef>,
    raws: &[String],
) -> Result<(&'a ProjectRef, Vec<Address<'a>>)> {
    let mut out: Vec<Address<'a>> = Vec::new();
    for raw in raws {
        let address = resolve(ws, here, raw)?;
        if out
            .first()
            .is_some_and(|a| a.project.key != address.project.key)
        {
            bail!("the addresses name more than one project: run the verb once per project");
        }
        if !out.contains(&address) {
            out.push(address);
        }
    }
    let project = match (out.first(), here) {
        (Some(first), _) => first.project,
        (None, Some(here)) => here,
        (None, None) => bail!("no address given"),
    };
    Ok((project, out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn ws() -> Workspace {
        let project = |key: &str| ProjectRef {
            key: key.to_string(),
            dir: PathBuf::from("/w").join(key),
            external: false,
        };
        Workspace {
            root: PathBuf::from("/w"),
            projects: vec![project("."), project("lib/svc"), project("pkg.v2")],
        }
    }

    #[test]
    fn every_spelling_of_one_address_resolves_alike() {
        let ws = ws();
        let root = ws.get(".");
        let svc = ws.get("lib/svc");
        let want = resolve(&ws, svc, "abcdefgh1.a").unwrap();
        for (here, raw) in [
            (root, "lib/svc:abcdefgh1.a"),
            (svc, "lib/svc:abcdefgh1.A"),
            (svc, "ABCDEFGHL.a"),
            (None, "lib/svc:abcdefghi.a"),
        ] {
            assert_eq!(resolve(&ws, here, raw).unwrap(), want, "{raw}");
        }
        assert_eq!(want.rooted(), "lib/svc:abcdefgh1.a");
        assert_eq!(want.from(svc.unwrap()), "abcdefgh1.a");
        let dot = resolve(&ws, svc, ".:abcdefgh1").unwrap();
        assert_eq!(dot.project.key, ".");
        assert_eq!(dot.rooted(), "abcdefgh1");
        assert_eq!(dot.from(svc.unwrap()), ".:abcdefgh1");
        assert_eq!(
            resolve(&ws, root, "pkg.v2:abcdefgh1").unwrap().project.key,
            "pkg.v2"
        );
    }

    #[test]
    fn an_alias_anchor_names_the_law_whose_head_keeps_it() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("docs/decisions")).unwrap();
        std::fs::write(
            dir.path().join("docs/decisions/n.md"),
            "# N\n\n**§ <a id=\"abcdefgh1\">abcdefgh1</a><a id=\"abcdefgh2\"></a> A law holds.**\n",
        )
        .unwrap();
        let ws = Workspace {
            root: dir.path().to_path_buf(),
            projects: vec![ProjectRef {
                key: ".".to_string(),
                dir: dir.path().to_path_buf(),
                external: false,
            }],
        };
        let here = ws.get(".");
        let by_alias = resolve(&ws, here, "ABCDEFGH2.a").unwrap();
        assert_eq!(
            (by_alias.id.as_str(), by_alias.letter.as_deref()),
            ("abcdefgh1", Some("a"))
        );
        assert_eq!(resolve(&ws, here, "abcdefgh1").unwrap().id, "abcdefgh1");
        assert_eq!(resolve(&ws, here, "abcdefgh3").unwrap().id, "abcdefgh3");
    }

    #[test]
    fn an_unknown_qualifier_or_an_unplaced_bare_address_fails() {
        let ws = ws();
        assert!(resolve(&ws, ws.get("."), "nope:abcdefgh1").is_err());
        assert!(resolve(&ws, None, "abcdefgh1").is_err());
    }

    #[test]
    fn several_projects_are_refused_and_duplicates_count_once() {
        let ws = ws();
        let root = ws.get(".");
        let raws = |r: &[&str]| r.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let (project, addrs) = resolve_one_project(
            &ws,
            root,
            &raws(&["lib/svc:abcdefgh1", "lib/svc:ABCDEFGH1"]),
        )
        .unwrap();
        assert_eq!((project.key.as_str(), addrs.len()), ("lib/svc", 1));
        assert!(
            resolve_one_project(&ws, root, &raws(&["abcdefgh1", "lib/svc:abcdefgh1"])).is_err()
        );
    }
}
