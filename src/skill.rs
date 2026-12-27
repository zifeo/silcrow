use anyhow::{bail, Result};

const TOPICS: &[&str] = &[
    "explore", "check", "fix", "squash", "accept", "eject", "code", "author", "spec", "verifier",
    "adopt", "review", "cite", "monorepo",
];

pub fn print(topic: Option<&str>) -> Result<()> {
    // § xyd17m6cv@tjbwr
    let text = match topic {
        None => index(),
        Some("explore") => topic_explore(),
        Some("check") => topic_check(),
        Some("fix") => topic_fix(),
        Some("squash") => topic_squash(),
        Some("accept") => topic_accept(),
        Some("eject") => topic_eject(),
        Some("code") => topic_code(),
        Some("author") => topic_author(),
        Some("spec") => topic_spec(),
        Some("verifier") => topic_verifier(),
        Some("adopt") => topic_adopt(),
        Some("review") => topic_review(),
        Some("cite") => topic_cite(),
        Some("monorepo") => topic_monorepo(),
        Some("agent") => index(),
        Some(other) => bail!("unknown agent topic: {other}\n{}", topics_line()),
    };
    print!("{text}");
    Ok(())
}

fn run() -> &'static str {
    // § vz45j4qce@zkxnt
    let in_repo = std::env::current_dir()
        .is_ok_and(|cwd| crate::hook::is_silcrow_repo(&crate::workspace::root_of(&cwd)));
    run_for(in_repo)
}

fn run_for(silcrow_repo: bool) -> &'static str {
    // § vz45j4qce@tbwrp
    if silcrow_repo {
        "cargo run -q --"
    } else {
        "silcrow"
    }
}

fn cmd(name: &str) -> String {
    format!("{} {name}", run())
}

/// The `## Workflow` and `## Success` sections a topic that drives work opens with, its steps
/// drawn as the flowchart whose lines are `flow`.
fn workflow(flow: &str, steps: &[String], success: &str) -> String {
    // § xyd17m6cv.m@qrjt9
    let steps: String = steps
        .iter()
        .enumerate()
        .map(|(i, step)| format!("{}. {step}\n", i + 1))
        .collect();
    // § xyd17m6cv.r@rhzek
    let flow = format!("```mermaid\nflowchart TD\n{flow}```\n");
    // § end xyd17m6cv.r
    format!("## Workflow\n\n{steps}\n{flow}\n## Success\n\n> **Done when** {success}\n\n")
    // § end xyd17m6cv.m
}

fn topics_line() -> String {
    format!("topics: {}", TOPICS.join(", "))
}

fn index() -> String {
    // § xyd17m6cv.a@va59f
    let run = run();
    let repo = if run == "silcrow" {
        ""
    } else {
        "This is the Silcrow repository. Every command is `cargo run -q -- <command>`. Never call a `silcrow` on PATH.\n\n"
    };
    let dev = if cfg!(debug_assertions) {
        "This is a development build. Writes default to dry-run unless `--write` is passed.\n\n"
    } else {
        ""
    };
    format!(
        concat!(
        "# Silcrow agent\n\
         \n\
         This binary owns the protocol. Follow the output of each call. Do not copy this into a skill file.\n\
         \n\
         {repo}{dev}\
         ## Topics\n\
         \n\
         - `explore`: design talk is not bound by the laws\n\
         - `check`: what a finding means and how to answer it, your findings first, formatters, after a merge\n\
         - `fix`: what it mints, rewrites, and pins, and what it never re-pins\n\
         - `squash`: squash-merge semantics, drop what was born and struck on the branch, and `compress` to retire what the default branch held\n\
         - `accept`: accept a law or a clause as it now stands, remint and re-pin\n\
         - `eject`: remove Silcrow from a project, leave its notes as plain prose\n\
         - `code`: implement a law in code or docs, follow marks, pins that drift too often\n\
         - `author`: draft or amend a decision note\n\
         - `spec`: research a topic and write a large spec with a person, as drafts beside their sources, checked fresh before any code\n\
         - `verifier`: cite, strike, implement, close the graph\n\
         - `adopt`: bring an existing project under Silcrow, with a writer, a verifier and a gap finder\n\
         - `review`: review a change law by law, yours before you hand it on, a finder per law and a verifier per finding\n\
         - `cite`: how to name a law to a human in a session\n\
         - `monorepo`: several projects in one repository, where to run each command, laws of another project, hooks and worktrees\n\
         \n\
         Run `{run} agent <topic>` for that protocol. Run `{run} <command> --help` for a command's flags, and `{run} help` for the verbs.\n\
         \n\
         Minting an id is a step of `fix`.\n\
         \n",
        // § pdjjwdpt2.f@3n9p1
        "## Before you hand a change on\n\
         \n\
         `{run} check` passing says the graph holds, not that the code honors the laws you changed. Then review the change as `{run} agent review` says: its `diff --md` packet from the point you started, a fresh finder per law and a fresh verifier per finding, never your own judgment. Fix what they confirm and review again what the fix touched.\n\
         \n",
        // § end pdjjwdpt2.f
        "## Every file you write\n\
         \n",
        // § zz2kta2ax@6rnk6
        "- State the product as it is, or as a person decided it will be. A decided promise whose code is not written yet is a draft, `**§? ...**` or `- (+)? ...`, as `{draft}` shows.\n",
        // § end zz2kta2ax
        // § zz2kta2ax.a@3dek5
        "- A dated record, a changelog entry, a research note or a rejected design states the past as past.\n",
        // § end zz2kta2ax.a
        // § zz2kta2ax.b@87sxq
        "- Write a current limit as the supported scope: \"runs on Linux and macOS\", not \"does not run on Windows yet\".\n",
        // § end zz2kta2ax.b
        // § zz2kta2ax.c@aja0j
        "- A promise no person decided goes to the issue tracker, never into the tree.\n",
        // § end zz2kta2ax.c
        ),
        repo = repo,
        dev = dev,
        run = run,
        draft = cmd("agent author"),
    )
}

fn topic_explore() -> String {
    // § ymabg4gp6.a@88dnm
    format!(
        concat!(
            "# Facet: Explore\n\
             \n\
             Use when the session designs rather than changes the product: it compares approaches, sketches something new, or argues a law. The laws are the subject, not the judge.\n\
             \n",
            // § ymabg4gp6@s93yc
            "- Laws are material to read. They are not a constraint on the argument. Do not refuse an idea because a current law would forbid it. Do not steer the session toward what the graph already allows. A law that would block a better design is a candidate to amend.\n",
            // § end ymabg4gp6
            // § ymabg4gp6.c@33xsa
            "- Explore ends when the session starts declaring, citing, striking, or writing code and docs that must carry a marker. Then the graph is live, as for any project.\n",
            // § end ymabg4gp6.c
            // § ymabg4gp6.b@tj3kk
            "- A session in a project starts by changing the product. It enters explore when the person turns to design, and says so.\n",
            // § end ymabg4gp6.b
            // § jv28npqgm.c@p6hpe
            "- When an idea breaks a law, mention the law in a line, as something the idea would move, and go on without waiting for an answer.\n",
            // § end jv28npqgm.c
            "\n\
             Print this again with `{}`.\n",
        ),
        cmd("agent explore")
    )
}

fn topic_check() -> String {
    // § xyd17m6cv.j@4pak3
    format!(
        concat!(
            "# check\n\
             \n\
             {workflow}\
             Validate the graph. Never writes. Run `{check}` after `{fix}`. Bare `{run}` with no verb prints the help and checks nothing.\n\
             \n\
             - Do not declare the graph closed from memory or from a search.\n\
             - A pointer that does not resolve is a defect. Fix the pointer or declare the missing law.\n\
             - A drifted pin fails and names what moved under it. Read the span against its law or clause with `{diff} --law <address>`, then accept it as `{accept}` says. A span that no longer honors its clause is fixed in code, never re-pinned to pass.\n\
             - A pin that only the pinned spans cut out of it moved since `HEAD` fails and names `{fix}`, which re-pins it: no code it reads moved.\n\
             - A drifted pin over a whole function also warns with the laws of the callers that do not follow it: a pinned function is a boundary that only a `functional` or `follow` mark pierces. Re-read those spans too.\n\
             - It checks the nearest project above the working directory, `{run} -C <dir> check` the project of `<dir>`, and `--all` every project of the workspace in one report, each finding prefixed by its project path, as `{monorepo}` details.\n\
             - `{fix}` only pins bare markers and rewrites ids, links and marker digests, never code or secrets, so an agent sandbox can allowlist it.\n\
             - Run it once, when the change is whole and before you hand it on. The hooks check each commit again, and CI every project, so a run after each edit or before each commit finds nothing they do not.\n\
             - When a run is slow, set `SILCROW_TIMINGS=1` on it: it prints on stderr the time of each phase and of git, with no path and no id, to report with the slowness.\n\
             \n\
             ## Your findings first\n\
             \n\
             - It prints the findings of your change first, then under a heading of their own those already there at the fork point with the default branch. Answer yours. Never accept a drift that was already there: it is not yours to approve.\n\
             - `--path <file>`, repeatable, keeps the findings in the files you touched and each drifted pin that reads one, such as a caller of a helper you edited. A filtered run passes or fails on what it keeps alone.\n\
             - `--json` prints the same findings as one JSON object, each with its kind, project, file, line, the address it names, what moved under a drift, its text, and whether it is yours. `list`, `diff` and `stats` take `--json` too.\n\
             - On a branch that no remote holds, the pre-commit hook prints each error as a warning and lets the commit through. Repair them before you push: once the branch is shared, the hooks block.\n\
             \n",
            // § xyd17m6cv.l@aha3s
            "## Formatters\n\
             \n\
             Run formatters and the linters that fix in place, such as `cargo fmt`, `cargo clippy --fix`, `ruff format`, `ruff check --fix`, `prettier` or `eslint --fix`, before Silcrow, and keep its hook last in the pre-commit order, so it checks the code they leave. A formatter rewrite moves no pin, but for the few the stated limits list. A linter autofix may, and its drift is read as any other: read each with `{diff} --law <address>`, then accept them in one call, `{run} accept <a> <b> ...`.\n\
             \n",
            // § end xyd17m6cv.l
            "## After a merge or a sync\n\
             \n\
             - While a conflict is unresolved, `check`, `fix`, `accept`, `list` and `diff` fail before they read the graph, naming the merge, rebase or cherry-pick in progress and each conflicted file with its first conflict line. Resolve each conflict, then `git add` it.\n\
             - Two branches that each re-pinned one marker conflict on its line alone. `{fix} --write` resolves exactly those blocks: it writes each such marker bare and names its address. Read each against its law or clause with `{diff} --law <address>`, then accept them all in one call, `{run} accept <a> <b> ...`. Never pick a digest by hand, and never resolve a digest conflict by taking either side, ours or theirs: that `@digest` hashed the code of one side, not the code the merge left.\n\
             - Then make the `<silcrow>` block of `AGENTS.md` valid and run `{check}`.\n\
             - When `check` opens with the steps of a hashing scheme change, follow them in order before anything else: `{fix} --remint`, which records the new scheme in the `<silcrow>` block, a commit of that alone, then every drift left read and accepted in one call. A drift that `--remint` leaves is one it cannot show held under the old scheme: read it like any other. A block that records no scheme fails `check`, naming `{fix} --remint`, which records it.\n\
             \n\
             ## A check that compares\n\
             \n",
            // § j44p1s9z8@qn406
            "- Without `--base`, and outside CI, it reads the tree as it stands and compares nothing. A deletion that leaves no pointer behind passes, and `diff` lists it as deleted, or as removed when the published tree held it struck. A struck clause, a tombstone or an alias anchor that no law holds fails: it is what a deletion left.\n\
         - With `--base <ref>`, or under `CI` where the forge names a merge target, it compares every project against that point, the merge-base of `HEAD` and the target in CI, and names each change a person must see before the merge, without failing on it: every pin the point held that now carries another digest, is bare or is gone, every pin added for an address it held, every id reminted, every law deleted, struck or kept only as an alias anchor, every change to the text of a law or of a clause it held, even with no pin moved, every law or clause the point did not hold, every draft the point did not hold and every `?` added to a law or clause, every `!` added to or dropped from a head, and every attribute of the Silcrow block written otherwise. It prints the count of its named changes per law, then the `diff --md` packet whenever it holds a change under a law, named or not, appends both to the file `GITHUB_STEP_SUMMARY` names, writes them to the file `--review-out` names on a forge with no job summary, ends with the named changes grouped per law, and a person reads it before the merge, which is the approval. It still fails a head whose id a removed law carried, a law the point holds struck that the tree writes active, a law or a clause the point holds struck whose struck text the tree writes otherwise, a letter the point wrote for a law that the tree still declares and no longer writes, and an active clause on a letter the point holds struck or as a tombstone, or that its history wrote. Where the block writes `drafts=\"error\"`, it also fails on each draft the tree holds, named with its text and its age. CI runs `{ci}` on a pull request, and a target the clone does not hold fails and names the fetch.\n",
            // § end j44p1s9z8
        ),
        check = cmd("check"),
        fix = cmd("fix"),
        diff = cmd("diff"),
        accept = cmd("agent accept"),
        monorepo = cmd("agent monorepo"),
        run = run(),
        ci = cmd("check --all"),
        workflow = workflow(
            // § one xyd17m6cv.r@res5v
                "  run[\"fix, then check\"] --> found{\"What does check report?\"}\n  found -->|a defect of your change| repair[\"Repair it\"]\n  found -->|a drift of your change| read[\"diff --law address: read it against its clause\"]\n  read -->|the clause no longer holds| code[\"Fix the code\"]\n  read -->|it holds| accept[\"Accept the rest in one accept call\"]\n  repair --> again[\"check again\"]\n  code --> again\n  accept --> again\n  again --> found\n  found -->|0 errors| done([\"Done\"])\n",
            &[
                format!("Run `{}`, then `{}`.", cmd("fix"), cmd("check")),
                format!(
                    "Answer the findings of your change, the first group: repair each defect, and read each drift with `{} --law <address>`.",
                    cmd("diff")
                ),
                format!(
                    "Fix the code where a clause no longer holds, and accept the rest of your drifts in one `{} <a> <b> ...`.",
                    cmd("accept")
                ),
                format!("Run `{}` again.", cmd("check")),
            ],
            &format!(
                "`{}` passes with 0 errors, and you read every drift of your change before accepting it.",
                cmd("check")
            ),
        ),
    )
}

fn topic_fix() -> String {
    // § jed5hb8sa@4zftb
    format!(
        "# fix\n\
         \n\
         {workflow}\
         The only verb that rewrites the graph. Run `{}`.\n\
         \n\
         - Mints the id of each `§ +<name>`, rewrites every pointer and cite link, and pins every new bare marker a tested grammar can delimit.\n\
         - Never re-pins a pin that drifted. That is `accept`.\n\
         - Re-pins a pin that `HEAD` held when only the pinned spans cut out of it moved since, a nested marker placed, moved or removed, and no code it reads did.\n\
         - `--remint` follows a hashing scheme change: when the `<silcrow>` block records another scheme than this binary's, or none, it re-pins every span unchanged since `HEAD`, names the rest for `accept` and records this binary's scheme in the block, and otherwise it remints every law id that does not hash its sentence.\n\
         - Strips a `<projectpath>:` qualifier that names the current project, and rewrites one that names no project to the one project that declares the id. Qualifies an unqualified id that only one other project declares, `.:` for the root. `--all` fixes every project.\n\
         - The pre-commit hook runs it on the staged files.\n\
         - A development build simulates unless `--write` is passed.\n",
        cmd("fix"),
        workflow = workflow(
            // § one xyd17m6cv.r@pwm49
                "  write[\"Write § +name, (+) and bare markers\"] --> fix[\"fix\"]\n  fix -->|an address left bare as a drift| read[\"diff --law address, then accept as the accept topic says\"] --> fix\n  fix -->|nothing to fix| check[\"check\"]\n  check -->|a finding| answer[\"Answer it as the check topic says\"] --> fix\n  check -->|0 errors| done([\"Done\"])\n",
            &[
                "Write each new law as `§ +<name>`, each new clause as `(+)`, and each new marker bare.".to_string(),
                format!("Run `{}`.", cmd("fix")),
                format!(
                    "Read each address it leaves bare as a drift with `{} --law <address>`, and accept it as `{}` says.",
                    cmd("diff"),
                    cmd("agent accept")
                ),
                format!(
                    "Run `{}`, and answer its findings as `{}` says.",
                    cmd("check"),
                    cmd("agent check")
                ),
            ],
            &format!(
                "`{}` prints nothing to fix and `{}` passes.",
                cmd("fix"),
                cmd("check")
            ),
        ),
    )
}

fn topic_squash() -> String {
    // § mstqr8xqs@88aeh
    format!(
        "# squash\n\
         \n\
         {workflow}\
         Squash-merge semantics for the notes, a step a person may run by hand. It erases each struck law or clause that the first-parent history of the default branch never held active, up to the fork point on a branch and up to `HEAD` on the default branch, so it leaves the same tree before the merge and after a merge commit or a squash merge. A fast-forward lands the branch's commits as the default branch's own, so what they held active stays. Run `{}` on the branch before the merge, or on the default branch after it, where it writes only with `--on-default-branch`.\n\
         \n\
         - What the default branch held active stays as written, struck text included, and so does a struck clause a compound `squash` keeps hangs under. An erased id or letter is free again only when the default branch never held it.\n\
         - A struck mention of what it erases, in this project's Markdown or MDX, goes with it.\n\
         - Refuses, naming each, while a marker, a cite, a mention, or a struck mention in another project or in the text of a law, names what it would erase.\n\
         - What the default branch held active only `{compress} <address>` retires, once the published tree holds its strike: a struck clause becomes `- (<letter>) **Retired.**`, and a struck law is abrogated. It writes on the default branch only with `--on-default-branch`.\n\
         - A development build simulates unless `--write` is passed.\n",
        cmd("squash"),
        compress = cmd("compress"),
        workflow = workflow(
            // § one xyd17m6cv.r@1vcb7
                "  preview[\"squash --dry-run: read what it would erase\"] --> refused{\"A marker, cite or mention refuses it?\"}\n  refused -->|yes| repoint[\"Repoint or remove it: accept removes the markers of a struck address\"] --> preview\n  refused -->|no| write[\"squash --write, with --on-default-branch on the default branch\"]\n  write --> check[\"check\"]\n  check -->|a finding| answer[\"Answer it as the check topic says\"] --> check\n  check -->|0 errors| done([\"Done\"])\n",
            &[
                format!("Preview with `{} --dry-run` and read what it would erase.", cmd("squash")),
                format!(
                    "Repoint or remove each marker, cite and mention it refuses on: `{} <address>` removes the markers of a struck address.",
                    cmd("accept")
                ),
                "Run it with `--write`, adding `--on-default-branch` on the default branch.".to_string(),
                format!(
                    "Run `{}`, and answer its findings as `{}` says.",
                    cmd("check"),
                    cmd("agent check")
                ),
            ],
            &format!(
                "`{} --dry-run` prints nothing to squash and `{}` passes.",
                cmd("squash"),
                cmd("check")
            ),
        ),
    )
}

const CHANGE_PROMISE: &str = concat!(
    // § jv28npqgm@035xd
    "When a request breaks a law or a clause it does not mention, tell the person before you change anything toward it: ",
    // § end jv28npqgm
    // § jv28npqgm.a@xrsbt
    "name the law and its reason, give one input the request and the law settle differently, and offer to change the law, to make an exception to it, or to keep it. ",
    // § end jv28npqgm.a
    "Laws are there to move when a person decides it: open the discussion, never answer that a law forbids the request. ",
    // § jv28npqgm.b@g8es3
    "A request mentions a rule when it names it, or speaks of it as a rule or a decision to change: then quote it, change the law and proceed without asking again. A request that asks for the new behavior, however clearly, or that describes today's, mentions no rule: the person may not know that a decision stands behind it.",
    // § end jv28npqgm.b
);

fn topic_accept() -> String {
    // § xnsbksxv6.c@53vkp
    format!(
        concat!(
            "# accept\n\
         \n\
         {workflow}\
         Accept a law or a clause as it now stands. Run `{} <id>` or `{0} <id>.<letter>`. A pin update records what the code now reads. It leaves the decision with the person. {change_promise}\n\
         \n\
         - Accept only the drift your change caused, by listing its addresses in one call, `{0} <a> <b>`: they are re-pinned in one reading of the tree, much faster than one call each. When one fails, or would remint a law, nothing is written: accept that one alone. A struck address among them loses its markers and keeps its text, as it does alone.\n\
         - `{0} --drifted` takes every drifted pin of the project, and with `--all` of every project, by the same rule. It re-pins them all, so use it only when you reviewed every drift and each is yours: after `{1} --remint` for a hashing scheme change, or after a refactor you just made and read in `diff`. `{0} --drifted --path <file>`, repeatable, takes only the drifted pins in those files or that read them: the drift of the files you touched.\n\
         - A law whose sentence moved gets its id reminted and every pointer rewritten. A published id stays in the head as an alias anchor.\n\
         - It acts in the project the address names, whatever directory or spelling named it, and re-pins each pin of the address where it sits, in that project and in every other project that is not external. Read each span against its text first: this is the review step.\n\
         - A remint rewrites the pointers to the law in every other project that is not external, those qualified with its project's path.\n\
         - Use it for form: a typo, a clearer wording, a richer table or diagram. A change of sense is a later clause, or a strike and a successor.\n",
            // § a74wk4ecd@egyr1
            "- On a struck law or clause it deletes every marker and explicit end of that address in every project, and the adoptions of it, and re-pins each pin that matched and whose span that moved. The struck text stays in its note, on a branch as on the default branch, and each `§` mention of the address in the documentation is struck in place.\n\
         - An id is never minted again once the default branch held it: a carrying sentence that mints one is reworded.\n",
            // § end a74wk4ecd
            "- A development build simulates unless `--write` is passed.\n",
        ),
        cmd("accept"),
        cmd("fix"),
        change_promise = CHANGE_PROMISE,
        workflow = workflow(
            // § one xyd17m6cv.r@kr0a2
                "  read[\"diff --law each drift of your change\"] --> holds{\"Does the clause hold?\"}\n  holds -->|no| code[\"Fix the code\"] --> check[\"check\"]\n  holds -->|yes| accept[\"Accept the rest in one accept call\"] --> check\n  check -->|a drift of your change| read\n  check -->|none| done([\"Done\"])\n",
            &[
                format!(
                    "Read each drift of your change against its law or clause with `{} --law <address>`.",
                    cmd("diff")
                ),
                "Fix the code where the clause no longer holds.".to_string(),
                format!("Accept the rest in one `{} <a> <b> ...`.", cmd("accept")),
                format!("Run `{}`.", cmd("check")),
            ],
            &format!(
                "`{}` names no drift of your change, and you read each address you accepted first.",
                cmd("check")
            ),
        ),
    )
}

fn topic_eject() -> String {
    // § qeka6zh48@c88k9
    format!(
        "# eject\n\
         \n\
         {workflow}\
         Remove Silcrow from a project. Run `{}`.\n\
         \n\
         - Deletes every marker, explicit end, and follow mark line in code and documentation.\n\
         - De-marks each decision note: a law head keeps its bold sentence, a clause stays a list item or a table row, a draft head or clause loses its `?`, a cite link keeps its text. A struck law keeps its struck sentence in bold and a struck clause stays a list item. Adoptions and tombstones go with their attached body.\n\
         - Removes the `AGENTS.md` block, and the file when nothing else is left.\n\
         - With the last project, deletes the hooks `install` wrote. A hook that is not ours stays.\n\
         - Refuses while a project that stays names a project it ejects.\n\
         - `--all` ejects every project of the workspace. Git history is never touched.\n\
         - A development build simulates unless `--write` is passed.\n",
        cmd("eject"),
        workflow = workflow(
            // § one xyd17m6cv.r@w7qjq
                "  preview[\"eject --dry-run: read what it would delete\"] --> refs{\"Does a project that stays reference it?\"}\n  refs -->|yes| remove[\"Remove the reference, or eject that project too\"] --> preview\n  refs -->|no| write[\"eject --write\"] --> done([\"Done\"])\n",
            &[
                format!("Preview with `{} --dry-run` and read what it would delete.", cmd("eject")),
                "Remove each reference into it that a project that stays holds, or eject that project too.".to_string(),
                "Run it with `--write`.".to_string(),
            ],
            "the project's `AGENTS.md` holds no Silcrow block, and none of its files holds a marker.",
        ),
    )
}

fn topic_code() -> String {
    // § xyd17m6cv.b@synta
    format!(
        concat!(
            "# code\n\
             \n\
             {workflow}",
            // § k40z0sght.c@f8kyr
            "Before you edit a file, run `{list} --path <file>[:<line>]`, repeatable: it prints each law and clause whose pin reads that file or line, with its text, the rules your edit can drift, each marker naming the targets it reads, then the drafts of the same notes, which your edit may be the one to implement. Ask about several lines in one call: each call reads the whole tree. Read a whole decision note only when you change a law or need its reasons.\n\
             \n",
            // § end k40z0sght.c
            // § xs2e8kj86@cepy1
            "When code carries a minted law, add `// § <id>` (or `// § <id>.a` for a clause) on a line of its own inside the block that implements it: ",
            // § end xs2e8kj86
            // § xs2e8kj86.b@x2yrd
            "a comment after code is no marker and fails `check`. ",
            // § end xs2e8kj86.b
            // § d1bc2zca5.e@0vzjn
            "Every authored clause. Never write a digest: `fix` pins the marker with `@<digest>`, a hash of the block and of the clause text. ",
            // § end d1bc2zca5.e
            // § rr512n5e2@a8ywj
            "The span runs to that construct's close. Place the marker in the block that holds the clause first, and add a `§ end` only when the rest of the block is not governed by the clause: then close the stretch with `// § end <id>` (or `// § end <id>.a`) and the span runs from the marker to that line. ",
            // § end rr512n5e2
            // § rr512n5e2.e@hvjg1
            "A marker outside every span pins nothing and fails `check` and `fix`: move it into the construct it carries. A marker on the line above a module-level function spans that function. ",
            // § end rr512n5e2.e
            // § rr512n5e2.f@4z33e
            "Each marker has a span of its own: two markers whose spans are the same code, or overlap without one holding the other, fail `check`, whatever their addresses. Give each address the statements that carry it, with its own construct or its own `§ end` stretch, or nest one strictly inside the other. ",
            // § end rr512n5e2.f
            // § rr512n5e2.h@24gm4
            "A `// § one <address>, <address>` marker spans only the statement or member right below it, such as a field, an argument, a match arm or a dict entry, and gives each address of its list its own pin. Use it only when that statement carries the whole clause: a value computed there and used further down takes the block. It takes no `§ end`, needs a tested grammar, and fails `check` when its list names an address twice or a law beside its own clause. ",
            // § end rr512n5e2.h
            "A pin that drifts fails `check`. ",
            // § kv22y3ap6@6qdc7
            "A pin also hashes the local functions its span calls, except a function whose own pin covers its whole body, unless a follow mark says otherwise: that pin already guards it. ",
            // § end kv22y3ap6
            // § rr512n5e2.g@tv9n1
            "A span whose every statement is a call its pin does not follow to a function the project declares, such as a method called on a value, discarded, returned or awaited, with only names and fields of names as its receivers and arguments, guards nothing and fails `check`: move the marker onto the code that acts, or mark the call `// silcrow:follow` so the pin reads its body. A call whose arguments hold a literal, a comparison or a closure carries what they decide, and so does a call to a library or standard function, by its name. ",
            // § end rr512n5e2.g
            // § rr512n5e2.ga@4358c
            "A call to a boundary whose own marker carries the span's law counts as followed: that boundary's pin guards the code that acts. ",
            // § end rr512n5e2.ga
            "A marker is not a comment to tidy: it binds the code to its law so a drift fails `check`. Never remove or reword one by hand, and never merge a digest by hand: after a merge, follow `{check_topic}`. To re-pin drifts, run one `accept` with all their addresses after reading each span against its law or clause, as `{accept_topic}` says, and fix the code when it no longer holds. `fix` pins no drift: a marker whose `@<digest>` is removed while its span changed since the last commit that pinned it stays bare and fails, committed bare or not. ",
            // § v28tpyq3p.c@sny8r
            "Code that carries no law carries no marker.\n",
            // § end v28tpyq3p.c
            // § xyd17m6cv.i@yjght
            "\n\
             A law written `**§? <id> ...**`, or a clause written `- (c)? ...`, is a draft: declared, cited and listed, and owing no marker until its code exists. To implement one, write its code and its marker, then run `{fix}`: it drops the `?` of each draft a marker names, and a marker on a draft fails `{check}` until it does. A clause of a draft law that no marker names keeps a `?` of its own.\n",
            // § end xyd17m6cv.i
            "\n\
             A law of another project of the workspace is marked qualified with its project path, the directory from the workspace root (`.` for the root): `// § <projectpath>:<id>.a`, `// § end <projectpath>:<id>.a`. Such a marker is checked and pinned to that project's text, and pays no duty there. An unqualified id resolves in the current project only. `{monorepo}` gives the rest of a repository of several projects.\n\
             \n",
            // § xs2e8kj86.c@3ty8q
            "A marker pays the code duty of its law or clause in a file the `code` list of the `AGENTS.md` block matches, every file when the block omits it. A Markdown file never pays it. A marker in test code fails `{check}` under `test-markers=\"error\"`, the default. The block admits it with a warning under `test-markers=\"warn\"` and without one under `test-markers=\"allow\"`, and then it pays the code duty as any other. Rules after the value set it per path, the last match winning: `test-markers=\"error tests/conformance/**:allow\"`. Test code is what the `tests` list of the block matches, or each language's convention when it omits it: `tests/`, Go `*_test.go`, Python `test_*.py` and `*_test.py`, JavaScript and TypeScript `*.test.*`, `*.spec.*` and `__tests__/`, Java and Kotlin `src/test/`, and Rust items compiled only for tests.\n\
             \n\
             Zone test code only where the law's deciding code lives in the test or outside this tree, with `test-markers=\"allow\"` in the block, and there place the marker on the assertions that check the clause, never on the setup.\n\
             \n",
            // § end xs2e8kj86.c
            // § xs2e8kj86.f@w3j20
            "Documentation that carries a law is a file the `docs` list of the block matches: the project's public manual, user guide, API spec or FAQ, in any language with a comment syntax, such as `<!-- § <id> -->` (or `<!-- § <id>.a -->`) in Markdown or HTML. A law written `§!`, a public promise, owes a marker of itself or of a clause there, and `check` fails one while `docs` is empty. A plain law owes code alone, and may carry a doc marker too, which pins the page that explains it. A marker in any other Markdown file that is not a decision note fails `check`: internal docs, such as architecture notes, carry none. ",
            // § end xs2e8kj86.f
            // § xs2e8kj86.i@r2qfs
            "In MDX, whose compiler refuses an HTML comment, write it `{{/* § <id> */}}`, and its end `{{/* § end <id> */}}`. ",
            // § end xs2e8kj86.i
            // § rr512n5e2.a@f0jsh
            "`fix` pins it like code: in Markdown the span is its section, from its heading to the next heading of the same or a higher level, or up to `<!-- § end <id> -->`, `{{/* § end <id> */}}` in MDX. A rewrite of the section fails `check` until `accept` re-pins it. ",
            // § end rr512n5e2.a
            "That `§` does not declare. HTML comments stay out of decision notes.\n\
             \n\
             ## Follow marks\n\
             \n",
            // § pyw49tg9j@rb87z
            "A pin reads the closure of its span: the span, the code of the function around it up to the span, the project functions, classes and constants its names denote, and the import lines of its file that spell those names. A name follows only into its cone, the directory of its file and below, and only when its own file, its qualifier, the file a relative import names or, in Rust, the workspace crate its path or `use` line starts at leaves it one declaration. Enums stay text. The rules and what is not read are one page: https://github.com/zifeo/silcrow/blob/main/docs/decisions/contract.md. ",
            // § end pyw49tg9j
            // § jncrstyg1@dn62a
            "A function whose own marker covers its whole body is a boundary: its pin already guards it, so callers do not follow it. A follow mark changes that, in the comment wrapper of a marker, on the line before the function or the call.\n\
             \n",
            // § end jncrstyg1
            // § jncrstyg1.c@n7mk6
            "- `// silcrow:technical` before a function: no caller follows it. Put it on shared plumbing, such as logging, padding or formatting, so its edits do not churn every caller.\n\
             - `// silcrow:skip` before one call: that call is not followed. Put it on one call that a law must not read.\n\
             - `// silcrow:functional` before a function: every caller follows it, even when it is a boundary or outside the cone. Put it on a helper whose behaviour every caller's law depends on, with its own law or outside the cone.\n\
             - `// silcrow:follow` before one call: that call is followed, even into a boundary or outside the cone, a method called on a value into the one method of its name other than the one around it. On a library call or a call on a value that names none, `once(x).map(fee)`, the mark passes to the project names it holds, and `check` fails when it reaches no single function, class or constant of the project. Put it on one call that must read such a helper.\n",
            // § end jncrstyg1.c
            // § jncrstyg1.d@psjym
            "- Precedence, from first to last: out of the tree, `skip`, `technical`, `follow`, `functional`, boundary, cone. A move or a rename across files drifts the callers whose import lines it rewrites, since those lines are read as text, and the callers whose cone it enters or leaves.\n",
            // § end jncrstyg1.d
            // § jncrstyg1.e@japw1
            "- A declaration mark may sit above the doc comments, attributes and decorators of its function. A mark that names no known mark, or attaches to nothing, fails `check`.\n",
            // § end jncrstyg1.e
            "\n\
             ## Q&A\n\
             \n\
             My pins drift too often, what do I do?\n\
             \n\
             - Keep one law to one function: an edit above a span in its function drifts it.\n\
             - Mark shared plumbing `// silcrow:technical`, or give it its own law with a marker over its whole body: it becomes a boundary its callers do not follow.\n\
             - Close the span earlier with `// § end <address>`, so it covers the code that implements the clause and not the rest of the function.\n\
             - Close every span on the statement that carries the clause, never in the middle of a fluent chain or inside a large config object, and read `{stats}` before handing on: a wide pin is a defect.\n\
             - Put the marker on the clause the code implements, `// § <id>.<letter>`, not on the whole law.\n\
             \n\
             A business rule in a helper changed and nothing failed, why?\n\
             \n\
             - Check that the helper sits in the caller's directory or below, or is marked `// silcrow:functional`, and that no other function shares its name.\n\
             - Check that the helper is neither `// silcrow:technical` nor a boundary: callers read neither.\n\
             - Remove `// silcrow:technical` from it: no mark follows past it.\n\
             - For a boundary, when every caller's law depends on it, mark it `// silcrow:functional`. When one call does, put `// silcrow:follow` before that call.\n\
             - A call on a value (`x.f()`) or a trait's method is not followed. Call it by name, through its type or class (`Type::f()`, `Class.f()`), or through `self`, `this` or `cls`.\n\
             \n\
             Run `{list}` for the active register. Run `{fix}`, then `{check}`, ",
            // § pdjjwdpt2.f@jb9hb
            "then review your change as `{review}` says before you hand it on.\n",
            // § end pdjjwdpt2.f
        ),
        list = cmd("list"),
        fix = cmd("fix"),
        check = cmd("check"),
        stats = cmd("stats"),
        monorepo = cmd("agent monorepo"),
        check_topic = cmd("agent check"),
        accept_topic = cmd("agent accept"),
        review = cmd("agent review"),
        workflow = workflow(
            // § one xyd17m6cv.r@0b0e8
                "  ask[\"A request of the person\"] --> read[\"list --path each file: read its laws and drafts\"]\n  read --> breaks{\"Does the request break a law it does not mention?\"}\n  breaks -->|yes| choice[\"Tell the person, and offer to change, except or keep the law\"] --> law{\"A law or clause new or changed?\"}\n  breaks -->|no| law\n  law -->|no| write[\"Write the code and a marker per law it carries\"]\n  law -->|yes| words{\"Did words of the person decide it?\"}\n  words -->|yes, quote them| write\n  words -->|no| person[\"Ask the person\"] --> write\n  write --> run[\"fix, then check\"]\n  run -->|a finding| answer[\"Answer it as the check topic says\"] --> run\n  run -->|0 errors| review[\"Review your change\"]\n  review -->|a confirmed finding| repair[\"Fix it, then review what the fix touched\"] --> run\n  review -->|none| done([\"Done\"])\n",
            &[
                format!(
                    "Run `{} --path <file>` for each file you will edit, and read the laws and drafts it prints.",
                    cmd("list")
                ),
                // § zz2kta2ax.d@nk4d8
                format!("{CHANGE_PROMISE} Before you write a law or a clause whose text is new or changed, quote to the person, in the session, their words that decided it. When no words did, ask the person."),
                // § end zz2kta2ax.d
                "Write the code and a marker on the code that carries each law or clause it implements.".to_string(),
                format!(
                    "Run `{}`, then `{}`, and answer its findings as `{}` says.",
                    cmd("fix"),
                    cmd("check"),
                    cmd("agent check")
                ),
                format!(
                    "Review your change as `{}` says, fix what it confirms, and review again what the fix touched.",
                    cmd("agent review")
                ),
            ],
            &format!(
                "`{}` passes with 0 errors and the review of your change confirms no finding.",
                cmd("check")
            ),
        ),
    )
}

fn topic_author() -> String {
    format!(
        concat!(
            "# Facet: Author\n\
             \n\
             {workflow}\
             Use when the session writes or amends a decision note. The author does not invent the decision. It extracts binding clauses from the context already in front of you.\n\
             \n",
            // § q3ckz9sm8.b@qpc4j
            "- Write the why in a decision note: a Markdown file the `notes` list of the `AGENTS.md` block matches, `docs/decisions/**/*.md` when the block omits it. Documentation is what its `docs` list matches. Declare by opening the paragraph with the head, in markdown bold: `**§ <id> The binding sentence.**` A `§` that does not open its paragraph does not declare. Several `§` per `##` section are allowed. Do not open a heading only to hold a second `§`.\n",
            // § end q3ckz9sm8.b
            "- The carrying sentence binds read alone, outside its section and its file: a heading is a boundary for the reader, and a section gets renamed. One decision per law: a sentence that binds two independent things is two laws.\n",
            // § hr2j2031z@9m304
            "- Write each law for the person who reviews it. ",
            // § end hr2j2031z
            // § hr2j2031z.a@kcebj
            "Write a law or a clause in the present indicative and the active voice, with the product or an actor as its subject: \"`check` fails a note past its limit\", not \"a note past its limit shall be failed\". Use plain words, never RFC 2119 capitals such as MUST, SHALL or SHOULD.\n",
            // § end hr2j2031z.a
            // § hr2j2031z.b@w5821
            "- Give each clause one of five shapes: a rule that always holds; `When <event>, ...` for a response to an event; `While <state>, ...` for a behaviour in a state; `If <unwanted>, then ...` for a response to an unwanted case; `Where <feature>, ...` for a behaviour of an optional feature.\n",
            // § end hr2j2031z.b
            // § hr2j2031z.f@sxkkp
            "- Name the objects of the product that have states, such as an order, an account, a job or a law, and write each once as a model law: its head says which states it takes, then a table of row clauses under the head, `| row | from | step | when | to | what stays |`, one `| (+) | ... |` row per transition, each marked on the code that performs that step. Draw its states as a mermaid `stateDiagram` in the law's context, above the table. A law of a verb that moves the object keeps its refusals and messages and cites the row it performs.\n",
            // § end hr2j2031z.f
            // § hr2j2031z.g@bnrr1
            "- Write other clauses that vary along one or two axes as a table of row clauses under the head, a header row then one `| (a) | ... |` row per case. Draw a state machine one marker carries whole, or a sequence, as a mermaid diagram in the clause body. Write an enumeration inside a clause as a sub-list under its item.\n",
            // § end hr2j2031z.g
            // § hr2j2031z.d@063tk
            "- A term a clause defines is used as that clause defines it, in every note.\n",
            // § end hr2j2031z.d
            // § wqhsnrn8a.g@699eb
            "- Author clauses as list items after the carrying sentence: `- (a)`, `- (b)`, `  - (aa)`. A blank line above each letter. ",
            // § end wqhsnrn8a.g
            // § wqhsnrn8a.b@d0n8h
            "A table, diagram, or code fence right after a clause belongs to it, until the next letter or a prose paragraph. A table right under the head may letter its rows: `| (a) ... |`. A line opening with `(a)` that is not `- (a)` fails. Unlettered lines are context. Never pick a positional `id.2`. Insert between two letters with a compound letter, `(aa)` after `(a)`. Never renumber a neighbour.\n",
            // § end wqhsnrn8a.b
            "- A letter states one obligation, permission, definition, or refusal that holds across time, and offers no choice. A line earns a letter when it obliges an implementer, fixes a form, names a refusal with the party it binds and what happens on breach, or states a condition a check can decide. A line whose deletion changes no one's obligation, or that only restates the carrying sentence, carries no letter. A line that leaves the decision open stays prose until the decision is taken.\n\
             - A law or a clause says what the product does or supports, never only an absence: something not done, not needed or not supported. Write an unsupported scope as the supported one, \"runs on Linux and macOS\" rather than \"refuses Windows\", and cut a clause such as \"undoes nothing\" or \"needs no worker in the process\", or say what the product does instead.\n",
            // § wqhsnrn8a.h@mdwp4
            "- Keep a clause and a carrying sentence short: `{check}` warns past 60 words and fails past 120, since a longer one holds a second promise, a reason or an example.\n",
            // § end wqhsnrn8a.h
            "- Reasons, analogies, benchmarks, measurements, probabilities, statuses, versions, counts, dates, and every rejected design with the reason it lost are prose beside the law: a reason dressed as a letter looks binding, and the next writer amends it instead of the law. An enforced quantity is written as the bound an implementer can meet, not the measurement that justified it. A law that the mere passage of work would retire is malformed. A conformance note names the hand path, owes the markers of its letter, and is struck when the tree conforms. An example, a command transcript, or a diagram that only illustrates is labelled as context and carries no letter.\n\
             - A letter no implementer can mark in code is a defect: `{check}` fails on it as a missing code marker.\n\
             - Open a note with its context and its problem before its first `§`. Put each law next to the prose that argues for it, with its source: a design note, the as-built, a test or the code, named by its symbol, never by a line number. A sentence written to justify the law is no source.\n",
            // § hr2j2031z.k@0n59s
            "- Justify a law by what it protects or what it costs, in words any reader of the repository may read. Who asked for it, the day they did and the words of the session stay in the session: \"asked by the owner on Monday\" gives a reader nothing to weigh, and a name, a customer, a private path or a quoted message leaks into a public tree. Keep a date only where it situates a measure or an event the reason rests on.\n",
            // § end hr2j2031z.k
            "- Name a note by its topic, `refunds.md`, never with an ordinal prefix such as `01-`. The reading order comes from the links of the note that states the product's promises, and the notes follow the product's topics, never the order they were written in or the order of a reference document.\n\
             - Keep a note under the `note-words` limit of the `AGENTS.md` block, 3000 words when it omits it: `{check}` fails a longer one, or warns on it where the block writes the limit `warn:<n>`. Split it by sub-topic into notes under a directory of the same name, `refunds/`, and link them from where the reader needs them.\n\
             - A rule about how to write or name a law that no lint can decide is guidance, not a law. It lives in this text. It becomes a law, with its code marker, when a lint can refuse its violation.\n",
            // § jnxf0eakp@q54vf
            "- Two active laws that contradict are a defect. ",
            // § jnxf0eakp.a@cnm59
            "Neither wins by being later, more specific, or citing the other. ",
            // § end jnxf0eakp.a
            "Strike one and declare the successor under a new id. ",
            // § jnxf0eakp.c@bn9k6
            "A condition that narrows a law is a clause of that law.\n",
            // § end jnxf0eakp.c
            // § end jnxf0eakp
            "- A change that adds a member to an enumeration a law declares exhaustive, or a state or a step to an object of a model law, adds its row in the same change.\n\
             - Reference a law with a link, never a bare id: `[<id>](<path>#<id>)`, and `[<id>.<letter>](<path>#<id>)` for a clause. A law of another project qualifies the link text with its project path: `[<projectpath>:<id>](<path>#<id>)`.\n",
            // § v8b14v6pn.a@0rrqs
            "- In a monorepo every directory whose `AGENTS.md` carries the block is a project, with its own notes and policy. To take another project's law as a duty of this one, write a paragraph that is only `**§ <projectpath>:<id>**`, or `**§ <projectpath>:<id>.<letter>**` for one letter. It declares nothing, and its clauses then owe qualified markers here.\n",
            // § end v8b14v6pn.a
            // § eh0rt4jyr@xg2vm
            "- Do not stop to mint an id. A new law carries `§ +<name>`: lowercase letters, digits and hyphens, unique within the change, spelled the same in every marker and cite. `{fix}` mints the real id, names the next clause letter, and rewrites cites. Never invent a nine-character id. Never rewrite an existing id, letter, or cite path by hand.\n",
            // § end eh0rt4jyr
            // § q3ckz9sm8.e@54k54
            "- A law the project's public documentation promises its readers is a public promise: open its head `**§! +<name> ...**`. It owes a documentation marker in a file the `docs` list matches, besides its code, and `{check}` fails it while `docs` is empty. Every other law is a plain `§` and owes code alone. A draft public promise opens `§!?`, the `?` last. Like the `?`, the `!` is never hashed.\n",
            // § end q3ckz9sm8.e
            // § xyd17m6cv.i@d31qs
            "- Write a spec before its code as a draft, on any branch: `**§? +<name> The binding sentence.**` for a law, `- (+)? ...` for a clause. A draft owes no marker, its `?` is never hashed, and `{check}` lists it as not implemented. Then write its code and its marker and run `{fix}`, which drops the `?`. Never add a `?` to a published law or clause to silence a missing marker. A comparing check names every `?` added and every new draft for the person who merges, and fails on every draft the tree holds where the block writes `drafts=\"error\"`: there, implement or strike each before the merge.\n",
            // § end xyd17m6cv.i
            "- Freeze a law. A change of sense strikes it in place (`~~...~~`) and declares the successor, with a link to it in the prose beside the struck law. A strike the default branch holds is final: a reversal is a successor law, reworded. A change of form is `{accept}`. Never delete a published line by hand.\n",
            // § a74wk4ecd@gc0p2
            "- Retire a law. Strike it in place and run `{accept} <id>`: its markers and explicit ends go in every project, the pins around them are re-pinned, and the struck text stays. A struck law or clause is the record of how the product changed, like a repealed article, so it stays where it was declared, on a branch and after the merge. A struck clause the default branch held keeps its letter, which is never given again.\n",
            // § end a74wk4ecd
            "- Notes are readable markdown. No HTML comments in decision notes.\n\
             - After writing, run `{fix}`, then `{check}`, then read `{list}` before handing the note on. What it prints is what the tree now believes binds.\n\
             \n\
             See `{cite}` for how to name a law to a human. For research or a large spec discussed with a person before any code, follow `{spec}`.\n",
        ),
        spec = cmd("agent spec"),
        check = cmd("check"),
        fix = cmd("fix"),
        accept = cmd("accept"),
        list = cmd("list"),
        cite = cmd("agent cite"),
        workflow = workflow(
            // § one xyd17m6cv.r@t8ge0
                "  decision[\"A decision from the discussion\"] --> kind{\"What changes?\"}\n  kind -->|a new law| law[\"§ +name\"]\n  kind -->|a new clause| clause[\"(+)\"]\n  kind -->|a change of sense| strike[\"A strike and a successor\"]\n  law --> run[\"fix, then check\"]\n  clause --> run\n  strike --> run\n  run -->|a finding| answer[\"Answer it as the check topic says\"] --> run\n  run -->|0 errors| list[\"Read list for the laws you wrote\"]\n  list --> review[\"Review your change\"]\n  review -->|a confirmed finding| repair[\"Fix it, then review what the fix touched\"] --> run\n  review -->|none| done([\"Done\"])\n",
            &[
                "Write each decision in its note beside its source: a new law as `§ +<name>`, a new clause as `(+)`, a change of sense as a strike and a successor.".to_string(),
                format!(
                    "Run `{}`, then `{}`, and answer its findings as `{}` says.",
                    cmd("fix"),
                    cmd("check"),
                    cmd("agent check")
                ),
                format!("Read `{}` for the laws you wrote.", cmd("list")),
                format!(
                    "Review your change as `{}` says, fix what it confirms, and review again what the fix touched.",
                    cmd("agent review")
                ),
            ],
            &format!(
                "`{}` passes with 0 errors, `{}` shows each law you wrote binding what you meant, and the review of your change confirms no finding.",
                cmd("check"),
                cmd("list")
            ),
        ),
    )
}

fn topic_spec() -> String {
    // § xyd17m6cv.o@ge3s7
    format!(
        concat!(
            "# Facet: Spec\n\
             \n\
             {workflow}\
             Use when a person and you research a topic or write a large spec together over several rounds, before any code.\n\
             \n\
             - Every hypothesis and every decided promise is a draft, `**§? +<name> ...**` or `- (+)? ...`, never an active law: a draft owes no marker, and `{check}` lists it as not implemented. Write it in its note next to the source it rests on, a link, a document, a measurement or what the person settled, put as a reason, as `{author}` says.\n\
             - Only the person decides. Say in the prose beside a draft whether it is a hypothesis or a decision, and once the person decides it, write the reason they gave there, so the check below finds it.\n\
             - Keep the drafts current as the discussion moves: a draft the person changed or dropped changes as `{author}` says.\n",
            // § xyd17m6cv.p@7maa8
            "- When the person says the discussion is settled, spawn a fresh subagent that gets the notes and the repository, never your summary. It checks each draft against the active laws and the other drafts, finds no contradiction, finds it marked decided with its reason, and applies the checks `{review}` gives a new law or clause: singular, verifiable, unambiguous, no vague word, and no better as a table of row clauses. Without a subagent tool, run it in a fresh session.\n\
             - Bring each finding to the person, settle it in the drafts, and check again what the answer changed.\n",
            // § end xyd17m6cv.p
            // § xyd17m6cv.q@ywrpk
            "- Then implement each draft as `{code}` says: its code, its marker, then `{fix}`, which drops the `?`. Review the change as `{review}` says, fix what it confirms, and review again what the fix touched.\n",
            // § end xyd17m6cv.q
        ),
        check = cmd("check"),
        fix = cmd("fix"),
        author = cmd("agent author"),
        code = cmd("agent code"),
        review = cmd("agent review"),
        workflow = workflow(
            // § one xyd17m6cv.r@gbge9
                "  talk[\"Discuss, research with sources, and write each hypothesis and decision as a draft beside its source\"] --> run[\"fix and check\"]\n  run -->|a finding| repair[\"Repair it\"] --> run\n  run -->|another round| talk\n  run -->|the person says it is settled| fresh[\"A fresh subagent checks every draft\"]\n  fresh -->|a finding| person[\"Bring it to the person and settle it in the drafts\"] --> run\n  fresh -->|none| code[\"Implement as the code topic says\"]\n  code --> review[\"Review as the review topic says\"]\n  review -->|a confirmed finding| code\n  review -->|none| done([\"Done\"])\n",
            &[
                "Discuss the topic with the person, research it with sources, and write each hypothesis and each decision they make as a draft, `§?` or `(+)?`, beside its source.".to_string(),
                format!("Run `{}` and `{}` after each round, and repair what they name, so the drafts stay a closed graph.", cmd("fix"), cmd("check")),
                "When the person says the discussion is settled, have a fresh subagent check every draft: coherent with the active laws and with each other, resting on a decision the person made, singular, verifiable and unambiguous.".to_string(),
                "Bring its findings to the person and settle them in the drafts.".to_string(),
                format!("Implement as `{}` says, then review as `{}` says until it confirms no finding.", cmd("agent code"), cmd("agent review")),
            ],
            &format!(
                "every draft the person settled is implemented, `{}` passes with 0 errors and no draft of the spec left, and the review of the change confirms no finding.",
                cmd("check")
            ),
        ),
    )
    // § end xyd17m6cv.o
}

fn topic_verifier() -> String {
    format!(
        "# Facet: Verifier\n\
         \n\
         {workflow}\
         Use when the session reads or writes a pointer (a cite, a marker, a strike) or claims the graph is closed.\n\
         \n\
         - Run `{list}` to see the active register. Run `{diff}` for the review law by law, and `{diff} --all` in a workspace that nests projects, which a plain `{diff}` at the root names and does not read. Run `{check}` to verify. Do not declare the graph closed from memory or from a search.\n\
         - A pointer that does not resolve is a defect. Fix the pointer or declare the missing law.\n\
         - Code and documentation markers: `{code}`.\n\
         - Do not invent a second graph. Do not embed. Do not use a commit SHA as a target. A commit message is never a cite target or a store of the law.\n\
         - `{squash}` is optional: a person may run it on the branch before the merge to erase what the default branch never held active, what it held active stays as written either way, and the tree is valid either way. Never run it yourself: a person runs it.\n\
         - Only `install` writes the hooks and the `AGENTS.md` block, and it writes no skill file. `check` fails when the block differs from this binary, and warns when a hook differs.\n",
        list = cmd("list"),
        diff = cmd("diff"),
        check = cmd("check"),
        code = cmd("agent code"),
        squash = cmd("squash"),
        workflow = workflow(
            // § one xyd17m6cv.r@qdj4x
                "  read[\"list and diff\"] --> check[\"check\"]\n  check -->|a pointer does not resolve| repair[\"Fix the pointer, or declare, strike or implement its law\"] --> check\n  check -->|0 errors| changed{\"Did you change a law or code?\"}\n  changed -->|yes| review[\"Review your change\"]\n  review -->|a confirmed finding| fix[\"Fix it\"] --> check\n  review -->|none| done([\"Done\"])\n  changed -->|no| done\n",
            &[
                format!("Run `{}` and `{}`.", cmd("list"), cmd("diff")),
                format!("Run `{}`.", cmd("check")),
                "Repair each pointer it says does not resolve, by fixing the pointer or by declaring, striking or implementing its law, and run it again.".to_string(),
                format!(
                    "When you changed a law or code, review your change as `{}` says and fix what it confirms.",
                    cmd("agent review")
                ),
            ],
            &format!(
                "`{}` passes with 0 errors, as its output says and never as memory says, and the review of any change you made confirms no finding.",
                cmd("check")
            ),
        ),
    )
}

fn topic_adopt() -> String {
    format!(
        concat!(
            "# Facet: Adopt\n\
             \n\
             {workflow}\
             Use when a project that already has code, docs and tests starts following Silcrow. Adoption invents no rule: it finds the decisions the project already made, writes each as a law beside the reason the project gives, and marks the code that decides it. Aim at the essence, what the product promises its users, the objects its promises move and the states each takes, its architecture and its invariants, complete at each pass. A clean list of checks and caps that misses how the system works has failed.\n\
             \n\
             ## Before the first pass\n\
             \n",
            // § xyd17m6cv.g@45bkt
            "- Run `{install}`. In a linked worktree it writes the block and leaves the hooks to the main checkout. In any other checkout whose hooks another tree shares, never install hooks there, and never write the `AGENTS.md` block or a hook by hand: only `install` writes them. Run `{install}` in a separate clone of the project, or ask the owner of the shared hooks to install. `{install} --dry-run` lists each hook and `AGENTS.md` block that differs from what this binary writes, and writes nothing.\n",
            // § end xyd17m6cv.g
            // § xyd17m6cv.h@wgmxf
            "- Adopt with `docs=\"\"` in the `AGENTS.md` block: laws, clauses and code markers first. Once the laws are true and reviewed, ask the owner which public documentation the project has, such as a website, a manual or an API reference, and name it in `docs`, `docs=\"website/docs/**/*.html\"` for one. Then mark as `§!` only the laws those docs promise their readers: each owes a documentation marker there. Documentation markers go there alone, never in internal docs such as architecture notes or design records.\n\
             - The doc duty never drives a law. Write public prose from the product, for its readers, never from a law. A docs line the adoption added stays correctable: fix it when it proves false.\n\
             - A business rule that must not be public is still a law, a plain `§` with no `!`, and its note is its home: it owes no documentation marker, so it stays out of the public docs.\n",
            // § end xyd17m6cv.h
            "- Read `{author}` and `{code}`. Write each new law as `§ +<name>` with `(+)` clauses: `fix` mints.\n",
            // § xyd17m6cv.i@h4yc2
            "- A promise the project decided and whose code is not written yet is a draft: write it `§? +<name>`, or `- (+)?` for a clause, so it owes no marker until the code lands, and list it in the ledger as open work.\n",
            // § end xyd17m6cv.i
            "- Move any earlier attempt out of the notes and keep it as material, not as a version to patch.\n\
             - Arrange the notes by the product's topics, each named by its topic with no ordinal prefix, never by the order below or the order of a reference document. The note of the promises links the others in reading order. Split a note past the `note-words` limit by sub-topic into a directory of the same name.\n",
            // § xyd17m6cv.g@ttbyp
            "- Never write outside the project.\n",
            // § end xyd17m6cv.g
            "\n",
            // § xyd17m6cv.c@833f1
            "## Roles\n\
             \n\
             The main agent spawns each role as a fresh agent and runs every stage itself: a role never spawns another. Without a subagent tool, run each in a fresh session. Write and verify with a frontier model.\n\
             \n\
             - Writer: drafts the laws of one note, each with its source and its carriers. Run one writer per note, in parallel.\n\
             - Verifier: a different and stronger model than the writer, or at least a fresh context that sees only the code, the docs and the law text, never the writer's reasoning or verdicts. One model that writes and verifies its own work does not verify. Per law it asks: is it true in every host and copy, does a source independent of the adoption state it, is it a decision with a stated reason, is it one decision. ",
            // § hr2j2031z.e@nvs5b
            "It asks too whether the law is singular, verifiable and unambiguous, whether it holds a vague word such as fast, appropriate or as needed, whether a table of row clauses would read it better, ",
            // § end hr2j2031z.e
            // § hr2j2031z.h@km3ea
            "whether a law that moves an object agrees with the row of that step in the object's model, and of each change that adds a state or a step whether it adds its row. ",
            // § end hr2j2031z.h
            "It answers holds, refuted with the symbol that refutes it, or unknown.\n\
             - Gap finder: reads the ledger against the sources and names each promise, area, host or copy no law covers, each object with states no model law covers, and each step the code performs that no row covers.\n\
             - Give each role its material up front: the `{list}` output, the candidate carriers, the test names and the design notes of its note.\n\
             - Every role writes as it goes. The verifier writes one line per address: stop a verifier that wrote no line for 20 minutes, and restart it on the addresses left.\n\
             - The writer revises only what was refuted or unknown, and the verifier rechecks only those.\n\
             \n\
             ## Order\n\
             \n\
             Top-down, and code last: code says what happens, the docs and the tests say what is promised.\n\
             \n\
             1. Promises: the README top, every section titled as guarantees or rules, and every \"not guaranteed\" list. One law per promise, and a promise about the fate of one object is a row of that object's model.\n\
             2. Objects, architecture and invariants: each object with states, written once as a model law, its states and every step that moves it, from the docs, the error tables and the tests before the code; then what is shared, where the commit point is, what is truth and what is a rebuildable hint, which component decides, the contract with each external dependency.\n\
             3. Mechanisms, section by section of the reference and its error table: errors, ordering, idempotence, limits, what crosses a restart.\n\
             4. Tests: read every test name. A name is often a clause already written, and a conformance test is the strongest evidence of a promise.\n\
             5. Code: to find carriers and settle what the docs leave open.\n\
             \n",
            // § end xyd17m6cv.c
            // § xyd17m6cv.d@kbb4p
            "## What is a law\n\
             \n\
             A law has a reason the project states, correctness, compatibility or cost, someone relies on it, and changing it silently would hurt. Write it at the altitude of the promise, one decision per law, never as a restatement of the code. It says what the product does or supports, never only an absence: write an unsupported scope as the supported one, and cut a clause that only says what is not done, not needed or not supported, or say what the product does instead.\n\
             \n\
             A model is a law too: an object with states, an order, a subscription, a job, gets one law whose rows are its transitions, and each row is marked on the code that performs it. Write it when two promises move the same object, since a promise per verb lets each verb decide the object's fate on its own.\n\
             \n\
             Cite its source in the prose beside it, a source independent of the adoption: a design note, the as-built, a test or the code, named by its symbol, never by a line number. A sentence the adoption wrote, in a note or in the docs, is never a source. If the reason is unclear, find the change that introduced the rule or fixed a regression. Look for what someone relied on in a regression test, a design note or the original discussion. Treat a reason inferred from current behaviour alone as a hypothesis. Check another path to the same outcome when one exists.\n\
             \n\
             Not a law:\n\
             \n\
             - a value with no stated reason: a page size, a poll interval, a default. A law states the property a value buys, with its reason;\n\
             - a host law that restates a core law: merge it into the core law and mark each host as a copy;\n\
             - a per-host API detail, a library, a helper or an internal type;\n\
             - a measurement, an example, a recipe, a list that only indexes the API, what is not implemented yet.\n\
             \n",
            // § end xyd17m6cv.d
            "## Carriers\n\
             \n\
             - The code that decides the clause, in every copy: each host, backend and script in another language gets its own deciding marker. Each head has a deciding carrier of its own.\n\
             - No marker on a forwarder, a constant, a type, a field, or code that does the opposite of the law.\n\
             - Place each marker in the block that holds its clause first, and add a `§ end` only when the rest of the block is not governed by the clause. Two markers never share one span: give each address the statements that carry it. A `§ one` marker fits only a statement or member that carries the whole clause alone, such as a field, a match arm or a dict entry: a value computed there and used further down takes the block.\n\
             - Close every span on the statement that carries the clause, never in the middle of a fluent chain or inside a large config object.\n\
             - A test marker only for a law whose deciding code is not in this tree, such as a compiled module or another repository's service: one per law, in the cross-host suite when one checks it. That law lives in a nested project rooted at the artifact whose tree holds that suite, whose block sets `test-markers=\"allow\"`, so a test marker pays the code duty like any other, and a test of another project names it qualified, `// § <path>:<id>`. A law decided here marks its deciding code. Zone test code only where the deciding code lives in the test or outside this tree, and there place the marker on the assertions that check the clause.\n\
             - Once `docs` names the public docs, a doc marker of each `§!` law around the one section that states it.\n\
             - Ask of every marker, with its refusal path named: if this line did the opposite, would the law break? If the law broke, would this pin move? A marker that fails goes, or moves to the deciding code.\n\
             - Read the placement lines `{diff} --md` lists under each new pin: a line after its span that uses what it binds, a call of its function that words its result, or a call it follows to no body, that decides the clause, takes a wider span, a follow mark or a marker of its own.\n\
             - Read `{stats}` before handing on. A wide pin is a defect: close its span earlier or move it to the deciding code. Shared plumbing every pin follows wants `silcrow:technical`. A law whose pins drift on most unrelated edits, with no narrower carrier, goes to the open list.\n\
             - When marker lines push a file past the repository's line ceiling, move code into a sibling file as a pure move, and prove it by its diff. Never add the file to an allowlist.\n\
             \n",
            // § xyd17m6cv.e@a6h8h
            "## Gaps between code and docs\n\
             \n\
             Settle each one yourself:\n\
             \n\
             - a documented promise wins over code that breaks it: change the code, and never leave a law active and false;\n\
             - a promise decided and not built stays a draft, with its item on the open list;\n\
             - hosts or copies that disagree align on the reference, else on the majority;\n\
             - a silent drop becomes an explicit failure;\n\
             - a value or a reason with no source stays out of the laws;\n\
             - a missing test gets written.\n\
             \n\
             Each settled gap states the decided behaviour in its law, fixes the reference, and comes with a test in every host it touches. Ask the owner only a business choice no rule settles, such as the support matrix, the product scope or the owner's own rationale, with its evidence.\n\
             \n",
            // § end xyd17m6cv.e
            // § xyd17m6cv.f@90arg
            "## Ledger\n\
             \n\
             Keep it in `docs/silcrow-adoption.md`, outside the `notes` list: the notes speak about the product only. Keep three lists in it by hand, never pruned:\n\
             \n\
             - decided: each gap settled, by which rule, and the change made;\n\
             - removed: each law cut, and where its content went;\n\
             - open: each business question for the owner, with its evidence.\n\
             \n\
             Derive coverage and carriers from `{list}` and `{stats}`, never from a hand-kept inventory. Cite a symbol, never a line number.\n\
             \n\
             ## Stop\n\
             \n\
             - Stop when every promise maps to a law and every object with states to a model law, `{fix} --all` then `{check} --all` pass, and a fresh verifier finds no false law and no wrong carrier on a sample of the laws and their markers.\n\
             - A law refuted three times goes to the open list with its evidence.\n\
             - Stop iterating when two rounds in a row add no refutation and no uncovered promise, or when a round adds only laws that restate others or values with no reason.\n",
            // § end xyd17m6cv.f
        ),
        install = cmd("install"),
        author = cmd("agent author"),
        code = cmd("agent code"),
        list = cmd("list"),
        fix = cmd("fix"),
        check = cmd("check"),
        stats = cmd("stats"),
        diff = cmd("diff"),
        workflow = adopt_workflow(),
    )
}

fn adopt_workflow() -> String {
    // § xyd17m6cv.n@9wh35
    workflow(
        // § one xyd17m6cv.r@8q6aq
        "  prepare[\"Prepare\"] --> write[\"Write the laws in order: a writer per note, a fresh verifier per law, a gap finder\"]\n  write --> settle[\"Settle each gap the rules settle, and log it\"]\n  settle --> ask[\"Put every question only a person settles in one batch\"]\n  ask --> apply[\"Apply the answers\"]\n  apply --> run[\"fix --all, then check --all\"]\n  run -->|errors| repair[\"Repair them\"] --> run\n  run -->|0 errors| hand[\"Hand over the diff --md packet and the decisions of the person\"]\n  hand --> done([\"Done\"])\n",
        &[
            "Prepare as Before the first pass says, then write the laws in the Order below, each note by a writer, each law checked by a fresh verifier, and the gaps named by a gap finder.".to_string(),
            "Settle yourself every gap the rules below settle, and log it in the ledger.".to_string(),
            "Gather every question only a person can settle, such as an ambiguous promise, a draft to implement now or keep as a draft, a promise to keep or cut, or sources that conflict, and put them to the person in one batch. Apply the answers.".to_string(),
            format!(
                "Run `{}`, then `{}`, until they pass with 0 errors.",
                cmd("fix --all"),
                cmd("check --all")
            ),
            format!(
                "Hand the person the `{} --md` packet of the adoption and the list of the decisions they made.",
                cmd("diff")
            ),
        ],
        &format!(
            "the graph is closed, `{}` then `{}` pass with 0 errors, no draft and no ambiguity is left undecided, and a fresh verifier found no false law and no wrong carrier.",
            cmd("fix --all"),
            cmd("check --all")
        ),
    )
    // § end xyd17m6cv.n
}

fn topic_review() -> String {
    // § pdjjwdpt2@wjc9h
    format!(
        concat!(
            "# Facet: Reviewer\n\
             \n\
             {workflow}\
             Use when the session reviews a change that another agent or a person made, or its own change once `check` passes, before it is accepted or merged. The main agent spawns every finder and verifier as a fresh agent and runs each stage itself: a finder never spawns a verifier. Without a subagent tool, run each in a fresh session.\n\
             \n",
            // § pdjjwdpt2.a@arwcy
            "## Find\n\
             \n\
             Run `{diff} --md`, with `<ref>` for the point the change started from. The packet holds one entry per law the change touched, riskiest first, then the changes under no law. The law is the unit, never the file.\n\
             \n\
             Spawn one finder per law entry. It gets the entry and the repository, never the author's summary. It reads the law's text on both sides, then each place: the span on both sides, the code before the span, the followed callees and the doc sections. It answers the entry's `Check:` line against the text as it now reads:\n\
             \n\
             - Deleted, retired or removed: no place still carries the old rule, and the successor, when there is one, carries it now.\n\
             - Pin updated. Check the code against the clause. The update alone tells you neither whether behaviour changed nor whether a person approved it.\n\
             - Reminted from one id to another: the new words state the same decision, since a change of sense is a strike and a successor.\n\
             - New or text changed: the code does what the new text says. A clause with no place under it is not implemented. A law or a clause says what the product does or supports: one that states only an absence, something not done, not needed or not supported, is a finding, answered by the supported scope or by a cut.\n\
             - Code changed: the pin still reads true, whatever moved in its span, its stretches or its callees.\n",
            // § hr2j2031z.e@80cnx
            "- Every law or clause whose text is new or changed: it is singular, verifiable and unambiguous, it holds no vague word such as fast, appropriate or as needed, and it reads no better as a table of row clauses. A miss is a finding that quotes the clause and cites its `path:line` in the note.\n",
            // § end hr2j2031z.e
            // § hr2j2031z.h@ccyva
            "- Every law or clause whose text is new or changed that moves an object of a model law agrees with the row of that step. A change that adds a state or a step to such an object without its row is a finding.\n",
            // § end hr2j2031z.h
            // § hr2j2031z.i@y3n1x
            "- Every law or clause whose text is new or changed contradicts no active law of its note, and a clause contradicts not its own head. A contradiction is a finding that quotes both texts, and only the person's decision answers it: a rewording that keeps what the text permits is no answer.\n",
            // § end hr2j2031z.i
            // § hr2j2031z.j@7a5yx
            "- Every law or clause whose text is new or changed rests on a decision a person made, quoted from the request. One no person decided is a finding, answered by keeping the law and asking the person.\n",
            // § end hr2j2031z.j
            // § hr2j2031z.k@0gzjv
            "- The prose beside a law gives its reason. Who asked, when, a name, a private path or the words of a session is a finding, answered by the reason in its place.\n",
            // § end hr2j2031z.k
            // § xyd17m6cv.i@mze4h
            "- Made a draft: the law or clause is meant to wait for code again, and nothing still relies on the code its markers covered. A draft that is new owes no place yet, and one that is no longer a draft has a marker on the code that carries it.\n",
            // § end xyd17m6cv.i
            "\n\
             A marker belongs in the block that holds its clause, with a `§ end` only when the rest of the block is not governed by the clause: a stretch that leaves out code the clause governs is a finding, and so is a `§ one` marker on a statement whose value the clause still governs further down.\n\
             \n\
             Check that a `§ one` marker on a binding carries the decision, and not only a value that the decision uses further down.\n\
             \n",
            // § pdjjwdpt2.e@7ez9m
            "Under each new or moved pin the packet lists what judging its place needs: the code that left or entered its read, the lines after its span that use what it binds or writes, the calls of its function in its file when its span reaches the function's result, and the calls it follows to no body. The pins that moved only through markers, ends and marks share one Placement item, and one more finder takes it. A listed line that decides the clause is an important finding, answered by a wider span, a follow mark or a marker of its own. The four places a marker most often misses:\n\
             \n\
             - A `§ one` on a binding whose use decides: `let roots = ...` pinned while the next line, `release_signed(install, &roots)`, is the check.\n\
             - A `§ end` before the statement that takes effect: a list built under the span and applied after it.\n\
             - A result its caller words: the span returns a value and the caller writes the refusal message the clause states.\n\
             - The same law decided at another site with no marker: a second backend, a validator called after the span, a copy in another language.\n\
             \n",
            // § end pdjjwdpt2.e
            "One more finder takes the changes under no law and says of each hunk whether it carries a business rule. One that does lacks a marker, or a law.\n\
             \n\
             For a new path outside the marked code, find the existing path to the same observable result and read its decisions. Try the smallest input that should be refused and a nearby input that should pass on both paths. Sharing a helper alone proves no violation. Report the difference or say what you could not check. Flag a second site that decides the rule without a marker even if both paths agree. For a bug fix, distinguish the case reproduced from related cases actually checked.\n\
             \n\
             A finding quotes the clause it breaks and cites the `path:line` that breaks it, with why. One without both is dropped. Holds is a full answer, and the right one when nothing breaks the text. Style, naming and taste are not findings.\n\
             \n",
            // § end pdjjwdpt2.a
            // § pdjjwdpt2.b@wwazr
            "## Verify\n\
             \n\
             Spawn one fresh verifier per finding. It gets the law text and the cited code, never the finder's reasoning, and confirms with the line it read, or refutes. Keep only a confirmed finding whose `path:line` and quote resolve.\n\
             \n",
            // § end pdjjwdpt2.b
            // § pdjjwdpt2.c@hpbv7
            "## Report\n\
             \n\
             Report each law as holds, or does not hold with its confirmed findings, ranked by severity:\n\
             \n\
             - blocking: the code breaks a clause, or a retired rule still lives in a place;\n\
             - important: a clause has no place, a marker sits on code that does not decide its clause, or a hunk carries a rule with no law;\n\
             - minor: the rest worth a person's read. It never blocks.\n\
             \n\
             Name laws as `{cite}` says.\n\
             \n",
            // § end pdjjwdpt2.c
            // § pdjjwdpt2.d@78rjq
            "## Stop\n\
             \n\
             After the author fixes, review again only the laws the fix touched and the open findings. A new finding counts only when the fix caused it, and a refuted one is raised again only with new evidence. Stop when a round confirms nothing new, or after three rounds, and hand what is still open to a person.\n\
             \n",
            // § end pdjjwdpt2.d
            "Never run `accept` or `fix` on the change under review, with or without `--write`: a re-pin approves it, and a release build writes without `--write`. Run `{check}` to confirm the graph holds. `--json` prints the same review for a script.\n",
        ),
        diff = cmd("diff"),
        check = cmd("check"),
        cite = cmd("agent cite"),
        workflow = workflow(
            // § one xyd17m6cv.r@rd57y
                "  diff[\"diff --md from the point the change started\"] --> finders[\"A fresh finder per law entry, and one for the changes under no law\"]\n  finders --> verifiers[\"A fresh verifier per finding\"]\n  verifiers --> report[\"Each law: holds, or its confirmed findings by severity\"]\n  report -->|a new finding| author[\"The author fixes\"]\n  author -->|review again only what the fix touched and the open findings| finders\n  report -->|no new finding, or three rounds| done([\"Done: what stays open goes to a person\"])\n",
            &[
                format!(
                    "Run `{} --md <ref>` from the point the change started.",
                    cmd("diff")
                ),
                "Spawn a fresh finder per law entry and one for the changes under no law, then a fresh verifier per finding.".to_string(),
                "Report each law as holds, or with its confirmed findings ranked by severity.".to_string(),
                "Once the author fixes, review again only what the fix touched and the open findings.".to_string(),
            ],
            "a round confirms no new finding, or three rounds ran and what stays open went to a person.",
        ),
    )
}

fn topic_monorepo() -> String {
    // § xyd17m6cv.k@hds7a
    format!(
        "# monorepo\n\
         \n\
         A repository of several projects, each a directory whose `AGENTS.md` holds a `<silcrow>` block.\n\
         \n\
         ## Where to run\n\
         \n\
         - A verb acts on the nearest project above the working directory. A project's tree stops at the next project below it, so two projects can declare the same id.\n\
         - Run each command from the project whose laws you touch, or name it: `{run} -C <dir> <verb>` runs as if started in `<dir>`, as `git -C` does, and `-C :/<path>` names `<path>` from the git root, alike from every directory.\n\
         - `{check} --all`, `fix --all`, `list --all`, `diff --all`, `eject --all` and `accept --drifted --all` act on every project. CI runs `{check} --all`, which also fails on a marker in a file outside every project.\n\
         - `{run} -C <dir> check` checks the project of `<dir>` alone, and `--path <file>` keeps the findings of a file and of each drifted pin that reads it.\n\
         \n\
         ## Several blocks\n\
         \n\
         - A new nested project starts as an `AGENTS.md` with a block in its folder: write it, then run `{install}` there. Each project has its own notes and its own policy.\n\
         - All blocks of a workspace name the same `default-branch`.\n\
         \n\
         ## Laws of another project\n\
         \n\
         - A marker of another project's law names it by its path from the git root: `// § libs/money:k924mpp7r`. It is pinned against that project's text, so an edit of the law there fails the pin here.\n\
         - A project that must implement another's law adopts it with a paragraph that is only the bold head, `**§ libs/money:k924mpp7r**`, in one of its notes, and then owes markers for it.\n\
         \n\
         ## Hooks and worktrees\n\
         \n\
         - The hooks live once, at the git root. In a linked worktree, `{install}` writes the block and no hook, since every worktree runs the hooks of the main checkout.\n\
         - Never run `{install}` where the repository's instructions say hooks are shared. Where `core.hooksPath`, hk, lefthook, pre-commit or a `hook.*` git config entry manages the hooks, `{install}` writes none and names the line `silcrow hook <event> \"$@\"` to add for each event: ask the owner to add them to the manager.\n",
        run = run(),
        check = cmd("check"),
        install = cmd("install"),
    )
}

fn topic_cite() -> String {
    format!(
        "# cite\n\
         \n\
         An id named in an interactive session is a link to the law and carries a short summary.\n\
         \n\
         - Link it. Write the id as a markdown link whose target is the note path from the git root plus `#<id>`. `{list}` prints the note path. Never write it as plain text or in backticks: both are inert.\n\
         - Drop the fragment only in a client that mishandles it, and link the note alone there. Cursor is such a client: it does not split the `#` fragment from the path.\n\
         - Never use a line number as the target.\n\
         - A law of another project of the workspace is named `<projectpath>:<id>` in the link text.\n\
         - Summarise it. Put a few words in parentheses right after the link, in your own phrasing. Do not quote the carrying sentence.\n\
         - A range is two links, one per endpoint. Name every letter in between that matters.\n",
        list = cmd("list")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_lists_topics_and_explore_is_separate() {
        let idx = index();
        assert!(idx.contains("Silcrow agent"));
        assert!(idx.contains("`explore`"));
        assert!(idx.contains("`author`"));
        assert!(!idx.contains("subject, not the judge"));
        let explore = topic_explore();
        assert!(explore.contains("The laws are the subject, not the judge."));
        assert!(explore.contains("go on without waiting for an answer"));
        assert!(!explore.contains("Facet: Verifier"));
        assert!(!explore.contains("Facet: Author"));
    }

    #[test]
    fn code_names_every_follow_mark_and_answers_drifting_pins() {
        let code = topic_code();
        for mark in [
            "silcrow:technical",
            "silcrow:functional",
            "silcrow:skip",
            "silcrow:follow",
        ] {
            assert!(code.contains(mark), "{mark}");
        }
        assert!(code.contains("My pins drift too often"));
        assert!(code.contains("A business rule in a helper changed and nothing failed"));
        assert!(code.contains("`// § end <address>`"));
    }

    #[test]
    fn code_says_code_that_carries_no_law_carries_no_marker() {
        assert!(topic_code().contains("Code that carries no law carries no marker."));
    }

    #[test]
    fn author_resolves_a_contradiction_by_a_strike_and_a_successor() {
        let author = topic_author();
        for line in [
            "Two active laws that contradict are a defect.",
            "Neither wins by being later, more specific, or citing the other.",
            "Strike one and declare the successor under a new id.",
            "A condition that narrows a law is a clause of that law.",
        ] {
            assert!(author.contains(line), "{line}");
        }
    }

    #[test]
    fn author_never_invents_a_nine_character_id() {
        assert!(topic_author().contains("Never invent a nine-character id."));
    }

    #[test]
    fn accept_sends_a_change_of_sense_to_a_strike_and_a_successor() {
        let accept = topic_accept();
        assert!(accept.contains("Use it for form"), "{accept}");
        assert!(
            accept.contains("A change of sense is a later clause, or a strike and a successor."),
            "{accept}"
        );
    }

    #[test]
    fn explore_names_the_acts_that_end_it() {
        assert!(topic_explore().contains(
            "Explore ends when the session starts declaring, citing, striking, or writing code and docs that must carry a marker."
        ));
    }

    #[test]
    fn index_and_code_send_a_finished_change_to_review() {
        assert!(index().contains("## Before you hand a change on"));
        assert!(index().contains(
            "a fresh finder per law and a fresh verifier per finding, never your own judgment"
        ));
        assert!(print(Some("code")).is_ok());
        assert!(topic_code().contains("then review your change as"));
        assert!(topic_review().contains("or its own change once `check` passes"));
    }

    #[test]
    fn prompts_seek_evidence_and_resolve_only_open_decisions() {
        let adoption = topic_adopt();
        assert!(adoption.contains("a reason inferred from current behaviour alone as a hypothesis"));
        assert!(adoption.contains("another path to the same outcome"));
        for topic in [topic_code(), topic_accept()] {
            assert!(topic.contains("give one input the request and the law settle differently"));
            assert!(topic.contains("quote it, change the law and proceed without asking again"));
        }
        let review = topic_review();
        assert!(review.contains("Pin updated"));
        assert!(review.contains("a nearby input that should pass on both paths"));
        assert!(review.contains("Sharing a helper alone proves no violation"));
        assert!(review.contains("even if both paths agree"));
    }

    #[test]
    fn review_judges_each_law_and_what_no_law_governs() {
        let review = topic_review();
        assert!(review.contains("diff --md"));
        assert!(review.contains("Check:"));
        assert!(review.contains("the changes under no law"));
        assert!(index().contains("`review`"));
        assert!(print(Some("review")).is_ok());
    }

    #[test]
    fn review_answers_a_contradiction_or_an_undecided_law_by_the_person() {
        let review = topic_review();
        assert!(
            review.contains("contradicts no active law of its note"),
            "{review}"
        );
        assert!(review.contains("a clause contradicts not its own head"));
        assert!(review.contains("a rewording that keeps what the text permits is no answer"));
        assert!(review.contains("rests on a decision a person made, quoted from the request"));
        assert!(review.contains("answered by keeping the law and asking the person"));
        assert!(review.contains("The prose beside a law gives its reason."));
        assert!(topic_author().contains("Justify a law by what it protects or what it costs"));
        let code = topic_code();
        assert!(code.contains("tell the person before you change anything toward it"));
        assert!(code.contains("never answer that a law forbids the request"));
        assert!(code.contains("A request that asks for the new behavior, however clearly"));
        let step = code
            .find("quote to the person, in the session, their words that decided it")
            .expect("the code workflow asks for the person's words");
        assert!(step < code.find("## Success").unwrap());
        assert!(code.contains("When no words did, ask the person."));
    }

    #[test]
    fn review_sends_a_finder_per_law_and_a_blind_verifier_per_finding() {
        let review = topic_review();
        for line in [
            "Spawn one finder per law entry.",
            "never the author's summary",
            "A finding quotes the clause it breaks and cites the `path:line` that breaks it",
            "One without both is dropped.",
            "Holds is a full answer",
            "Spawn one fresh verifier per finding. It gets the law text and the cited code, never the finder's reasoning",
            "Keep only a confirmed finding",
            "ranked by severity",
            "- blocking:",
            "- important:",
            "- minor:",
            "review again only the laws the fix touched",
            "Stop when a round confirms nothing new, or after three rounds",
            "Never run `accept` or `fix` on the change under review, with or without `--write`",
        ] {
            assert!(review.contains(line), "{line}");
        }
    }

    #[test]
    fn adopt_prints_roles_order_test_rule_ledger_and_stop() {
        let adopt = topic_adopt();
        for line in [
            "Writer:",
            "Run one writer per note, in parallel.",
            "Verifier: a different and stronger model than the writer, or at least a fresh context that sees only the code, the docs and the law text, never the writer's reasoning or verdicts.",
            "is it true in every host and copy, does a source independent of the adoption state it, is it a decision with a stated reason, is it one decision",
            "stop a verifier that wrote no line for 20 minutes",
            "the `cargo run -q -- list` output, the candidate carriers, the test names and the design notes",
            "Gap finder:",
            "1. Promises:",
            "4. Tests:",
            "5. Code:",
            "A law has a reason the project states",
            "a value with no stated reason",
            "never as a restatement of the code",
            "No marker on a forwarder, a constant, a type, a field, or code that does the opposite of the law.",
            "if this line did the opposite, would the law break? If the law broke, would this pin move?",
            "never in the middle of a fluent chain or inside a large config object",
            "a pure move, and prove it by its diff. Never add the file to an allowlist.",
            "merge it into the core law and mark each host as a copy",
            "A sentence the adoption wrote, in a note or in the docs, is never a source.",
            "a promise decided and not built stays a draft",
            "Derive coverage and carriers from `cargo run -q -- list` and `cargo run -q -- stats`, never from a hand-kept inventory. Cite a symbol, never a line number.",
            "A test marker only for a law whose deciding code is not in this tree",
            "place the marker on the assertions that check the clause",
            "a documented promise wins over code that breaks it",
            "align on the reference, else on the majority",
            "a silent drop becomes an explicit failure",
            "a value or a reason with no source stays out of the laws",
            "a missing test gets written",
            "Ask the owner only a business choice no rule settles",
            "`docs/silcrow-adoption.md`",
            "- decided:",
            "- removed:",
            "- open:",
            "no false law and no wrong carrier",
            "A law refuted three times goes to the open list",
            "never install hooks",
            "in a separate clone of the project, or ask the owner of the shared hooks to install",
            "lists each hook and `AGENTS.md` block that differs",
            "Never write outside the project.",
        ] {
            assert!(adopt.contains(line), "{line}");
        }
        assert!(
            !adopt.contains("write the `AGENTS.md` block and the skill pointer by hand"),
            "{adopt}"
        );
        assert!(index().contains("`adopt`"));
        assert!(print(Some("adopt")).is_ok());
    }

    /// The topics an agent reads say what the laws say: a comparing check names every change a
    /// person must see and the command CI runs, and `squash` is a person's optional step.
    #[test]
    fn the_check_and_verifier_topics_follow_the_comparing_check_and_squash_laws() {
        let check = topic_check();
        for line in [
            "names each change a person must see before the merge, without failing on it",
            "a law the point holds struck that the tree writes active",
            "every law deleted, struck or kept only as an alias anchor",
            "every change to the text of a law or of a clause it held",
            "every attribute of the Silcrow block written otherwise",
            "every draft the point did not hold",
            "check --all` on a pull request",
        ] {
            assert!(check.contains(line), "{line}");
        }
        let verifier = topic_verifier();
        assert!(
            verifier.contains("is optional: a person may run it"),
            "{verifier}"
        );
        assert!(!verifier.contains(", run `"), "{verifier}");
    }

    #[test]
    fn author_adopt_and_review_state_a_law_as_what_the_product_does() {
        assert!(topic_author().contains("never only an absence"));
        assert!(
            topic_author().contains("\"runs on Linux and macOS\" rather than \"refuses Windows\"")
        );
        assert!(topic_adopt().contains("never only an absence"));
        assert!(topic_review().contains("one that states only an absence"));
    }

    #[test]
    fn author_adopt_and_review_write_each_object_with_states_once_as_a_model_law() {
        let author = topic_author();
        assert!(
            author.contains("write each once as a model law"),
            "{author}"
        );
        assert!(author.contains("`| row | from | step | when | to | what stays |`"));
        assert!(author.contains("a mermaid `stateDiagram` in the law's context"));
        assert!(author.contains("a diagram that only illustrates is labelled as context"));
        let adopt = topic_adopt();
        assert!(adopt.contains("each object with states no model law covers"));
        assert!(adopt.contains("every object with states to a model law"));
        assert!(topic_review().contains("agrees with the row of that step"));
    }

    #[test]
    fn adopt_names_the_public_docs_last_and_keeps_a_private_rule_a_law() {
        let adopt = topic_adopt();
        for line in [
            "Adopt with `docs=\"\"` in the `AGENTS.md` block",
            "Once the laws are true and reviewed, ask the owner which public documentation the project has",
            "never in internal docs such as architecture notes",
            "The doc duty never drives a law. Write public prose from the product, for its readers, never from a law.",
            "A docs line the adoption added stays correctable",
            "A business rule that must not be public is still a law",
            "a plain `§` with no `!`, and its note is its home: it owes no documentation marker",
        ] {
            assert!(adopt.contains(line), "{line}");
        }
        assert!(!adopt.contains("too internal"), "{adopt}");
    }

    #[test]
    fn code_re_pins_a_drift_with_accept_alone() {
        let code = topic_code();
        assert!(
            code.contains("To re-pin drifts, run one `accept` with all their addresses"),
            "{code}"
        );
        assert!(code.contains("`fix` pins no drift"), "{code}");
        assert!(code.contains("a wide pin is a defect"), "{code}");
    }

    #[test]
    fn check_gives_the_protocol_of_a_large_repository_and_a_merge() {
        let check = topic_check();
        for step in [
            "Never accept a drift that was already there",
            "--law <address>",
            "agent accept` says",
            "--path <file>",
            "--json",
            "On a branch that no remote holds",
            "so an agent sandbox can allowlist it",
            "Run formatters and the linters that fix in place",
            "`cargo run -q -- fix --write` resolves exactly those blocks",
            "never resolve a digest conflict by taking either side",
            "--remint`, which records the new scheme in the `<silcrow>` block, a commit of that alone",
            " -C <dir> check",
        ] {
            assert!(check.contains(step), "{step}\n{check}");
        }
        let code = topic_code();
        assert!(!code.contains("## Large repositories"), "{code}");
        assert!(code.contains("agent check"), "{code}");
        assert!(topic_monorepo()
            .contains("Never run `cargo run -q -- install` where the repository's instructions say hooks are shared"));
    }

    #[test]
    fn code_adopt_and_review_place_a_marker_on_its_block_first() {
        assert!(topic_code().contains("Place the marker in the block that holds the clause first"));
        assert!(
            topic_adopt().contains("Place each marker in the block that holds its clause first")
        );
        assert!(topic_review().contains("A marker belongs in the block that holds its clause"));
        assert!(topic_code().contains(
            "two markers whose spans are the same code, or overlap without one holding the other, fail `check`"
        ));
        assert!(topic_code().contains("guards nothing and fails `check`"));
    }

    #[test]
    fn code_adopt_and_review_keep_a_one_marker_to_a_statement_that_carries_the_whole_clause() {
        let block = "a value computed there and used further down takes the block";
        assert!(topic_code().contains(block));
        assert!(topic_adopt().contains(block));
        assert!(topic_review().contains(
            "a `§ one` marker on a statement whose value the clause still governs further down"
        ));
        assert!(topic_review().contains(
            "Check that a `§ one` marker on a binding carries the decision, and not only a value that the decision uses further down."
        ));
    }

    /// xyd17m6cv.m, xyd17m6cv.r: every topic that drives work opens with its numbered steps,
    /// their flowchart and its end condition, above its reference text; a reference topic has
    /// none of them.
    #[test]
    fn each_work_topic_opens_with_its_workflow_and_its_success() {
        let topics = [
            ("check", topic_check as fn() -> String),
            ("fix", topic_fix),
            ("squash", topic_squash),
            ("accept", topic_accept),
            ("eject", topic_eject),
            ("code", topic_code),
            ("author", topic_author),
            ("spec", topic_spec),
            ("verifier", topic_verifier),
            ("adopt", topic_adopt),
            ("review", topic_review),
        ];
        for (name, topic) in topics {
            let text = topic();
            let title_end = text.find("\n\n").unwrap() + 2;
            assert!(
                text[title_end..].starts_with("## Workflow\n\n1. "),
                "{name}: {text}"
            );
            let success = text
                .find("\n## Success\n\n> **Done when** ")
                .unwrap_or_else(|| panic!("{name}: {text}"));
            let reference = text[success..].find("\n\n").unwrap() + success;
            assert!(text[reference..].trim().len() > 100, "{name}: {text}");
            assert_eq!(text.matches("## Workflow").count(), 1, "{name}");
            let steps_end = text.find("\n\n```mermaid\nflowchart TD\n").unwrap();
            assert!(steps_end < success, "{name}: {text}");
            assert_eq!(text.matches("```mermaid").count(), 1, "{name}");
            assert!(text[steps_end..success].contains("done([\"Done"), "{name}");
        }
        for topic in [topic_explore, topic_cite, topic_monorepo] {
            let text = topic();
            assert!(!text.contains("## Workflow") && !text.contains("## Success"));
            assert!(!text.contains("flowchart"));
        }
    }

    /// xyd17m6cv.o, xyd17m6cv.p, xyd17m6cv.q: the spec topic keeps every hypothesis and decision a
    /// draft beside its source, has a fresh subagent check the drafts once the person settles the
    /// discussion, then sends the work to the code and review topics, and the index and the
    /// author topic link it.
    #[test]
    fn the_spec_topic_drafts_checks_fresh_then_codes_and_reviews() {
        let text = topic_spec();
        for part in [
            "`§?` or `(+)?`, beside its source",
            "When the person says the discussion is settled, have a fresh subagent check every draft",
            "coherent with the active laws and with each other",
            "resting on a decision the person made",
            "singular, verifiable and unambiguous",
            "agent code` says, then review as `",
            "never an active law",
            "never your summary",
            "```mermaid\nflowchart TD\n",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
        let settled = text
            .find("the person says the discussion is settled")
            .unwrap();
        assert!(settled < text.find("agent code").unwrap());
        assert!(TOPICS.contains(&"spec"));
        assert!(index().contains("- `spec`: "));
        assert!(topic_author().contains(&cmd("agent spec")));
        assert_eq!(text.matches("```mermaid").count(), 1);
    }

    /// xyd17m6cv.n: an adoption ends on a closed graph after one batch of questions to the
    /// person, and hands over its packet and the decisions made.
    #[test]
    fn the_adoption_workflow_asks_once_closes_the_graph_and_hands_off() {
        let text = topic_adopt();
        let workflow = &text[..text.find("## Success").unwrap()];
        assert!(
            workflow.contains("put them to the person in one batch"),
            "{workflow}"
        );
        assert!(workflow.contains("a draft to implement now or keep as a draft"));
        assert!(workflow
            .contains("--md` packet of the adoption and the list of the decisions they made"));
        let success = &text[text.find("> **Done when**").unwrap()..];
        let success = &success[..success.find('\n').unwrap()];
        for part in [
            "the graph is closed",
            "fix --all` then `",
            "check --all` pass with 0 errors",
            "no draft and no ambiguity is left undecided",
            "a fresh verifier found no false law and no wrong carrier",
        ] {
            assert!(success.contains(part), "{part}: {success}");
        }
        let code = topic_code();
        let success = &code[code.find("> **Done when**").unwrap()..];
        assert!(success.contains("the review of your change confirms no finding"));
    }

    #[test]
    fn a_topic_that_repeats_help_is_gone() {
        for topic in ["list", "diff", "log", "install", "help"] {
            assert!(print(Some(topic)).is_err(), "{topic}");
        }
    }

    #[test]
    fn unknown_topic_fails() {
        let err = print(Some("markers")).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("unknown agent topic: markers"));
        assert!(msg.contains("author"));
    }

    #[test]
    fn monorepo_is_a_short_topic_the_index_and_code_name() {
        // § xyd17m6cv.k@3vq6k
        let text = topic_monorepo();
        assert!(text.lines().count() < 40, "{text}");
        for needle in [
            " -C <dir> <verb>",
            "check --all",
            "`**§ libs/money:k924mpp7r**`",
            "// § libs/money:k924mpp7r",
            "linked worktree",
            "silcrow hook <event>",
        ] {
            assert!(text.contains(needle), "{needle}: {text}");
        }
        assert!(!text.contains("test-markers"), "{text}");
        assert!(index().contains("- `monorepo`:"));
        assert!(topic_code().contains("agent monorepo"));
        assert!(print(Some("monorepo")).is_ok());
    }
}
