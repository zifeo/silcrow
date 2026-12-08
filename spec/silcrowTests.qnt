// -*- mode: Bluespec; -*-
/// Named scenarios of silcrow.qnt, each a trace the replayer runs against the binary: the squash
/// bug proptest found, each squash case of mstqr8xqs, the refusals, an accept chain, a merge
/// collision, a scheme remint, a deletion check lets through, an unmark, a compress, on a branch
/// and on main, an id and a letter main held for one commit, the refusals of a published strike
/// and of a taken id, a remint back to an alias anchor, an accept of several laws, what a
/// comparing check fails, edits and squash on main, an erasure in review, a burned letter `fix`
/// refuses, two laws on one id, the refusals of compress, an accept of a struck clause, and the
/// findings.
module silcrowTests {
  import silcrow(
    LAWS = Set(1, 2), WORK = Set("w1", "w2"), LETTERS = List("a", "aa", "b"),
    LAND_SLOTS = Set("p1", "p2"), CITE_SLOTS = Set("c1"), MAX_VER = 2, MAX_STEPS = 100,
    MAIN_EDITS = true,
    R = {
      block: true, dangling: true, alias: true, join: true, burn: true,
      published: true, keep: true, parent: true, frozen: true, follow: true,
      compare: true, held: true, exempt: true, revive: true, dup: true,
    },
  ).* from "./silcrow"

  /// The reproduction proptest reduced: a law born and struck on the branch, a table under its
  /// letter, and a struck letter with a table under a live law. squash deletes the law whole and
  /// the letter with its table.
  run bornSquashTest = initWith(false)
    .then(declare("w1", 2, 0, true))
    .then(addClause("w1", 2, false))
    .then(addClause("w1", 2, false))
    .then(strike("w1", 2, ""))
    .then(addClause("w1", 1, true))
    .then(addClause("w1", 1, false))
    .then(strike("w1", 1, "aa"))
    .then(squash("w1")).expect(last.why == "valid" and not(trees.get("w1").laws.keys().contains(2)) and
      not(trees.get("w1").laws.get(1).als.keys().contains("aa")) and inv_all)
    .then(check("w1")).expect(last.done)
    .then(merge("w1")).expect(last.done and inv_all)

  /// Published struck letters stay as written through squash. Once main holds the strike,
  /// compress turns a letter into its tombstone alone, its table deleted.
  run tombstoneTest = initWith(false)
    .then(addClause("w1", 1, false))
    .then(addClause("w1", 1, true))
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w2"))
    .then(strike("w2", 1, "a"))
    .then(strike("w2", 1, "b"))
    .then(squash("w2")).expect(last.why == "same" and inv_all)
    .then(compress("w2", 1, "b")).expect(last.why == "unpublished" and not(last.done))
    .then(check("w2")).expect(last.done)
    .then(merge("w2")).expect(last.done and inv_all)
    .then(rebranch("w1"))
    .then(compress("w1", 1, "b")).expect(last.why == "tomb" and trees.get("w1").laws.get(1).als.get("b") == al(TOMB, 0) and inv_all)
    .then(check("w1")).expect(last.done)
    .then(merge("w1")).expect(last.done and inv_all)

  /// A clause born on the branch under a published law that is then struck: squash erases it in
  /// either order of the two strikes, and keeps the law with the letter main holds
  /// (pxb8k3rpp.g).
  run squashRetiredTest = initWith(false)
    .then(addClause("w1", 1, true))
    .then(strike("w1", 1, ""))
    .then(squash("w1")).expect(last.why == "valid" and trees.get("w1").laws.get(1).als.keys() == Set("a") and inv_all)
    .then(addClause("w2", 1, true))
    .then(strike("w2", 1, "aa"))
    .then(strike("w2", 1, ""))
    .then(squash("w2")).expect(last.why == "valid" and trees.get("w2").laws.get(1) == trees.get("w1").laws.get(1) and inv_all)
    .then(check("w2")).expect(last.done)

  /// compress turns a published struck letter into its tombstone while a live compound hangs
  /// under it, which stays (pxb8k3rpp.i).
  run compressParentTest = initWith(false)
    .then(addClause("w1", 1, false))
    .then(strike("w1", 1, "a"))
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w1"))
    .then(compress("w1", 1, "a")).expect(last.why == "tomb" and trees.get("w1").laws.get(1).als.get("aa") == al(LIVE, 0) and inv_all)
    .then(check("w1")).expect(last.done)
    .then(merge("w1")).expect(last.done)

  /// A struck letter born on the branch stays while a compound under it is live, then both go.
  run compoundTest = initWith(false)
    .then(declare("w1", 2, 0, false))
    .then(addClause("w1", 2, false))
    .then(strike("w1", 2, "a"))
    .then(squash("w1")).expect(last.why == "same" and
      trees.get("w1").laws.get(2).als == Map("a" -> al(STRUCK, 0), "aa" -> al(LIVE, 0)))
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
    .then(declare("w1", 2, 0, false))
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
    .then(merge("w2")).expect(last.done and trees.get("main").laws.get(1).aliases.length() == 2 and inv_all)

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
    .then(declare("w2", 2, 0, false)).expect(trees.get("w2").ptrs.get("p2") == ptr(trees.get("w2").laws.get(1).id, "a"))

  /// A cite of a law born on the branch and deleted there names nothing.
  run unresolvedTest = initWith(false)
    .then(declare("w1", 2, 0, false))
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
    .then(merge("w1")).expect(last.done and trees.get("main").laws.get(1).id % 10 != LEGACY)
    .then(rebranch("w2"))
    .then(editLaw("w2", 1))
    .then(accept("w2", 1)).expect(last.why == "alias")
    .then(merge("w2")).expect(last.done and inv_all)

  /// A law born on the branch and reworded: accept gives it the id of its new sentence, and no
  /// alias anchor, since the base never published the old one.
  run acceptRemintTest = initWith(false)
    .then(declare("w1", 2, 0, false))
    .then(editLaw("w1", 2))
    .then(check("w1")).expect(last.why == "hash")
    .then(accept("w1", 2)).expect(last.why == "remint" and trees.get("w1").laws.get(2).aliases == List() and inv_all)
    .then(check("w1")).expect(last.done)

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

  /// A published law struck: accept takes its marker and keeps its text, on the branch and once
  /// main holds the strike. compress removes it then, refused while the strike is unpublished or
  /// a cite names it. Declared again, its id is refused.
  run removeTest = initWith(false)
    .then(addPointer("w1", "p1", 1, "a"))
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w1"))
    .then(strike("w1", 1, ""))
    .then(check("w1")).expect(last.why == "struck")
    .then(accept("w1", 1)).expect(last.why == "unmarked" and trees.get("w1").ptrs.keys().size() == 0 and inv_all)
    .then(compress("w1", 1, "")).expect(last.why == "unpublished" and not(last.done))
    .then(check("w1")).expect(last.done)
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w2"))
    .then(accept("w2", 1)).expect(last.why == "unmarked" and inv_all)
    .then(addPointer("w2", "c1", 1, ""))
    .then(compress("w2", 1, "")).expect(last.why == "cited" and not(last.done))
    .then(removePointer("w2", "c1"))
    .then(compress("w2", 1, "")).expect(last.why == "removed" and not(trees.get("w2").laws.keys().contains(1)) and inv_all)
    .then(check("w2")).expect(last.done)
    .then(merge("w2")).expect(last.done and not(trees.get("main").laws.keys().contains(1)))
    .then(rebranch("w1"))
    .then(declare("w1", 1, 0, false)).expect(last.why == "frozen" and not(last.done))

  /// squash on main right after the merge, against its first parent.
  run squashOnMainTest = initWith(false)
    .then(declare("w1", 2, 0, true))
    .then(strike("w1", 2, ""))
    .then(addClause("w1", 1, true))
    .then(strike("w1", 1, "aa"))
    .then(merge("w1")).expect(last.done)
    .then(squash("main")).expect(last.why == "valid" and not(trees.get("main").laws.keys().contains(2)) and inv_all)
    .then(check("main")).expect(last.done)

  /// A law and a letter born on a branch, struck and merged, then erased by a squash on main:
  /// main held them for one commit, so the id stays taken and the letter is never given again
  /// (n78k6apjw.f, pxb8k3rpp.g).
  run burnedLetterTest = initWith(false)
    .then(declare("w1", 2, 0, false))
    .then(strike("w1", 2, ""))
    .then(addClause("w1", 1, false))
    .then(strike("w1", 1, "aa"))
    .then(merge("w1")).expect(last.done)
    .then(squash("main")).expect(last.why == "valid" and not(trees.get("main").laws.keys().contains(2)) and inv_all)
    .then(rebranch("w1"))
    .then(declare("w1", 2, 0, false)).expect(last.why == "frozen" and not(last.done) and inv_all)
    .then(addClause("w1", 1, false))
    .expect(last.why == "" and trees.get("w1").laws.get(1).als.keys() == Set("a", "b") and inv_all)
    .then(check("w1")).expect(last.done)
    .then(compare("w1")).expect(last.done)

  /// A law and a letter a work branch erased with its own squash before its merge: main never
  /// held them, so after the merge the branch declares the law and writes the letter again,
  /// and the comparing check, which reads main's history as `fix` does, passes them.
  run ownHistoryTest = initWith(false)
    .then(declare("w1", 2, 0, false))
    .then(strike("w1", 2, ""))
    .then(addClause("w1", 1, false))
    .then(strike("w1", 1, "aa"))
    .then(squash("w1")).expect(last.why == "valid")
    .then(addPointer("w1", "p1", 1, "a"))
    .then(merge("w1")).expect(last.done)
    .then(declare("w1", 2, 0, false)).expect(last.done)
    .then(addClause("w1", 1, false)).expect(trees.get("w1").laws.get(1).als.keys().contains("aa"))
    .then(compare("w1")).expect(last.done and inv_all)
    .then(merge("w1")).expect(last.done)

  /// A comparing check fails a published letter deleted by hand, and a published struck letter
  /// written live again, which a plain check passes.
  run droppedLetterTest = initWith(false)
    .then(addClause("w1", 1, false))
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w2"))
    .then(remove("w2", 1, "aa"))
    .then(check("w2")).expect(last.done)
    .then(compare("w2")).expect(last.why == "dropped" and not(last.done))
    .then(rebranch("w1"))
    .then(strike("w1", 1, "aa"))
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w2"))
    .then(unstrike("w2", 1, "aa"))
    .then(check("w2")).expect(last.done)
    .then(compare("w2")).expect(last.why == "burned" and not(last.done))

  /// A law reworded back to a wording it had: `accept` takes back the alias anchor of that
  /// wording as its id, and so does `fix --remint` (n78k6apjw.e).
  run remintBackTest = initWith(false)
    .then(addPointer("w1", "p1", 1, "a"))
    .then(editLaw("w1", 1))
    .then(accept("w1", 1)).expect(last.why == "alias")
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w1"))
    .then(reword("w1", 1, 0))
    .then(accept("w1", 1)).expect(last.why == "alias" and trees.get("w1").laws.get(1).id == mint(1, 0) and
      trees.get("w1").laws.get(1).aliases == List(mint(1, 1)) and inv_all)
    .then(compare("w1")).expect(last.done)
    .then(rebranch("w2"))
    .then(reword("w2", 1, 0))
    .then(schemeRemint("w2")).expect(last.why == "valid" and trees.get("w2").laws.get(1).aliases == List(mint(1, 1)) and inv_all)
    .then(check("w2")).expect(last.done)

  /// `accept` of every law in one call takes the markers of each struck one, and refuses, writing
  /// nothing, while a law would remint (xnsbksxv6.k).
  run acceptManyTest = initWith(false)
    .then(declare("w1", 2, 0, false))
    .then(addPointer("w1", "p1", 2, "a"))
    .then(addPointer("w1", "p2", 1, "a"))
    .then(strike("w1", 2, ""))
    .then(editLaw("w1", 1))
    .then(acceptAll("w1")).expect(last.why == "alone" and not(last.done) and inv_all)
    .then(accept("w1", 1)).expect(last.why == "alias")
    .then(acceptAll("w1")).expect(last.why == "unmarked" and last.done and not(trees.get("w1").ptrs.keys().contains("p1")) and inv_all)
    .then(acceptAll("w1")).expect(last.why == "unmarked" and inv_all)
    .then(check("w1")).expect(last.done)

  /// `compress --on-default-branch` reads main's own tree as the base: a struck law main holds
  /// leaves, and a struck letter becomes its tombstone.
  run compressOnMainTest = initWith(false)
    .then(declare("w1", 2, 0, false))
    .then(addClause("w1", 1, false))
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w1"))
    .then(strike("w1", 2, ""))
    .then(strike("w1", 1, "aa"))
    .then(merge("w1")).expect(last.done)
    .then(compress("main", 2, "")).expect(last.why == "removed" and inv_all)
    .then(compress("main", 1, "aa")).expect(last.why == "tomb" and inv_all)
    .then(check("main")).expect(last.done)
    .then(rebranch("w2"))
    .then(declare("w2", 2, 0, false)).expect(last.why == "frozen")

  /// A strike main holds is terminal: undone and reworded on a branch, accept and the scheme
  /// remint refuse to remint the law, and a comparing check keeps the branch from merging.
  run struckAtBaseTest = initWith(false)
    .then(strike("w1", 1, ""))
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w2"))
    .then(unstrike("w2", 1, ""))
    .then(editLaw("w2", 1))
    .then(check("w2")).expect(last.why == "hash")
    .then(compare("w2")).expect(last.why == "revived" and last.errs == Set("hash", "revived"))
    .then(accept("w2", 1)).expect(last.why == "struckAtBase" and not(last.done) and inv_all)
    .then(schemeRemint("w2")).expect(last.why == "struckAtBase" and not(last.done) and inv_all)
    .then(strike("w2", 1, ""))
    .then(schemeRemint("w2")).expect(last.why == "struckAtBase" and not(last.done))
    .then(check("w2")).expect(last.why == "hash")
    .then(compare("w2")).expect(last.why == "struckText" and last.errs == Set("hash", "struckText"))

  /// A struck law reworded as it was struck keeps no new id: `accept`, of it alone or with
  /// another law, and the scheme remint refuse it, published or born on the branch
  /// (sh08cg85f.p).
  run struckMovedTest = initWith(false)
    .then(addPointer("w1", "p1", 1, "a"))
    .then(editLaw("w1", 1))
    .then(strike("w1", 1, ""))
    .then(accept("w1", 1)).expect(last.why == "struckMoved" and not(last.done) and inv_all)
    .then(schemeRemint("w1")).expect(last.why == "struckMoved" and not(last.done) and inv_all)
    .then(declare("w1", 2, 0, false))
    .then(acceptAll("w1")).expect(last.why == "struckMoved" and not(last.done) and inv_all)
    .then(rebranch("w1"))
    .then(declare("w1", 2, 0, false))
    .then(strike("w1", 2, ""))
    .then(editLaw("w1", 2))
    .then(accept("w1", 2)).expect(last.why == "struckMoved" and not(last.done) and inv_all)
    .then(schemeRemint("w1")).expect(last.why == "struckMoved" and not(last.done))
    .then(check("w1")).expect(last.why == "hash")

  /// `accept` and the scheme remint refuse an id a removed law carried, as `fix` does.
  run remintFrozenTest = initWith(false)
    .then(declare("w1", 2, 0, false))
    .then(editLaw("w1", 2))
    .then(accept("w1", 2)).expect(last.why == "remint")
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w1"))
    .then(strike("w1", 2, ""))
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w1"))
    .then(compress("w1", 2, "")).expect(last.why == "removed")
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w1"))
    .then(declare("w1", 2, 0, false)).expect(last.done)
    .then(editLaw("w1", 2))
    .then(accept("w1", 2)).expect(last.why == "frozen" and not(last.done) and inv_all)
    .then(schemeRemint("w1")).expect(last.why == "frozen" and not(last.done) and inv_all)
    .then(check("w1")).expect(last.why == "hash")

  /// A law declared and struck on main by hand: main held it active, so a squash there keeps it,
  /// with no merge before it (m2gcm2ckr.c).
  run heldOnMainTest = initWith(false)
    .then(declare("main", 2, 0, false)).expect(last.done and not(wit_editOnMain))
    .then(strike("main", 2, ""))
    .then(squash("main")).expect(last.why == "same" and trees.get("main").laws.keys().contains(2) and inv_all)
    .then(check("main")).expect(last.why == "valid")

  /// A merge brings a law and a letter born struck, which main holds struck and never held
  /// active. A squash on main after a later edit erases them, and a branch forked after the merge
  /// erases them in review alike; its comparing check passes the letter it drops, which stays
  /// taken (m2gcm2ckr.c, p3d0xmb3t.c).
  run erasedInReviewTest = initWith(false)
    .then(declare("w1", 2, 0, false))
    .then(strike("w1", 2, ""))
    .then(addClause("w1", 1, false))
    .then(strike("w1", 1, "aa"))
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w2"))
    .then(addPointer("main", "p1", 1, "a"))
    .then(squash("main")).expect(last.why == "valid" and not(trees.get("main").laws.keys().contains(2)) and inv_all)
    .then(squash("w2")).expect(last.why == "valid" and not(trees.get("w2").laws.keys().contains(2)) and
      trees.get("w2").laws.get(1).als.keys() == Set("a") and inv_all)
    .then(compare("w2")).expect(last.done)
    .then(addClause("w2", 1, false)).expect(last.done and trees.get("w2").laws.get(1).als.keys() == Set("a", "b"))
    .then(check("w2")).expect(last.done)

  /// `fix` refuses an active clause written by hand on a letter the base holds struck, for a new
  /// clause and for a new law alike, until it is struck again (pxb8k3rpp.k).
  run burnedFixTest = initWith(false)
    .then(addClause("w1", 1, false))
    .then(strike("w1", 1, "aa"))
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w2"))
    .then(unstrike("w2", 1, "aa"))
    .then(addClause("w2", 1, false)).expect(last.why == "burned" and not(last.done) and inv_all)
    .then(declare("w2", 2, 0, false)).expect(last.why == "burned" and not(last.done) and inv_all)
    .then(strike("w2", 1, "aa"))
    .then(declare("w2", 2, 0, false)).expect(last.done and inv_all)

  /// Two laws may take one sentence, so one id: `fix`, `accept` and `fix --remint` refuse the
  /// second (cmx8g7zp2.a).
  run duplicateTest = initWith(false)
    .then(reword("w1", 1, SHARED))
    .then(accept("w1", 1)).expect(last.why == "alias" and trees.get("w1").laws.get(1).id == SHARED)
    .then(declare("w1", 2, SHARED, false)).expect(last.why == "duplicate" and not(last.done) and inv_all)
    .then(declare("w1", 2, 0, false)).expect(last.done)
    .then(reword("w1", 2, SHARED))
    .then(accept("w1", 2)).expect(last.why == "duplicate" and not(last.done) and inv_all)
    .then(schemeRemint("w1")).expect(last.why == "duplicate" and not(last.done) and inv_all)
    .then(check("w1")).expect(last.why == "hash")

  /// An alias anchor is a taken id: `fix` and `accept` refuse to give it to another law
  /// (cmx8g7zp2.d).
  run aliasTakenTest = initWith(false)
    .then(reword("w1", 1, SHARED))
    .then(accept("w1", 1)).expect(last.why == "alias")
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w1"))
    .then(reword("w1", 1, 1))
    .then(accept("w1", 1)).expect(last.why == "alias" and trees.get("w1").laws.get(1).aliases == List(SHARED, mint(1, 0)))
    .then(declare("w1", 2, SHARED, false)).expect(last.why == "aliasTaken" and not(last.done) and inv_all)
    .then(declare("w1", 2, 0, false)).expect(last.done)
    .then(reword("w1", 2, SHARED))
    .then(accept("w1", 2)).expect(last.why == "aliasTaken" and not(last.done) and inv_all)
    .then(schemeRemint("w1")).expect(last.why == "aliasTaken" and not(last.done) and inv_all)

  /// `fix --remint` refuses to give a law the id another law it remints in the same run keeps as
  /// an alias anchor, and gives it an id the other law leaves free.
  run remintAliasTest = initWith(false)
    .then(declare("w1", 2, 0, false))
    .then(reword("w1", 1, SHARED))
    .then(accept("w1", 1)).expect(last.why == "alias")
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w1"))
    .then(reword("w1", 1, 1))
    .then(reword("w1", 2, SHARED))
    .then(schemeRemint("w1")).expect(last.why == "aliasTaken" and not(last.done) and inv_all)

  /// `fix --remint` gives a law the id another law it remints in the same run leaves free, and
  /// moves every pointer at once.
  run remintSwapTest = initWith(false)
    .then(declare("w1", 2, SHARED, false))
    .then(addPointer("w1", "p1", 2, ""))
    .then(addPointer("w1", "p2", 1, ""))
    .then(reword("w1", 2, 0))
    .then(reword("w1", 1, SHARED))
    .then(schemeRemint("w1")).expect(last.why == "valid" and trees.get("w1").laws.get(1).id == SHARED and
      trees.get("w1").ptrs.get("p1") == ptr(mint(2, 0), "") and trees.get("w1").ptrs.get("p2") == ptr(SHARED, "") and inv_all)
    .then(check("w1")).expect(last.done)

  /// `compress` refuses an active address, a tombstone and a clause of a struck law
  /// (wt9yvd3gw.c).
  run compressRefusalsTest = initWith(false)
    .then(compress("w1", 1, "")).expect(last.why == "active" and not(last.done))
    .then(compress("w1", 1, "a")).expect(last.why == "active" and not(last.done))
    .then(addClause("w1", 1, false))
    .then(strike("w1", 1, "aa"))
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w1"))
    .then(compress("w1", 1, "aa")).expect(last.why == "tomb" and inv_all)
    .then(compress("w1", 1, "aa")).expect(last.why == "tombAlready" and not(last.done))
    .then(strike("w1", 1, ""))
    .then(compress("w1", 1, "a")).expect(last.why == "lawStruck" and not(last.done) and inv_all)

  /// `accept <id>.<letter>` takes the markers of a struck clause and keeps the others, and acts
  /// alike on main (a74wk4ecd, pxb8k3rpp.f).
  run acceptClauseTest = initWith(false)
    .then(addClause("w1", 1, false))
    .then(addPointer("w1", "p1", 1, "aa"))
    .then(addPointer("w1", "p2", 1, "a"))
    .then(strike("w1", 1, "aa"))
    .then(acceptClause("w1", 1, "aa")).expect(last.why == "unmarked" and not(trees.get("w1").ptrs.keys().contains("p1")) and
      trees.get("w1").ptrs.keys().contains("p2") and inv_all)
    .then(acceptClause("w1", 1, "a")).expect(last.why == "same")
    .then(check("w1")).expect(last.done)
    .then(merge("w1")).expect(last.done)
    .then(strike("main", 1, ""))
    .then(acceptClause("main", 1, "a")).expect(last.why == "unmarked" and trees.get("main").ptrs.keys().size() == 0 and inv_all)
    .then(accept("main", 1)).expect(last.why == "unmarked" and inv_all)
    .then(check("main")).expect(last.done)

  /// A branch merged and continued keeps the comparison point of its first fork, so its squash
  /// erases a law main held active since the merge, and the next merge deletes it from main
  /// (fnd_squashAfterOwnMerge, silcrowLaw.qnt).
  run squashAfterMergeTest = initWith(false)
    .then(declare("w1", 2, 0, false))
    .then(merge("w1")).expect(last.done)
    .then(strike("w1", 2, ""))
    .then(squash("w1")).expect(last.why == "valid" and not(trees.get("w1").laws.keys().contains(2)))
    .then(merge("w1")).expect(last.done and not(trees.get("main").laws.keys().contains(2)))

  /// A struck law main held active keeps the compound it held and, above it, the parent it never
  /// held active, which was struck before the law reached main (pxb8k3rpp.g), so squash leaves the
  /// law as it stands and `check` passes (inv_squashKeepsParent, silcrowClause.qnt).
  run orphanCompoundTest = initWith(false)
    .then(declare("w1", 2, 0, false))
    .then(addClause("w1", 2, false))
    .then(strike("w1", 2, "a"))
    .then(merge("w1")).expect(last.done)
    .then(strike("main", 2, ""))
    .then(squash("main")).expect(last.why == "same" and trees.get("main").laws.get(2).als.keys() == Set("a", "aa") and inv_all)
    .then(check("main")).expect(last.done)

  /// The same squash on a work branch forked after the merge, whose comparing check then passes.
  run orphanCompoundBranchTest = initWith(false)
    .then(declare("w1", 2, 0, false))
    .then(addClause("w1", 2, false))
    .then(strike("w1", 2, "a"))
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w1"))
    .then(strike("w1", 2, ""))
    .then(squash("w1")).expect(last.why == "same" and trees.get("w1").laws.get(2).als.keys() == Set("a", "aa") and inv_all)
    .then(compare("w1")).expect(last.done)

  /// A tombstone of a letter main never held active goes with squash, which no row names
  /// (fnd_tombErased, silcrowClause.qnt).
  run tombErasedTest = initWith(false)
    .then(addClause("w1", 1, false))
    .then(strike("w1", 1, "aa"))
    .then(merge("w1")).expect(last.done)
    .then(rebranch("w1"))
    .then(compress("w1", 1, "aa")).expect(last.why == "tomb")
    .then(squash("w1")).expect(last.why == "valid" and trees.get("w1").laws.get(1).als.keys() == Set("a"))
    .then(compare("w1")).expect(last.done)
}
