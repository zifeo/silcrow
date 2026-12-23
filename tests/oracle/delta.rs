//! The hidden inputs the oracle varies. Each takes two fresh copies of a built world, the
//! reference and the perturbed one, changes what its row of the context model names, and gives
//! the context each probe runs in. `None` when the world holds nothing to vary.
use std::path::{Path, PathBuf};

use crate::build::World;
use crate::obs::Ctx;
use crate::repo::Repo;

pub type Delta = fn(&Facts, &Repo, &Repo) -> Option<(Ctx, Ctx)>;

/// What a perturbation reads of the world it varies.
#[derive(Debug, Clone)]
pub struct Facts {
    pub default: String,
    pub nested: Option<String>,
    /// The branch `HEAD` is on, `None` when detached.
    pub branch: Option<String>,
    pub on_default: bool,
    pub pending: bool,
    /// An active law of the root project and its code file.
    pub active: Option<(String, String)>,
    /// The comparison point: `HEAD` on the default branch, the fork point elsewhere.
    pub fork: Option<String>,
    /// The start of the committed range `diff` reads: the fork point, or the root commit when
    /// `HEAD` is the fork point.
    pub start: Option<String>,
    /// A law of the root project `HEAD` holds, which `log` can follow.
    pub logged: Option<String>,
    /// A law of the nested project `HEAD` holds, by its address from the root.
    pub nested_logged: Option<String>,
}

impl Facts {
    pub fn of(w: &World) -> Facts {
        let laws = w.laws();
        let active = laws
            .iter()
            .filter(|l| l.project == "." && !l.struck && !l.draft)
            .find_map(|l| w.code_of(l).map(|c| (l.id.clone(), c)));
        let nested = w.nested();
        let sym = w.q(&["symbolic-ref", "-q", "--short", "HEAD"]);
        let status = w.q(&["status", "--porcelain"]).text;
        let fork = w.point();
        let head = w.q(&["rev-parse", "HEAD"]).text.trim().to_string();
        let start = match &fork {
            Some(f) if *f != head => Some(f.clone()),
            _ => w
                .q(&["rev-list", "--max-parents=0", "HEAD"])
                .text
                .lines()
                .next()
                .map(str::to_string),
        };
        let at_head = w.q(&["show", "HEAD:docs/decisions/n.md"]);
        let logged = at_head
            .ok
            .then(|| {
                at_head
                    .text
                    .split("<a id=\"")
                    .nth(1)
                    .map(|s| s[..9].to_string())
            })
            .flatten();
        let nested_logged = nested.as_ref().and_then(|sub| {
            let at = w.q(&["show", &format!("HEAD:{sub}/docs/decisions/n.md")]);
            let id = at.text.split("<a id=\"").nth(1).map(|s| s[..9].to_string());
            at.ok
                .then_some(id)
                .flatten()
                .map(|id| format!("{sub}:{id}"))
        });
        Facts {
            fork,
            start,
            logged,
            nested_logged,
            default: w.default.to_string(),
            nested,
            branch: sym.ok.then(|| sym.text.trim().to_string()),
            on_default: w.on_default(),
            pending: !status.trim().is_empty(),
            active,
        }
    }
}

pub fn git(r: &Repo, args: &[&str]) -> bool {
    r.git_with(Path::new(""), args, false).ok
}

fn same() -> Option<(Ctx, Ctx)> {
    Some((Ctx::default(), Ctx::default()))
}

pub fn branch_name(f: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    // On the default branch the name is the `--on-default-branch` gate, which is visible.
    if f.on_default {
        return None;
    }
    git(p, &["checkout", "-q", "-b", "oracle-other"]).then(same)?
}

pub fn detach(f: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    f.branch.as_ref()?;
    git(p, &["checkout", "-q", "--detach"]).then(same)?
}

/// Every project's block names another default branch, as f46qcnawn.f wants it named alike.
pub fn default_unlanded(f: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    let to = if f.default == "main" { "trunk" } else { "main" };
    let mut blocks = vec!["AGENTS.md".to_string()];
    blocks.extend(f.nested.iter().map(|n| format!("{n}/AGENTS.md")));
    for rel in blocks {
        let text = p.try_read(&rel)?;
        let tag = text.find('>')?;
        let head = &text[..tag];
        let attr = " default-branch=\"";
        let head = match head.find(attr) {
            Some(at) => {
                let end = at + attr.len() + head[at + attr.len()..].find('"')?;
                format!(
                    "{} default-branch=\"{to}\"{}",
                    &head[..at],
                    &head[end + 1..]
                )
            }
            None => format!("{head} default-branch=\"{to}\""),
        };
        p.write(&rel, &format!("{head}{}", &text[tag..]));
    }
    same()
}

pub fn origin_both(f: &Facts, r: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    let _ = r;
    git(
        p,
        &[
            "update-ref",
            &format!("refs/remotes/origin/{}", f.default),
            &f.default,
        ],
    )
    .then(same)?
}

pub fn origin_only(f: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    if f.on_default || f.branch.as_deref() == Some(f.default.as_str()) {
        return None;
    }
    let ok = git(
        p,
        &[
            "update-ref",
            &format!("refs/remotes/origin/{}", f.default),
            &f.default,
        ],
    ) && git(p, &["branch", "-q", "-D", &f.default]);
    ok.then(same)?
}

pub fn origin_head(_: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    let ok = git(
        p,
        &["update-ref", "refs/remotes/origin/oracle-elsewhere", "HEAD"],
    ) && git(
        p,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/oracle-elsewhere",
        ],
    );
    ok.then(same)?
}

pub fn remote_tracking(f: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    let b = f.branch.as_ref().filter(|b| **b != f.default)?;
    git(
        p,
        &["update-ref", &format!("refs/remotes/upstream/{b}"), "HEAD"],
    )
    .then(same)?
}

pub fn ci_set(_: &Facts, _: &Repo, _: &Repo) -> Option<(Ctx, Ctx)> {
    Some((Ctx::default(), Ctx::default().env("CI", "true")))
}

pub fn forge_var(f: &Facts, r: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    let origin = format!("refs/remotes/origin/{}", f.default);
    if !(git(r, &["update-ref", &origin, &f.default])
        && git(p, &["update-ref", &origin, &f.default]))
    {
        return None;
    }
    Some((
        Ctx::default()
            .env("CI", "true")
            .env("GITHUB_BASE_REF", &f.default),
        Ctx::default()
            .env("CI", "true")
            .env("CI_MERGE_REQUEST_TARGET_BRANCH_NAME", &f.default),
    ))
}

pub fn uncommitted(f: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    let (id, code) = f.active.as_ref()?;
    let body = p.try_read(code)?;
    p.write(code, &body.replacen("{}", "{ let _ = 7; }", 1));
    let note = "docs/decisions/n.md";
    let text = strike_head(&p.try_read(note)?, id);
    p.write(
        note,
        &format!("{text}\n**§ +oracle-new The oracle adds an uncommitted law.**\n"),
    );
    same()
}

/// The note with the head of `id` struck in place.
pub fn strike_head(note: &str, id: &str) -> String {
    let lines: Vec<String> = note
        .lines()
        .map(|l| {
            let open = format!("{id}</a> ");
            match (l.find(&open), l.strip_suffix("**")) {
                (Some(at), Some(body)) if !l[at + open.len()..].starts_with("~~") => {
                    let s = at + open.len();
                    format!("{}~~{}~~**", &body[..s], &body[s..])
                }
                _ => l.to_string(),
            }
        })
        .collect();
    format!("{}\n", lines.join("\n"))
}

pub fn staged(f: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    if !f.pending {
        return None;
    }
    let staged = !p
        .git_with(Path::new(""), &["diff", "--cached", "--quiet"], false)
        .ok;
    let ok = if staged {
        git(p, &["reset", "-q"])
    } else {
        git(p, &["add", "-A"])
    };
    ok.then(same)?
}

pub fn untracked(f: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    if let Some((id, _)) = &f.active {
        p.write(
            "src/oracle_untracked.rs",
            &format!("// § {id}\npub fn untracked() {{}}\n"),
        );
    }
    p.write("extra/AGENTS.md", "<silcrow>\n</silcrow>\n");
    p.write(
        "extra/docs/decisions/x.md",
        "# X\n\n**§ +oracle-extra The extra project holds an untracked law.**\n",
    );
    same()
}

pub fn ignored(f: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    p.append(".git/info/exclude", "ignored/\n");
    let marker = f
        .active
        .as_ref()
        .map_or(String::new(), |(id, _)| format!("// § {id}\n"));
    p.write("ignored/x.rs", &format!("{marker}pub fn ignored() {{}}\n"));
    p.write("ignored/AGENTS.md", "<silcrow>\n</silcrow>\n");
    // A nested checkout, as an agent worktree under a dot directory is.
    p.write(".dot/nested/AGENTS.md", "<silcrow>\n</silcrow>\n");
    p.write(
        ".dot/nested/docs/decisions/x.md",
        "# X\n\n**§ +oracle-dot A dot directory holds a law.**\n",
    );
    p.git_with(
        Path::new(".dot/nested"),
        &["init", "-q", "--template="],
        false,
    )
    .ok
    .then(same)?
}

pub fn move_worktree(f: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    let sub = f.nested.as_ref()?;
    let to = if sub == "svc" { "moved" } else { "lib/moved" };
    std::fs::create_dir_all(p.path(to).parent().unwrap()).ok()?;
    std::fs::rename(p.path(sub), p.path(to)).ok()?;
    same()
}

pub fn nested_gone(f: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    let sub = f.nested.as_ref()?;
    std::fs::remove_dir_all(p.path(sub)).ok()?;
    same()
}

pub fn subdir(_: &Facts, r: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    r.path("docs").is_dir().then_some(())?;
    let _ = p;
    Some((
        Ctx::default(),
        Ctx {
            cwd: PathBuf::from("docs"),
            ..Ctx::default()
        },
    ))
}

pub fn linked_sibling(_: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    git(
        p,
        &["worktree", "add", "-q", "--detach", ".wt/sibling", "HEAD"],
    )
    .then(same)?
}

pub fn run_in_linked(f: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    if f.pending {
        return None;
    }
    let dir = p.root().join(".wt/linked");
    git(
        p,
        &["worktree", "add", "-q", "--detach", ".wt/linked", "HEAD"],
    )
    .then_some(())?;
    Some((
        Ctx::default(),
        Ctx {
            root: Some(dir),
            ..Ctx::default()
        },
    ))
}

pub fn cache_cold(_: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    let _ = std::fs::remove_dir_all(p.path(".git/silcrow/cache"));
    same()
}

pub fn cache_off(_: &Facts, _: &Repo, _: &Repo) -> Option<(Ctx, Ctx)> {
    Some((Ctx::default(), Ctx::default().env("SILCROW_CACHE", "off")))
}

fn config(p: &Repo, k: &str, v: &str) -> Option<(Ctx, Ctx)> {
    git(p, &["config", k, v]).then(same)?
}

pub fn quote_path(_: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    config(p, "core.quotePath", "true")
}

pub fn color_always(_: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    config(p, "color.ui", "always")
}

pub fn diff_noprefix(_: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    config(p, "diff.noprefix", "true")
}

pub fn diff_renames_off(_: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    config(p, "diff.renames", "false")
}

pub fn diff_external(_: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    config(p, "diff.external", "/usr/bin/false")
}

pub fn autocrlf(_: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    config(p, "core.autocrlf", "true")
}

pub fn show_signature(_: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    config(p, "log.showSignature", "true")
}

/// The attributes git reads from the worktree, in a file git ignores so it is no change itself.
pub fn attributes(_: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    p.append(".git/info/exclude", ".gitattributes\n");
    p.write(".gitattributes", "*.rs -diff\n*.md diff=oracle\n");
    config(p, "diff.oracle.textconv", "/usr/bin/false")
}

pub fn hooks_path(_: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    config(p, "core.hooksPath", ".husky")
}

/// The default branch one commit deeper: an empty commit on its tip, which `HEAD` is on, with
/// the index and the worktree left as they were.
pub fn deeper(f: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    let branch = f.branch.as_ref().filter(|_| f.on_default)?;
    let tree = p.git_with(Path::new(""), &["rev-parse", "HEAD^{tree}"], false);
    tree.ok.then_some(())?;
    let commit = p.git_with(
        Path::new(""),
        &[
            "commit-tree",
            tree.text.trim(),
            "-p",
            "HEAD",
            "-m",
            "deeper",
        ],
        false,
    );
    commit.ok.then_some(())?;
    git(
        p,
        &[
            "update-ref",
            &format!("refs/heads/{branch}"),
            commit.text.trim(),
        ],
    )
    .then(same)?
}

/// A later clock: git writes every age against `GIT_TEST_DATE_NOW` when it is set.
pub fn clock_later(_: &Facts, _: &Repo, _: &Repo) -> Option<(Ctx, Ctx)> {
    Some((
        Ctx::default(),
        Ctx::default().env("GIT_TEST_DATE_NOW", "1893456000"),
    ))
}

/// Standard output a terminal, as a person at a shell runs the verb.
pub fn tty(_: &Facts, _: &Repo, _: &Repo) -> Option<(Ctx, Ctx)> {
    Some((
        Ctx::default(),
        Ctx {
            tty: true,
            ..Ctx::default()
        },
    ))
}

pub fn locale(_: &Facts, _: &Repo, _: &Repo) -> Option<(Ctx, Ctx)> {
    Some((
        Ctx::default(),
        Ctx::default()
            .env("LANG", "fr_FR.UTF-8")
            .env("LC_ALL", "fr_FR.UTF-8")
            .env("TZ", "Asia/Tokyo")
            .env("COLUMNS", "20")
            .env("PAGER", "false"),
    ))
}

pub fn home_skills(_: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    let home = p.home();
    for dir in [
        ".claude/skills/other",
        ".agents/skills/silcrow",
        ".codex/skills/silcrow",
    ] {
        std::fs::create_dir_all(home.join(dir)).ok()?;
        std::fs::write(
            home.join(dir).join("SKILL.md"),
            "---\nname: other\n---\nA skill.\n",
        )
        .ok()?;
    }
    same()
}

pub fn non_utf8_name(_: &Facts, r: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    use std::os::unix::ffi::OsStrExt;
    std::fs::create_dir_all(p.path("src")).ok()?;
    std::fs::create_dir_all(r.path("src")).ok()?;
    std::fs::write(r.path("src/plain-x.rs"), "pub fn z() {}\n").ok()?;
    let name = std::ffi::OsStr::from_bytes(b"plain-\xff.rs");
    std::fs::write(p.root().join("src").join(name), "pub fn z() {}\n").ok()?;
    same()
}

pub fn attr_defaults(_: &Facts, _: &Repo, p: &Repo) -> Option<(Ctx, Ctx)> {
    let mut any = false;
    for rel in [
        "AGENTS.md",
        "svc/AGENTS.md",
        "lib/core/AGENTS.md",
        "lib/svc/AGENTS.md",
    ] {
        let Some(text) = p.try_read(rel) else {
            continue;
        };
        let mut add = String::new();
        for (k, v) in [
            ("notes", "docs/decisions/**/*.md"),
            ("code", "**/*"),
            ("tests", "conventions"),
            ("test-markers", "error"),
            ("note-words", "error:3000"),
        ] {
            let head = &text[..text.find('>').unwrap_or(0)];
            if !head.contains(&format!(" {k}=\"")) {
                add.push_str(&format!(" {k}=\"{v}\""));
            }
        }
        p.write(
            rel,
            &text.replacen("<silcrow", &format!("<silcrow{add}"), 1),
        );
        any = true;
    }
    any.then(same)?
}
