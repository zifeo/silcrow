# § Silcrow

Silcrow is an overlay for your coding agent that binds the code it writes to the decisions behind it. As you discuss the work, the agent extracts each decision, abstracts it into a law and marks the code that carries it. Silcrow pins the law to that code, and no change to either gets past a person unseen: `silcrow diff` shows every change rule by rule.

[Lade](https://github.com/zifeo/lade) and [Substantial](https://github.com/zifeo/substantial) run on it, and Silcrow governs its own code the same way.

It reads Rust, Python, JavaScript, TypeScript, HTML, CSS, Terraform, Bash, Lua, YAML and Helm, Dockerfile, Prisma, TOML, Protobuf, WIT, SQL, Markdown and a few more with tested grammars, listed in [Languages](#languages). Another language works with a coarser fallback until it gets a grammar: [open an issue](https://github.com/zifeo/silcrow/issues/new?title=Add+tested+grammar%3A+) to request one.

## Why

If you work with a coding agent every day, some of these will sound familiar.

**The rule you settled three sessions ago.** You and the agent agreed that a refund over 500 needs a second approval. That decision now lives in a closed chat or on line 140 of a rules file, and a fresh session refactors the payments module, rewrites its tests, and drops the check. A Codex user [reports](https://github.com/openai/codex/issues/58369) the same pattern: "It repeatedly challenges or reopens decisions explicitly made by the user, proposes alternative workflows, and requires repeated reminders of project rules."

**Green CI, broken product.** An agent merges two dozen pull requests in one evening, each of them green. [An issue on Claude Code](https://github.com/anthropics/claude-code/issues/86278) sums it up: "Despite every merge being CI-green, the user personally hit at least nine live regressions across the evening on his real install". The tests check what the agent found easy to assert, and the rule you care about may have no test at all.

**The pull request too large to read.** Teams with high AI adoption merge 98% more pull requests while review time grows 91%, [by Faros AI's numbers](https://www.faros.ai/blog/ai-productivity-paradox-report-2025), so you skim and approve. "When AI writes code, the reasoning is gone. The reviewer is left reverse-engineering intent from a diff," as [The New Stack](https://thenewstack.io/ai-code-review-burnout/) puts it. What you need is the handful of rules the change touches, and whether each one moved.

**"Why does the code do this?"** Six months later a cap or a special case looks odd, and the session that wrote it is gone. "No one on the team could explain why certain components existed or how they interacted," reads [a post on cognitive debt](https://www.rockoder.com/beyondthecode/cognitive-debt-when-velocity-exceeds-comprehension/). A reason that lives away from the code is lost at the next refactor.

**The spec that went stale.** A spec written before the code falls behind at the first direct fix. [A review of spec-driven tools](https://martinfowler.com/articles/exploring-gen-ai/sdd-3-tools.html) calls one of them "spec-first only, not spec-anchored over time." A stale spec then gives the agent a second answer to choose from, which, [in a study of small open models](https://arxiv.org/abs/2611.04169), hurts recall far more than length alone.

Take a step back. Writing code is no longer the slow part. Keeping the decisions behind it coherent, and each change to them reviewable, is.

Silcrow becomes a necessity once the code no longer fits in approximately half the agent's context window. That threshold is an estimate from measurements, not a hard law. Measured on real code, a line runs at about 8 to 17 tokens depending on the tokenizer, so half the window is about 6k to 12k lines in a 200k window and 30k to 60k lines in a 1M window. The half comes from the context-rot studies, which find attention to rules fading well before the window is full: on [NoLiMa](https://arxiv.org/abs/2502.05167), "At 32K, for instance, 11 models drop below 50% of their strong short-length baselines", and [Chroma](https://www.trychroma.com/research/context-rot) measures the same decline with input length across 18 models. Past that size the agent reads the project in slices, and a rule held in a prompt or a rules file is one it may not weigh. Claude Code's own [best practices](https://code.claude.com/docs/en/best-practices) say to turn a rule that cannot bend into a hook. Silcrow is that check for business rules: each rule sits beside the code that carries it, and `check` fails when either side moves. Below that size, Silcrow is worth it for the structure alone: decisions written down, the code of each one marked, and a review per rule.

Silcrow does not prove the code right. It makes sure no change to a rule, or to the code under it, goes unread: a law the agent rewrites shows in `silcrow diff` as a changed law, and the review asks whether a person decided it.

Silcrow does not replace a modular design either. When every change drifts the pins of laws it never meant to touch, or one function carries most of the laws of a feature, the code mixes decisions that belong apart. The answer is to split it into components with clear boundaries, each carrying its own laws, not more markers.

## Workflows

Silcrow is a tool for your agent, not for you. It sits on top of the agent CLI you already use and replaces none of it, and you keep prompting, dictating, reviewing and merging as before. The agent learns the protocol from `silcrow agent` and from the messages of each command, so you never name Silcrow in a prompt, and it runs every command.

Laws are written by agents, not by people. You discuss the work as you always do. The agent extracts each decision you make, abstracts it into a law that quotes your words as its reason, and Silcrow enforces it. You read the laws and correct them in plain words. A law no person decided comes back to you as a question.

`silcrow diff` is where you look, in every workflow. It prints the change law by law: each rule, the code that moved under it, the rules retired, then what no rule governs.

### Adopt a project

**You say:** "Once that is done, adopt this service." One sentence like that is the whole brief an adoption starts from.

**Your agent** runs `silcrow install` and follows `silcrow agent adopt`: writers, fresh verifiers and a gap finder, as [Adopt an existing project](#adopt-an-existing-project) details. It settles every gap a rule settles, puts the questions only you can settle to you in one batch, applies your answers, then runs:

```console
$ silcrow fix --all      # mints every id, pins every marker
$ silcrow check --all    # 0 errors, no draft and no ambiguity left undecided
$ silcrow diff --md      # the packet of the adoption
```

**You see** the packet and the list of the decisions you made. On a secrets loader, an adoption yields 10 notes, 128 laws, 814 markers, and fixes with tests for the bugs the laws expose, among them a service-account token that reached the secret of another rule.

### A daily change

**You say:** "Find the instability now and fix it." Or, in the [Example](#example): "The requester can still approve their own refund when the email case differs."

**Your agent** follows `silcrow agent code`:

```console
$ silcrow list --path src/refunds.ts:9   # before the edit: the laws that line carries
$ silcrow fix                            # after it: pins each new marker
$ silcrow check                          # names each law whose code moved
$ silcrow diff --law c09206qct.a         # reads that drift against its clause
$ silcrow accept c09206qct.a             # accepts only the drift its change caused
$ silcrow diff --md                      # the packet, for fresh reviewer agents
```

It is done when `check` passes and the review confirms no finding: a fresh finder per law, a fresh verifier per finding, and for every new or changed law a check that it contradicts no active law and rests on a decision a person made.

**You see** one verdict per law in plain words, and the packet for any law you want to read yourself. Then you merge. On an internal service, a refactor drifts 54 pins, and the reviewer who reads them before any accept finds 4 real defects.

### Change your mind

**You say:** "Laws are not made to be indestructible, they change. A customer who asks for store credit gets store credit."

**Your agent** strikes the old law in place, abstracts your decision into its successor, runs `silcrow fix`, then `silcrow accept` on the struck id, as [Retiring a law](#retiring-a-law) shows.

**You see** in `silcrow diff` the old law as retired, with its struck text and the code that left with it, then the successor as new, with each place that carries it. The struck text stays in the note as the product's record. Substantial 0.4.0 strikes 22 laws and adds 47 this way.

### Review and merge a pull request

**You say:** "go pr". Later, you merge.

**Your agent** runs `silcrow check --all --base main`, the check CI runs, then opens the pull request.

**You see** the `silcrow diff --md` packet in the job summary, under one line per changed law, as [CI](#ci) shows. Only a broken graph fails CI, so the merge is the approval. On an internal storage service, the agent sums up a packet as "71 points to approve: 4 struck laws and their successors, 45 pins re-accepted, 17 gone with the struck laws, 3 moved, 2 new", and the owner approves it in one sentence.

### Overnight, laws first

**You say:** "I want to see all the laws before I go to sleep. Then I can trust you on the implementation."

**Your agent** follows `silcrow agent spec`: it writes the feature as drafts, `**§? +name ...**`, beside their sources, runs `silcrow fix` and `silcrow check`, which lists them under `Not implemented, not pinned`, shows you `silcrow list`, and stops before code. You answer in plain words. Once you are satisfied, a fresh agent checks the drafts against the active laws and against each other. Agents build overnight, `fix` drops each `?` once its marker exists, and fresh reviewers read the packet.

**You see** a branch, the verdicts and the packet in the morning. In a monorepo of services, an owner decides 148 drafts by voice in about 45 minutes.

### In practice

- Substantial's first adoption pass writes 97 surface laws. The owner's answer, "that is noise, not decisions, the essence is missing", becomes `silcrow agent adopt`.
- Substantial's one law set over three language hosts exposes silent data corruption: a `Date` stored as a string in TypeScript, `{1: x}` turned into `{"1": x}` in Python, NaN written as `null` in Rust. The one question left for the owner takes one line: "It must be symmetric everywhere, even if that is an API change."
- Shown bare pin digests, an owner answers: "Give me a recap and a diff." The law's text and `silcrow diff` are that recap.

## How it works

From what you discuss, the agent extracts each business decision and abstracts it into a law, with its clauses, in a markdown note under `docs/decisions/`, and marks the code that carries each one. Silcrow pins every marker to the code it reads and to the text of its law. When either side moves, `silcrow check` fails until someone reads the code against its law.

### Example

While you build refunds with the agent, you mention: "Big refunds can't go out on one person's say-so. Above 500 someone else signs off, and not whoever asked for it. And the money goes back the way it came." The agent abstracts that into two laws, writes the note and marks the code. After `silcrow fix`, step 2 of [the loop](#the-loop), `docs/decisions/refunds.md` reads:

> # Refunds
>
> Refunds send money out of the company, so a large one needs a second pair of eyes, and the money goes back the way it came in.
>
> **§ <a id="c09206qct">c09206qct</a> A refund over 500 is paid only after a second person approves it.**
>
> - (a) The person who requested the refund cannot be its approver.
>
> **§ <a id="hsqwqt1vn">hsqwqt1vn</a> A refund goes back to the payment method the customer paid with.**

and `src/refunds.ts` reads:

```ts
const LIMIT = 500;

export function canPay(refund: Refund): boolean {
  // § c09206qct@gjq4h
  if (refund.amount <= LIMIT) {
    return true;
  }
  // § c09206qct.a@w5y2q
  const approvers = refund.approvals.filter((who) => !samePerson(who, refund.requestedBy));
  // § end c09206qct.a
  return approvers.length >= 1;
}

function samePerson(a: string, b: string): boolean {
  return a === b;
}

export function refundTarget(order: { paidWith: string }): string {
  // § hsqwqt1vn@vzab8
  return order.paidWith;
}
```

- A **law** is one rule: a bold sentence opened by `§` and an id, a hash of the sentence. A law the public documentation promises opens `§!` and owes a marker in that documentation too. A **clause** is a lettered item under it, or a table row whose first cell is `(a)`, addressed as `c09206qct.a`.
- A **marker** is a `§` comment on its own line in the code that carries a law or a clause, wrapped in `//`, `#`, `--` or a one-line `/* */`, and `<!-- § c09206qct.a -->` in documentation.
- Its **span** is the code it covers: the whole construct that holds it, here the function `canPay`, or the lines down to its `§ end`. A clause span is cut out of the law span around it. A **`§ one`** marker spans only the statement or member right below it, and may list several addresses, `// § one c09206qct.a, 4mzp1x8kd`.
- Its **pin** is the digest after `@`. It hashes the span, the code before it in its function, the project functions the span calls by name, the constants they name, the imports of those names, and the text of the law and of its clause. `fix` and `accept` write it, never a person.

What fails which pin in these two files:

- `LIMIT = 1000` fails `c09206qct` and `c09206qct.a`. Both read the constant, the clause through the `if` before its span.
- An edit of the filter, or of the body of `samePerson`, which the clause span calls, fails `c09206qct.a` alone.
- `>= 2` on the last line of `canPay` fails `c09206qct` alone.
- An edit of the text of clause (a) fails `c09206qct.a`. An edit of the law's sentence fails both pins and no longer matches the id: for a change of form, `silcrow accept c09206qct` remints the id and rewrites every pointer to it.
- An edit of `refundTarget` fails `hsqwqt1vn` alone.
- Reformatting, a comment, renaming `who`, or renaming `samePerson` with its call, or moving it within the file fails nothing.

### The loop

1. **You discuss and decide**, as above, and the agent abstracts each decision into a law.
2. **The agent writes the note and marks the code.** It never picks an id: it writes a provisional name, `**§ +second-approval A refund over 500 ...**`, a `(+)` in place of each letter, and markers that name them, `// § +second-approval.a`. Then:

   ```console
   $ silcrow fix
     MINT +second-approval -> c09206qct
     MINT +target -> hsqwqt1vn
     LETTER c09206qct.a
     REWRITE docs/decisions/refunds.md
     REWRITE src/refunds.ts
     PIN src/refunds.ts

   ✓ Fixed. Run `silcrow check`.
   ```

   The files now read as in the example, and the `pre-commit` hook runs `fix` and `check` on every commit. A rule decided before its code is a draft, `**§? ...**` or `- (+)? ...`: it owes no marker, and `check` lists it apart, as neither an error nor a warning:

   ```console
   $ silcrow check
   Not implemented, not pinned:
     docs/decisions/refunds.md:11: (not committed) § q5gw44g66 A refund may cover part of an order, line by line.

   ✓ Graph is closed. 3 reference(s) resolved, 0 error(s), 0 warning(s), 1 draft(s).
   ```

   A project that keeps its default branch free of drafts writes `drafts="error"` in its block: the check CI runs before the merge, or `check --base`, then fails on each draft the tree holds, named with its text and its age, while a `check` with no comparison point and the hooks still list them apart.

3. **Weeks later, a change.** "The requester can still approve their own refund when the email case differs." The agent makes `samePerson` compare lowercase. The clause span calls it, so:

   ```console
   $ silcrow check
     ERR src/refunds.ts:8: § c09206qct.a changed since its pin @w5y2q: the followed callee `samePerson` in src/refunds.ts reads otherwise since the last commit that held this pin. Read it against its law or clause with `silcrow diff --law c09206qct.a`, then accept it with the other drifts you read, in one `silcrow accept <address>...`.

   Read each drift with `silcrow diff --law <address>`, then accept them in one call: `silcrow accept c09206qct.a`.

   ✗ Graph is broken. 3 reference(s) resolved, 1 error(s), 0 warning(s).
   ```

4. **The agent reads the span against clause (a).** The clause still holds, so it accepts the new code:

   ```console
   $ silcrow accept c09206qct.a
     REPIN src/refunds.ts § c09206qct.a
   ✓ Re-pinned § c09206qct.a.
   ```

   Had the clause no longer held, it would fix the code, or ask you and, on your decision, strike the law and write a successor.
5. **The reviewer runs `silcrow diff`.** It shows the law, the clause, its span and the callee that changed, here through delta:

   ![silcrow diff in a terminal, side by side: law c09206qct and its clause (a) as one hunk of the decision note, the span of the clause, and the patch of the followed callee samePerson, which now compares lowercase](docs/assets/diff.png)

   The reviewer can be another agent, as [Review by another agent](#review-by-another-agent) shows. Merging ratifies it.
6. **CI runs `silcrow check --all` on the pull request.** It compares against the branch the pull request targets, prints the packet, names each change for the person who merges, and passes, since the merge is the approval:

   ```console
   $ silcrow check --all
   # Silcrow: 1 change(s) named for the person who merges

   - [.] § c09206qct: 1

   # Silcrow review against 53fb6ddb29d769ca21e68d4285480c0064f04228
   ...
   Changed since the comparison point, named for the person who merges, as the packet above shows:
     [.] § c09206qct, 1 change(s):
       [.] src/refunds.ts:8: § c09206qct.a carries @1e8cb, and 53fb6ddb2 pinned it here as @w5y2q: it was re-pinned.

   ✓ Graph is closed. 3 reference(s) resolved, 0 error(s), 0 warning(s), 1 change(s) named.
   ```

## What it installs

The [changelog](CHANGELOG.md) lists the changes in each release and the upgrade steps from the previous version.

Prebuilt binaries for macOS (x86_64, aarch64) and Linux (x86_64, aarch64, gnu and musl) are attached to each [GitHub release](https://github.com/zifeo/silcrow/releases), with a `.sha256` beside each archive. The installer picks yours, fails unless the checksum matches, and moves `silcrow` to `/usr/local/bin`, with `sudo` if that folder is not writable:

```sh
curl -fsSL https://raw.githubusercontent.com/zifeo/silcrow/main/installer.sh | bash
```

`VERSION=0.5.3` pins a release, `OUT_DIR=~/.local/bin` changes the folder, `PLATFORM=x86_64-unknown-linux-musl` overrides detection, each on the `bash` side of the pipe. From crates.io: `cargo install silcrow --locked`.

Then, at the root of a git repository:

```console
$ silcrow install
  WRITE /home/dev/shop/AGENTS.md
  WRITE /home/dev/shop/.git/hooks/pre-commit
  WRITE /home/dev/shop/.git/hooks/post-merge
  WRITE /home/dev/shop/.git/hooks/post-rewrite
  WRITE /home/dev/shop/.git/hooks/pre-merge-commit
  WRITE /home/dev/shop/.git/hooks/pre-push
```

That is the whole setup: one block in `AGENTS.md` and five git hooks. `install` names only the files it writes, so a second run prints nothing. CI is the one line you add yourself, as [CI](#ci) shows.

Your agent reads `AGENTS.md` at the start of a session, and the block tells it: "Before any change, run `silcrow agent` and follow its output." That line is the whole activation. The protocol comes from the binary, so it never goes stale, and Silcrow writes no skill file.

This is the block, in full. The rest of `AGENTS.md` is yours, and `install` leaves it as it is:

```html
<silcrow scheme="26 md=25 rust=27 js=27 python=27 html=25 css=25 hcl=25 helm=28 cedar=25 dockerfile=25 prisma=25 jsonc=25 fallback=25">
This repo follows [Silcrow](https://github.com/zifeo/silcrow).
Decisions: the notes the `notes` list matches, `docs/decisions/**/*.md` by default. Before any change, run `silcrow agent` and follow its output.
Engineering principles:
- Locality: keep behavior, data, and decisions close to where they are used, and fix a shared defect once at its source.
- Explicitness: make inputs, outputs, dependencies, and failure modes visible.
- Economy: use the smallest mechanism that completely solves the problem, reusing existing code before adding any, and finish every caller, test, and fixture it touches.
- Stability: preserve observable behavior, including error handling and validation, across refactors unless a law changes it.
- Decisions: state each law as a business decision, in plain and abstract words a person can reason about and steer behavior with, never as a restatement of the code, and leave out any value or detail with no reason behind it.
- Verifiability: prefer deterministic behavior that can be checked directly, leave a test for new non-trivial logic, and name what was skipped or left unchecked.
- Order: make it work, then make it right, then make it fast only when a measured need or a law demands it.
</silcrow>
```

The principles are guidance for the agent, never parsed or cited. The opening tag holds ten attributes. Nine are the whole configuration of a project, each read as its default when the tag omits it: write one in the tag to set it. The tenth, `scheme`, is no setting: it records the [hashing scheme](#faq) the pins were written in. An unknown attribute, or a value `check` cannot read, fails `check` and `install`. No other file or flag sets a project's policy.

| Attribute | Default | What it decides |
| --- | --- | --- |
| `notes` | `docs/decisions/**/*.md` | Which Markdown files are decision notes, as gitignore-style patterns from the project root, `!` to exclude. |
| `default-branch` | `main` | The branch changes land on, which `diff` compares against, and whose history keeps the ids and letters a law once held. |
| `code` | `**/*` | The files whose markers pay the code duty: every active clause, or law with none, owes a marker in one. |
| `docs` | `""`, empty | The public documentation: every `§!` law owes a marker in one of its files. |
| `tests` | `conventions` | The test code, by default each language's convention (`tests/`, `*_test.go`, `test_*.py`, `*.test.*`, `src/test/` and so on). |
| `test-markers` | `error` | Whether a marker in test code fails `check` (`error`), warns (`warn`) or counts (`allow`), with `<glob>:<value>` rules after it. |
| `note-words` | `error:3000` | The words a note holds at most before `check` fails it, or warns under `warn:`, and asks to split it. |
| `drafts` | `allow` | Whether the check CI runs before the merge, with `--base` or a merge target, admits a draft (`allow`) or fails on each draft the tree holds (`error`). |
| `sealed` | `""`, empty | Records no verb reads or rewrites, such as the pages of finished runs, as gitignore-style patterns from the project root. |
| `scheme` | none, required | The hashing scheme of the pins, written by `install` in a project with no pin yet and by `silcrow fix --remint`. |

## Commands

| Command | What it does |
| --- | --- |
| `silcrow agent [topic]` | Prints the protocol for the agent: the index, or one topic such as `code`, `author`, `review`, `adopt`. |
| `silcrow list` | The active laws, or with `--path <file>:<line>` the laws whose pins read that line. |
| `silcrow fix` | Mints ids, rewrites pointers, pins bare markers, and re-pins a span when only the spans nested in it moved. |
| `silcrow check` | Validates the graph. Never writes. |
| `silcrow accept <address>...` | Re-pins, remints a reworded law, or removes the markers of a struck one. |
| `silcrow diff` | The review, law by law, then what no law governs. |
| `silcrow log <id>` | A law's genealogy from git. |
| `silcrow stats` | The size of the law set and of what its pins read, or with `--history` how its pins moved. |
| `silcrow squash` | Erases what a branch struck before the default branch ever held it. |
| `silcrow compress` | Shortens a note by removing published strikes, a person's explicit act. |
| `silcrow install`, `eject`, `upgrade` | Set up, remove, update. |

`silcrow -C <dir> <verb>` runs a verb as if started in `<dir>`, and `<dir>` written `:/<path>` names a directory from the root of the git repository. A command Silcrow prints for a project other than the one the run stands in runs as printed from any directory: one that takes an address of that project names it as `<path>:<address>`, and one that takes none, or an address of a third project, reaches that project with `-C :/<path>`, or with its absolute path outside git. `list`, `stats`, `diff` and `check` print JSON under `--json`.

## Review with `diff`

`silcrow diff` compares your work with the point where it left the default branch, or with the revisions you pass: `<rev>`, `<a> <b>`, `<a>..<b>` or `<a>...<b>`. The rule is the unit, not the file: one entry per law the change touched, riskiest first, each with its text and every place that moved for it, in any file or language, then the changes no law governs.

Here the branch of the loop also struck `hsqwqt1vn` and declared a successor that allows store credit, and added a currency suffix to a formatter no law governs. `silcrow diff --md` prints:

````markdown
# Silcrow review against 53fb6ddb29d769ca21e68d4285480c0064f04228

3 laws: 1 retired, 1 pin updated, 1 new. 1 file changed under no law.

Each section is one law. Read its text, then each place under it: the spans, the code before them, the followed callees and the doc sections that changed. Judge whether they still do what the text says. Then judge whether a change under no law carries a rule that lacks a law or a marker.

## § hsqwqt1vn: retired

Decision note `docs/decisions/refunds.md`.

Check: does nothing still rely on hsqwqt1vn, and does its successor, if any, carry what still holds?

~~A refund goes back to the payment method the customer paid with.~~

<details>
<summary>Patch of hsqwqt1vn</summary>

```diff
diff --git a/docs/decisions/refunds.md b/docs/decisions/refunds.md
--- a/docs/decisions/refunds.md
+++ b/docs/decisions/refunds.md
@@ -1,1 +0,0 @@ text of hsqwqt1vn
-A refund goes back to the payment method the customer paid with.
```

</details>

* `src/refunds.ts:19`: span of hsqwqt1vn, removed.

```diff
diff --git a/src/refunds.ts b/src/refunds.ts
--- a/src/refunds.ts
+++ b/src/refunds.ts
@@ -18,3 +17,0 @@ span of hsqwqt1vn, removed
-export function refundTarget(order: { paidWith: string }): string {
-  return order.paidWith;
-}
```

## § c09206qct: pin updated

Decision note `docs/decisions/refunds.md`.

Check: does the code below still do what c09206qct.a says?

> A refund over 500 is paid only after a second person approves it.

### c09206qct.a: pin updated

> The person who requested the refund cannot be its approver.

* `src/refunds.ts:8`: span of c09206qct.a, pin updated (@w5y2q → @1e8cb). A callee changed: its patch is below.
* Used after its span: `src/refunds.ts:11` `return approvers.length >= 1;`.

```diff
diff --git a/src/refunds.ts b/src/refunds.ts
--- a/src/refunds.ts
+++ b/src/refunds.ts
@@ -9,1 +9,1 @@ span of c09206qct.a, pin updated
   const approvers = refund.approvals.filter((who) => !samePerson(who, refund.requestedBy));
@@ -14,3 +14,3 @@ followed callee samePerson
 function samePerson(a: string, b: string): boolean {
-  return a === b;
+  return a.toLowerCase() === b.toLowerCase();
 }
```

## § ngd1hef99: new

Decision note `docs/decisions/refunds.md`.

Check: does the code below do what ngd1hef99 says, and does every place that carries it hold a marker?

**A refund goes back to the payment method the customer paid with, or to store credit when the customer asks for it.**

<details>
<summary>Patch of ngd1hef99</summary>

```diff
diff --git a/docs/decisions/refunds.md b/docs/decisions/refunds.md
--- a/docs/decisions/refunds.md
+++ b/docs/decisions/refunds.md
@@ -0,0 +1,1 @@ text of ngd1hef99
+A refund goes back to the payment method the customer paid with, or to store credit when the customer asks for it.
```

</details>

* `src/refunds.ts:19`: span of ngd1hef99, added.

```diff
diff --git a/src/refunds.ts b/src/refunds.ts
--- a/src/refunds.ts
+++ b/src/refunds.ts
@@ -17,0 +18,6 @@ span of ngd1hef99, added
+export function refundTarget(order: { paidWith: string; wantsCredit: boolean }): string {
+  if (order.wantsCredit) {
+    return "store-credit";
+  }
+  return order.paidWith;
+}
```

## Changes under no law

No marker covers these lines and no pin reads them. Check: does any of them carry a rule that lacks a law or a marker?

* `src/format.ts`: +1 -1

```diff
diff --git a/src/format.ts b/src/format.ts
--- a/src/format.ts
+++ b/src/format.ts
@@ -2,1 +2,1 @@
-  return (cents / 100).toFixed(2);
+  return (cents / 100).toFixed(2) + " EUR";
```
````

- **retired**: the law was struck in its note, and its marker went with it.
- **pin updated** marks a re-pin. **pin moved** and **pin removed** flag a change in coverage. Check whether the code still keeps the promise. The JSON status remains `accepted` for all three.
- **newly followed, unchanged** marks a function the pin now reads. Expand it to read the existing code. A new, edited or ambiguous declaration gets the full patch.
- **new**: the successor and each place that now carries it.
- A reworded law reads as **reminted from `<old>` to `<new>`**, its text as ~~old~~ **new**. A law deleted without a strike is listed first, with its last text and code, so nothing disappears unseen.
- **Changes under no law** lists each changed line no marker covers and no pin reads, here the formatter.

Without `--md`, only the patches remain: per law its text as one hunk of its note, then its code, on a TTY through delta side by side when delta is installed. `--law <address>` keeps one law or clause, and `--all` reads every project of a monorepo as one review.

## Review by another agent

One agent makes the change and fresh agents review it before a person merges. The author starts that review itself once `check` passes. The reviewer needs no context of the first session: the packet holds each rule beside what moved for it, and the `Check:` line of each entry is the question to answer. `silcrow agent review` gives the protocol:

1. Run `silcrow diff --md` from where the change started.
2. Spawn one fresh finder per law, given its entry and the repository, never the author's summary, and one more for the changes under no law. For every law or clause whose text is new or changed, the finder also asks whether it contradicts an active law of its note, and whether it rests on a decision a person made, quoted from the request. Only the person answers either: a rewording that keeps what the text permits is no answer.
3. Spawn one fresh verifier per finding, given the law and the cited code, never the finder's reasoning. Only a confirmed finding is kept.
4. Report each law as holds, or does not hold with its confirmed findings ranked blocking, important or minor.
5. After a fix, review again only what it touched. Stop when a round confirms nothing new, or after three rounds, and hand what is open to a person.

The reviewer never runs `accept` or `fix` on the change under review: a re-pin approves it. On the packet above, a verdict reads like this:

> - `hsqwqt1vn`, retired: holds. No place still returns `paidWith` alone, and `ngd1hef99` carries the rule.
> - `c09206qct.a`, pin updated: holds. `samePerson` now compares lowercase, so the requester still cannot approve, whatever the case.
> - `ngd1hef99`, new: holds in `src/refunds.ts:19`, and rests on your words: "A customer who asks for store credit gets store credit."
> - Under no law, important: `src/format.ts:2` fixes the currency of every amount to EUR. That is a rule without a law. Is it a decision to keep, which then gets a law, or one to drop?

## Adopt an existing project

A project with code, docs and tests already made its decisions. `silcrow agent adopt` gives the agent the method:

- Writers draft the laws, one note each, in parallel. A verifier of a stronger model, or at least a fresh context, gets the code and the docs but never the writers' conclusions, and tries to refute each law. A gap finder names each promise no law covers.
- It reads the promises and the docs first, then the tests, then the code: code says what happens, docs and tests say what is promised.
- A law needs a reason a source independent of the adoption states, and says what the product does or supports. It follows the form `silcrow agent author` gives: present tense, active voice, plain words.
- A gap between code and docs is settled by rule, a documented promise winning over the code. Only a question no rule settles comes to you, in one batch with its evidence.
- It is done when `fix --all` then `check --all` pass with 0 errors, no draft and no ambiguity is left undecided, and a fresh verifier finds no false law and no wrong carrier, or at a cap on rounds.

## Retiring a law

Once you decide a law no longer holds, the agent strikes it in place, `**§ <a id="hsqwqt1vn">hsqwqt1vn</a> ~~A refund goes back to the payment method the customer paid with.~~**`, then runs `silcrow accept` on it. It deletes the markers of the law and re-pins the code around them:

```console
$ silcrow accept hsqwqt1vn
  [.] UNMARK src/refunds.ts:19 § hsqwqt1vn
✓ Removed the markers of § hsqwqt1vn. Its struck text stays in its note as the record of the retirement.
```

Once merged, every branch reads the law as retired. The struck law stays in its note, like a repealed article in a code: the notes tell how the product changed, not only what binds today. On a branch, `silcrow squash`, run by a person, erases what was born and struck before the default branch ever held it.

## Languages

Tested grammars, parsed with Tree-sitter, Helm templates included under YAML:

| Language | Extensions |
| --- | --- |
| Rust | `.rs` |
| Python | `.py` |
| JavaScript, JSX | `.js`, `.jsx`, `.mjs`, `.cjs` |
| TypeScript | `.ts`, `.mts`, `.cts` |
| TSX | `.tsx` |
| HTML | `.html`, `.htm` |
| CSS | `.css` |
| HCL | `.hcl`, `.tf`, `.tfvars` |
| Bash | `.sh`, `.bash` |
| YAML | `.yaml`, `.yml` |
| Cedar | `.cedar` |
| Dockerfile | `.dockerfile`, `.containerfile` |
| Prisma | `.prisma` |
| JSONC | `.jsonc` |
| TOML | `.toml` |
| INI, systemd units | `.service`, `.mount`, `.socket`, `.timer`, `.path`, `.target` |
| KCL | `.k` |
| Lua | `.lua` |
| Protobuf | `.proto` |
| WIT | `.wit` |
| SQL | `.sql` |
| Markdown | `.md`, `.markdown`, `.mdx` |

Some give a marker a construct of its own: a JSX child, a Rust macro entry, a Cedar policy, a Dockerfile instruction, a TOML table or pair, a YAML entry or sequence item, a SQL statement. In Protobuf and WIT the file is a construct, so a marker at its top spans the file, and one above a message, an interface or a world spans that item.

A `.lua` file that holds Luau, such as `local x: string`, reads as a `.luau` one does. Luau and every other language, Go, Java, Kotlin, C, C++ and Ruby included, get a fallback pin over the text from the marker to the end of the file, or to its `§ end`, so any edit in that stretch drifts it. `fix` and `check` warn once per such file and link an issue to request the grammar:

```text
WRN svc/pay.go: `Go` has no tested grammar, so its pins use a fallback heuristic. Each span runs to the end of the file, or to its `§ end` line, so a pin is coarse and will drift often. Tested languages: rust (.rs), python (.py), javascript (.js, .jsx, .mjs, .cjs), typescript (.ts, .mts, .cts), tsx (.tsx), html (.html, .htm), css (.css), hcl (.hcl, .tf, .tfvars), bash (.sh, .bash), yaml (.yaml, .yml), cedar (.cedar), dockerfile (.dockerfile, .containerfile), prisma (.prisma), jsonc (.jsonc), toml (.toml), ini (.service, .mount, .socket, .timer, .path, .target), kcl (.k), lua (.lua), protobuf (.proto), wit (.wit), sql (.sql), markdown (.md, .markdown, .mdx). Search existing requests: https://github.com/zifeo/silcrow/issues?q=is%3Aissue+Add+tested+grammar%3A+Go  Request support: https://github.com/zifeo/silcrow/issues/new?title=Add+tested+grammar%3A+Go
```

Avoid the fallback for code that carries laws. To request the grammar of another language, check the [existing requests](https://github.com/zifeo/silcrow/issues?q=is%3Aissue+Add+tested+grammar) and [open an issue](https://github.com/zifeo/silcrow/issues/new?title=Add+tested+grammar%3A+) if yours is missing.

## What a pin reads

A pin reads whole syntactic units around its span, as the [Example](#example) shows. Silcrow never models what a language means by a name, and narrows one only by its text. The rules are [docs/decisions/contract.md](docs/decisions/contract.md), and what is not read is [docs/decisions/limits.md](docs/decisions/limits.md).

Formatting, whitespace, comments, the rename of a local, and the rename of a followed function with all its calls move no pin, nor do rustfmt, ruff format and deno fmt, but for the few rewrites the limits list. Reading whole units costs noise rather than missed reads: an edit near the top of a long function drifts every marker below it, and moving code across files drifts the callers whose imports it rewrites.

A pin follows the project functions its span calls by name, and what those call in turn, but only into its cone: the directory of the caller's file and below. A call through a value, `x.f()`, is not followed. A function whose own marker covers its body is a boundary, which callers do not follow. Four marks, each a comment on the line before a function or a call, change what is followed:

| Mark | Where | Effect |
| --- | --- | --- |
| `// silcrow:technical` | before a function | No caller follows it. For logging, formatting and other plumbing. |
| `// silcrow:functional` | before a function | Every caller follows it, even a boundary or outside the cone. |
| `// silcrow:skip` | before a call | That call is not followed. |
| `// silcrow:follow` | before a call | That call is followed, even into a boundary, outside the cone, or on a value. |

When pins drift too often, keep one law to one function, mark shared plumbing `silcrow:technical`, and mark the clause the code implements rather than the whole law. `silcrow stats` shows what each pin reads, and `silcrow agent code` gives the agent the same guidance.

Beyond the pins, `check` and `diff` catch an edit of a law's text, a law or clause deleted without a strike, a marker a law owes and lacks, a pointer to an id that does not exist, and a clean git merge where one side changed a law and the other its marker. What stays with the reviewer: whether the code does what the law says, code that carries a rule but has no marker, and a commit no hook ran on.

## Check and accept

A project adopted over months may keep errors on its default branch. A local `check` prints the findings of your change first, then those already there at the fork point with the default branch, with the same exit status. `--path <file>`, repeatable, keeps the findings in that file and each drifted pin that reads it.

Accept only the drift your change caused, after reading it with `silcrow diff --law <address>`. `silcrow accept <a> <b> ...` takes several addresses in one write, acts in the project each address names, and writes nothing when one fails. `silcrow accept --drifted --path <file>` takes the drifted pins that read those files, and `silcrow accept --drifted` every drifted pin of the project, for when every drift is yours to approve. The check in CI still names each re-pin.

`silcrow check --json` prints the findings as one JSON object, with the same exit status. Fields may be added, and none is renamed or removed:

- `closed` is `true` exactly when the exit status is 0, and `filter` names the filter flags, or is `null`.
- `counts` holds `resolved`, `errors`, `warnings`, `drafts` and `named`.
- `findings` lists each finding with `kind`, `error`, `warning`, `draft` or `named`, a draft that `drafts="error"` refuses in a comparing check being an `error`, then `project`, `path`, `line` and `address`, each `null` when it names none, `cause`, what moved under a drifted pin or `null`, `text`, the line the text report prints, and `own`, `true` for a finding of your change, `false` for one already at the fork point, `null` when no fork point can be read.

A comparing check prints its packet on stderr, so stdout holds the object alone.

## Log and history

```console
$ silcrow log c09206qct --verbose
[c09206qct] A refund over 500 is paid only after a second person approves it.
  declared  2026-12-05  (3 hours ago)
  markers  code 2  doc 0  remint 0  accept 0  re-pin 1
  re-pin  2d5cf3f  Dev, 5 Dec 2026  c09206qct.a
[c09206qct] declare, Dev, 5 Dec 2026
  + A refund over 500 is paid only after a second person approves it.
```

The genealogy comes from `git log -S`, with no store beside the tree. It follows a law across rewordings and counts every re-pin.

`silcrow stats --history` measures whether the laws pay for themselves, from git alone: per law and clause, the re-pins by cause (`span`, `callee`, `text`, `remint` and others), the re-pins whose commit also wrote a test marker of the same address, and those with neither a change to their own span nor a test, the closest history comes to an accept by reflex. Per ISO week it counts commits, re-pins, laws declared and struck, and markers added.

## Eject

`silcrow eject` removes the markers, the follow marks, the `§` and ids in the notes, the `AGENTS.md` block, and the hooks. Each active law stays as a bold sentence with its clauses lettered in order, struck laws and clauses go, and a cite that only named an id goes with its parentheses, so the notes remain the record of why the code is the way it is, with nothing that points nowhere. Git history, which keeps what was struck, is never touched. Preview it first:

```console
$ silcrow eject --dry-run
  would EJECT docs/decisions/refunds.md
  would EJECT src/refunds.ts
  would DELETE .git/hooks/post-merge
  would DELETE .git/hooks/post-rewrite
  would DELETE .git/hooks/pre-commit
  would DELETE .git/hooks/pre-merge-commit
  would DELETE .git/hooks/pre-push
  would DELETE AGENTS.md
...
```

The diff of each file follows the list. Here `AGENTS.md` held only the block, so it goes.

## Hooks

| Hook | What it does |
| --- | --- |
| `pre-commit` | Runs `fix` on the staged files, restages them, then `check` on the index. On a branch no remote shares, it only warns. |
| `pre-merge-commit` | Runs `check` on a merge before git commits it, and refuses a failing merge into a shared branch. |
| `pre-push` | Runs `check` on each shared branch a push updates, and refuses the push when one fails. A new branch goes through, for review. |
| `post-merge` | Runs `check` after a pull or merge, and fails on a law changed by one side and its marker by the other. |
| `post-rewrite` | Runs `check` after a rebase or `commit --amend`. |

In a monorepo, `pre-push` checks every project. The other hooks check the projects the change touches, and those that cite a project whose Markdown it changed, so a commit outside every project costs a tenth of a second. Set `SILCROW_TIMINGS=1` to see where a slow run spends its time.

Each hook is a three-line script that runs `exec silcrow hook <event>`. Silcrow never overwrites a hook it did not write: where hk, husky, lefthook, pre-commit or `core.hooksPath` runs your hooks, `install` writes none and names the line `silcrow hook <event> "$@"` to add for each event. Run Silcrow after your formatters and the linters that fix in place, so it checks the code they leave.

While a merge conflict is unresolved, the verbs fail before reading the graph and name each conflicted file. Two branches that each re-pinned one marker conflict on its line alone: `silcrow fix` writes each such marker bare and names its address to read and accept. Never resolve such a conflict by taking one side's `@digest`.

Hooks are local to a clone, so run `silcrow check --all` in CI either way.

<details>
<summary>Monorepos</summary>

Every directory whose `AGENTS.md` carries the block is a project, with its own notes and policy, and its tree stops at the next project. Write the block in the folder's `AGENTS.md`, then run `silcrow install` there. The hooks are written once, at the git root.

A marker for a law of another project names its path from the git root, `# § libs/money:k924mpp7r@x101z`, and is pinned against that project's text. A project that must implement another's law adopts it with a paragraph that is only the bold head, `**§ libs/money:k924mpp7r**`. Every verb acts on the nearest project, `--all` on every project, and `accept <address>` on the project the address names. When `fix --all` fails in one project, it writes nothing for any beyond the merge conflicts it resolves first, and names each project that failed. `silcrow agent monorepo` gives your agent this guide.

</details>

## CI

```yaml
check:
  runs-on: ubuntu-24.04
  steps:
    - uses: actions/checkout@v6
      with:
        fetch-depth: 0
    - run: curl -fsSL https://raw.githubusercontent.com/zifeo/silcrow/main/installer.sh | VERSION=0.5.3 OUT_DIR="$RUNNER_TEMP" bash
    - run: $RUNNER_TEMP/silcrow check --all
```

`uses: zifeo/silcrow@v0.5.3` with `version: 0.5.3` installs the same binary and puts it on `PATH`, and the image `ghcr.io/zifeo/silcrow:0.5.3` holds it for a container job.

With `CI` set, `check` compares against the merge-base of `HEAD` and the merge target the forge names (GitHub, GitLab, Bitbucket, Azure Pipelines, Jenkins, Buildkite, Woodpecker), or `--base <ref>`. It prints the `diff --md` packet, appends it to the GitHub job summary where the person who merges reads it, and names each change under it. Those pass: only what breaks the graph fails, so a legitimate `accept` never turns CI red. Under `drafts="error"`, each draft the tree holds fails it too. The check reads the history of the target for the ids a removed law held, so a shallow clone fails: hence `fetch-depth: 0`.

GitLab has no job summary, so `--review-out <file>` writes the packet to a file, empty when there is nothing to review, for the merge request to link as an artifact:

```yaml
silcrow:
  image: alpine:3
  rules:
    - if: $CI_PIPELINE_SOURCE == "merge_request_event"
  variables:
    GIT_DEPTH: 0
  script:
    - apk add --no-cache bash curl git
    - curl -fsSL https://raw.githubusercontent.com/zifeo/silcrow/main/installer.sh | VERSION=0.5.3 OUT_DIR=/usr/local/bin bash
    - silcrow check --all --review-out silcrow-review.md
  artifacts:
    paths: [silcrow-review.md]
    expose_as: "Silcrow review"
    when: always
```

## FAQ

**Why are ids hashes and not readable names?**
The id is a hash of the sentence, nine characters. Two branches that write the same sentence get the same id with no counter to coordinate, and moving a note breaks nothing. People read the sentence, which `list`, `diff` and `log` print next to it. A published id stays as an alias after a rewording, so old links resolve.

**Can the agent re-pin until `check` passes?**
It can run `accept`. For a re-pin, `diff` reports **pin updated**, `log` counts it, and the check in CI names it for the person who merges. The reviewer still judges whether the promise holds. Deleting a digest is no way around it: `fix` leaves a marker bare when its span changed since its last pin. A digest is 25 bits, so it guards against accidental drift, not against a deliberate search for a matching span.

**Do I write the notes?**
No. The agent extracts the decisions from what you discuss and writes the notes, and you correct them in plain words. You read the laws in `diff`, and `silcrow list` prints every active one.

**How do upgrades work?**
`silcrow upgrade` downloads the latest release for your platform, fails unless its `.sha256` matches, and replaces the binary after a confirm that `--yes` skips. At a terminal, a command checks for a newer release at most once a day and prints one line on stderr:

```text
silcrow: release 0.4.0 is out, this is 0.2.3. Run `silcrow upgrade` to install it.
```

`silcrow --version` names the hashing scheme beside the version, `26 md=25 rust=27 js=27 python=27 html=25 css=25 hcl=25 helm=28 cedar=25 dockerfile=25 prisma=25 jsonc=25 fallback=25`, versioned per part: `core`, `md` and one per language. When a release hashes a part differently from the scheme a block records, the pins that read it drift, and `check` prints the steps: `silcrow fix --remint`, with `--all` in a monorepo, commit that alone, then read and accept each drift left. A block that a newer release wrote gets `silcrow upgrade` from `check` instead, and `fix --remint` refuses it, so an older binary never moves a project back. A project an older release set up runs `silcrow install` first, which rewrites the block and the hooks and deletes the `commit-msg` hook an older release wrote.

**Does it slow commits?**
Little. A run caches what it derived from each file in the git directory and parses only the files whose text changed. On a repository of 1,200 files a `check` with nothing changed takes about half a second, and the `pre-commit` hook about a second and a half. The cache never changes what a run prints.

**Does it send anything over the network?**
Only the daily release check at a terminal, and `silcrow upgrade`. Comparisons are local git.

## License

[MPL-2.0](LICENSE). The KCL grammar vendored under `vendor/tree-sitter-kcl` is [Apache-2.0](vendor/tree-sitter-kcl/LICENSE), and the WIT grammar vendored under `vendor/tree-sitter-wit` is [Apache-2.0 with the LLVM exception](vendor/tree-sitter-wit/LICENSE).
