// -*- mode: Bluespec; -*-
/// Named scenarios of silcrow.qnt, each a trace the replayer runs against the binary: the squash
/// bug proptest found, each squash case of mstqr8xqs, the refusals, an accept chain, a merge
/// collision, a scheme remint, a deletion check lets through, a removal and a deleted letter.
module silcrowTests {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    R = { block: true, dangling: true, alias: true, join: true, burn: true },
  ).* from "./silcrow"

  /// The reproduction proptest reduced: a law born and struck on the branch, a table under its
  /// letter, and a struck letter with a table under a live law. squash deletes the law whole and
  /// leaves the letter its tombstone alone.
  run bornSquashTest = initWith(false)
    .then(declare("w1", 2, true))
    .then(addClause("w1", 2, false))
    .then(addClause("w1", 2, false))
    .then(strike("w1", 2, ""))
    .then(addClause("w1", 1, true))
    .then(addClause("w1", 1, false))
    .then(strike("w1", 1, "aa"))
    .then(squash("w1")).expect(last.why == "valid" and not(wit_bornDeleted) and inv_all)
    .then(check("w1")).expect(last.done)
    .then(merge("w1")).expect(last.done and inv_all)

  /// A published struck letter becomes the tombstone alone, its table deleted; a published struck
  /// parent with a live compound is a tombstone too, the compound kept.
  run tombstoneTest = initWith(false)
    .then(addClause("w1", 1, false))
    .then(addClause("w1", 1, true))
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w2"))
    .then(strike("w2", 1, "a"))
    .then(strike("w2", 1, "b"))
    .then(squash("w2")).expect(last.why == "valid" and not(wit_tombstoneBody) and inv_all)
    .then(check("w2")).expect(last.done)
    .then(squash("w2")).expect(last.why == "same")
    .then(merge("w2")).expect(last.done and inv_all)

  /// A struck letter born on the branch stays while a compound under it is live, then both are
  /// tombstones.
  run compoundTest = initWith(false)
    .then(declare("w1", 2, false))
    .then(addClause("w1", 2, false))
    .then(strike("w1", 2, "a"))
    .then(squash("w1")).expect(last.why == "same" and not(wit_keptForCompound))
    .then(strike("w1", 2, "aa"))
    .then(squash("w1")).expect(last.why == "valid" and inv_all)
    .then(check("w1")).expect(last.done)

  /// squash refuses while a marker or a cite names a clause it would remove.
  run danglingTest = initWith(false)
    .then(addClause("w1", 1, false))
    .then(addPointer("w1", "p1", 1, "aa"))
    .then(strike("w1", 1, "aa"))
    .then(check("w1")).expect(last.why == "struck")
    .then(squash("w1")).expect(last.why == "dangling")
    .then(removePointer("w1", "p1"))
    .then(declare("w1", 2, false))
    .then(addPointer("w1", "c1", 2, ""))
    .then(strike("w1", 2, ""))
    .then(squash("w1")).expect(last.why == "dangling")
    .then(removePointer("w1", "c1"))
    .then(squash("w1")).expect(last.why == "valid" and inv_all)
    .then(check("w1")).expect(last.done)

  /// Two published rewordings of one law, each accepted: the head keeps both ids as aliases.
  run aliasChainTest = initWith(false)
    .then(addPointer("w1", "p1", 1, "a"))
    .then(addPointer("w1", "c1", 1, ""))
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w1"))
    .then(editLaw("w1", 1))
    .then(check("w1")).expect(last.why == "hash")
    .then(accept("w1", 1)).expect(last.why == "alias")
    .then(accept("w1", 1)).expect(last.why == "same")
    .then(check("w1")).expect(last.done)
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w2"))
    .then(editLaw("w2", 1))
    .then(accept("w2", 1)).expect(last.why == "alias")
    .then(merge("w2")).expect(last.done and not(wit_aliasChain) and inv_all)

  /// One branch rewords a law, the other lands on its old id: git merges both and post-merge fails
  /// on the collision. main's check resolves the marker through the alias anchor, and the next
  /// `fix` rewrites it to the current id.
  run collisionTest = initWith(false)
    .then(editLaw("w1", 1))
    .then(accept("w1", 1))
    .then(addPointer("w2", "p2", 1, "a"))
    .then(merge("w1")).expect(last.done)
    .then(merge("w2")).expect(last.why == "collision" and last.errs == Set("collision") and inv_all)
    .then(check("main")).expect(last.done)
    .then(rebranch("w2"))
    .then(declare("w2", 2, false)).expect(trees.get("w2").ptrs.get("p2") == ptr(trees.get("w2").laws.get(1).id, "a"))

  /// A cite of a law born on the branch and deleted there names nothing.
  run unresolvedTest = initWith(false)
    .then(declare("w1", 2, false))
    .then(addPointer("w1", "c1", 2, ""))
    .then(remove("w1", 2, ""))
    .then(check("w1")).expect(last.why == "unresolved")

  /// A law struck on one branch while the other lands on it: the strike is not a change of its
  /// text, so post-merge finds no collision, only the marker on a struck law.
  run strikeJoinTest = initWith(false)
    .then(strike("w1", 1, ""))
    .then(addPointer("w2", "p2", 1, "a"))
    .then(merge("w1")).expect(last.done)
    .then(merge("w2")).expect(not(last.flag) and last.errs == Set("struck") and inv_all)

  /// A published law accepted, then struck with a published letter, on one branch: published
  /// through its alias, squash keeps it as it stands, the struck letter with it.
  run squashAliasTest = initWith(false)
    .then(addClause("w1", 1, false))
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w1"))
    .then(editLaw("w1", 1))
    .then(accept("w1", 1)).expect(last.why == "alias")
    .then(strike("w1", 1, "aa"))
    .then(strike("w1", 1, ""))
    .then(squash("w1")).expect(last.why == "same" and inv_all)
    .then(check("w1")).expect(last.done)

  /// After a scheme upgrade main holds a legacy id: check fails until `fix --remint`, which keeps
  /// it as an alias anchor. A later accept keeps it too.
  run remintTest = initWith(true)
    .then(check("main")).expect(last.why == "hash")
    .then(addPointer("w1", "p1", 1, "a"))
    .then(check("w1")).expect(last.why == "hash")
    .then(schemeRemint("w1")).expect(last.why == "valid")
    .then(schemeRemint("w1")).expect(last.why == "same")
    .then(check("w1")).expect(last.done)
    .then(merge("w1")).expect(last.done and not(wit_remintMerged))
    .then(rebranch("w2"))
    .then(editLaw("w2", 1))
    .then(accept("w2", 1)).expect(last.why == "alias")
    .then(merge("w2")).expect(last.done and inv_all)

  /// A remint over a reworded published law keeps its id as an alias anchor.
  run remintRewordTest = initWith(false)
    .then(editLaw("w1", 1))
    .then(schemeRemint("w1")).expect(last.why == "valid" and trees.get("w1").laws.get(1).aliases == List(mint(1, 0)))
    .then(check("w1")).expect(last.done)

  /// check reads the tree alone: a published letter or law removed, or a struck letter live
  /// again, passes it and merges. `diff` lists each deletion as retired.
  run deletedTest = initWith(false)
    .then(remove("w1", 1, "a"))
    .then(check("w1")).expect(last.done)
    .then(rebranch("w1"))
    .then(strike("w1", 1, "a"))
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w2"))
    .then(unstrike("w2", 1, "a"))
    .then(check("w2")).expect(last.done)
    .then(remove("w2", 1, ""))
    .then(check("w2")).expect(last.done)
    .then(merge("w2")).expect(last.done and not(trees.get("main").laws.keys().contains(1)) and inv_all)

  /// A published law struck: accept deletes its marker while the fork holds it live. Once the
  /// strike is merged, accept removes it, refused while a cite names it. Declared again, its id
  /// is refused.
  run removeTest = initWith(false)
    .then(addPointer("w1", "p1", 1, "a"))
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w1"))
    .then(strike("w1", 1, ""))
    .then(check("w1")).expect(last.why == "struck")
    .then(accept("w1", 1)).expect(last.why == "unmarked" and not(wit_unmarked) and inv_all)
    .then(check("w1")).expect(last.done)
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w2"))
    .then(addPointer("w2", "c1", 1, ""))
    .then(accept("w2", 1)).expect(last.why == "cited" and not(last.done))
    .then(removePointer("w2", "c1"))
    .then(accept("w2", 1)).expect(last.why == "removed" and not(wit_removed) and inv_all)
    .then(check("w2")).expect(last.done)
    .then(merge("w2")).expect(last.done and not(trees.get("main").laws.keys().contains(1)))
    .then(rebranch("w1"))
    .then(declare("w1", 1, false)).expect(last.why == "frozen" and not(last.done) and not(wit_frozen))

  /// squash on main right after the merge, against its first parent.
  run squashOnMainTest = initWith(false)
    .then(declare("w1", 2, true))
    .then(strike("w1", 2, ""))
    .then(addClause("w1", 1, true))
    .then(strike("w1", 1, "aa"))
    .then(merge("w1")).expect(last.done)
    .then(squash("main")).expect(last.why == "valid" and not(wit_squashOnMain) and inv_all)
    .then(check("main")).expect(last.done)

  /// A published letter deleted by hand and merged: a new clause takes the letter after it, never
  /// the deleted one again.
  run burnedLetterTest = initWith(false)
    .then(addClause("w1", 1, false))
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w2"))
    .then(remove("w2", 1, "aa"))
    .then(check("w2")).expect(last.done)
    .then(merge("w2")).expect(last.done)
    .then(rebranch("w1"))
    .then(addClause("w1", 1, false))
    .expect(last.why == "" and trees.get("w1").laws.get(1).als.keys() == Set("a", "b") and inv_all)
    .then(check("w1")).expect(last.done)
}
