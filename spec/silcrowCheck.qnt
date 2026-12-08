// -*- mode: Bluespec; -*-
/// The instances of the composed model (silcrow.qnt) that run.sh simulates: the simulator's and
/// one strawman per rule whose harm only shows across objects. Every other rule's strawman runs
/// in the model of its object. TLC's instances are alone in silcrowWork.qnt, silcrowMain.qnt and
/// silcrowMixed.qnt.

/// The simulator's instance, every rule in force.
module silcrowSim {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrow"
}

// ---- strawmen: one rule dropped each, which must break an invariant ----

/// A merge joins a law change and a marker change on one id: only both objects show it.
module silcrowNoJoin {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: false, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrow"
}

/// compress reads the base of a law and of a letter, and the cites of both.
module silcrowNoPublished {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: false, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrow"
}

/// accept keeps an alias anchor, which the id rows read with the steps of a law.
module silcrowNoAlias {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: false, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrow"
}
