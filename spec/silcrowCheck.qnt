// -*- mode: Bluespec; -*-
/// The instances of silcrow.qnt that run.sh simulates: the simulator's and one strawman per rule.
/// TLC's instances are alone in silcrowWork.qnt, silcrowMain.qnt and silcrowMixed.qnt.

/// The simulator's instance, every rule in force.
module silcrowSim {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true, STOP_AT_ORPHAN = false,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrow"
}

// ---- strawmen: one rule dropped each, which must break an invariant ----

module silcrowNoBlock {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true, STOP_AT_ORPHAN = false,
    R = {
      block: false, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrow"
}

module silcrowNoDangling {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true, STOP_AT_ORPHAN = false,
    R = {
      block: true, dangling: false, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrow"
}

module silcrowNoAlias {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true, STOP_AT_ORPHAN = false,
    R = {
      block: true, dangling: true, alias: false, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrow"
}

module silcrowNoJoin {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true, STOP_AT_ORPHAN = false,
    R = {
      block: true, dangling: true, alias: true, join: false, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrow"
}

module silcrowNoBurn {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true, STOP_AT_ORPHAN = false,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: false,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrow"
}

module silcrowNoPublished {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true, STOP_AT_ORPHAN = false,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: false, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrow"
}

module silcrowNoKeep {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true, STOP_AT_ORPHAN = false,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: false, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrow"
}

module silcrowNoParent {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true, STOP_AT_ORPHAN = false,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: false, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrow"
}

module silcrowNoFrozen {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true, STOP_AT_ORPHAN = false,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: false, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrow"
}

module silcrowNoFollow {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true, STOP_AT_ORPHAN = false,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: false,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrow"
}

module silcrowNoCompare {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true, STOP_AT_ORPHAN = false,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: false, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrow"
}

module silcrowNoHeld {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true, STOP_AT_ORPHAN = false,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: false, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrow"
}

module silcrowNoExempt {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true, STOP_AT_ORPHAN = false,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: false, revive: true, dup: true,
    },
  ).* from "./silcrow"
}

module silcrowNoRevive {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true, STOP_AT_ORPHAN = false,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: false, dup: true,
    },
  ).* from "./silcrow"
}

module silcrowNoDup {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true, STOP_AT_ORPHAN = false,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: false,
    },
  ).* from "./silcrow"
}
