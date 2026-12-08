// -*- mode: Bluespec; -*-
/// The instances of the law's model (silcrowLaw.qnt) that run.sh simulates: the
/// simulator's and one strawman per rule. Apart from the model, as TLC's instance imports it:
/// Apalache compiles every module of the file it imports, and these took it over 20M characters.

/// The simulator's instance, every rule in force.
module lawSim {
  import lawModel(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a"), LAND_SLOTS = Set(), CITE_SLOTS = Set(),
    MAX_VER = 2, MAX_STEPS = 100, MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowLaw"
}

// ---- strawmen: one rule dropped each, which must break an invariant ----

module lawNoPublished {
  import lawModel(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a"), LAND_SLOTS = Set(), CITE_SLOTS = Set(),
    MAX_VER = 2, MAX_STEPS = 100, MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: false, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowLaw"
}

module lawNoKeep {
  import lawModel(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a"), LAND_SLOTS = Set(), CITE_SLOTS = Set(),
    MAX_VER = 2, MAX_STEPS = 100, MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: false, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowLaw"
}

module lawNoCompare {
  import lawModel(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a"), LAND_SLOTS = Set(), CITE_SLOTS = Set(),
    MAX_VER = 2, MAX_STEPS = 100, MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: false, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowLaw"
}

module lawNoHeld {
  import lawModel(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a"), LAND_SLOTS = Set(), CITE_SLOTS = Set(),
    MAX_VER = 2, MAX_STEPS = 100, MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: false, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowLaw"
}
