// -*- mode: Bluespec; -*-
/// TLC's instance of the pointer's model (silcrowPointer.qnt): every state of one law and one
/// work branch within ten steps, main changed by merges alone. With main edits too, TLC found 19
/// million states by depth nine and the queue still growing: a pointer's rules read the tree and
/// its base alone, so edits on the branch reach every case.
/// Alone in its file: Apalache, which compiles it, refuses an input over 20M characters, and
/// compiles every module of the file with it.

module pointerTlc {
  import pointerModel(
    LAWS = Set(1), WORK = Set("w1"), LETTERS = List("a", "aa"), LAND_SLOTS = Set("p1"), CITE_SLOTS = Set("c1"),
    MAX_VER = 1, MAX_STEPS = 10, MAIN_EDITS = false,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowPointer"
}
