// -*- mode: Bluespec; -*-
/// TLC's instance, alone in its file: Apalache refuses a compiled input over 20M characters,
/// and every module of a file is compiled with it, so beside the other instances it was 20.4M.

/// Every state within ten steps, about eight million.
module silcrowSmall {
  import silcrow(
    LAWS = Set(1), WORK = Set("w1"), LETTERS = List("a", "aa"),
    LAND_SLOTS = Set("p1"), CITE_SLOTS = Set(), MAX_VER = 1, MAX_STEPS = 10,
    R = { block: true, dangling: true, alias: true, join: true, burn: true },
  ).* from "./silcrow"
}
