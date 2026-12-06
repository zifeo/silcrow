//! Each failure the code has today, one entry per distinct failure: the seed that shows it, the
//! relation and the row of the model of context it breaks, and the law the observed run breaks.
//! A fix removes its entry; `oracle_fast` fails on an entry that no longer fails.

pub struct Expected {
    pub seed: u64,
    /// `Failure::key`: the relation, the row, the value varied and the verb probed.
    pub key: &'static str,
    /// The law the observed run breaks.
    pub law: &'static str,
}

pub const EXPECTED: &[Expected] = &[];
