// -*- mode: Bluespec; -*-
/// A piece of TLC's run of the composed model (silcrow.qnt), edits on main and on the work branch
/// mixed, within seven steps (run.sh says why it runs in pieces).
/// Alone in its file: Apalache, which compiles it, refuses an input over 20M characters, and
/// compiles every module of the file with it.

module silcrowMixed {
  import silcrow(
    LAWS = Set(1), WORK = Set("w1"), LETTERS = List("a", "aa"),
    LAND_SLOTS = Set("p1"), CITE_SLOTS = Set(), MAX_VER = 1, MAX_STEPS = 7,
    MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrow"
}
