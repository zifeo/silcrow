//! The modules that read the disk or start a program directly, past the `disallowed-methods` of
//! `clippy.toml`. The list only shrinks: a new module reads project files through `side` and
//! starts git through `git::git`.
use std::path::Path;

const ALLOWED: [&str; 7] = [
    "build.rs",
    "src/cache.rs",
    "src/git.rs",
    "src/list_tty.rs",
    "src/main.rs",
    "src/side.rs",
    "src/upgrade.rs",
];

const DISALLOWED: [&str; 8] = [
    "std::process::Command::new",
    "std::fs::read_to_string",
    "std::fs::read",
    "std::fs::read_dir",
    "std::fs::metadata",
    "std::path::Path::exists",
    "std::path::Path::is_file",
    "std::path::Path::is_dir",
];

fn sources(dir: &Path, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path.to_string_lossy().into_owned());
        }
    }
}

#[test]
fn only_the_allowlisted_modules_pass_the_disallowed_methods() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    sources(&root.join("src"), &mut files);
    files.push(root.join("build.rs").to_string_lossy().into_owned());
    let mut allowing: Vec<String> = files
        .iter()
        .filter(|file| {
            std::fs::read_to_string(file)
                .unwrap()
                .contains("allow(clippy::disallowed_methods)")
        })
        .map(|file| {
            Path::new(file)
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    allowing.sort();
    assert_eq!(
        allowing, ALLOWED,
        "the allowlist only shrinks: update ALLOWED when a module leaves it"
    );
    let config = std::fs::read_to_string(root.join("clippy.toml")).unwrap();
    for method in DISALLOWED {
        assert!(
            config.contains(&format!("path = \"{method}\"")),
            "clippy.toml no longer disallows {method}"
        );
    }
}
