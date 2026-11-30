// -*- mode: Bluespec; -*-
/// The instances of silcrow.qnt that run.sh simulates: the simulator's and one strawman per rule.
/// TLC's instance is alone in silcrowSmall.qnt.

/// The simulator's instance, every rule in force.
module silcrowSim {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    R = { block: true, dangling: true, alias: true, join: true, burn: true },
  ).* from "./silcrow"
}

// ---- strawmen: one rule dropped each, which must break an invariant ----

module silcrowNoBlock {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    R = { block: false, dangling: true, alias: true, join: true, burn: true },
  ).* from "./silcrow"
}

module silcrowNoDangling {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    R = { block: true, dangling: false, alias: true, join: true, burn: true },
  ).* from "./silcrow"
}

module silcrowNoAlias {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    R = { block: true, dangling: true, alias: false, join: true, burn: true },
  ).* from "./silcrow"
}

module silcrowNoJoin {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    R = { block: true, dangling: true, alias: true, join: false, burn: true },
  ).* from "./silcrow"
}

module silcrowNoBurn {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    R = { block: true, dangling: true, alias: true, join: true, burn: false },
  ).* from "./silcrow"
}
