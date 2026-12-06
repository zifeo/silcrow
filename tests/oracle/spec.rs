//! A world as plain data: what proptest generates and shrinks, and what `build` writes. Every
//! reference to a law is an index taken modulo the laws the tree holds when the step runs, so
//! any subsequence of steps is a world too.
use proptest::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Single,
    /// A root project and one nested at this path.
    Nested(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Landing {
    None,
    Merge,
    SquashMerge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Head {
    DefaultTip,
    Branch,
    DetachedBranch,
    DetachedDefault,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Declare {
        project: u8,
        clauses: u8,
        draft: bool,
    },
    AddClause {
        law: u8,
    },
    StrikeLaw {
        law: u8,
    },
    StrikeClause {
        law: u8,
        clause: u8,
    },
    Unstrike {
        law: u8,
    },
    Reword {
        law: u8,
    },
    EditMarked {
        law: u8,
    },
    Mention {
        project: u8,
        law: u8,
        struck: bool,
    },
    QualifiedMark {
        law: u8,
    },
    Accept {
        laws: Vec<u8>,
    },
    AcceptDrifted,
    Squash,
    Compress {
        law: u8,
    },
    MoveNested,
}

impl Step {
    pub fn is_verb(&self) -> bool {
        matches!(
            self,
            Step::Accept { .. } | Step::AcceptDrifted | Step::Squash | Step::Compress { .. }
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Branch {
    /// The commit of the default branch it forks from, modulo their count.
    pub fork_at: u8,
    pub commits: Vec<Vec<Step>>,
    pub landing: Landing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldSpec {
    pub layout: Layout,
    /// `trunk` written in the block, against `main` omitted.
    pub trunk: bool,
    /// Each commit of the default branch after `init`: its steps, then `fix --all --write`.
    pub main: Vec<Vec<Step>>,
    pub branch: Option<Branch>,
    pub head: Head,
    /// Steps left in the worktree, uncommitted.
    pub pending: Vec<Step>,
    /// Whether the pending steps are staged.
    pub staged: bool,
    /// Picks the relations and the hidden inputs this world is checked under.
    pub picks: Vec<u16>,
}

#[derive(Debug, Clone, Copy)]
pub struct Bounds {
    pub main: usize,
    pub branch: usize,
    pub steps: usize,
    pub pending: usize,
    pub picks: usize,
}

pub const FAST: Bounds = Bounds {
    main: 2,
    branch: 2,
    steps: 3,
    pending: 2,
    picks: 6,
};

pub const DEEP: Bounds = Bounds {
    main: 5,
    branch: 4,
    steps: 5,
    pending: 3,
    picks: 8,
};

fn step() -> impl Strategy<Value = Step> {
    let law = any::<u8>();
    prop_oneof![
        5 => (0u8..2, 0u8..3, prop::bool::weighted(0.15))
            .prop_map(|(project, clauses, draft)| Step::Declare { project, clauses, draft }),
        2 => law.prop_map(|law| Step::AddClause { law }),
        3 => law.prop_map(|law| Step::StrikeLaw { law }),
        2 => (law, any::<u8>()).prop_map(|(law, clause)| Step::StrikeClause { law, clause }),
        1 => law.prop_map(|law| Step::Unstrike { law }),
        2 => law.prop_map(|law| Step::Reword { law }),
        3 => law.prop_map(|law| Step::EditMarked { law }),
        2 => (0u8..2, law, any::<bool>())
            .prop_map(|(project, law, struck)| Step::Mention { project, law, struck }),
        2 => law.prop_map(|law| Step::QualifiedMark { law }),
        4 => prop::collection::vec(any::<u8>(), 1..3).prop_map(|laws| Step::Accept { laws }),
        2 => Just(Step::AcceptDrifted),
        2 => Just(Step::Squash),
        1 => law.prop_map(|law| Step::Compress { law }),
        1 => Just(Step::MoveNested),
    ]
}

fn commit(b: Bounds) -> impl Strategy<Value = Vec<Step>> {
    prop::collection::vec(step(), 1..=b.steps)
}

/// The first commit of the default branch declares a law, so most worlds hold one to act on.
fn first_commit(b: Bounds) -> impl Strategy<Value = Vec<Step>> {
    (
        (0u8..2, 0u8..3).prop_map(|(project, clauses)| Step::Declare {
            project,
            clauses,
            draft: false,
        }),
        prop::collection::vec(step(), 0..b.steps),
    )
        .prop_map(|(d, mut rest)| {
            rest.insert(0, d);
            rest
        })
}

pub fn world(b: Bounds) -> impl Strategy<Value = WorldSpec> {
    let layout = prop_oneof![
        2 => Just(Layout::Single),
        2 => Just(Layout::Nested("svc")),
        1 => Just(Layout::Nested("lib/core")),
    ];
    let branch = prop::option::weighted(
        0.7,
        (
            any::<u8>(),
            prop::collection::vec(commit(b), 1..=b.branch),
            prop_oneof![
                3 => Just(Landing::None),
                1 => Just(Landing::Merge),
                1 => Just(Landing::SquashMerge),
            ],
        )
            .prop_map(|(fork_at, commits, landing)| Branch {
                fork_at,
                commits,
                landing,
            }),
    );
    let head = prop_oneof![
        2 => Just(Head::DefaultTip),
        4 => Just(Head::Branch),
        1 => Just(Head::DetachedBranch),
        1 => Just(Head::DetachedDefault),
    ];
    (
        layout,
        prop::bool::weighted(0.2),
        (first_commit(b), prop::collection::vec(commit(b), 0..b.main)),
        branch,
        head,
        prop::collection::vec(step(), 0..=b.pending),
        any::<bool>(),
        prop::collection::vec(any::<u16>(), b.picks..=b.picks),
    )
        .prop_map(
            |(layout, trunk, (first, rest), branch, head, pending, staged, picks)| {
                let mut main = vec![first];
                main.extend(rest);
                WorldSpec {
                    layout,
                    trunk,
                    main,
                    branch,
                    head,
                    // A pending verb would be a write the worktree holds; keep pending to edits.
                    pending: pending.into_iter().filter(|s| !s.is_verb()).collect(),
                    staged,
                    picks,
                }
            },
        )
}
