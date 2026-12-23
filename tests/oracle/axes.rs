//! The rows of the model of context, docs/decisions/model/context.md, as the oracle reads them:
//! to which class of verb each input is hidden, and the code that varies it. A relation draws
//! its perturbations from these tables, so the hidden set is the law's and no test's choice.
use crate::delta::{self, Delta};
use crate::relations;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Class {
    Tree,
    Point,
    Revs,
    Index,
}

use Class::{Index, Point, Revs, Tree};

pub struct Axis {
    /// The row of the model, as `context-model.md` numbers it.
    pub row: u8,
    pub address: &'static str,
    pub input: &'static str,
    pub hidden: &'static [Class],
    pub deltas: &'static [(&'static str, Delta)],
}

/// A probe a row shows its input to although the probe's class hides it.
// § one g4vqb5q5m.w@91r12
pub const VISIBLE_TO: &[(&str, relations::Probe)] = &[("g4vqb5q5m.w", relations::Probe::History)];

pub const AXES: &[Axis] = &[
    // § one g4vqb5q5m.a@481sa
    Axis {
        row: 1,
        address: "g4vqb5q5m.a",
        input: "the name of the checked-out branch",
        hidden: &[Tree, Point, Revs],
        deltas: &[("another branch at HEAD", delta::branch_name)],
    },
    // § one g4vqb5q5m.b@2jxdh
    Axis {
        row: 2,
        address: "g4vqb5q5m.b",
        input: "the commit HEAD names",
        hidden: &[Revs],
        deltas: &[],
    },
    // § one g4vqb5q5m.c@39pmb
    Axis {
        row: 3,
        address: "g4vqb5q5m.c",
        input: "a detached or attached HEAD",
        hidden: &[Tree, Point, Revs],
        deltas: &[("HEAD detached", delta::detach)],
    },
    // § one g4vqb5q5m.d@a8xwm
    Axis {
        row: 4,
        address: "g4vqb5q5m.d",
        input: "the default-branch value",
        hidden: &[],
        deltas: &[],
    },
    // § one g4vqb5q5m.e@gjd4t
    Axis {
        row: 5,
        address: "g4vqb5q5m.e",
        input: "a change of default-branch not landed",
        hidden: &[Tree, Point, Revs, Index],
        deltas: &[(
            "default-branch changed in the worktree",
            delta::default_unlanded,
        )],
    },
    // § one g4vqb5q5m.f@2ffpm
    Axis {
        row: 6,
        address: "g4vqb5q5m.f",
        input: "the default branch's refs",
        hidden: &[Tree, Point, Revs, Index],
        deltas: &[
            (
                "origin/<default> equal to the local branch",
                delta::origin_both,
            ),
            ("origin/<default> alone", delta::origin_only),
        ],
    },
    // § one g4vqb5q5m.w@ryrj0
    Axis {
        row: 8,
        address: "g4vqb5q5m.w",
        input: "the depth of the default branch",
        hidden: &[Tree, Point, Revs, Index],
        deltas: &[("the default branch one empty commit deeper", delta::deeper)],
    },
    // § one g4vqb5q5m.i@d5w2q
    Axis {
        row: 9,
        address: "g4vqb5q5m.i",
        input: "origin/HEAD",
        hidden: &[Tree, Point, Revs, Index],
        deltas: &[("origin/HEAD set", delta::origin_head)],
    },
    // § one g4vqb5q5m.j@fbanz
    Axis {
        row: 10,
        address: "g4vqb5q5m.j",
        input: "a remote-tracking ref of the branch",
        hidden: &[Tree, Point, Revs],
        deltas: &[("upstream/<branch> set", delta::remote_tracking)],
    },
    // § one g4vqb5q5m.k@bsbyd
    Axis {
        row: 11,
        address: "g4vqb5q5m.k",
        input: "CI",
        hidden: &[Revs, Index],
        deltas: &[("CI=true", delta::ci_set)],
    },
    // § one g4vqb5q5m.l@h1gvz
    Axis {
        row: 12,
        address: "g4vqb5q5m.l",
        input: "the forge variable",
        hidden: &[Tree, Point, Revs, Index],
        deltas: &[("GitLab's variable for GitHub's", delta::forge_var)],
    },
    // § one g4vqb5q5m.m@3zryy
    Axis {
        row: 13,
        address: "g4vqb5q5m.m",
        input: "--base",
        hidden: &[Revs, Index],
        deltas: &[],
    },
    // § one g4vqb5q5m.n@20a5j
    Axis {
        row: 14,
        address: "g4vqb5q5m.n",
        input: "uncommitted edits",
        hidden: &[Point, Revs, Index],
        deltas: &[(
            "a law struck, its code edited and a law added, uncommitted",
            delta::uncommitted,
        )],
    },
    // § one g4vqb5q5m.o@fjh14
    Axis {
        row: 15,
        address: "g4vqb5q5m.o",
        input: "staged against unstaged",
        hidden: &[Tree, Point, Revs],
        deltas: &[("the pending edits staged or unstaged", delta::staged)],
    },
    // § one g4vqb5q5m.p@c6jy7
    Axis {
        row: 16,
        address: "g4vqb5q5m.p",
        input: "untracked files",
        hidden: &[Point, Revs, Index],
        deltas: &[(
            "an untracked marker and an untracked project",
            delta::untracked,
        )],
    },
    // § one g4vqb5q5m.q@6ckce
    Axis {
        row: 17,
        address: "g4vqb5q5m.q",
        input: "ignored files and dot-directory checkouts",
        hidden: &[Tree, Point, Revs, Index],
        deltas: &[(
            "an ignored marker and a project under a dot directory",
            delta::ignored,
        )],
    },
    // § one g4vqb5q5m.r@1pytc
    Axis {
        row: 18,
        address: "g4vqb5q5m.r",
        input: "a move",
        hidden: &[Point, Revs],
        deltas: &[(
            "the nested project moved with a plain mv",
            delta::move_worktree,
        )],
    },
    // § one g4vqb5q5m.t@dgrbd
    Axis {
        row: 20,
        address: "g4vqb5q5m.t",
        input: "a nested project gone from the worktree",
        hidden: &[Point, Revs],
        deltas: &[(
            "the nested project deleted in the worktree",
            delta::nested_gone,
        )],
    },
    // § one g4vqb5q5m.u@5k5eh
    Axis {
        row: 21,
        address: "g4vqb5q5m.u",
        input: "an external project",
        hidden: &[],
        deltas: &[],
    },
    // § one g4vqb5q5m.v@y1y5h
    Axis {
        row: 22,
        address: "g4vqb5q5m.v",
        input: "another checkout",
        hidden: &[Tree, Point, Revs, Index],
        deltas: &[
            ("run from docs/", delta::subdir),
            ("a sibling linked worktree", delta::linked_sibling),
            ("run in a linked worktree at HEAD", delta::run_in_linked),
        ],
    },
    // § one d0ta3jafx.n@ge1xn
    Axis {
        row: 36,
        address: "d0ta3jafx.n",
        input: "a file name that is not UTF-8",
        hidden: &[Tree, Point, Revs],
        deltas: &[(
            "a file named with a byte that is not UTF-8",
            delta::non_utf8_name,
        )],
    },
    // § one d0ta3jafx.r@c28gv
    Axis {
        row: 40,
        address: "d0ta3jafx.r",
        input: "the derivation cache",
        hidden: &[Tree, Point, Revs, Index],
        deltas: &[
            ("a cold cache", delta::cache_cold),
            ("SILCROW_CACHE=off", delta::cache_off),
        ],
    },
    // § one d0ta3jafx.s@52fjc
    Axis {
        row: 41,
        address: "d0ta3jafx.s",
        input: "the git configuration",
        hidden: &[Tree, Point, Revs, Index],
        deltas: &[
            ("core.quotePath=true", delta::quote_path),
            ("color.ui=always", delta::color_always),
            ("diff.noprefix=true", delta::diff_noprefix),
            ("diff.renames=false", delta::diff_renames_off),
            ("diff.external=/usr/bin/false", delta::diff_external),
            ("core.autocrlf=true", delta::autocrlf),
            ("log.showSignature=true", delta::show_signature),
        ],
    },
    // § one d0ta3jafx.t@gtshr
    Axis {
        row: 42,
        address: "d0ta3jafx.t",
        input: "core.hooksPath",
        hidden: &[Point, Revs],
        deltas: &[("core.hooksPath=.husky", delta::hooks_path)],
    },
    // § one d0ta3jafx.u@6mrtt
    Axis {
        row: 43,
        address: "d0ta3jafx.u",
        input: "block attributes at their defaults",
        hidden: &[Tree, Point, Revs, Index],
        deltas: &[(
            "every block attribute written at its default",
            delta::attr_defaults,
        )],
    },
    // § one d0ta3jafx.v@zah2v
    Axis {
        row: 44,
        address: "d0ta3jafx.v",
        input: "clock, locale, PAGER and COLUMNS",
        hidden: &[Tree, Point, Revs, Index],
        deltas: &[
            ("LANG, TZ, COLUMNS and PAGER set", delta::locale),
            ("a clock four years later", delta::clock_later),
            ("standard output a terminal", delta::tty),
        ],
    },
    // § one d0ta3jafx.x@yfmfq
    Axis {
        row: 45,
        address: "d0ta3jafx.x",
        input: "skill directories under HOME",
        hidden: &[Tree, Point, Revs, Index],
        deltas: &[("skills under HOME", delta::home_skills)],
    },
    // § one g4vqb5q5m.y@a521v
    Axis {
        row: 50,
        address: "g4vqb5q5m.y",
        input: "the attributes that steer how git prints a file",
        hidden: &[Tree, Point, Revs, Index],
        deltas: &[(
            "code that git calls binary and notes it prints through a program",
            delta::attributes,
        )],
    },
];

/// A world built twice, once as written and once under a renaming the model hides: the outputs
/// must agree once the renaming is undone in them.
pub struct Sigma {
    pub row: u8,
    pub address: &'static str,
    pub name: &'static str,
    pub run: relations::SigmaRun,
}

pub const SIGMAS: &[Sigma] = &[
    // § one g4vqb5q5m.s@mssf2
    Sigma {
        row: 19,
        address: "g4vqb5q5m.s",
        name: "the one project nested under a root project of no law",
        run: relations::sigma_nest,
    },
    // § one d0ta3jafx.m@fkppm
    Sigma {
        row: 35,
        address: "d0ta3jafx.m",
        name: "notes and code renamed with spaces and non-ASCII letters",
        run: relations::sigma_spaces,
    },
    // § one d0ta3jafx.p@ev6c5
    Sigma {
        row: 38,
        address: "d0ta3jafx.p",
        name: "every text file in CRLF",
        run: relations::sigma_crlf,
    },
    // § one g4vqb5q5m.x@j044d
    Sigma {
        row: 49,
        address: "g4vqb5q5m.x",
        name: "notes and code renamed with a quote, which git prints escaped",
        run: relations::sigma_quoted,
    },
    // § one g4vqb5q5m.z@d9btb
    Sigma {
        row: 51,
        address: "g4vqb5q5m.z",
        name: "the nested project moved in the commit that names another default branch",
        run: relations::sigma_moved,
    },
];

/// An address spelled another way the model hides, for a law of the project the form names.
pub struct Form {
    pub row: u8,
    pub address: &'static str,
    pub name: &'static str,
    pub spell: relations::Spell,
    /// The form spells an alias anchor, which both copies of the world write in the law's head
    /// first.
    pub anchor: bool,
}

pub const FORMS: &[Form] = &[
    // § one d0ta3jafx.a@1tpfy
    Form {
        row: 23,
        address: "d0ta3jafx.a",
        name: "the local id under -C",
        spell: relations::spell_dash_c,
        anchor: false,
    },
    // § one d0ta3jafx.a@j4n1m
    Form {
        row: 23,
        address: "d0ta3jafx.a",
        name: "the local id from a directory of the project",
        spell: relations::spell_cwd,
        anchor: false,
    },
    // § one d0ta3jafx.a@rv2ye
    Form {
        row: 23,
        address: "d0ta3jafx.a",
        name: "the id in capitals",
        spell: relations::spell_upper,
        anchor: false,
    },
    // § one d0ta3jafx.a@gd3ag
    Form {
        row: 23,
        address: "d0ta3jafx.a",
        name: "the id with Crockford homoglyphs",
        spell: relations::spell_homoglyph,
        anchor: false,
    },
    // § one d0ta3jafx.a@xrfj8
    Form {
        row: 23,
        address: "d0ta3jafx.a",
        name: "an alias anchor the law's head keeps",
        spell: relations::spell_alias,
        anchor: true,
    },
    // § one d0ta3jafx.b@bm357
    Form {
        row: 24,
        address: "d0ta3jafx.b",
        name: "the id qualified with the project the verb runs in",
        spell: relations::spell_self_qualified,
        anchor: false,
    },
];

/// An environment of the pairwise table of MR7: every verb either works or fails with one named
/// error and writes nothing, and a verb that reads a class the row fails fails.
pub struct Env {
    pub row: u8,
    pub address: &'static str,
    pub name: &'static str,
    pub make: relations::EnvMake,
    /// The classes whose verbs the row says fail in this environment.
    pub fails: &'static [Class],
}

pub const ENVS: &[Env] = &[
    // § one g4vqb5q5m.g@91e1k
    Env {
        row: 7,
        address: "g4vqb5q5m.g",
        name: "the default branch absent",
        make: relations::env_default_absent,
        // The row's cells hold a verb that reads the default branch, as f46qcnawn.c does: `log`
        // and a named range read none, so revisions are not held to it.
        fails: &[Point, Index],
    },
    // § one g4vqb5q5m.g@gsrw0
    Env {
        row: 7,
        address: "g4vqb5q5m.g",
        name: "the default branch diverged from origin",
        make: relations::env_diverged,
        fails: &[Point, Index],
    },
    // § one g4vqb5q5m.w@sgfr7
    Env {
        row: 8,
        address: "g4vqb5q5m.w",
        name: "a default branch of one commit",
        make: relations::env_one_commit,
        fails: &[],
    },
    // § one d0ta3jafx.y@vh5ax
    Env {
        row: 47,
        address: "d0ta3jafx.y",
        name: "git absent",
        make: relations::env_no_git,
        fails: &[Point, Revs],
    },
    // § one d0ta3jafx.j@7z5bp
    Env {
        row: 32,
        address: "d0ta3jafx.j",
        name: "git with no commit",
        make: relations::env_unborn,
        fails: &[Revs],
    },
    // § one d0ta3jafx.z@8z9ts
    Env {
        row: 48,
        address: "d0ta3jafx.z",
        name: "a shallow clone",
        make: relations::env_shallow,
        fails: &[Point, Revs],
    },
    // § one d0ta3jafx.l@d01hh
    Env {
        row: 34,
        address: "d0ta3jafx.l",
        name: "a merge in progress with a conflict",
        make: relations::env_conflict,
        fails: &[Tree, Point, Revs, Index],
    },
    // § one fcknw57x1.c@3qz07
    Env {
        row: 34,
        address: "fcknw57x1.c",
        name: "a staged conflict block that differs only in a marker digest",
        make: relations::env_digest_conflict,
        fails: &[],
    },
    // § one d0ta3jafx.o@z1ash
    Env {
        row: 37,
        address: "d0ta3jafx.o",
        name: "a project path outside the grammar",
        make: relations::env_bad_project,
        fails: &[Tree, Point, Revs, Index],
    },
    // § one d0ta3jafx.q@7em8v
    Env {
        row: 39,
        address: "d0ta3jafx.q",
        name: "a file whose content is not UTF-8",
        make: relations::env_non_utf8_content,
        fails: &[],
    },
    Env {
        row: 13,
        address: "g4vqb5q5m.m",
        name: "a --base that names no revision",
        make: relations::env_missing_base,
        fails: &[],
    },
    Env {
        row: 11,
        address: "g4vqb5q5m.k",
        name: "CI with a merge target the clone lacks",
        make: relations::env_ci_missing_target,
        fails: &[],
    },
    Env {
        row: 43,
        address: "d0ta3jafx.u",
        name: "a block attribute that is unknown",
        make: relations::env_malformed_attr,
        fails: &[],
    },
];
