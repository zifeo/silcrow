# Upgrade

A binary installed from a release has no package manager to say that a newer one is out, so the CLI says it, and replaces itself from the same release assets the installer reads. A development build is built from its source and a release would overwrite that work, and a binary swap has no diff a dry run could show. The notice must never cost a command its result: it reads the network at most once a day, gives up fast, and stays silent wherever no person reads stderr.

**§ <a id="g24nqa18j">g24nqa18j</a> `silcrow upgrade` replaces the running binary with the latest GitHub release of `zifeo/silcrow`, or with the release `--version` names.**

- (a) It replaces nothing without a confirm, which `--yes` gives, and it refuses a development build.

- (b) It runs anywhere: the only tree it reads is the project around it, for the steps of [a4wspz4b2.c](../git.md#a4wspz4b2), and a tree it cannot read changes neither what it installs nor its exit status.

- (c) It installs only the archive published under the exact name for its platform, and only when the `.sha256` published beside it matches, failing otherwise, as the installer does.

- (d) When GitHub holds no release by the name it asks for, the latest included, it fails naming that release as not published.

Asked by the owner on 2026-09-01 and 2026-11-16: an auto upgrade.

**§ <a id="nfzrg1qsg">nfzrg1qsg</a> When a newer release is out, a command prints one line on stderr that names `silcrow upgrade`.**

- (a) A command keeps its result and its exit code whatever the notice meets, and a fetch that fails or times out stays silent.

- (b) It reads the network at most once a day, and nothing is fetched or printed where no person reads stderr: off a TTY, in CI, in a development build, and for `hook` and `upgrade`.

Asked by the owner on 2026-11-16.
