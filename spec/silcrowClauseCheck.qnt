// -*- mode: Bluespec; -*-
/// The instances of the clause's model (silcrowClause.qnt) that run.sh simulates: the
/// simulator's and one strawman per rule. Apart from the model, as TLC's instance imports it:
/// Apalache compiles every module of the file it imports, and these took it over 20M characters.

/// The simulator's instance, every rule in force.
module clauseSim {
  import clauseModel(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"), LAND_SLOTS = Set(), CITE_SLOTS = Set(), MAX_VER = 1, MAX_STEPS = 100,
    MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowClause"
}

// ---- strawmen: one rule dropped each, which must break an invariant ----

module clauseNoBlock {
  import clauseModel(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"), LAND_SLOTS = Set(), CITE_SLOTS = Set(), MAX_VER = 1, MAX_STEPS = 100,
    MAIN_EDITS = true,
    R = {
      block: false, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowClause"
}

module clauseNoBurn {
  import clauseModel(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"), LAND_SLOTS = Set(), CITE_SLOTS = Set(), MAX_VER = 1, MAX_STEPS = 100,
    MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: false,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowClause"
}

module clauseNoPublished {
  import clauseModel(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"), LAND_SLOTS = Set(), CITE_SLOTS = Set(), MAX_VER = 1, MAX_STEPS = 100,
    MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: false, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowClause"
}

module clauseNoKeep {
  import clauseModel(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"), LAND_SLOTS = Set(), CITE_SLOTS = Set(), MAX_VER = 1, MAX_STEPS = 100,
    MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: false, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowClause"
}

module clauseNoParent {
  import clauseModel(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"), LAND_SLOTS = Set(), CITE_SLOTS = Set(), MAX_VER = 1, MAX_STEPS = 100,
    MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: false, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowClause"
}

module clauseNoCompare {
  import clauseModel(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"), LAND_SLOTS = Set(), CITE_SLOTS = Set(), MAX_VER = 1, MAX_STEPS = 100,
    MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: false, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowClause"
}

module clauseNoHeld {
  import clauseModel(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"), LAND_SLOTS = Set(), CITE_SLOTS = Set(), MAX_VER = 1, MAX_STEPS = 100,
    MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: false, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowClause"
}

module clauseNoExempt {
  import clauseModel(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"), LAND_SLOTS = Set(), CITE_SLOTS = Set(), MAX_VER = 1, MAX_STEPS = 100,
    MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: false, revive: true, dup: true,
    },
  ).* from "./silcrowClause"
}

module clauseNoRevive {
  import clauseModel(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"), LAND_SLOTS = Set(), CITE_SLOTS = Set(), MAX_VER = 1, MAX_STEPS = 100,
    MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: false, dup: true,
    },
  ).* from "./silcrowClause"
}
