# Authoring

A decision note is the note a reader was already going to open: the problem, the forces that pull against each other, the options that lost, and the laws born from them. A lettered line is a promise, not a paragraph. Reasons sit in prose and letters bind, because a reason dressed as a letter looks binding and makes the next writer amend it instead of the law. Most of what this note asks cannot be decided by a lint, so it is guidance in the skill text, and only what a tool decides is a law here.

## Guidance

How to write a law well cannot be decided by a lint: what earns a letter, why reasons stay prose, that a carrying sentence binds read alone and one law carries one decision, that one `##` section may hold several laws, and that the writer reads `silcrow list` before handing a note on. A rule of that kind, kept as a law, is either a dead letter or an unchecked claim. So it is not a law. It is prose in the skill text, printed by `silcrow agent author`, and it becomes a law, with its code marker, only when a lint can refuse its violation. The one part a tool decides, that a letter no implementer can mark is a defect, is already the code duty of [xs2e8kj86.d](contract/markers.md#xs2e8kj86).

A law or a clause says what the product does or supports, never only an absence, something not done, not needed or not supported. An absence binds no implementer to any code, so no marker can carry it, and it reads as a promise while it only lists what is missing. An unsupported scope is written as the supported one, "runs on Linux and macOS" rather than "refuses Windows", and a clause such as "undoes nothing" or "needs no worker in the process" is cut or says what the product does instead. No lint can tell an absence from a refusal with a reason, so this too is guidance, printed by `silcrow agent author`, `silcrow agent adopt` and `silcrow agent review`.

A note is named by its topic, `refunds.md`, never with an ordinal prefix such as `01-refunds.md`: a number fixes an order that the next note breaks, and a rename to restore it breaks every link. The reading order comes from the links of the note that states the product's promises, which names the others where a reader needs them. The notes are arranged by the product's topics, and never by the order an adoption read its sources in or the order of a reference document, since a reader looks for a topic, not for a step of how the notes were written. A tool cannot tell a topic from an order, so this is guidance too.

## Form for review

A law is read more often by the person who approves it than by the one who writes it, so its form serves that reader. A sentence in the present tense, with the product or an actor as its subject, says who does what. The five shapes of EARS, the Easy Approach to Requirements Syntax, name what a promise waits on: nothing, an event, a state, an unwanted case or an optional feature. The capitals of RFC 2119 grade obligations, and every law binds alike. Prose hides a rule that varies along an axis, where a table, a diagram or a list shows it, and across the six projects adopted first, no project writes more than one law as a table and none as a diagram. No lint can tell a vague word, or a table that would read better, so the form is the skill text, and the law below holds that text to it. An object whose fate is spread over one law per verb lets each verb treat it otherwise: in Silcrow's own notes, `accept`, `squash`, `eject`, `note-words` and the mention warning each treated a struck law differently until 0.4.0 wrote its fate in one place. So an object with states is written once, as a model law, and a law of a verb cites the row it performs.

**§ <a id="hr2j2031z">hr2j2031z</a> `silcrow agent author` gives the form of a law written for a person's review, and the adoption verifier and `silcrow agent review` check each law against it.**

- (a) A law or a clause is written in the present indicative and the active voice, with the product or an actor as its subject, in plain words and without RFC 2119 capitals.

- (b) A clause takes one of five shapes:

  - a rule that always holds;
  - `When <event>`, for a response to an event;
  - `While <state>`, for a behaviour in a state;
  - `If <unwanted>, then`, for a response to an unwanted case;
  - `Where <feature>`, for a behaviour of an optional feature.

- (c) ~~Clauses that vary along one or two axes are a table of row clauses, a state machine or a sequence is a mermaid diagram in the clause body, and an enumeration inside a clause is a sub-list.~~

- (d) A term a clause defines is used as that clause defines it, in every note.

- (e) The adoption verifier and `silcrow agent review` ask of each law whether it is singular, verifiable and unambiguous, whether it holds a vague word, and whether a table would read it better.

- (f) An object with states is a model law: a table of row clauses, one row per transition, with the state it leaves, the step, the condition its person sees, the state it reaches and what stays, and its states drawn as a mermaid `stateDiagram` in the law's context.

- (g) Other clauses that vary along one or two axes are a table of row clauses, a state machine one marker carries whole or a sequence is a mermaid diagram in the clause body, and an enumeration inside a clause is a sub-list.

- (h) The adoption verifier and `silcrow agent review` ask of each law that moves an object of a model law whether it agrees with the row of that step, and of each change that adds a state or a step whether it adds its row.

- (i) `silcrow agent review` asks of each law or clause whose text is new or changed whether it contradicts an active law of its note, and of a clause whether it contradicts its own head, and answers a contradiction it finds only by the person's decision, as [jnxf0eakp](lifecycle.md#jnxf0eakp) resolves one, never by a rewording that keeps what the text permits.

- (j) `silcrow agent review` asks of each law or clause whose text is new or changed whether it rests on a decision a person made, quoted from the request, and answers one no person decided by keeping the law and asking the person, as [zz2kta2ax.c](harness.md#zz2kta2ax) sends a promise no person decided out of the tree.

- (k) `silcrow agent author` has a note justify each law by what it protects or costs, in words any reader of the repository may read, and `silcrow agent review` has its reason take the place of who asked, when, a name or the words of a session.

A reader weighs a reason and cannot weigh an authority: "asked on Monday" says neither what breaks without the law nor when it may change. The request lives in the session, the author and the day in git, and a note copies both into a tree that may be public, along with the names, the customers and the paths a conversation holds.

## How long a note runs

A note is read whole, by the person who reviews it and by the agent that loads it before it writes code, and a long one is skimmed: its reader must hold the problem while reaching the laws, and past about a quarter of an hour of reading that hold slips. A note grows by one law at a time, and no single change looks like the one that made it too long, so `check` holds every note to a limit its project sets, and the fix it names keeps the topic whole: a note per sub-topic, in a directory named as the note was. The limit fails a note unless the block sets it as a warning, which a project that imports longer records it does not want to split yet does. Struck text is the record of how the product changed, and a reader skips it, so the limit counts active text alone and a strike never pushes a note toward a split.

**§ <a id="ht00zbbhg">ht00zbbhg</a> `check` fails a decision note past the word limit of the `note-words` attribute of the `AGENTS.md` block, or warns on it when the block sets the limit as a warning.**

- (a) ~~A word is a whitespace-separated token of the note file, and the failure or the warning names the note, its count and the limit, and says to split the note by sub-topic into a directory of the same name.~~

- (b) `note-words="error:<n>"` fails a note past n words, n a positive integer, and `note-words="warn:<n>"` warns on it. Any other value fails `check`, which names both forms.

- (c) ~~A block a commit holds that omits `note-words` reads as `error:3000`, the limit `install` writes.~~

- (d) A word is a whitespace-separated token of the active text of the note, outside its struck laws, struck clauses and tombstones, and the failure or the warning names the note, its count and the limit, and says to split the note by sub-topic into a directory of the same name.

## Who mints

A writer needs a name for a new law before the CLI has minted one, and an agent that invents a nine-character id writes one that hashes nothing. So the writer names, and the CLI mints. `+<name>` is disjoint from the Crockford alphabet, so it can never be read as an id, and it only has to be unique in the change, since `fix` replaces it before anyone else reads it. A `?` loses to punctuation and a `+1` loses the way a positional letter does. A clause waiting for its letter is written `(+)` for the same reason.

**§ <a id="fxas3vhge">fxas3vhge</a> A law being written carries a provisional name `§ +<name>` until `fix` mints its id.**

- (a) A name is lowercase letters, digits and hyphens, unique within the change and not necessarily in the tree. A minted id never holds `+`.

- (b) A marker or a cite anywhere in the change may name it, `// § +<name>.a` or `[+<name>.a](note.md#+<name>)`, and it resolves to no law until it is minted.

- (c) `fix` mints the id and rewrites every pointer that named the name, a marker or a mention alike.

- (d) A `§ +<name>` inside a string, a heredoc or a template is a value of the program, and `fix` leaves it as written.

- (e) `check` fails a provisional name and a clause written `(+)`, a `- (+)` item or a `(+)` row of a table that letters its rows, so neither reaches the default branch.

A draft or a new law needs a name its marker can cite before the binary mints its id, and one unique in its change lets the graph resolve it once.

**§ <a id="eh0rt4jyr">eh0rt4jyr</a> The writer never picks a law id, a clause letter or a cite path, and never rewrites one by hand: the CLI writes them.**

An agent that picks an id repeats one or writes one of the wrong shape, so the binary writes every id and corrects one every time.

## Where a law lives

The alternative that keeps being proposed is a central home: a `/laws/` folder, a catalog file, a YAML block the harness loads. It makes listing every rule easy, and that query is the one `silcrow list` already answers from the tree. A law extracted into a catalog reaches the reader without the problem it solved or the options that lost, so the reader can obey it but cannot judge it, and a rule nobody can judge is the one that gets worked around.

**§ <a id="v9apefaqs">v9apefaqs</a> A law lives in the decision note where it was declared, the one place its text is written.**
