// -*- mode: Bluespec; -*-
/// The instances of the pointer's model (silcrowPointer.qnt) that run.sh simulates: the
/// simulator's and one strawman per rule. Apart from the model, as TLC's instance imports it:
/// Apalache compiles every module of the file it imports, and these took it over 20M characters.

/// The simulator's instance, every rule in force.
module pointerSim {
  import pointerModel(
    LAWS = Set(1, 2), WORK = Set("w1"), LETTERS = List("a", "aa", "b"), LAND_SLOTS = Set("p1", "p2"),
    CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100, MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowPointer"
}

// ---- strawmen: one rule dropped each, which must break an invariant ----

module pointerNoDangling {
  import pointerModel(
    LAWS = Set(1, 2), WORK = Set("w1"), LETTERS = List("a", "aa", "b"), LAND_SLOTS = Set("p1", "p2"),
    CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100, MAIN_EDITS = true,
    R = {
      block: true, dangling: false, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowPointer"
}

module pointerNoPublished {
  import pointerModel(
    LAWS = Set(1, 2), WORK = Set("w1"), LETTERS = List("a", "aa", "b"), LAND_SLOTS = Set("p1", "p2"),
    CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100, MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: false, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowPointer"
}

module pointerNoFollow {
  import pointerModel(
    LAWS = Set(1, 2), WORK = Set("w1"), LETTERS = List("a", "aa", "b"), LAND_SLOTS = Set("p1", "p2"),
    CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100, MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: false,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowPointer"
}
