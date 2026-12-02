//! What every `silcrow` the suite spawns shares.

use assert_cmd::Command;

/// `CI` and each variable through which a CI job names its merge target. The suite runs on
/// GitHub Actions, which sets them, so a spawned `silcrow` drops them all, and a test that
/// reads one sets it itself.
pub const CI_VARS: [&str; 9] = [
    "CI",
    "GITHUB_BASE_REF",
    "CI_MERGE_REQUEST_DIFF_BASE_SHA",
    "CI_MERGE_REQUEST_TARGET_BRANCH_NAME",
    "BITBUCKET_PR_DESTINATION_BRANCH",
    "SYSTEM_PULLREQUEST_TARGETBRANCH",
    "CHANGE_TARGET",
    "BUILDKITE_PULL_REQUEST_BASE_BRANCH",
    "CI_COMMIT_TARGET_BRANCH",
];

/// The `silcrow` under test, with no CI variable of the job that runs the suite.
pub fn silcrow() -> Command {
    let mut com = Command::cargo_bin("silcrow").unwrap();
    for var in CI_VARS {
        com.env_remove(var);
    }
    com
}

/// Writes `scheme` as the hashing scheme the Silcrow block of the `AGENTS.md` at `root` records,
/// as a release of that scheme left it.
#[allow(dead_code)]
pub fn record_scheme(root: &std::path::Path, scheme: &str) {
    let path = root.join("AGENTS.md");
    let text = std::fs::read_to_string(&path).unwrap();
    let start = text.find("<silcrow").unwrap();
    let end = start + text[start..].find('>').unwrap();
    let tag = &text[start..end];
    let tag = match tag.find(" scheme=\"") {
        Some(at) => {
            let close = at + " scheme=\"".len() + tag[at + " scheme=\"".len()..].find('"').unwrap();
            format!("{}{}", &tag[..at], &tag[close + 1..])
        }
        None => tag.to_string(),
    };
    let tag = format!("{tag} scheme=\"{scheme}\"");
    std::fs::write(&path, format!("{}{tag}{}", &text[..start], &text[end..])).unwrap();
}

/// The hashing scheme the Silcrow block of the `AGENTS.md` at `root` records, if any.
#[allow(dead_code)]
pub fn recorded_scheme(root: &std::path::Path) -> Option<String> {
    let text = std::fs::read_to_string(root.join("AGENTS.md")).unwrap();
    let start = text.find("<silcrow")?;
    let tag = &text[start..start + text[start..].find('>')?];
    let at = tag.find(" scheme=\"")? + " scheme=\"".len();
    Some(tag[at..at + tag[at..].find('"')?].to_string())
}

/// Removes the hashing scheme from the Silcrow block of the `AGENTS.md` at `root`, as a release
/// that recorded it in no block left it.
#[allow(dead_code)]
pub fn unrecord_scheme(root: &std::path::Path) {
    let path = root.join("AGENTS.md");
    let text = std::fs::read_to_string(&path).unwrap();
    if let Some(scheme) = recorded_scheme(root) {
        std::fs::write(
            &path,
            text.replacen(&format!(" scheme=\"{scheme}\""), "", 1),
        )
        .unwrap();
    }
}

/// The scheme the `silcrow` under test hashes with, as `--version` writes it.
#[allow(dead_code)]
pub fn binary_scheme() -> String {
    let out = silcrow().arg("--version").output().unwrap();
    String::from_utf8(out.stdout)
        .unwrap()
        .trim()
        .rsplit_once("hashing scheme ")
        .unwrap()
        .1
        .to_string()
}
