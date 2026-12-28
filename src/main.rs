use anyhow::{Context, Result};
use clap::{CommandFactory, Parser, Subcommand};

mod accept;
mod address;
mod base;
mod cache;
mod check;
mod conflict;
mod conserve;
mod diff;
mod eject;
mod fallback;
mod follow;
mod git;
mod graph;
mod harness;
mod hash;
mod hook;
mod list;
mod list_path;
mod list_tty;
mod log;
mod luau;
mod marker;
mod merge;
mod meta;
mod model;
#[cfg(test)]
mod note_gen;
mod notice;
mod out;
mod par;
mod parse;
mod plane;
mod policy;
mod published;
mod remove;
mod resolve;
mod scheme;
mod side;
mod skill;
mod span;
mod span_lang;
mod squash;
mod stats;
mod stats_history;
mod timing;
mod upgrade;
mod walk;
mod workspace;
mod write;

const HELP_AFTER: &str = "\
`agent` is the live index of what an agent can do. A topic prints that protocol. \
`install` writes the `AGENTS.md` block and the hooks in this repo, \
and `install --dry-run` reports each one that differs from this binary.";

// § a4wspz4b2.d@c74m7
/// The version `--version` prints, with the hashing scheme of `scheme::PARTS` written as a block
/// records it, which a test holds equal, so `upgrade` can read the scheme of the binary it installed.
const VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    ", hashing scheme 25 core=26 rust=27 js=27 python=27 bash=26 yaml=26 helm=28 toml=26 ini=26 kcl=26 lua=30 protobuf=26 wit=26 sql=29"
);
// § end a4wspz4b2.d

#[derive(Parser)]
#[command(
    name = "silcrow",
    about = "Silcrow CLI",
    version = VERSION,
    disable_help_subcommand = true,
    after_help = HELP_AFTER
)]
struct Cli {
    /// Run as if started in this directory, as `git -C` does; `:/<path>` names it from the git root
    #[arg(short = 'C', value_name = "DIR", global = true)]
    dir: Option<std::path::PathBuf>,
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(clap::Args, Clone, Copy, Default)]
struct WriteFlags {
    // § j3m715h92.b@g4505
    /// Simulate every write and change nothing (default in a development build)
    #[arg(long, conflicts_with = "write")]
    dry_run: bool,

    /// Perform writes (default in a release build)
    #[arg(long)]
    write: bool,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
enum WriteMode {
    Dry,
    Write,
}

impl WriteMode {
    fn resolve(dry_run: bool, write: bool, dev_build: bool) -> Self {
        // § j3m715h92.c@84x98
        match (dry_run, write) {
            (true, _) => Self::Dry,
            (_, true) => Self::Write,
            _ if dev_build => Self::Dry,
            _ => Self::Write,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Dry => "dry-run: nothing will be written",
            Self::Write => "write: the tree will be modified",
        }
    }

    fn is_dry(self) -> bool {
        matches!(self, Self::Dry)
    }
}

fn dev_build() -> bool {
    // § j3m715h92.a@w9w7r
    cfg!(debug_assertions)
}

// § j3m715h92.g@1p9rh
#[derive(Parser)]
struct ListArgs {
    /// Show the metadata of each law
    #[arg(long)]
    long: bool,
    /// Print the register as JSON
    #[arg(long)]
    json: bool,
    /// Every project of the workspace, each law tagged with its project path
    #[arg(long, conflicts_with = "id")]
    all: bool,
    /// Law id whose metadata to print
    #[arg(value_name = "ID")]
    id: Option<String>,
    /// Only the laws and clauses whose pins read this file or line, `<file>[:<line>]`; repeatable
    #[arg(long, value_name = "FILE[:LINE]", conflicts_with_all = ["id", "all", "long"])]
    path: Vec<String>,
}

#[derive(Parser)]
struct StatsArgs {
    /// Print the figures as JSON
    #[arg(long)]
    json: bool,
    /// Measure the history: re-pins by cause, weekly totals and marker overhead
    #[arg(long)]
    history: bool,
    /// Revision or range git reads (default: the history of the default branch)
    #[arg(value_name = "RANGE", requires = "history")]
    range: Option<String>,
    /// Read only the commits after this date, as `git log --since` reads it
    #[arg(long, value_name = "DATE", requires = "history")]
    since: Option<String>,
}

#[derive(Parser)]
struct DiffArgs {
    // § one cme63msgx.a@4h4d1
    /// Revisions as `git diff` takes them: none for the published tree against the worktree,
    /// `<rev>` against the worktree, `<a> <b>` or `<a>..<b>`, or `<a>...<b>` from their merge-base
    #[arg(value_name = "REV", num_args = 0..=2)]
    revs: Vec<String>,
    // § one cme63msgx.d@n55nt
    /// Keep only this law or clause, `[projectpath:]id[.letter]`; repeatable
    #[arg(long = "law", value_name = "ADDRESS")]
    laws: Vec<String>,
    /// Show hash scheme remint detail
    #[arg(long)]
    verbose: bool,
    /// Print the review as JSON
    #[arg(long, conflicts_with = "md")]
    json: bool,
    /// Print the markdown review packet, to hand to a reviewing agent
    #[arg(long)]
    md: bool,
    /// Diff every project of the workspace
    #[arg(long)]
    all: bool,
}

#[derive(Parser)]
struct AcceptArgs {
    /// Laws or clauses to accept as they now stand, each `[projectpath:]id` or `[projectpath:]id.letter`.
    /// Several are re-pinned in one reading of the tree, and a failing one writes nothing
    #[arg(value_name = "ADDRESS", required_unless_present = "drifted")]
    addrs: Vec<String>,
    /// Every address with a drifted pin, a bare marker that drifted since its last pin included,
    /// each named as it is re-pinned. Read them in `diff` first
    #[arg(long, conflicts_with = "addrs")]
    drifted: bool,
    /// With `--drifted`, every project of the workspace
    #[arg(long, requires = "drifted")]
    all: bool,
    // § one xnsbksxv6.i@bs0z8
    /// With `--drifted`, only the drifted pins in this file or whose pin reads it, through a
    /// followed body or the YAML keys above its span; repeatable
    #[arg(long, value_name = "FILE", requires = "drifted")]
    path: Vec<String>,
    #[command(flatten)]
    flags: WriteFlags,
}

#[derive(Parser)]
struct LogArgs {
    /// Law id to trace
    #[arg(value_name = "ID")]
    id: String,
    /// Show hash scheme remint steps and each re-pin commit
    #[arg(long)]
    verbose: bool,
}

#[derive(Parser)]
struct HookArgs {
    /// Git hook event name
    #[arg(value_name = "EVENT")]
    event: String,
    /// Arguments passed by git
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    rest: Vec<String>,
}

#[derive(Parser)]
struct CheckArgs {
    // § f46qcnawn@18gdn
    /// Revision to compare against, naming each change a person must see before the merge
    /// (default: under `CI`, the merge-base of the merge target the forge names)
    #[arg(long)]
    base: Option<String>,
    /// Check every project of the workspace in one report
    #[arg(long)]
    all: bool,
    /// Also print the scan count, every resolved reference, and every absent optional marker
    #[arg(long, conflicts_with = "json")]
    verbose: bool,
    /// Print the findings as one JSON object, of the schema the README documents
    #[arg(long)]
    json: bool,
    /// Keep only the findings in this file; repeatable. Others are neither printed, counted nor failed on
    #[arg(long, value_name = "FILE")]
    path: Vec<String>,
    /// Write the review packet of a comparing check to this file, empty when it holds none,
    /// for a forge with no job summary, such as a GitLab artifact
    #[arg(long, value_name = "FILE")]
    review_out: Option<std::path::PathBuf>,
}

#[derive(Parser)]
struct FixArgs {
    // § jed5hb8sa.a@sjr3z
    /// After a hashing scheme change, remint the pin digests that held at `HEAD`, or with no
    /// scheme change recorded, every law id that does not hash its sentence
    #[arg(long)]
    remint: bool,
    /// Fix every project of the workspace
    #[arg(long)]
    all: bool,
    #[command(flatten)]
    flags: WriteFlags,
}

#[derive(Parser)]
struct SquashArgs {
    /// Run on the default branch, where no pull request reviews the change
    #[arg(long)]
    on_default_branch: bool,
    #[command(flatten)]
    flags: WriteFlags,
}

#[derive(Parser)]
struct CompressArgs {
    /// Struck laws or clauses whose strike the published tree, the fork point with the default
    /// branch, holds, each `[projectpath:]id` or `[projectpath:]id.letter`
    #[arg(value_name = "ADDRESS", required = true)]
    addrs: Vec<String>,
    /// Run on the default branch, where no pull request reviews the change
    #[arg(long)]
    on_default_branch: bool,
    #[command(flatten)]
    flags: WriteFlags,
}

#[derive(Parser)]
struct InstallArgs {
    #[command(flatten)]
    flags: WriteFlags,
}

#[derive(Parser)]
struct EjectArgs {
    /// Eject every project of the workspace
    #[arg(long)]
    all: bool,
    #[command(flatten)]
    flags: WriteFlags,
}

#[derive(Parser)]
struct UpgradeArgs {
    /// Install this version (e.g. 0.2.3) instead of the latest
    #[arg(long, value_name = "VERSION")]
    version: Option<String>,
    /// Skip the confirm
    #[arg(short, long)]
    yes: bool,
}

#[derive(Parser)]
struct AgentArgs {
    /// Topic from the index (`explore`, `code`, `author`, `adopt`, `review`, ...)
    #[arg(value_name = "TOPIC")]
    topic: Option<String>,
}
// § end j3m715h92.g

#[derive(Subcommand)]
enum Commands {
    // § anabq1wt3@wkmgx
    /// Active register of laws, as text wherever stdout goes, a TTY paged, and as JSON under --json.
    List(ListArgs),
    /// Review of a change law by law, then what no law governs
    Diff(DiffArgs),
    /// Validate the graph. Never writes.
    Check(CheckArgs),
    /// Mint ids, rewrite pointers and links, pin bare markers
    Fix(FixArgs),
    // § one m2gcm2ckr@sx3qw
    /// Give the notes squash-merge semantics: drop each struck law or clause the default branch never held active
    Squash(SquashArgs),
    /// Accept laws or clauses as they now stand: remint a law whose sentence moved, re-pin their markers, and remove the markers of a struck address
    Accept(AcceptArgs),
    /// Abrogate published strikes to shorten a note, a person's explicit act for the size of what an agent reads: a struck law leaves the tree, a struck clause becomes a tombstone
    Compress(CompressArgs),
    /// Print a law's genealogy from git log -S
    Log(LogArgs),
    /// Size of the law set and of what its pins read, or with --history how its pins moved, as text wherever stdout goes and as JSON under --json.
    Stats(StatsArgs),
    /// Index of what an agent can do. A topic prints that protocol.
    Agent(AgentArgs),
    /// Write the `AGENTS.md` block and the git hooks in this repo
    Install(InstallArgs),
    /// Remove Silcrow: markers, note grammar, the block, and the hooks
    Eject(EjectArgs),
    /// Replace this binary with the latest GitHub release
    Upgrade(UpgradeArgs),
    /// Git hook entry point (written by `silcrow install`)
    #[command(hide = true)]
    Hook(HookArgs),
    /// Show available commands
    Help,
}

impl Commands {
    fn writes(&self) -> bool {
        // § anabq1wt3.a@sr273
        matches!(
            self,
            Commands::Fix(_)
                | Commands::Accept(_)
                | Commands::Squash(_)
                | Commands::Compress(_)
                | Commands::Install(_)
                | Commands::Eject(_)
        )
    }

    /// The `--dry-run` and `--write` of a verb that writes, its own binary for `upgrade`.
    fn write_flags(&self) -> Option<WriteFlags> {
        // § j3m715h92.g@w275f
        match self {
            Commands::Fix(FixArgs { flags, .. })
            | Commands::Accept(AcceptArgs { flags, .. })
            | Commands::Squash(SquashArgs { flags, .. })
            | Commands::Compress(CompressArgs { flags, .. })
            | Commands::Install(InstallArgs { flags })
            | Commands::Eject(EjectArgs { flags, .. }) => Some(*flags),
            _ => None,
        }
    }
}

fn main() -> Result<()> {
    exit_quietly_on_a_closed_stdout();
    std::thread::Builder::new()
        .stack_size(par::STACK)
        .spawn(run)?
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

/// `silcrow log <id> | head -1` closes stdout early, and `println!` panics on the broken pipe.
/// Exit as a process killed by `SIGPIPE` does, with no message, rather than report a crash.
fn exit_quietly_on_a_closed_stdout() {
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if luau::parsing() {
            return;
        }
        let payload = info.payload();
        let message = payload
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| payload.downcast_ref::<&str>().copied())
            .unwrap_or_default();
        // `EPIPE` is 32 on Linux and macOS, and the panic message ends with the error it got.
        let broken_pipe = std::io::Error::from_raw_os_error(32).to_string();
        if message.starts_with("failed printing to stdout") && message.ends_with(&broken_pipe) {
            std::process::exit(141);
        }
        report(info);
    }));
}

/// Runs the command, and keeps what a failed run derived: the next one reads the same tree.
fn run() -> Result<()> {
    timing::start();
    let result = run_command();
    cache::flush();
    result
}

fn run_command() -> Result<()> {
    let cli = Cli::parse();
    start_in(cli.dir.as_deref())?;
    // § anabq1wt3.c@ksddx
    if cli.command.is_none() {
        Cli::command().print_help()?;
        println!();
        return Ok(());
    }
    // § end anabq1wt3.c
    let flags = cli.command.as_ref().and_then(Commands::write_flags);
    let flags = flags.unwrap_or_default();
    let mode = WriteMode::resolve(flags.dry_run, flags.write, dev_build());
    // § g24nqa18j.b@eejxk
    if let Some(Commands::Upgrade(args)) = &cli.command {
        return upgrade::self_upgrade(args.version.as_deref(), args.yes, dev_build());
    }
    // § end g24nqa18j.b
    let writes = cli.command.as_ref().is_some_and(Commands::writes);
    // `fix`, `accept` and a hook write through `write` alone, and a hook forgets its walks when
    // it writes the index out. `install`, `eject` and `squash` write or run git besides.
    let walks_once = !writes || matches!(cli.command, Some(Commands::Fix(_) | Commands::Accept(_)));
    if walks_once {
        walk::read_only_run();
    }
    let cwd = std::env::current_dir()?;
    if matches!(&cli.command, Some(Commands::Hook(args)) if args.event == "pre-commit")
        && timing::phase("look for a project in the change", || {
            hook::touches_no_project(&workspace::root_of(&cwd))
        })?
    {
        return Ok(());
    }
    let ws = timing::phase("find the projects", || workspace::Workspace::discover(&cwd))?;
    cache::open(&ws.root);
    let near = ws.enclosing(&cwd);
    // § fcknw57x1@kc5r7
    if matches!(
        cli.command,
        Some(
            Commands::Check(_)
                | Commands::Accept(_)
                | Commands::List(_)
                | Commands::Diff(_)
                | Commands::Squash(_)
                | Commands::Compress(_)
                | Commands::Log(_)
                | Commands::Stats(_)
                | Commands::Eject(_)
                | Commands::Install(_)
        )
    ) {
        // A `.git` file `install` cannot follow is named as such before git fails on it.
        if matches!(cli.command, Some(Commands::Install(_))) {
            hook::hooks_dir(&ws.root)?;
        }
        timing::phase("look for conflicts", || {
            conflict::refuse(&ws, &std::collections::BTreeMap::new())
        })?;
    }
    // § end fcknw57x1

    // § j3m715h92.d@pw80p
    if dev_build() && writes && !matches!(cli.command, Some(Commands::Hook(_))) {
        eprintln!("silcrow: {}", mode.label());
    }
    // § end j3m715h92.d
    let acts_on_project = matches!(
        cli.command,
        None | Some(
            Commands::List(_)
                | Commands::Diff(_)
                | Commands::Check(_)
                | Commands::Fix(_)
                | Commands::Squash(_)
                | Commands::Compress(_)
                | Commands::Accept(_)
                | Commands::Log(_)
                | Commands::Stats(_)
                | Commands::Eject(_)
        )
    );
    // § d0ta3jafx.y@ywc89
    if matches!(cli.command, Some(Commands::Accept(_))) {
        side::require_history(&ws.root)?;
    }
    // § end d0ta3jafx.y
    // § egfcsmhyg.h@ahtw7
    // A verb that reads commits alone finds its projects in the commit it reads.
    let reads_commits = match &cli.command {
        Some(Commands::Log(_)) => true,
        Some(Commands::Stats(args)) => args.history && args.range.is_some(),
        Some(Commands::Diff(args)) => {
            let rev = diff::revision(&args.revs).ok().flatten();
            diff::range_end(rev.as_deref()).is_some()
        }
        _ => false,
    };
    // § end egfcsmhyg.h
    if acts_on_project && !reads_commits && ws.projects.is_empty() {
        // § egfcsmhyg.h@y1c3y
        if !crate::side::exists(ws.root.join(".git")) {
            anyhow::bail!(
                "Silcrow is not installed here: no `AGENTS.md` carries a Silcrow block, and this folder is in no git repository, where `silcrow install` writes. Run `git init`, then `silcrow install`."
            );
        }
        anyhow::bail!(
            "Silcrow is not installed here: no `AGENTS.md` carries a Silcrow block. Run `silcrow install`."
        );
    }

    // § jktfe2atw.c@2fqyq
    let is_check = matches!(cli.command, Some(Commands::Check(_)));
    // A verb that reads commits alone reads no block of the worktree, so it reports none.
    let revisions = match &cli.command {
        Some(Commands::Log(_)) => true,
        Some(Commands::Stats(args)) => args.history,
        Some(Commands::Diff(args)) => {
            let rev = diff::revision(&args.revs).ok().flatten();
            diff::range_end(rev.as_deref()).is_some()
        }
        _ => false,
    };
    let probe_quiet = revisions
        || matches!(
            cli.command,
            Some(Commands::Hook(_) | Commands::Install(_) | Commands::Eject(_))
        );
    if !is_check && !probe_quiet {
        if let Some(project) = near {
            harness::report_drift(&project.dir)?;
        }
    }
    // § end jktfe2atw.c

    // § nfzrg1qsg.b@305tc
    let notice = notice::begin_release_check(
        !dev_build() && !matches!(cli.command, Some(Commands::Hook(_))),
    );
    // § end nfzrg1qsg.b
    let result = match cli.command {
        Some(Commands::List(args)) if !args.path.is_empty() => {
            // § d0ta3jafx.a@k5k0f
            // A path names its file wherever the run starts: the project that holds the first
            // one reads them.
            let first = args.path[0]
                .rsplit_once(':')
                .map_or(args.path[0].as_str(), |(p, _)| p);
            let owner = std::fs::canonicalize(cwd.join(first))
                .ok()
                .and_then(|path| path.parent().and_then(|dir| ws.enclosing(dir)));
            let project = match owner {
                Some(project) => ws.require(&project.dir)?,
                None => ws.require(&cwd)?,
            };
            // § end d0ta3jafx.a
            list_path::run(&ws, project, &cwd, &args.path, args.json)
        }
        Some(Commands::List(args)) if args.id.is_some() || args.long => {
            let law = args
                .id
                .as_deref()
                .map(|id| address::resolve(&ws, near, id))
                .transpose()?;
            let projects = match &law {
                Some(law) => vec![ws.require(&law.project.dir)?],
                None if args.all => ws.local(),
                None => vec![ws.require(&cwd)?],
            };
            // § d0ta3jafx.z@8g9vw
            for project in &projects {
                side::require_commits(&project.dir)?;
            }
            // § end d0ta3jafx.z
            if law.as_ref().is_some_and(|law| law.letter.is_some()) {
                anyhow::bail!("list expects a 9-character law id");
            }
            let id = law.map(|law| law.id);
            list::run(&projects, args.all, args.long, args.json, id)
        }
        Some(Commands::List(args)) => {
            // § egfcsmhyg.e@zyrvc
            let projects = if args.all {
                ws.local()
            } else {
                vec![ws.require(&cwd)?]
            };
            list::run(&projects, args.all, args.long, args.json, args.id)
        }
        Some(Commands::Diff(args)) => {
            let rev = diff::revision(&args.revs)?;
            diff::refuse_unresolved(&ws.root, rev.as_deref())?;
            let end = diff::range_end(rev.as_deref());
            // A range is read in a checkout of its end, where `HEAD` names that end.
            let rev = match end {
                Some(_) => rev.map(|rev| diff::pinned(&ws.root, &rev)).transpose()?,
                None => rev,
            };
            let end = diff::range_end(rev.as_deref());
            // § n4fbh9vd4.k@0kntt
            // A committed range never reads the worktree: it is read from a checkout of its
            // right end, which holds every project that end holds.
            let tree = end
                .as_deref()
                .map(|end| side::Tree::at(&ws.root, end))
                .transpose()?;
            let read = tree.as_ref().map_or(&ws, |tree| &tree.ws);
            let here = match (&tree, &end) {
                (Some(tree), Some(end)) => tree.holding(near, &cwd, end)?,
                _ => near,
            };
            let held_here = || match (here, &end) {
                (Some(project), _) => Ok(project),
                (None, Some(end)) => {
                    anyhow::bail!("`{end}` holds no project at {}", cwd.display())
                }
                (None, None) => ws.require(&cwd),
            };
            // § end n4fbh9vd4.k
            // § d0ta3jafx.a@0shje
            // A `--law` review reads every project, so each pin of the addresses shows whatever
            // directory or spelling named them.
            let laws = args
                .laws
                .iter()
                .map(|law| address::resolve(read, here, law))
                .collect::<Result<Vec<_>>>()?;
            let projects = match args.all || !laws.is_empty() {
                true => read.local(),
                false => vec![held_here()?],
            };
            let laws: Vec<String> = laws.iter().map(address::Address::rooted).collect();
            // § end d0ta3jafx.a
            name_broken_graphs(read, &projects, end.as_deref())?;
            diff::run(
                read,
                &projects,
                args.all,
                rev,
                &laws,
                args.verbose,
                diff::Form::chosen(args.json, args.md),
            )
        }
        Some(Commands::Agent(args)) => skill::print(args.topic.as_deref()),
        Some(Commands::Install(_)) => plane::install(mode.is_dry()),
        Some(Commands::Help) => {
            Cli::command().print_help()?;
            println!();
            Ok(())
        }
        Some(Commands::Check(args)) => {
            let projects = if args.all {
                ws.local()
            } else {
                vec![ws.require(&cwd)?]
            };
            let filter = check_filter(&ws, &projects, &cwd, &args.path)?;
            run_check(
                &ws,
                &projects,
                args.base.as_deref(),
                args.all,
                CheckOutput {
                    verbose: args.verbose,
                    json: args.json,
                    filter,
                    review_out: args.review_out.as_ref().map(|path| cwd.join(path)),
                },
            )
        }
        Some(Commands::Fix(args)) => {
            // § one egfcsmhyg@88c75
            let mut projects = if args.all {
                ws.local()
            } else {
                vec![ws.require(&cwd)?]
            };
            // § sz5rb62rg.f@tshhv
            let mut unrecorded: Vec<&workspace::ProjectRef> = Vec::new();
            if !args.remint {
                let mut recorded = Vec::new();
                for project in projects {
                    let agents = project.dir.join("AGENTS.md");
                    let text = crate::side::read_to_string(&agents)
                        .with_context(|| format!("cannot read `{}`", agents.display()))?;
                    match scheme::has_block(&text) && !policy::records_scheme(&text) {
                        true => unrecorded.push(project),
                        false => recorded.push(project),
                    }
                }
                projects = recorded;
            }
            let unrecorded_error = format!("AGENTS.md: {}", policy::unrecorded_scheme());
            if !args.all && !unrecorded.is_empty() {
                anyhow::bail!("{unrecorded_error}");
            }
            // § end sz5rb62rg.f
            // § z0xqn70bp.h@et93n
            let spelled = |project: &workspace::ProjectRef, text: &str| {
                format!("[{}] {}", project.key, check::spelled(&ws, project, text))
            };
            let release = |project: &workspace::ProjectRef, written: &[u8]| {
                out::release(spelled_output(&ws, project, written).as_bytes());
            };
            // § end z0xqn70bp.h
            // § sz5rb62rg.g@g820x
            if args.remint {
                let binary = scheme::Scheme::binary();
                for project in &projects {
                    if let Some(recorded) = scheme::recorded_in(&project.dir)?
                        .filter(|recorded| recorded.newer_than(&binary))
                    {
                        anyhow::bail!(spelled(
                            project,
                            &format!("AGENTS.md records hashing scheme {recorded}, which a newer release of Silcrow wrote, and this binary hashes with scheme {binary}: `fix --remint` would move the project back, so it writes nothing. Run `silcrow upgrade`, then `silcrow fix --remint` if `silcrow check` still names it.")
                        ));
                    }
                }
            }
            // § end sz5rb62rg.g
            // § fcknw57x1.c@mfha5
            let resolved = conflict::resolve_digests(&ws, &projects, mode.is_dry())?;
            conflict::refuse(&ws, &resolved)?;
            // A dry run reads each file it resolved as the write leaves it, so both read one tree.
            if mode.is_dry() {
                for (path, text) in &resolved {
                    side::stage(path.clone(), text.clone());
                }
            }
            // § end fcknw57x1.c
            // § egfcsmhyg.g@07pp8
            let mut failed: Vec<String> = unrecorded
                .iter()
                .map(|project| spelled(project, &unrecorded_error))
                .collect();
            // A run that fails writes nothing but the conflicts it resolved: `--all` first reads
            // every project as a dry run would, and goes on only when none fails. It shows the
            // dry read of each project that failed, whose error names the lines it printed.
            if args.all {
                // The dry read stages what each project would write for the next one, and the
                // run itself starts again from the tree.
                side::unstaged_after(|| {
                    for project in &projects {
                        let (result, written) =
                            out::held(|| resolve::run(&ws, project, true, args.remint));
                        if let Err(e) = result {
                            println!("[{}]", project.key);
                            release(project, &written);
                            failed.push(spelled(project, &format!("{e:#}")));
                        }
                    }
                });
            }
            if !failed.is_empty() {
                let wrote = match mode.is_dry() || resolved.is_empty() {
                    true => "wrote nothing",
                    false => "wrote only the conflicts it resolved",
                };
                anyhow::bail!(
                    "fix failed in {} project(s), and {wrote}:\n{}",
                    failed.len(),
                    failed.join("\n")
                );
            }
            // Projects that rewrite no decision note read nothing another writes: they run
            // beside each other, and each prints in project order what it would have printed
            // alone.
            let independent = (args.all && !args.remint && projects.len() > 1)
                .then(|| {
                    let unscoped: Vec<_> = projects.iter().map(|p| (*p, None)).collect();
                    resolve::independent_plans(&ws, &unscoped)
                })
                .flatten();
            match independent {
                Some(plans) => {
                    let runs = par::map(
                        projects.iter().zip(plans).collect(),
                        |_| 1,
                        |(p, plan)| {
                            out::held(|| {
                                say!("[{}]", p.key);
                                resolve::run_planned(&ws, p, mode.is_dry(), plan)
                            })
                        },
                    );
                    for (project, (result, written)) in projects.iter().zip(runs) {
                        release(project, &written);
                        if let Err(e) = result {
                            failed.push(spelled(project, &format!("{e:#}")));
                        }
                    }
                }
                None => {
                    let mut first = Vec::new();
                    for project in &projects {
                        if args.all {
                            println!("[{}]", project.key);
                        }
                        let (result, written) =
                            out::held(|| resolve::run(&ws, project, mode.is_dry(), args.remint));
                        release(project, &written);
                        first.push(written);
                        match result {
                            Err(e) if args.all => failed.push(spelled(project, &format!("{e:#}"))),
                            result => result?,
                        }
                    }
                    // A project that ran before another changed it, by a draft implemented or a
                    // name minted for its markers, is fixed once more, and shown when it did more.
                    if args.all && projects.len() > 1 && failed.is_empty() {
                        for (project, before) in projects.iter().zip(first) {
                            let (result, written) = out::held(|| {
                                resolve::run(&ws, project, mode.is_dry(), args.remint)
                            });
                            let idle = String::from_utf8_lossy(&written).contains("Nothing to fix");
                            if written != before && !idle {
                                println!("[{}]", project.key);
                                release(project, &written);
                            }
                            if let Err(e) = result {
                                failed.push(spelled(project, &format!("{e:#}")));
                            }
                        }
                    }
                }
            }
            if !failed.is_empty() {
                anyhow::bail!(
                    "fix failed in {} project(s), while writing, after its dry read passed:\n{}",
                    failed.len(),
                    failed.join("\n")
                );
            }
            // § end egfcsmhyg.g
            Ok(())
        }
        Some(Commands::Squash(args)) => squash::run(
            &ws,
            &ws.require(&cwd)?.dir,
            args.on_default_branch,
            mode.is_dry(),
        ),
        Some(Commands::Compress(args)) => {
            require_schemes(&ws)?;
            let (project, addrs) = address::resolve_one_project(&ws, near, &args.addrs)?;
            let project = ws.require(&project.dir)?;
            // § d0ta3jafx.c@5sj9f
            let mut addrs: Vec<String> = addrs.iter().map(address::Address::local).collect();
            addrs.sort();
            addrs.dedup();
            let mut typed = args.addrs.clone();
            typed.sort();
            typed.dedup();
            // § end d0ta3jafx.c
            remove::compress(
                &ws,
                project,
                &addrs,
                &typed.join(" "),
                args.on_default_branch,
                mode.is_dry(),
            )
        }
        Some(Commands::Eject(args)) => {
            // § qeka6zh48.a@tbywv
            let projects = if args.all {
                ws.local()
            } else {
                vec![ws.require(&cwd)?]
            };
            eject::run(&ws, &projects, mode.is_dry())
        }
        Some(Commands::Accept(args)) if args.drifted => {
            // § xnsbksxv6.h@3zksy
            let projects = if args.all {
                ws.local()
            } else {
                vec![ws.require(&cwd)?]
            };
            // § end xnsbksxv6.h
            require_schemes(&ws)?;
            // § xnsbksxv6.i@g7d8g
            let filter = check_filter(&ws, &projects, &cwd, &args.path)?;
            let paths = filter.as_ref().map_or(&[][..], |f| f.paths.as_slice());
            let label = filter.as_ref().map(|f| f.label.as_str());
            accept::run_drifted(&ws, &projects, paths, label, mode.is_dry())
            // § end xnsbksxv6.i
        }
        Some(Commands::Accept(args)) => {
            require_schemes(&ws)?;
            let addrs = args
                .addrs
                .iter()
                .map(|addr| address::resolve(&ws, near, addr))
                .collect::<Result<Vec<_>>>()?;
            // § xnsbksxv6.l@dzw9x
            let here = match (near, addrs.first()) {
                (Some(here), _) => here,
                (None, Some(first)) if !first.project.external => first.project,
                (None, _) => ws.require(&cwd)?,
            };
            // § end xnsbksxv6.l
            accept::run(&ws, here, &addrs, mode.is_dry())
        }
        Some(Commands::Log(args)) => {
            side::require_commits(&cwd)?;
            // § j38jtk0t2.c@0vnty
            let head = side::Tree::at(&ws.root, "HEAD")?;
            // § g4vqb5q5m.t@kx28v
            // The worktree is hidden to revisions: the address resolves in the projects `HEAD`
            // holds, from the project `HEAD` holds where the run starts, and an address spelled
            // with a path the worktree moved resolves where `HEAD` held that project.
            let at_head =
                |project: &workspace::ProjectRef| -> Result<Option<&workspace::ProjectRef>> {
                    Ok(published::dir_at(&project.dir, "HEAD")?
                        .and_then(|was| {
                            was.strip_prefix(&ws.root)
                                .ok()
                                .map(|rel| head.ws.root.join(rel))
                        })
                        .and_then(|was| head.ws.projects.iter().find(|p| p.dir == was)))
                };
            let moved = match near {
                Some(project) => at_head(project)?,
                None => None,
            };
            // The innermost of the two: a project the worktree moved, or one whose block it lost.
            let here = [moved, head.here(&cwd)]
                .into_iter()
                .flatten()
                .max_by_key(|p| p.dir.components().count());
            let (held, id, letter) = match address::resolve(&head.ws, here, &args.id) {
                Ok(law) => (
                    head.ws.require(&law.project.dir)?,
                    law.id.clone(),
                    law.letter.is_some(),
                ),
                Err(e) => {
                    let law = address::resolve(&ws, near, &args.id).map_err(|_| e)?;
                    let Some(held) = at_head(law.project)? else {
                        anyhow::bail!("`HEAD` holds no project `{}`", law.project.key);
                    };
                    (held, law.id.clone(), law.letter.is_some())
                }
            };
            if letter {
                anyhow::bail!("log expects a 9-character law id");
            }
            // § end g4vqb5q5m.t
            require_closed_graph(&head.ws, held)?;
            // § end j38jtk0t2.c
            log::run(&held.dir, Some(&held.dir), &id, args.verbose)
        }
        Some(Commands::Stats(args)) if args.history => {
            // § f46qcnawn.g@pq4nc
            side::require_commits(&cwd)?;
            let range = match &args.range {
                // The range is read in a checkout of its end, where `HEAD` names that end.
                Some(range) => stats_history::Range {
                    rev: diff::pinned(&ws.root, range)?,
                    shown: range.clone(),
                },
                None => {
                    // The default branch is named by the block of the worktree's project.
                    let project = ws.require(&cwd)?;
                    stats_history::Range {
                        rev: published::tip(&project.dir, &[&project.dir])?,
                        shown: published::held_branch(&project.dir, &[&project.dir])?.name,
                    }
                }
            };
            let end = diff::range_end(Some(&range.rev)).unwrap_or_else(|| range.rev.clone());
            let tree = side::Tree::at(&ws.root, &end)?;
            // The project is the one the end of the range holds where the run starts.
            let held = tree.holding(near, &cwd, &end)?;
            let dir = match held.or(near) {
                Some(project) => &project.dir,
                None => anyhow::bail!("`{end}` holds no project at {}", cwd.display()),
            };
            stats_history::run(
                dir,
                held.map(|p| p.dir.as_path()),
                &range,
                args.since.as_deref(),
                args.json,
            )
            // § end f46qcnawn.g
        }
        Some(Commands::Stats(args)) => stats::run(&ws, ws.require(&cwd)?, args.json),
        Some(Commands::Hook(args)) => hook::run(&ws, &args.event, &args.rest),
        Some(Commands::Upgrade(_)) => unreachable!("upgrade returns before the tree is read"),
        None => unreachable!("no verb prints the help before the tree is read"),
    };
    notice::print_release_notice(notice);
    result
}

/// How `check` prints its report.
struct CheckOutput {
    verbose: bool,
    json: bool,
    filter: Option<check::Filter>,
    /// The file `--review-out` names, read from the working directory.
    review_out: Option<std::path::PathBuf>,
}

/// The filter `--path` names, each path read from `cwd`.
fn check_filter(
    ws: &workspace::Workspace,
    projects: &[&workspace::ProjectRef],
    cwd: &std::path::Path,
    paths: &[String],
) -> Result<Option<check::Filter>> {
    // § awnw08yp4.a@yt941
    if paths.is_empty() {
        return Ok(None);
    }
    let mut label = Vec::new();
    let mut kept = Vec::new();
    for arg in paths {
        // A path spelled through a symbolic link, as macOS spells `/tmp`, names the file the
        // workspace root reaches.
        let path = check::normalize(&cwd.join(arg));
        let path = std::fs::canonicalize(&path).unwrap_or(path);
        if !path.starts_with(&ws.root) {
            anyhow::bail!(
                "`--path {arg}` names a path outside the workspace `{}`",
                ws.root.display()
            );
        }
        if !crate::side::is_file(&path) {
            anyhow::bail!("`--path {arg}` names no file");
        }
        let owner = path.parent().and_then(|dir| ws.enclosing(dir));
        let read = match owner {
            Some(project) => {
                project.dir.join("AGENTS.md") == path
                    || walk::code_files(&project.dir)?.contains(&path)
                    || walk::decision_files(&project.dir)?.contains(&path)
            }
            None => false,
        };
        if !read {
            anyhow::bail!(
                "`--path {arg}` names a file no project reads: neither code, a decision note nor an `AGENTS.md`, so no finding is about it"
            );
        }
        if let Some(owner) = owner.filter(|owner| !projects.iter().any(|p| p.key == owner.key)) {
            anyhow::bail!(
                "`--path {arg}` names a file of project `{}`, which this run does not read: run it from that project, or pass `--all`",
                owner.key
            );
        }
        label.push(format!("--path {arg}"));
        kept.push(path);
    }
    Ok(Some(check::Filter {
        paths: kept,
        label: label.join(" "),
    }))
}

/// Makes `dir`, which `-C` names, the working directory every verb starts from.
fn start_in(dir: Option<&std::path::Path>) -> Result<()> {
    // § xn501ngys@qpv8p
    let Some(dir) = dir else {
        return Ok(());
    };
    let dir = match dir.to_str().and_then(|dir| dir.strip_prefix(":/")) {
        Some(rest) => {
            // § xn501ngys.b@4g1nz
            let cwd = std::env::current_dir()?;
            let root = workspace::root_of(&cwd);
            // § xn501ngys.c@a4nm8
            if !crate::side::exists(root.join(".git")) {
                anyhow::bail!(
                    "-C {}: `:/` names a directory from the root of a git repository, and {} is in none. Spell `-C` from the working directory.",
                    dir.display(),
                    cwd.display()
                );
            }
            // § end xn501ngys.c
            let path = std::path::Path::new(rest);
            if path.has_root()
                || path
                    .components()
                    .any(|c| matches!(c, std::path::Component::ParentDir))
            {
                anyhow::bail!(
                    "-C {}: `:/` names a directory below the root of the git repository, so the path after it is neither absolute nor holds a `..` segment.",
                    dir.display()
                );
            }
            root.join(rest)
            // § end xn501ngys.b
        }
        None => dir.to_path_buf(),
    };
    // § xn501ngys.a@5x40h
    std::env::set_current_dir(&dir)
        .with_context(|| format!("-C {}: no directory to run in", dir.display()))
    // § end xn501ngys.a
}

fn run_check(
    ws: &workspace::Workspace,
    projects: &[&workspace::ProjectRef],
    base: Option<&str>,
    prefix: bool,
    output: CheckOutput,
) -> Result<()> {
    // § f46qcnawn.h@3682y
    let point = check_point(ws, base, output.json)?;
    // § j44p1s9z8.f@6d83a
    let every = ws.local();
    let (projects, prefix) = match point {
        Some(_) => (every.as_slice(), true),
        None => (projects, prefix),
    };
    // § end j44p1s9z8.f
    let mut report = check::validate(ws, projects, prefix)?;
    // § a4wspz4b2.b@z1fh9
    // A block whose scheme does not read fails the check of its project, which names it.
    let recorded = check::recorded_schemes(&ws.root, projects);
    let several = ws.local().len() > 1;
    if let Some(steps) = check::scheme_steps(&recorded, &scheme::Scheme::binary(), several) {
        match output.json {
            true => eprint!("{steps}"),
            false => print!("{steps}"),
        }
    }
    // § end a4wspz4b2.b
    if prefix {
        report.errors.extend(hook::stray_markers(ws)?);
    }
    if let Some(base) = &point {
        report.named = check::accepted_pins(ws, projects, base, prefix)?;
        report
            .errors
            .extend(check::returned_tokens(projects, base, prefix)?);
        // § j44p1s9z8.k@m5b8k
        let (packet, holds, shared) = diff::packet(ws, projects, base)?;
        let review = holds || !report.named.is_empty();
        let packet = match (review, report.named.is_empty()) {
            (false, _) => String::new(),
            (true, true) => format!("{shared}{packet}"),
            (true, false) => format!("{}{shared}{packet}", check::named_summary(&report.named)),
        };
        if let Some(out) = &output.review_out {
            // § j44p1s9z8.ka@6gcsq
            std::fs::write(out, &packet).with_context(|| {
                format!(
                    "cannot write the review packet to `{}`, the file --review-out names",
                    out.display()
                )
            })?;
        }
        // The packet reviews the whole change, so a run filtered by `--path` prints none of it.
        // § one awnw08yp4.b@p5k43
        if review && output.filter.is_none() {
            // § gbcb9abtz.b@9t0we
            match output.json {
                true => eprint!("{packet}"),
                false => print!("{packet}"),
            }
            // § end gbcb9abtz.b
            if let Some(path) = std::env::var_os("GITHUB_STEP_SUMMARY").filter(|p| !p.is_empty()) {
                use std::io::Write;
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&path)
                    .and_then(|mut file| file.write_all(packet.as_bytes()))
                    .with_context(|| {
                        format!(
                            "cannot append the packet to `{}`, the file GITHUB_STEP_SUMMARY names",
                            path.to_string_lossy()
                        )
                    })?;
            }
        }
        // § end j44p1s9z8.k
    }
    // § k4b5m9ywj.c@vxbk6
    if point.is_some() {
        check::CheckReport::refuse_drafts(&mut report);
    }
    // § end k4b5m9ywj.c
    // A path that names no project tag is read from the one project checked, or else from the
    // workspace root.
    let single = (!prefix).then(|| projects[0]);
    let untagged = single.map_or(ws.root.as_path(), |project| project.dir.as_path());
    let fork = check::fork_point(ws, point.as_deref());
    check::read_structure(ws, &fork, untagged, &mut report);
    if let Some(filter) = &output.filter {
        report.keep(filter, ws, untagged);
    }
    let label = output.filter.as_ref().map(|filter| filter.label.as_str());
    let owned = check::owned(ws, &fork, untagged, &report);
    // § j7vy53sbp.d@wsed0
    let closed = match (output.json, point.is_some()) {
        (true, _) => check::print_json(
            &report,
            label,
            single.map(|project| project.key.as_str()),
            &owned,
        )?,
        (false, true) => {
            check::print_report(&report, output.verbose, label, false, &check::Owned::Off)
        }
        (false, false) => check::print_report(&report, output.verbose, label, false, &owned),
    };
    // § end j7vy53sbp.d
    if !closed {
        cache::flush();
        std::process::exit(1);
    }
    Ok(())
}

/// The revision a `check` compares against: the one `--base` names, else under `CI` the
/// merge-base of the merge target the forge names, else none.
fn check_point(
    ws: &workspace::Workspace,
    base: Option<&str>,
    json: bool,
) -> Result<Option<String>> {
    // § j44p1s9z8.h@78qq0
    if let Some(base) = base {
        return base::named(&ws.root, base).map(Some);
    }
    if !notice::ci_job(std::env::var("CI").ok().as_deref()) {
        return Ok(None);
    }
    let target = published::merge_target(|var| std::env::var(var).ok());
    // § end j44p1s9z8.h
    // § j44p1s9z8.i@84jy0
    let Some(target) = target else {
        let line = "CI names no merge target and no `--base` is given: this check compared nothing, and holds the tree to itself alone.";
        // § gbcb9abtz.b@q32jp
        match json {
            true => eprintln!("{line}"),
            false => println!("{line}"),
        }
        // § end gbcb9abtz.b
        return Ok(None);
    };
    // § end j44p1s9z8.i
    published::merge_point(&ws.root, &target).map(Some)
}

/// What a run of `project` printed, each line spelled as `check::spelled` spells it but those of
/// a dry run's diff, from its `--- a/` line to the empty line that closes it, which show a file.
fn spelled_output(
    ws: &workspace::Workspace,
    project: &workspace::ProjectRef,
    written: &[u8],
) -> String {
    // § z0xqn70bp.h@4x0th
    let mut in_diff = false;
    let mut out = String::new();
    for line in String::from_utf8_lossy(written).split_inclusive('\n') {
        in_diff = (in_diff || line.starts_with("--- a/")) && line != "\n";
        match in_diff {
            true => out.push_str(line),
            false => out.push_str(&check::spelled(ws, project, line)),
        }
    }
    out
}

fn require_schemes(ws: &workspace::Workspace) -> Result<()> {
    for project in ws.local() {
        // § z0xqn70bp.h@ss61a
        if let Err(e) = policy::require_scheme(&project.dir) {
            anyhow::bail!("{}", check::spelled(ws, project, &format!("{e:#}")));
        }
        // § end z0xqn70bp.h
    }
    Ok(())
}

/// `log` reads the graph `HEAD` commits, so it refuses a broken one, a drifted pin included.
/// A drifted harness is not the graph, so it does not count.
fn require_closed_graph(ws: &workspace::Workspace, project: &workspace::ProjectRef) -> Result<()> {
    // § j38jtk0t2.d@91m1h
    let report = check::validate(ws, &[project], false)?;
    let blocking = report.errors.len() + report.drifts.len();
    if blocking > 0 {
        anyhow::bail!(
            "the graph is broken ({blocking} error(s)). Run `silcrow check` and fix it first."
        );
    }
    Ok(())
}

/// Each error of the graphs `diff` reviews, on stderr before the review, which still shows every
/// law it can read. A drifted pin is what the review exists to show, so it is none. A range
/// names the errors of the graph its right end commits, `at`, never those of the worktree.
fn name_broken_graphs(
    ws: &workspace::Workspace,
    projects: &[&workspace::ProjectRef],
    at: Option<&str>,
) -> Result<()> {
    // § j38jtk0t2@bcg9h
    for errors in check::errors_of(ws, projects)? {
        // § one j38jtk0t2.b@eawcy
        print_graph_errors(&errors, at);
    }
    Ok(())
}

fn print_graph_errors(errors: &[String], rev: Option<&str>) {
    // § j38jtk0t2@jef0z
    if errors.is_empty() {
        return;
    }
    let at = rev.map_or(String::new(), |rev| format!(" at `{rev}`"));
    eprintln!(
        "silcrow: the graph{at} is broken ({} error(s)), so the review leaves out what they keep it from reading. Run `silcrow check` to fix them:",
        errors.len()
    );
    for err in errors {
        eprintln!("  ERR {err}");
    }
}

/// A `git` command that reads no global or system config, so a test commits unsigned, with no
/// template and no hooks path of the machine it runs on.
#[cfg(test)]
#[allow(clippy::disallowed_methods)]
pub(crate) fn test_git() -> std::process::Command {
    let mut cmd = std::process::Command::new("git");
    cmd.env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dev_build_defaults_to_dry_run() {
        assert_eq!(WriteMode::resolve(false, false, true), WriteMode::Dry);
        assert_eq!(WriteMode::resolve(false, false, false), WriteMode::Write);
    }

    #[test]
    fn the_version_names_the_hashing_scheme_of_this_binary() {
        // § a4wspz4b2.d@8n6g4
        assert!(
            VERSION.ends_with(&format!(", hashing scheme {}", scheme::Scheme::binary())),
            "{VERSION}"
        );
    }

    #[test]
    fn explicit_flag_beats_the_build_default() {
        assert_eq!(WriteMode::resolve(false, true, true), WriteMode::Write);
        assert_eq!(WriteMode::resolve(true, false, false), WriteMode::Dry);
    }

    #[test]
    fn only_the_mutating_verbs_write() {
        assert!(!Commands::Check(CheckArgs {
            base: None,
            all: false,
            verbose: false,
            json: false,
            path: Vec::new(),
            review_out: None,
        })
        .writes());
        assert!(Commands::Fix(FixArgs {
            remint: false,
            all: false,
            flags: WriteFlags::default(),
        })
        .writes());
        assert!(Commands::Accept(AcceptArgs {
            addrs: vec!["abcdefgh1".into()],
            drifted: false,
            all: false,
            path: Vec::new(),
            flags: WriteFlags::default(),
        })
        .writes());
        assert!(Commands::Squash(SquashArgs {
            on_default_branch: false,
            flags: WriteFlags::default()
        })
        .writes());
        assert!(Commands::Compress(CompressArgs {
            addrs: vec!["abcdefgh1".into()],
            on_default_branch: false,
            flags: WriteFlags::default(),
        })
        .writes());
        assert!(!Commands::Log(LogArgs {
            id: "abcdefgh1".into(),
            verbose: false,
        })
        .writes());
        assert!(!Commands::Agent(AgentArgs { topic: None }).writes());
        assert!(!Commands::Stats(StatsArgs {
            json: false,
            history: true,
            range: None,
            since: None,
        })
        .writes());
        assert!(Commands::Install(InstallArgs {
            flags: WriteFlags::default()
        })
        .writes());
        assert!(Commands::Eject(EjectArgs {
            all: false,
            flags: WriteFlags::default(),
        })
        .writes());
        assert!(!Commands::Upgrade(UpgradeArgs {
            version: None,
            yes: false,
        })
        .writes());
    }
}
