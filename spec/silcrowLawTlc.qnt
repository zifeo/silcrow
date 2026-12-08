// -*- mode: Bluespec; -*-
/// TLC's instance of the law's model (silcrowLaw.qnt): every state of one law and one work
/// branch, main editing too, within ten steps.
/// Alone in its file: Apalache, which compiles it, refuses an input over 20M characters, and
/// compiles every module of the file with it.

module lawTlc {
  import lawModel(
    LAWS = Set(1), WORK = Set("w1"), LETTERS = List("a"), LAND_SLOTS = Set(), CITE_SLOTS = Set(),
    MAX_VER = 1, MAX_STEPS = 10, MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrowLaw"
}
