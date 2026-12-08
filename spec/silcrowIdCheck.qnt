// -*- mode: Bluespec; -*-
/// The instances of the id's model (silcrowId.qnt) that run.sh simulates: the
/// simulator's and one strawman per rule. Apart from the model, as TLC's instance imports it:
/// Apalache compiles every module of the file it imports, and these took it over 20M characters.

/// The simulator's instance, every rule in force.
module idSim {
  import idModel(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a"), LAND_SLOTS = Set(), CITE_SLOTS = Set(),
    MAX_VER = 2, MAX_STEPS = 100, MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowId"
}

// ---- strawmen: one rule dropped each, which must break an invariant ----

module idNoAlias {
  import idModel(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a"), LAND_SLOTS = Set(), CITE_SLOTS = Set(),
    MAX_VER = 2, MAX_STEPS = 100, MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: false, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowId"
}

module idNoFrozen {
  import idModel(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a"), LAND_SLOTS = Set(), CITE_SLOTS = Set(),
    MAX_VER = 2, MAX_STEPS = 100, MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: false, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowId"
}

module idNoDup {
  import idModel(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a"), LAND_SLOTS = Set(), CITE_SLOTS = Set(),
    MAX_VER = 2, MAX_STEPS = 100, MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: false,
    },
  ).* from "./silcrowId"
}
