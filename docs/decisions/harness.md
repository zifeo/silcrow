# Harness

Silcrow is an overlay on the agent CLI a project already uses, and it replaces none of them. An agent reads `AGENTS.md` and a skill before it reads anything else, so that is where Silcrow plugs in. The harness surface has to stay small: a project owns its `AGENTS.md`, a person may keep their own skills at home, and two installs must never fight over a file. The binary owns the long text and prints it on demand through `silcrow agent`, so a pointer on disk never goes stale against the binary that answers it, and no agent tool needs a hook of its own.

## The `AGENTS.md` block

**§ <a id="yymjgaqr0">yymjgaqr0</a> A project plugs Silcrow in through one block at the top of its `AGENTS.md`, and the rest of the file is the project's to edit.**

- (a) ~~The block is `<silcrow>` … `</silcrow>`, and its opening tag carries the whole configuration of the project, `notes`, `default-branch`, `code`, `docs`, `tests`, `test-markers` and `note-words`, then `scheme`, the hashing scheme its pins were written in.~~

- (b) ~~`install` writes the seven attributes of the configuration in the block, keeping every value it finds and writing the default of each one the block omits.~~

- (c) ~~When the block names no `default-branch`, `install` writes it from `origin/HEAD`, else from the current branch.~~

- (d) ~~The block names the decision notes and the CLI usage, and it never copies a law.~~

- (e) It carries Silcrow's generic engineering principles, which guide an agent and are never parsed, cited or implemented.

- (f) Guidance of the project stays outside the block, and `install` leaves it as it is.

- (g) A block that a commit holds is read in the names and values it was written in.

- (h) ~~The block of the tree writes each of the seven attributes of the configuration, and `check` fails one it omits, naming each and `install`, which writes them.~~

- (i) `install` fails on a block whose attributes `check` fails, an attribute it does not know or a value it cannot read, naming each unknown attribute as `check` does, and writes no file.

- (j) `install` keeps each attribute of the configuration the block writes, at its value, and writes another only when its value is not its default, then `scheme`.

- (k) Where no block was, `install` writes `default-branch` from `origin/HEAD`, else from the current branch, when that branch is not `main`.

- (l) ~~The block is `<silcrow>` … `</silcrow>`, and its opening tag carries the configuration of the project, each of `notes`, `default-branch`, `code`, `docs`, `tests`, `test-markers` and `note-words` it sets, then `scheme`, the hashing scheme its pins were written in.~~

- (m) The block names the decision notes, tells any agent to run `silcrow agent` before a change and follow its output, and never copies a law.

- (n) The block is `<silcrow>` … `</silcrow>`, and its opening tag carries the configuration of the project, each of `notes`, `default-branch`, `code`, `docs`, `tests`, `test-markers`, `note-words` and `drafts` it sets, and `scheme`, the hashing scheme its pins were written in.

Asked by the owner from 2026-09-01 to 2026-09-20: a minimal configuration in one `AGENTS.md` tag that holds no law, with generic guidelines for agents. Asked by the owner on 2026-12-04: the block points any agent at `silcrow agent`.

Asked by the owner on 2026-12-07: the `drafts` attribute of [k4b5m9ywj](compare.md#k4b5m9ywj), so (n) took the place of (l).

**§ <a id="mx2v8eyd9">mx2v8eyd9</a> An attribute of the configuration that the block omits reads as its default, a value fixed in the binary that a release keeps, so a block written at its defaults and one that omits them hold the tree to the same policy.**

- (a) ~~The defaults are `notes="docs/decisions/**/*.md"`, `default-branch="main"`, `code="**/*"`, `docs=""`, `tests="conventions"`, `test-markers="error"` and `note-words="error:3000"`.~~

- (b) A comparison reads an omitted attribute at its default, so writing one at its default or dropping it changes no attribute of the block.

- (c) The defaults are `notes="docs/decisions/**/*.md"`, `default-branch="main"`, `code="**/*"`, `docs=""`, `tests="conventions"`, `test-markers="error"`, `note-words="error:3000"` and `drafts="allow"`.

Asked by the owner on 2026-12-03: optional attributes with fixed defaults. Of the blocks of 14 hosts, only `test-markers` and `code` departed from them.

The `drafts` attribute joined them on 2026-12-07, so (c) took the place of (a).

## The skill

**§ <a id="k3v7hb6mk">k3v7hb6mk</a> ~~Silcrow ships as one skill, a local pointer under `.agents/skills`, and the binary owns its body.~~**

- (a) The pointer delegates to `silcrow agent`, and the long skill text is not a file.

- (b) It is written only at `.agents/skills/silcrow/SKILL.md`, the one skill file the probe reads. `install` overwrites a file of ours there and leaves any other alone.

- (c) It is written inside the git root, and outside a git repository `install` fails.

- (d) The pointer's frontmatter is its `name` and its `description`, so an agent loads it for every file.

- (e) A file of ours left in a native skill directory stays on disk until `eject` deletes it.

- (f) The pointer is the same file in every build and every repository, and names the binary `silcrow`.

Asked by the owner from 2026-09-01 to 2026-11-17: one skill, a small pointer under `.agents`, its body embedded in the binary.

**§ <a id="ptdmqhab4">ptdmqhab4</a> An agent finds Silcrow through the `AGENTS.md` block alone: `silcrow install` writes no skill file, under `.agents/skills` or any other skill directory, and the binary owns the protocol.**

- (a) The block points an agent at `silcrow agent`, which prints the protocol, so no protocol text is a file.

- (b) ~~`install` deletes each skill file an older Silcrow wrote, the pointer under `.agents/skills` and each copy in a native skill directory, recognised by its content as `eject` recognises it, with each directory that deletion leaves empty, and leaves alone a file it did not write.~~

- (c) ~~Until `install` deletes it, `check` names each such file as a harness file that differs from this binary, as [xhnqr18y4](git.md#xhnqr18y4) reads one, with `silcrow install` as its repair.~~

Asked by the owner on 2026-12-05, for 0.4.0: activation goes through `AGENTS.md` alone, and [k3v7hb6mk](#k3v7hb6mk) gave way. A skill an agent loads is a second door to the same protocol that the block already opens, and one more file to keep current in every repository. An older release wrote that file, so `install` deleted it, recognised by its content as `eject` recognised it, and never a file Silcrow did not write.

Decided by the owner on 2026-12-06: since very few projects installed a release that wrote a skill file, (b) and (c) are struck, and the commands read no skill file.

**§ <a id="xyd17m6cv">xyd17m6cv</a> `silcrow agent` prints the index of what an agent can do with this binary, and `silcrow agent <topic>` prints that topic's protocol.**

- (a) A topic gives the protocol around the commands, when to run each and how to answer what it prints, and leaves the list of a command's flags and its summary to its `--help`.

- (b) `silcrow agent code` names every follow mark with when to use it, and answers what to do when pins drift too often.

- (c) `silcrow agent adopt` gives an agent adopting an existing project its method: a writer per note in parallel, a verifier of a stronger model or a fresh context that gets the code and the docs but never the writer's conclusions, and a gap finder, reading the promises and the docs first, then the tests, then the code.

- (d) The adoption method makes a law only of a decision someone relies on, whose reason a source independent of the adoption states, never of a value with no source, of a restatement of the code, or of a sentence the adoption wrote.

- (e) The adoption method settles a gap between code and docs by a written rule, a documented promise winning over code that breaks it, and asks the owner only a business choice that no rule settles, with its evidence.

- (f) The adoption method keeps the decided, removed and open lists of its ledger by hand in the project's adoption doc, derives coverage and carriers from `list` and `stats`, and stops when every promise maps to a law and a fresh review finds no false law and no wrong carrier, or at a cap on rounds.

- (g) The adoption method installs hooks only in a checkout whose hooks no other tree shares, and writes only inside the project.

- (h) The adoption method adopts with an empty `docs` list, names the project's public documentation in `docs` once the laws are true and reviewed, marks as public promises only the laws those docs promise, places documentation markers there alone, and keeps a rule that must not be public a plain law.

- (i) The author, code, adopt and review topics give the spec-first workflow: a law or a clause written as a draft, then its code and its marker, then `fix`, which drops the `?`. Adoption writes as a draft a decided promise whose code is not written yet.

A large repository carries findings on its default branch that nobody has repaired yet, and a merge leaves conflicts and drift behind. An agent looks for what to do in the topic of the verb that reports them.

- (j) `silcrow agent check` gives the protocol of a large repository and of a merge: which findings are the change's own, how to accept the drift it caused in one call, and how to come back to a sound graph after a merge.

In a monorepo every agent meets the choice of a project, the names of another project's laws and hooks shared across checkouts at once, and a large adopter's agents could not find them among the code protocol, so they have a topic of their own.

- (k) `silcrow agent monorepo` gives the protocol of a repository of several projects: where each command runs, how a project names and adopts the law of another, and where the hooks live.

- (l) `silcrow agent check` tells an agent to run formatters and the linters that fix in place before Silcrow, its hook last, and to read each drift a linter autofix causes as any other before the push.

Asked by the owner on 2026-09-20: `silcrow agent` lists what an agent can do with Silcrow, from the binary.

Agents that finished an adoption did not know what to do next, so each topic that drives work states its steps and its end condition first.

- (m) Each topic that drives work to an end state, `check`, `fix`, `squash`, `accept`, `eject`, `code`, `author`, `verifier`, `adopt` and `review`, opens with a `## Workflow` of numbered steps and a `## Success` line that states its end condition, above its reference text.

- (n) An adoption puts every question only a person settles to that person in one batch, applies the answers, and ends once the graph is closed, no draft or ambiguity is left undecided and a fresh verifier finds no false law or wrong carrier, handing over its `diff --md` packet and the decisions the person made.

Asked by the owner on 2026-12-04: each protocol topic opens with its workflow and its success condition, and an adoption ends with one batch of questions, a closed graph and a hand-off.

A large spec takes rounds of talk before any code, and a hypothesis written as an active law binds code nobody decided. Drafts keep it a proposal, and a fresh reader catches the contradictions and vague words a long discussion leaves.

- (o) `silcrow agent spec` gives the protocol of research and a large spec: the person and the agent discuss, research with sources and iterate, and the agent writes each hypothesis and each decided promise as a draft, `§?` or `(+)?`, beside its sources, never as an active law.

- (p) When the person says the discussion is settled, a fresh subagent checks the drafts before any code: each coheres with the active laws and the other drafts, rests on a decision the person made, is singular, verifiable and unambiguous, and passes the checks the review gives a new law.

- (q) After that check, the spec topic sends the implementation to `silcrow agent code` and the change to the loop of `silcrow agent review`, opens with a `## Workflow` and a `## Success` line, and is linked from the index and from the author topic.

Asked by the owner on 2026-12-05: a workflow for research and large specs.

- (r) Each topic with a `## Workflow` draws it as a mermaid `flowchart` above its `## Success` line, its loops and its end included.

Asked by the owner on 2026-12-06: a mermaid diagram of every workflow.

An adoption that checks its own work finds what it already believes: a writer that verified its own laws shipped false ones and pass-through carriers, and an independent review caught them. A verifier that holds the code and not the writer's reasoning cannot be talked into agreeing, and a verifier of the writer's own model shares its blind spots. A sentence written for a law proves nothing, so a law rests on a source that existed before the adoption. The method reads promises before code because code says what happens and only the docs and the tests say what is promised. Only the public docs make a promise to a user, so they alone carry documentation markers, and they come last: a doc duty that drives the laws cuts the business rules a project keeps private, and writes public prose to justify the rest. A hand-kept inventory drifts from the tree, which `list` and `stats` read as it stands. It settles a code and docs gap by rule, since a question the philosophy already answers only waits on the owner.

**§ <a id="pdjjwdpt2">pdjjwdpt2</a> `silcrow agent review` gives an agent that reviews another's change its protocol: read the `diff` packet, judge each law against its places, and flag ungoverned changes that carry a rule.**

- (a) Each law of the packet goes to its own finder, and every finding names the clause it breaks and the `path:line` that breaks it.

- (b) Each finding goes to a fresh verifier that gets the law and the code, never the finder's reasoning, and only a finding it confirms is reported.

- (c) A law with no confirmed finding is reported as holding, and the confirmed findings are reported ranked by severity.

- (d) A later round reads only what the last fix touched, and the review stops when a round confirms nothing new, or at a cap on rounds.

- (e) A finder judges, from the placement lines the packet shows under each new or moved pin and in its placement item, whether each marker sits on the code that decides its clause.

- (f) The index and the code topic send an agent that made a change to this review once `check` passes, its finders and verifiers fresh agents, before it hands the change on.

A reviewer asked to find problems always finds some, and a judge drifts toward a view it was told. The finder therefore cites a line and a clause a verifier can check without reading its argument, a finding no verifier confirms never reaches the author, and holding is an answer. A loop with no cap on its rounds does not converge, and a round that confirms nothing new is the sign it is done. A passing `check` says the graph holds, not that the code honors the laws it changed: agents that only ran `check` handed on changes no one had read law by law. Asked by the owner on 2026-12-04.

Silcrow manages only its own hooks. A hook another tool wrote may run Silcrow through a line its owner added, and nothing Silcrow can read says whether it does, so `check --all` in CI is the gate. A global git template often holds a `pre-commit` that `git init` copied into every repository, which no one in this repository wrote: overwriting it would still be silent, so `install` names it as that copy and leaves the choice to the person.

**§ <a id="hqv22s05t">hqv22s05t</a> ~~`silcrow install` writes the skill pointer, the `AGENTS.md` block, and the hooks into the git root.~~**

- (a) It names every file it writes, or would write in a dry run, the hooks included, and no file that is already current.

- (b) It never overwrites or counts as installed a git hook Silcrow did not write. It writes every other file, then fails and names each such hook with the line `silcrow hook <event> "$@"` to add to it.

- (c) It names a hook that is the copy `git init` made of the git template as that copy, with the choice to delete it, and a hook a hook manager it knows wrote with that manager.

- (d) A dry run also names each skill named `silcrow` in the home skill directory of an agent, which that agent may load in place of the repository pointer, and leaves it in place.

- (e) In a linked git worktree, whose git directory is not the common one, `install` writes the skill pointer and the block and no hook, and names the main checkout, where the shared hooks are installed, as `check` does for a hook that differs.

- (f) While a hook manager runs the hooks, `install` writes no hook and fails, naming the manager and, for each hook Silcrow does not run, the line `silcrow hook <event> "$@"` to add to it, and `install --dry-run` and `check` name the same.

  - (fa) A hook manager runs the hooks while `core.hooksPath` is set, while the git config holds a `hook.*` entry, or while a file of the hooks directory is one that hk, husky, lefthook or pre-commit wrote and not the copy of the git template.

- (g) `install` deletes the `commit-msg` hook an older release of Silcrow wrote, an event this binary runs none of. Until then `check` names that hook, and `silcrow hook commit-msg` names `install` on stderr and lets the commit through.

Asked by the owner on 2026-09-02: `install` installs or restores the hooks, the block and the skill; on 2026-11-30, a linked worktree and hooks another tool owns.

A binary upgraded before `install` runs meets the `commit-msg` script an older release wrote to record the hashing scheme, which the `AGENTS.md` block records now. Failing every commit on it would teach `--no-verify`, which skips every hook, so the script names `install` and passes.

A manager's configuration file in the tree says how its hooks would run once installed, not that they run: the pre-commit framework is often configured for CI alone, with Silcrow's own scripts in the hooks directory. A manager runs the hooks once its install wrote them, as files of the hooks directory or as git config entries, or pointed git elsewhere. A pre-commit shim that `git init` copied from a global template into every repository is that copy, which (c) names with the choice to delete it.

Every worktree of a repository runs the hooks of its common git directory. An agent in a worktree of its own runs `install` there, and the hooks it would write replace those of every other worktree and of the main checkout, with the script of whatever binary that agent holds. So the hooks belong to the main checkout, and a worktree writes only what git versions.

The law that replaced it is [nvvzsjhp1](harness/install.md#nvvzsjhp1).

## What a file states

An agent reads every file of the tree as the product it works on. A promise written as built sends it after code that does not exist, a limit written as a refusal reads as a promise of what is missing, and a plan nobody decided reads as decided. A record that dates itself is the one file that may speak of the past, and it does so as the past. No verb can tell a claim from a fact, so the skill tells the agent, and the index every session reads first carries it.

**§ <a id="zz2kta2ax">zz2kta2ax</a> The skill tells an agent that a file it writes states the product as it is or as it is decided to be, and that a decided promise not built yet is a draft.**

- (a) A dated record, a changelog entry, a research note or a rejected design states the past as past.

- (b) A current limit is written as the supported scope.

- (c) A promise no person decided goes to the tracker, not to the tree.

- (d) Before an agent writes a law or a clause whose text is new or changed, the code topic's workflow has it quote the words of the person that decided it, and ask the person when no words did.

## Explore

The framework is also argued about. A session that compares designs or brainstorms needs to read the laws as material, not as a judge of the argument, or it can never propose the law that should replace the current one. No verb reads a chat, so explore is guidance, and its home is the skill text.

**§ <a id="ymabg4gp6">ymabg4gp6</a> A session that is designing rather than changing the product is in explore: laws are material to read, not a constraint on the argument, until the session starts declaring or implementing.**

- (a) Explore is a facet of the one skill, printed by `silcrow agent explore`. It does not author and it does not verify.

- (b) In a project checkout a session starts by changing the product, and enters explore when it turns to design.

- (c) Explore ends when the session declares, cites, retires, or writes code or docs that must carry a marker. Then the graph is live.

Asked by the owner on 2026-09-02 and 2026-09-20: a meta-editing mode where the laws of the repository are proposals, not rules, named explore on 2026-11-15.

## Naming a law in a session

How a session names a law to a person, as a link to its note with a short summary in the writer's own words, is guidance: no verb reads a chat. It is prose in the skill text, printed by `silcrow agent cite`.
