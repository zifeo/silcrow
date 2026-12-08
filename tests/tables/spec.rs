//! The vocabulary the model tables are read in: the variables a condition speaks of, the phrases
//! of the "when" column, and for each table the phrases of its "from", "step" and "to" columns.
//! A phrase not listed here fails the test, so a new row either reuses the vocabulary or extends
//! it in the same change.

pub const BOOL: &[&str] = &["false", "true"];

/// The variables a condition reads, each with every value it can take.
pub const VARS: &[(&str, &[&str])] = &[
    // What the comparison point holds of the object.
    (
        "point",
        &[
            "absent",
            "draft",
            "active",
            "struck",
            "retired",
            "tombstone",
        ],
    ),
    ("point_text", BOOL),
    ("history_active", BOOL),
    ("default_held", BOOL),
    ("markers", &["none", "other", "own"]),
    ("id_free", BOOL),
    ("id_hashes", BOOL),
    ("cited", BOOL),
    ("letter_free", BOOL),
    ("law", &["draft", "active", "struck"]),
    ("compound", BOOL),
    ("kept_compound", BOOL),
    ("carrying_cite", BOOL),
    ("address_held", BOOL),
    ("in_minted_carrying", BOOL),
    ("in_other_carrying", BOOL),
    ("pin_left", BOOL),
    ("span", BOOL),
    ("moved_else", BOOL),
    ("held_at_head", BOOL),
    ("moved_since", BOOL),
    // Whether what a pin reads with no nested span cut out moved since `HEAD`.
    ("whole_moved", BOOL),
    // The state of an adopted address in the project that declares it.
    ("declarer", &["none", "draft", "active", "struck"]),
    ("project_exists", BOOL),
    ("own", BOOL),
    ("adopter_stays", BOOL),
    ("attrs_ok", BOOL),
    ("pins_ok", BOOL),
    ("scheme", &["this", "other", "none"]),
];

/// The "when" vocabulary: each phrase a row may write as a condition, and the predicate it names.
/// A predicate is atoms joined by ` & `: `var=a|b`, `var` (true) or `!var` (false).
pub const WHEN: &[(&str, &str)] = &[
    (
        "its sentence hashes to an id the project holds for no law, no alias and no removed law",
        "id_free",
    ),
    ("a marker of its project names it", "markers=own"),
    ("no marker names it", "markers=none"),
    ("the comparison point holds it", "point=draft|active|struck|retired|tombstone"),
    ("the comparison point does not hold it", "point=absent"),
    ("the comparison point holds it struck", "point=struck"),
    (
        "the comparison point holds it active or does not hold it",
        "point=active|absent",
    ),
    ("the comparison point lacks that text", "!point_text"),
    (
        "the first-parent history of the default branch held it active in a commit up to the comparison point",
        "history_active",
    ),
    (
        "the first-parent history of the default branch held it active in no commit up to the comparison point",
        "!history_active",
    ),
    ("the default branch held it", "default_held"),
    ("the default branch never held it", "!default_held"),
    ("no law text or prose cites it", "!cited"),
    ("its id does not hash the sentence", "!id_hashes"),
    ("a letter before `(z)` is free", "letter_free"),
    ("its law is struck", "law=struck"),
    ("its law is active", "law=active"),
    ("its law is active or a draft", "law=active|draft"),
    ("an active compound hangs under it", "compound"),
    ("no active compound hangs under it", "!compound"),
    ("a compound `squash` keeps hangs under it", "kept_compound"),
    ("no compound `squash` keeps hangs under it", "!kept_compound"),
    ("a carrying sentence cites it", "carrying_cite"),
    ("no carrying sentence cites it", "!carrying_cite"),
    (
        "its id and letter were held by the tree or by the history of the default branch of the project it names",
        "address_held",
    ),
    ("outside a minted carrying sentence", "!in_minted_carrying"),
    ("outside the carrying sentence of another law", "!in_other_carrying"),
    ("a span holds it", "span"),
    (
        "a pin of its address that `HEAD` held, or the last commit that held one when `HEAD` holds it bare, has left its file",
        "pin_left",
    ),
    (
        "no pin of its address that `HEAD` held, or the last commit that held one when `HEAD` holds it bare, has left its file",
        "!pin_left",
    ),
    ("nothing else it reads moved", "!moved_else"),
    ("it held at `HEAD`", "held_at_head"),
    ("nothing it reads moved since", "!moved_since"),
    ("it did not hold at `HEAD`", "!held_at_head"),
    (
        "what it reads with no nested span cut out moved since",
        "whole_moved",
    ),
    (
        "what it reads with no nested span cut out stayed since",
        "!whole_moved",
    ),
    (
        "another project declares the address active",
        "declarer=active & project_exists & !own",
    ),
    ("the address is no law or clause of that project", "declarer=none"),
    ("the project does not exist", "!project_exists"),
    ("it is the adopter's own", "own"),
    ("the adopter stays", "adopter_stays"),
    ("every attribute is known and readable", "attrs_ok"),
    ("an attribute is unknown or a value unreadable", "!attrs_ok"),
    (
        "each pin holds under this binary's scheme or is named for `accept`",
        "pins_ok",
    ),
];

/// Phrasings a row uses for a predicate the vocabulary already writes otherwise, each with the
/// vocabulary text it stands for. Each use is a vocabulary finding.
pub const VARIANTS: &[(&str, &str)] = &[
    ("the base holds it", "the comparison point holds it"),
    ("the base does not hold it", "the comparison point does not hold it"),
    ("the base holds it struck", "the comparison point holds it struck"),
    ("the base lacks that text", "the comparison point lacks that text"),
    (
        "the default branch held it, even struck for one commit",
        "the default branch held it",
    ),
    // A reference to another row: the negation of clause (g)'s condition.
    (
        "(g) does not erase it",
        "the first-parent history of the default branch held it active in a commit up to the comparison point, or a compound `squash` keeps hangs under it",
    ),
];

/// The pointer table's state is a kind of pointer against the state of its address. The kinds
/// leave out where a pointer stands (Markdown, law text, prose), which only (i), (k) and (n)
/// narrow by, so a gap that turns on that place is not found.
pub const KINDS: &[&str] = &[
    "cite",
    "mention",
    "struck-mention",
    "marker",
    "end",
    "adoption",
    "refline",
];
pub const TARGETS: &[&str] = &[
    "active",
    "draft",
    "struck",
    "tombstone",
    "alias",
    "reminted",
    "squashed",
    "compressed",
];

pub struct Spec {
    /// The law whose table this reads.
    pub law: &'static str,
    pub object: &'static str,
    /// Every state; empty for the pointer table, whose states are each kind against each target.
    pub states: &'static [&'static str],
    /// States in which no object stands in the tree for a verb to act on.
    pub absent: &'static [&'static str],
    /// What `any state` names.
    pub any: &'static [&'static str],
    /// States the law declares final, each with the words that declare it.
    pub terminal: &'static [(&'static str, &'static str)],
    /// A from phrase, the states it names (`*` is `any state`, `k/t` a pointer kind and target,
    /// `-` excludes), and the condition it adds.
    pub from: &'static [(&'static str, &'static str, &'static str)],
    pub steps: &'static [(&'static str, &'static str)],
    /// The steps a verb performs, each with the premise without which it cannot meet the object.
    pub verbs: &'static [(&'static str, &'static str)],
    /// A to phrase opening the cell, and its outcome: states joined by `|`, `=` the state it left,
    /// `^` the state before the strike, `!x` a verdict that names no state.
    pub to: &'static [(&'static str, &'static str)],
    /// What a state implies of the variables.
    pub implies: &'static [(&'static str, &'static str)],
    /// Edits that only exist in some states, such as removing tildes from struck text: a row
    /// that names more states meets the step only in these.
    pub only: &'static [(&'static str, &'static [&'static str])],
    /// Variables whose values this object narrows.
    pub domains: &'static [(&'static str, &'static [&'static str])],
}

const OBJECT_DOMAINS: &[(&str, &[&str])] = &[("point", &["absent", "draft", "active", "struck"])];

pub const SPECS: &[Spec] = &[
    Spec {
        law: "sh08cg85f",
        object: "law",
        states: &[
            "none",
            "provisional",
            "draft",
            "active",
            "struck",
            "erased",
            "abrogated",
            "deleted",
            "prose",
        ],
        absent: &["none"],
        any: &["provisional", "draft", "active", "struck"],
        terminal: &[
            ("erased", "its diagram draws `erased --> [*]`"),
            ("abrogated", "its diagram draws `abrogated --> [*]`"),
            ("deleted", "its head: \"until it leaves the tree\""),
        ],
        from: &[
            ("none", "none", ""),
            ("provisional", "provisional", ""),
            ("draft", "draft", ""),
            ("active", "active", ""),
            ("struck", "struck", ""),
            ("any state", "*", ""),
        ],
        steps: &[
            (
                "a writer opens a paragraph of a decision note with `§ +<name>` and a sentence",
                "write-head",
            ),
            ("`fix`", "fix"),
            ("the `pre-commit` hook", "fix"),
            ("a writer adds `?` to its head", "add-draft-mark"),
            ("a writer rewords its sentence, then runs `accept`", "reword-accept"),
            ("a writer strikes its sentence in place", "strike"),
            ("a writer removes its tildes", "unstrike"),
            ("`accept <id>`", "accept"),
            ("`squash`", "squash"),
            ("`compress <id>`", "compress"),
            ("a writer deletes its lines", "delete"),
            ("a writer adds or drops the `!` of its head", "toggle-public"),
            ("`eject`", "eject"),
            ("a writer edits the text between its tildes", "edit-struck"),
            ("rewords it unstruck and strikes it again", "reword-strike"),
            ("a writer rewords it as it strikes it", "reword-strike"),
            ("edits its struck text", "edit-struck"),
        ],
        verbs: &[
            ("fix", ""),
            ("accept", ""),
            ("squash", ""),
            ("compress", ""),
            ("eject", ""),
        ],
        to: &[
            ("provisional", "provisional"),
            ("active, or a draft when its head opens `§?`", "active|draft"),
            ("active", "active"),
            ("draft", "draft"),
            ("the same state", "="),
            ("struck still", "struck"),
            ("struck and unmarked", "struck"),
            ("struck", "struck"),
            ("the state it had before the strike", "^"),
            ("erased", "erased"),
            ("abrogated", "abrogated"),
            ("deleted", "deleted"),
            ("prose", "prose"),
            ("refused", "!refused"),
        ],
        // A provisional head has no id for the point to hold.
        implies: &[("provisional", "point=absent")],
        only: &[("edit-struck", &["struck"]), ("unstrike", &["struck"])],
        domains: OBJECT_DOMAINS,
    },
    Spec {
        law: "pxb8k3rpp",
        object: "clause",
        states: &[
            "none",
            "provisional",
            "draft",
            "active",
            "struck",
            "retired",
            "tombstone",
            "erased",
            "prose",
        ],
        absent: &["none", "erased"],
        any: &[
            "provisional",
            "draft",
            "active",
            "struck",
            "retired",
            "tombstone",
        ],
        terminal: &[],
        from: &[
            ("none", "none", ""),
            ("provisional", "provisional", ""),
            ("draft", "draft", ""),
            ("active", "active", ""),
            ("struck", "struck", ""),
            ("retired with its law", "retired", ""),
            ("any state", "*", ""),
            (
                "held by the comparison point",
                "*",
                "point=draft|active|struck|retired|tombstone",
            ),
            (
                "struck or a tombstone at the comparison point",
                "struck,tombstone",
                "point=struck|tombstone",
            ),
            ("written in its history and gone", "erased", "default_held"),
            (
                "struck, or retired with its law, at the comparison point",
                "struck,retired",
                "point=struck|retired",
            ),
        ],
        steps: &[
            (
                "a writer adds `- (+)`, or a `(+)` row to a table that letters its rows",
                "write-provisional",
            ),
            ("`fix`", "fix"),
            ("a writer strikes its text in place", "strike"),
            ("a writer strikes its law", "strike-law"),
            ("`accept <id>.<letter>`", "accept"),
            ("`squash`", "squash"),
            ("a writer deletes its line", "delete"),
            ("`compress <id>.<letter>`", "compress"),
            (
                "a writer writes an active clause on its letter",
                "write-on-letter",
            ),
            ("removes its tildes", "unstrike"),
            ("a writer removes its tildes", "unstrike"),
            ("`eject`", "eject"),
            ("a writer edits its struck text", "edit-struck"),
        ],
        verbs: &[
            ("fix", ""),
            ("accept", ""),
            ("squash", ""),
            ("compress", ""),
            ("eject", ""),
        ],
        to: &[
            ("provisional", "provisional"),
            ("active, or a draft written `(+)?`", "active|draft"),
            ("active", "active"),
            ("struck and unmarked", "struck"),
            ("struck", "struck"),
            ("retired with its law", "retired"),
            ("erased", "erased"),
            ("unchanged", "="),
            ("the tombstone `(<letter>) **Retired.**`", "tombstone"),
            ("a comparing `check` fails it", "!check-fails"),
            ("refused", "!refused"),
            ("the state it had before the strike", "^"),
            ("its line", "prose"),
        ],
        // A provisional clause has no letter for the point to hold, a clause of a struck law is
        // retired with it, a tombstone stands under a law that stays, and a law struck in place
        // is struck with every clause, so a retired clause has struck text.
        implies: &[
            ("retired", "law=struck"),
            ("tombstone", "law=active|draft"),
            ("provisional", "point=absent & law=active|draft"),
            ("draft", "law=active|draft"),
            ("active", "law=active|draft"),
        ],
        only: &[
            ("edit-struck", &["struck", "retired"]),
            ("unstrike", &["struck", "retired"]),
        ],
        domains: &[],
    },
    Spec {
        law: "n78k6apjw",
        object: "id",
        states: &["free", "declared", "alias", "taken"],
        absent: &["free"],
        any: &[],
        terminal: &[(
            "taken",
            "its head: \"once the default branch held it, it names one law for the life of the project\"",
        )],
        from: &[
            ("free", "free", ""),
            ("declared", "declared", ""),
            ("alias anchor", "alias", ""),
        ],
        steps: &[
            ("`fix` or `accept` mints it for a sentence", "mint"),
            ("`fix` or `accept` would mint it for a second law", "mint"),
            ("a remint of its law", "remint"),
            ("a remint back to it", "remint-back"),
            ("`squash` erases its struck law", "squash"),
            ("`compress` or a deletion takes its law", "law-taken"),
        ],
        verbs: &[("mint", ""), ("remint", ""), ("squash", "")],
        to: &[
            ("declared", "declared"),
            ("an alias anchor", "alias"),
            ("free", "free"),
            ("taken", "taken"),
        ],
        implies: &[],
        only: &[],
        domains: &[("point", &["absent", "active"])],
    },
    Spec {
        law: "tavfa9ps9",
        object: "pointer",
        states: &[],
        absent: &[],
        any: &[],
        terminal: &[],
        from: &[
            (
                "a cite to a struck address or a tombstone",
                "cite/struck,cite/tombstone",
                "",
            ),
            (
                "a mention to a struck address or a tombstone",
                "mention/struck,mention/tombstone,struck-mention/struck,struck-mention/tombstone",
                "",
            ),
            (
                "a mention a `~~` pair encloses in Markdown or MDX",
                "struck-mention/*",
                "",
            ),
            ("a marker to a struck address", "marker/struck", ""),
            ("a marker to a draft", "marker/draft", ""),
            ("any pointer to an alias anchor", "*/alias", ""),
            ("any pointer to a reminted id", "*/reminted", ""),
            (
                "a marker, an end or an adoption of a struck address",
                "marker/struck,end/struck,adoption/struck",
                "",
            ),
            (
                "a mention of a struck address in Markdown or MDX documentation",
                "mention/struck,struck-mention/struck",
                "",
            ),
            (
                "any other pointer to what `squash` would erase",
                "*/squashed,-struck-mention/squashed",
                "",
            ),
            (
                "a cite or an unstruck mention in law text or prose to what `compress` takes",
                "cite/compressed,mention/compressed",
                "",
            ),
            (
                "a marker, an end, or a line of references only, to what `compress` takes",
                "marker/compressed,end/compressed,refline/compressed",
                "",
            ),
            (
                "a marker line, an end line, or a cite in a decision note",
                "marker/*,end/*,cite/*",
                "",
            ),
            (
                "a marker or end line, or a cite in prose or a comment",
                "marker/*,end/*,cite/*",
                "",
            ),
            (
                "a struck mention of what `squash` erases, in Markdown or MDX of its project, outside the text of a law",
                "struck-mention/squashed",
                "",
            ),
        ],
        steps: &[
            ("`check`", "check"),
            ("`fix`", "fix"),
            ("`accept`", "accept"),
            ("`fix --remint`", "fix-remint"),
            ("`accept <address>`", "accept"),
            ("`squash`", "squash"),
            ("`compress`", "compress"),
            ("`eject`", "eject"),
        ],
        verbs: &[
            ("check", ""),
            ("fix", ""),
            ("accept", ""),
            ("fix-remint", ""),
            ("squash", ""),
            ("compress", ""),
            ("eject", ""),
        ],
        to: &[
            ("resolved", "!resolved"),
            ("a warning", "!warning"),
            ("history", "!history"),
            ("an error", "!error"),
            ("the current id", "!retarget"),
            ("the new id", "!retarget"),
            ("deleted", "!deleted"),
            ("struck in place", "!struck"),
            ("unchanged", "!unchanged"),
        ],
        implies: &[],
        only: &[],
        domains: &[],
    },
    Spec {
        law: "t01d8tt8q",
        object: "pin",
        states: &["none", "bare", "pinned", "drifted", "unreadable", "deleted"],
        absent: &["none"],
        any: &["bare", "pinned", "drifted", "unreadable"],
        terminal: &[],
        from: &[
            ("none", "none", ""),
            ("bare", "bare", ""),
            ("pinned", "pinned", ""),
            ("drifted", "drifted", ""),
            ("any state", "*", ""),
        ],
        steps: &[
            (
                "a writer writes a marker on the code that carries its address",
                "write-marker",
            ),
            ("`fix`", "fix"),
            ("an edit of what its closure reads", "edit-closure"),
            ("`accept` of its address, `--drifted` or `--path`", "accept"),
            ("a remint of its address", "remint"),
            ("`fix --remint` after a scheme change", "fix-remint"),
            ("a merge conflict on its digest alone, then `fix`", "conflict-fix"),
            ("a unit of its closure cannot be read", "unreadable-unit"),
            ("`accept` of its struck address", "accept-struck"),
            ("`compress`", "compress"),
        ],
        verbs: &[
            ("fix", ""),
            ("accept", ""),
            ("fix-remint", ""),
            ("accept-struck", ""),
            ("compress", ""),
        ],
        to: &[
            ("bare and drifted", "drifted"),
            ("bare", "bare"),
            ("pinned", "pinned"),
            ("drifted", "drifted"),
            ("unreadable", "unreadable"),
            ("deleted", "deleted"),
        ],
        implies: &[],
        only: &[],
        domains: &[],
    },
    Spec {
        law: "zrsmexfjm",
        object: "adoption",
        states: &["none", "owed", "waiting", "refused", "deleted"],
        absent: &["none"],
        any: &["owed", "waiting", "refused"],
        terminal: &[(
            "deleted",
            "its head: \"leaves the tree with that address\"",
        )],
        from: &[
            ("none", "none", ""),
            ("owed", "owed", ""),
            ("waiting", "waiting", ""),
            ("refused", "refused", ""),
            ("any state", "*", ""),
        ],
        steps: &[
            ("a writer writes a bold qualified head alone", "write-adoption"),
            (
                "the declaring project makes the address a draft",
                "declarer-drafts",
            ),
            ("the declaring project drops its `?`", "declarer-undrafts"),
            ("`accept` remints the law", "remint"),
            (
                "the declaring project strikes the address, its law or its clause",
                "declarer-strikes",
            ),
            ("`accept` of the struck address", "accept-struck"),
            ("`compress`", "compress"),
            ("`eject` of the adopter", "eject"),
            ("`eject` of the declaring project", "eject-declarer"),
        ],
        // A struck law is never reminted, and only a struck address is accepted or compressed.
        verbs: &[
            ("remint", "declarer=draft|active"),
            ("accept-struck", "declarer=struck"),
            ("compress", "declarer=struck"),
            ("eject", ""),
            ("eject-declarer", ""),
        ],
        to: &[
            ("owed", "owed"),
            ("`check` fails it", "!check-fails"),
            ("waiting", "waiting"),
            ("the same state", "="),
            ("refused", "refused"),
            ("deleted", "deleted"),
            ("unchanged", "="),
        ],
        implies: &[
            ("owed", "declarer=active"),
            ("waiting", "declarer=draft"),
            ("refused", "declarer=struck"),
        ],
        only: &[],
        domains: &[],
    },
    Spec {
        law: "qmvyyezgg",
        object: "block",
        states: &["absent", "current", "differing"],
        absent: &[],
        any: &["absent", "current", "differing"],
        terminal: &[],
        from: &[
            ("absent", "absent", ""),
            ("current", "current", ""),
            ("differing", "differing", ""),
            ("any state", "*", ""),
            ("recording another scheme", "current,differing", "scheme=other"),
            ("recording no scheme", "current,differing", "scheme=none"),
        ],
        steps: &[
            ("`install`", "install"),
            ("`check`", "check"),
            (
                "a writer writes an attribute at its default, or drops it",
                "restate-default",
            ),
            ("a writer changes an attribute", "change-attribute"),
            ("a binary that writes other block text runs", "other-binary"),
            ("`fix --remint`", "fix-remint"),
            ("a verb that writes pins", "write-pins"),
            ("`eject`", "eject"),
        ],
        verbs: &[
            ("install", ""),
            ("check", ""),
            ("fix-remint", ""),
            ("write-pins", ""),
            ("eject", ""),
        ],
        to: &[
            ("current", "current"),
            ("unchanged", "="),
            ("differing", "differing"),
            ("recording this binary's scheme", "="),
            ("`check` fails", "!check-fails"),
            ("absent", "absent"),
        ],
        // An absent block has no attribute to be unknown.
        implies: &[("absent", "attrs_ok")],
        only: &[],
        domains: &[],
    },
];
