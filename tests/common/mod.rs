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
