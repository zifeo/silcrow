// -*- mode: Bluespec; -*-
/// Silcrow's register across branches (README.md, "How this surfaces with git"), every object
/// together: the default branch `main` and work branches, each holding a tree of laws, their
/// lettered clauses and the pointers that name them. People edit any branch, `main` included
/// (declare, add a letter, strike, reword, add or drop a pointer, and by mistake unstrike or
/// delete); the tool runs `fix`, `accept`, `fix --remint`, `compress`, `squash`, `check` and the
/// `post-merge` hook on any branch, `squash` and `compress` on `main` with `--on-default-branch`.
/// CI merges a work branch only when its comparing `check` passes. Each rule of the tool is a
/// field of R, so a strawman drops one. The replayer (tests/replay.rs) renders every state as
/// notes and code, runs each step with the binary and compares its answer and the tree.
///
/// The composed model, alone in its file: each object's rules live in its own model, which checks
/// what that object promises on its own (silcrowLaw.qnt, silcrowClause.qnt, silcrowId.qnt,
/// silcrowPointer.qnt); this one runs them together and checks what crosses objects: that each
/// step moves each law, letter and id along a row of its model whatever the other objects do, and
/// that a merge flags a law change joined with a marker change. Its scenarios and random runs are
/// the traces the replayer runs.
///
/// What the model leaves out, which tests of the code cover: more than one project, the worktree
/// and the index apart from `HEAD` (every step commits), pins and digests, adoptions, the block of
/// `AGENTS.md`, drafts, `§!`, eject, mentions, the text of a clause, heads written by hand, and a
/// merge of two branches that each minted one id for different laws, which post-merge reports.
module silcrow {
  import branches.* from "./silcrowCore"
  export branches.*
  import law.* from "./silcrowLaw"
  import clause.* from "./silcrowClause"
  import id.* from "./silcrowId"
  import pointer.* from "./silcrowPointer"

  // ---- the graph as check reads it ----

  /// The kinds of error `check` reports on `t`, which it reads alone.
  pure def checkErrs(t) =
    pointerErrs(t).union(Set("hash", "duplicate", "orphan").filter(e =>
      if (e == "hash") t.laws.keys().exists(n => t.laws.get(n).id != mint(n, t.laws.get(n).ver))
      else if (e == "duplicate") not(uniqueNames(t))
      else not(parentsWritten(t))))

  // ---- post-merge ----

  /// A law as post-merge compares it: its sentence, tildes stripped, so a strike of the law is no
  /// change, and its live letters.
  pure def snap(l) =
    { id: l.id, ver: l.ver, live: l.als.keys().filter(k => stOf(l.als.get(k)) == LIVE) }

  /// Ids whose law, as post-merge reads it (sentence and live letters), differs from t0 to t1.
  pure def lawChanges(t0, t1) = LAWS.fold(Set(), (acc, n) => {
    val a = if (t0.laws.keys().contains(n)) Set(t0.laws.get(n)) else Set()
    val b = if (t1.laws.keys().contains(n)) Set(t1.laws.get(n)) else Set()
    val sa = a.map(l => snap(l))
    val sb = b.map(l => snap(l))
    acc.union(sa.union(sb).filter(x => not(sa.contains(x) and sb.contains(x))).map(x => x.id))
  })

  /// Ids named by a marker file that changed from t0 to t1.
  pure def landChanges(t0, t1) = LAND_SLOTS.fold(Set(), (acc, s) => {
    val a = if (t0.ptrs.keys().contains(s)) Set(t0.ptrs.get(s)) else Set()
    val b = if (t1.ptrs.keys().contains(s)) Set(t1.ptrs.get(s)) else Set()
    if (a == b) acc else acc.union(a.union(b).map(p => idOf(p)))
  })

  pure def collides(base, left, right) =
    lawChanges(base, left).intersect(landChanges(base, right)).size() > 0 or
      lawChanges(base, right).intersect(landChanges(base, left)).size() > 0

  // ---- people, on any branch ----

  /// Why `fix` refuses tree `h` of branch `b`, minting `fresh` when it is not 0, or "": a duplicate
  /// id, an alias anchor of another law or a taken id, then an active clause on a burned letter
  /// (pxb8k3rpp.o).
  def fixRefusal(b, h, fresh) = {
    val idWhy = if (fresh != 0) mintRefusal(h, fresh, frozenFor(b, fresh)) else ""
    if (idWhy != "") idWhy
    else if (R.revive and burnedIn(baseOf(b), h, mainAls)) "burned"
    else ""
  }

  /// A provisional `+name` law with one letter and sentence `v`, then `fix`, which mints its id
  /// and rewrites every pointer on an alias anchor to the current id, or refuses.
  action declare(b, n, v, body) = all {
    not(trees.get(b).laws.keys().contains(n)),
    val h = trees.get(b)
    val why = fixRefusal(b, h, mint(n, v))
    if (why != "") commit(b, h, { ...did("declare", b, n, body, false, why, Set()), ver: v })
    else commit(b, follow(withLaw(h, n, {
      id: mint(n, v), st: "live", ver: v, aliases: List(), als: Map("a" -> al(LIVE, if (body) 1 else 0)),
    })), { ...did("declare", b, n, body, true, "", Set()), ver: v }),
  }

  /// Edit law `n` of branch `b` by hand; the step is done. The world pins it with `fix`, which
  /// also rewrites each pointer on an alias anchor.
  action edit(b, n, l, kind, flag) =
    commit(b, follow(withLaw(trees.get(b), n, l)), did(kind, b, n, flag, true, "", Set()))

  /// A `(+)` clause, then `fix`: the first letter `freeLetters` gives. The step says "reused"
  /// when it writes a letter that history held. `fix` refuses as it does for `declare`.
  action addClause(b, n, body) = all {
    trees.get(b).laws.keys().contains(n),
    val h = trees.get(b)
    val l = h.laws.get(n)
    val free = freeLetters(l, wroteFor(mainAls, n))
    val why = fixRefusal(b, h, 0)
    all {
      l.st == "live", free.length() > 0,
      if (why != "") commit(b, h, { ...did("addClause", b, n, body, false, why, Set()), letter: free[0] })
      else commit(b, follow(withLaw(h, n, { ...l, als: l.als.put(free[0], al(LIVE, if (body) 1 else 0)) })),
        { ...did("addClause", b, n, body, true, if (mainAls.contains(held(n, free[0]))) "reused" else "", Set()), letter: free[0] }),
    },
  }

  /// Strike in place, or by mistake undo a strike: letter "" is the law.
  action setStruck(b, n, k, was, now, kind) = all {
    trees.get(b).laws.keys().contains(n),
    val l = trees.get(b).laws.get(n)
    if (k == "") all { l.st == stName(was), edit(b, n, { ...l, st: stName(now) }, kind, false) }
    else all {
      l.als.keys().contains(k), stOf(l.als.get(k)) == was,
      edit(b, n, { ...l, als: l.als.set(k, al(now, bodyOf(l.als.get(k)))) }, kind, false),
    },
  }

  action strike(b, n, k) = setStruck(b, n, k, LIVE, STRUCK, "strike")
  action unstrike(b, n, k) = setStruck(b, n, k, STRUCK, LIVE, "unstrike")

  /// A clause deleted by hand: a law with its letters, or a letter with no compound under it.
  action remove(b, n, k) = all {
    trees.get(b).laws.keys().contains(n),
    val t = trees.get(b)
    val l = t.laws.get(n)
    if (k == "")
      commit(b, follow({ ...t, laws: t.laws.keys().exclude(Set(n)).mapBy(x => t.laws.get(x)) }), did("remove", b, n, false, true, "", Set()))
    else all {
      l.als.keys().contains(k), not(l.als.keys().exists(c => isUnder(c, k))),
      edit(b, n, { ...l, als: l.als.keys().exclude(Set(k)).mapBy(x => l.als.get(x)) }, "remove", false),
    },
  }

  /// The carrying sentence reworded to version `v`, between its tildes too when struck, an
  /// earlier wording or the shared one included: its id no longer matches until accept, which
  /// then takes back the alias anchor of that wording (n78k6apjw.e).
  action reword(b, n, v) = all {
    trees.get(b).laws.keys().contains(n),
    val l = trees.get(b).laws.get(n)
    all { v != l.ver, VERS.contains(v), edit(b, n, { ...l, ver: v }, "editLaw", false) },
  }

  action editLaw(b, n) = all {
    trees.get(b).laws.keys().contains(n),
    reword(b, n, trees.get(b).laws.get(n).ver + 1),
  }

  /// A marker (code) or a cite (a note) naming the law's id as written now.
  action addPointer(b, slot, n, k) = all {
    val t = trees.get(b)
    all {
      t.laws.keys().contains(n), not(t.ptrs.keys().contains(slot)),
      k == "" or (slotKind(slot) == "land" and t.laws.get(n).als.keys().contains(k)),
      commit(b, follow({ ...t, ptrs: t.ptrs.put(slot, ptr(t.laws.get(n).id, k)) }),
        did("addPointer", b, n, false, true, "", Set())),
    },
  }

  action removePointer(b, slot) = all {
    val t = trees.get(b)
    all {
      t.ptrs.keys().contains(slot),
      commit(b, follow(without(t, Set(slot))), did("removePointer", b, 0, false, true, "", Set())),
    },
  }

  // ---- the tool ----

  /// `accept <id>`: a law whose sentence moved gets the id of its sentence, every pointer
  /// follows, and an id the base declares stays as an alias anchor. A law the base holds struck
  /// is refused (sh08cg85f.o), then an id another law carries or keeps (cmx8g7zp2.a,
  /// cmx8g7zp2.d), then a taken id (cmx8g7zp2.b). Without R.keep, accept writes a law the base
  /// holds struck back as the base holds it instead.
  action accept(b, n) = all {
    trees.get(b).laws.keys().contains(n),
    addressed(trees.get(b), n),
    val t = trees.get(b)
    val l = t.laws.get(n)
    val base = baseOf(b)
    if (l.st == "struck")
      if (struckMoved(base, t, n)) commit(b, t, did("accept", b, n, false, false, "struckMoved", Set()))
      else unmark(b, n, "")
    else {
      val fresh = mint(n, l.ver)
      val alias = keepsAlias(base, l)
      val why = remintRefusal(t, n, fresh, frozenFor(b, fresh))
      if (fresh == l.id) commit(b, t, did("accept", b, n, false, true, "same", Set()))
      else if (struckTextMoved(base, t, n))
        if (R.keep) commit(b, t, did("accept", b, n, false, false, "struckAtBase", Set()))
        else commit(b, withLaw(t, n, base.laws.get(n)), did("accept", b, n, false, true, "restored", Set()))
      else if (why != "") commit(b, t, did("accept", b, n, false, false, why, Set()))
      else commit(b, { laws: t.laws.put(n, reminted(l, fresh, alias)), ptrs: renamed(t.ptrs, Map(l.id -> fresh)), stray: t.stray },
        did("accept", b, n, false, true, if (alias) "alias" else "remint", Set()))
    },
  }

  /// `accept <id>` on a struck law, or `accept <id>.<letter>` on a struck clause or a clause of a
  /// struck law: its markers go, and its text stays wherever it runs (a74wk4ecd, sh08cg85f.i,
  /// pxb8k3rpp.f). A struck law reworded as it was struck is refused first (sh08cg85f.p).
  action unmark(b, n, k) = {
    val t = trees.get(b)
    commit(b, without(t, naming(t, t.laws.get(n), k, true)),
      { ...did("accept", b, n, false, true, "unmarked", Set()), letter: k })
  }

  /// `accept <id>.<letter>`: on a struck clause or a clause of a struck law its markers go, and
  /// on an active clause its pins are taken as they stand.
  action acceptClause(b, n, k) = all {
    trees.get(b).laws.keys().contains(n),
    addressed(trees.get(b), n),
    trees.get(b).laws.get(n).als.keys().contains(k),
    val t = trees.get(b)
    val l = t.laws.get(n)
    if (l.st == "struck" or stOf(l.als.get(k)) != LIVE)
      if (struckMoved(baseOf(b), t, n)) commit(b, t, { ...did("accept", b, n, false, false, "struckMoved", Set()), letter: k })
      else unmark(b, n, k)
    else commit(b, t, { ...did("accept", b, n, false, true, "same", Set()), letter: k }),
  }

  /// `accept <id> <id>`, every law of the tree in one call: each struck law loses its markers
  /// as `accept <id>` takes them, and a live law whose id matches its sentence is re-pinned. A
  /// law to remint is accepted alone, so the call refuses and writes nothing (xnsbksxv6.k).
  action acceptAll(b) = all {
    val t = trees.get(b)
    val struck = t.laws.keys().filter(n => t.laws.get(n).st == "struck")
    val gone = t.ptrs.keys().filter(s => slotKind(s) == "land" and
      struck.exists(n => names(t.laws.get(n), idOf(t.ptrs.get(s)))))
    val s = did("acceptMany", b, 0, false, true, if (struck.size() > 0) "unmarked" else "same", Set())
    // Each address in turn, by law number, and the first that fails stops the call.
    val refusal = firstWhy(t.laws.keys().mapBy(n =>
      if (t.laws.get(n).st == "struck") (if (struckMoved(baseOf(b), t, n)) "struckMoved" else "")
      else if (t.laws.get(n).id != mint(n, t.laws.get(n).ver)) "alone"
      else ""))
    all {
      t.laws.keys().size() >= 2,
      if (refusal != "") commit(b, t, { ...s, done: false, why: refusal })
      else commit(b, without(t, gone), s),
    },
  }

  /// `compress <id>` or `compress <id>.<letter>` on a work branch, or on main with
  /// `--on-default-branch`, where `HEAD` is the base: a struck law the base holds struck leaves
  /// the tree with its markers, refused while a cite names it, and a struck clause of a live law
  /// the base holds struck becomes a tombstone without its body, its markers gone. An active
  /// address, a tombstone and a clause of a struck law are refused (wt9yvd3gw.c).
  action compress(b, n, k) = all {
    trees.get(b).laws.keys().contains(n),
    k == "" or trees.get(b).laws.get(n).als.keys().contains(k),
    val t = trees.get(b)
    val l = t.laws.get(n)
    val base = baseOf(b)
    val cited = naming(t, l, k, false).exists(x => slotKind(x) == "cite")
    val unmarked = without(t, naming(t, l, k, true))
    val why = if (k == "") compressLawWhy(l, baseHoldsStruck(base, t, n), cited)
      else compressLetterWhy(l, k, baseHoldsLetterStruck(base, t, n, k), cited)
    val s = { ...did("compress", b, n, false, true, why, Set()), letter: k }
    all {
      addressed(t, n),
      if (why == "removed") commit(b, { ...unmarked, laws: t.laws.keys().exclude(Set(n)).mapBy(x => t.laws.get(x)) }, s)
      else if (why == "tomb") commit(b, withLaw(unmarked, n, { ...l, als: l.als.set(k, al(TOMB, 0)) }), s)
      else commit(b, t, { ...s, done: false }),
    },
  }

  /// `fix --remint`: every id that does not hash its sentence is minted again, and an id the base
  /// declares stays as an alias anchor, as accept keeps it. It refuses, and writes nothing, as it
  /// reads each law in turn: a law the base holds struck whose text moved, which it reads for
  /// every law, a struck law reworded as it was struck, and an id a law keeping its id carries or
  /// an earlier law mints; then an alias anchor of a law, then a taken id.
  action schemeRemint(b) = {
    val t = trees.get(b)
    val base = baseOf(b)
    val r = schemeRemintOf(t, base)
    val remap = r.stale.map(n => t.laws.get(n).id).mapBy(x => r.fresh.get(lowest(r.stale.filter(n => t.laws.get(n).id == x))))
    val s = did("schemeRemint", b, 0, false, true, if (r.stale.size() == 0) "same" else "valid", Set())
    val refusal = firstWhy(t.laws.keys().mapBy(n =>
      if (struckTextMoved(base, t, n)) "struckAtBase"
      else if (not(r.stale.contains(n))) ""
      else if (struckMoved(base, t, n)) "struckMoved"
      else if (r.dup.contains(n)) "duplicate"
      else ""))
    if (refusal != "") commit(b, t, { ...s, done: false, why: refusal })
    else if (r.aliasTaken) commit(b, t, { ...s, done: false, why: "aliasTaken" })
    else if (R.frozen and r.minting.exists(n => frozenFor(b, r.fresh.get(n))))
      commit(b, t, { ...s, done: false, why: "frozen" })
    else commit(b, { ...r.out, ptrs: renamed(t.ptrs, remap) }, s)
  }

  /// squash: the tree it writes from what main's first-parent history held active (`live`) and
  /// the base, and the laws and letters it erases: a struck law it never held active, with its
  /// clauses (sh08cg85f.j); of a law that stays, what `keptLetters` drops (pxb8k3rpp.g). Without
  /// R.held, what the base tree holds is kept: a law it finds, with the letters it writes.
  pure def squashed(live, base, t) = {
    val pub = published(live, base, t)
    val gone = erased(pub, t)
    val folds = t.laws.keys().exclude(gone).mapBy(n => {
      val l = t.laws.get(n)
      val heldK = if (R.held) heldLetters(live, l)
        else if (pub.get(n)) l.als.keys().filter(k => base.laws.get(n).als.keys().contains(k)) else Set()
      folded(keptLetters(heldK, l), l)
    })
    val left = gone.fold(folds.keys().fold(t.stray, (acc, n) => acc + folds.get(n).left), (acc, n) =>
      t.laws.get(n).als.keys().fold(acc, (a, k) => a + bodyOf(t.laws.get(n).als.get(k))))
    {
      tree: {
        laws: folds.keys().mapBy(n =>
          if (not(R.keep) and pub.get(n) and base.laws.keys().contains(n)) base.laws.get(n)
          else { ...t.laws.get(n), als: folds.get(n).als }),
        ptrs: t.ptrs,
        stray: if (R.block) t.stray else left,
      },
      dangles: dangles(t, gone, folds.keys().mapBy(n => folds.get(n).removed)),
    }
  }

  /// `squash` on a work branch, or on main with `--on-default-branch`, against what main's
  /// first-parent history held active up to its comparison point: on main `HEAD`, on a branch
  /// the newest commit of that history its fork point holds (m2gcm2ckr.a).
  action squash(b) = {
    val t = trees.get(b)
    val q = squashed(pointOf(b).live, fork.get(b), t)
    val out = if (q.dangles) t else q.tree
    commit(b, out, did("squash", b, 0, false, not(q.dangles), if (q.dangles) "dangling" else if (out == t) "same" else "valid", Set()))
  }

  /// The kinds of error a comparing `check` on work branch `b` adds to `check`'s: a strike
  /// undone (revived) or its text changed (struckText), a live clause on a burned letter
  /// (burned), a letter the fork wrote that the tree dropped (dropped), and a head the fork and
  /// the point do not declare whose id main's history held up to the point (taken).
  def compareErrs(b) = {
    val base = fork.get(b)
    val t = trees.get(b)
    val p = point.get(b)
    lawCompareErrs(base, t).union(Set("burned", "dropped", "taken").filter(e =>
      if (e == "burned") burnedIn(base, t, p.als)
      else if (e == "dropped") droppedIn(base, t, p.live)
      else t.laws.keys().exists(n => {
        val x = t.laws.get(n).id
        not(namedIn(base, x)) and not(p.names.contains(x)) and p.ids.contains(x)
      })))
  }

  /// `check` on any branch: the tree alone.
  action check(b) = {
    val errs = checkErrs(trees.get(b))
    observe(did("check", b, 0, false, errs.size() == 0, firstOf(errs), errs))
  }

  /// CI's comparing `check` on a work branch, against its fork point: `check`'s errors and, under
  /// R.compare, what the comparison adds.
  action compare(b) = all {
    WORK.contains(b),
    val errs = checkErrs(trees.get(b)).union(if (R.compare) compareErrs(b) else Set())
    observe(did("compare", b, 0, false, errs.size() == 0, firstOf(errs), errs)),
  }

  /// CI merges a work branch whose check and comparing check pass and which git merges cleanly;
  /// post-merge then checks main and looks for a collision. A merge whose two sides minted one id
  /// for two laws is left out. join: post-merge joins a law change and a marker change on the id
  /// across every file either parent changed (dveb6b5vj.a).
  action merge(b) = all {
    WORK.contains(b),
    val base = fork.get(b)
    val work = trees.get(b)
    val m = merged(base, mainTree, work)
    val hit = collides(base, mainTree, work)
    val errs = checkErrs(m).union(if (R.join and hit) Set("collision") else Set())
    all {
      work != base, checkErrs(work).size() == 0, clean(base, mainTree, work), uniqueNames(m),
      not(R.compare) or compareErrs(b).size() == 0,
      mergeTo(b, m, did("merge", b, 0, hit, errs.size() == 0, firstOf(errs), errs)),
    },
  }

  /// Each verb binds only the choices it reads: bound once for every verb, they made TLC run each
  /// verb once per choice of every other, about 14 times the work for the same states.
  action step = all {
    steps < MAX_STEPS,
    any {
      {
        nondet e = EDITED.oneOf()
        nondet n = LAWS.oneOf()
        nondet dv = Set(0).union(SHARING).oneOf()
        nondet body = Bool.oneOf()
        declare(e, n, dv, body)
      },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() nondet body = Bool.oneOf() addClause(e, n, body) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() nondet k = CLAUSES.oneOf() strike(e, n, k) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() nondet k = CLAUSES.oneOf() unstrike(e, n, k) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() nondet k = CLAUSES.oneOf() remove(e, n, k) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() nondet v = VERS.oneOf() reword(e, n, v) },
      {
        nondet e = EDITED.oneOf()
        nondet slot = SLOTS.oneOf()
        nondet n = LAWS.oneOf()
        nondet k = CLAUSES.oneOf()
        addPointer(e, slot, n, k)
      },
      { nondet e = EDITED.oneOf() nondet slot = SLOTS.oneOf() removePointer(e, slot) },
      { nondet b = WORK.oneOf() rebranch(b) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() accept(e, n) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() nondet c = LETTER_SET.oneOf() acceptClause(e, n, c) },
      { nondet e = EDITED.oneOf() acceptAll(e) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() nondet k = CLAUSES.oneOf() compress(e, n, k) },
      { nondet e = EDITED.oneOf() schemeRemint(e) },
      { nondet br = BRANCHES.oneOf() squash(br) },
      { nondet br = BRANCHES.oneOf() check(br) },
      { nondet b = WORK.oneOf() compare(b) },
      { nondet b = WORK.oneOf() merge(b) },
    },
  }

  // ---- invariants: what crosses objects ----

  /// The steps the tool takes: `fix` (which ends `declare` and `addClause`), `accept` of one
  /// address or several, `fix --remint`, `squash` and `compress`.
  pure def isTool(kind) = Set("declare", "accept", "acceptMany", "schemeRemint", "squash", "compress").contains(kind)
  /// The steps that edit one tree.
  pure def isModelStep(kind) = isTool(kind) or
    Set("addClause", "strike", "unstrike", "remove", "editLaw", "addPointer", "removePointer").contains(kind)

  /// A merge where one parent changed a law and the other a marker of its id is flagged.
  val inv_mergeFlagged = not(last.kind == "merge" and last.flag) or (not(last.done) and last.errs.contains("collision"))
  /// IL1: each step of every object together moves each law along a row of sh08cg85f, or leaves
  /// its state: the law model's rows hold whatever the letters, ids and pointers do.
  val inv_lawModel = not(isModelStep(last.kind)) or LAWS.forall(n => {
    val s0 = lawState(before, n)
    val s1 = lawState(acted, n)
    s0 == s1 or lawRow(last.kind, s0, s1, s0 != "absent" and heldLaw(stepLive, before.laws.get(n)), baseHoldsStruck(stepBase, before, n))
  })
  /// Each step of every object together moves each letter along a row of pxb8k3rpp, or leaves
  /// its state.
  val inv_clauseModel = not(isModelStep(last.kind)) or LAWS.forall(n => LETTER_SET.forall(k => {
    val s0 = letterState(before, n, k)
    val s1 = letterState(acted, n, k)
    s0 == s1 or clauseRow(last.kind, s0, s1, clauseWhen(stepBase, stepLive, before, n, k))
  }))
  /// Each step of every object together moves each id along a row of n78k6apjw, or leaves its
  /// state.
  val inv_idModel = not(isModelStep(last.kind)) or {
    val h = hist.union(idsOf(preMain))
    idsOf(before).union(idsOf(acted)).forall(x => {
      val s0 = idState(before, x, h)
      val s1 = idState(acted, x, h)
      val n = if (holder(before, x) != 0) holder(before, x) else holder(acted, x)
      s0 == s1 or idRow(last.kind, s0, s1, stepBase.laws.keys().exists(m => stepBase.laws.get(m).id == x),
        n != 0 and before.laws.keys().contains(n) and heldLaw(stepLive, before.laws.get(n)), namedIn(preMain, x))
    })
  }

  val inv_all = and { inv_mergeFlagged, inv_lawModel, inv_clauseModel, inv_idModel }
  /// What a strawman must reach: a collision merged silently, or an object moved off its rows.
  val inv_harm = inv_all

  // ---- witnesses: each must be reached, which quint reports as a violation ----

  val wit_collision = not(last.kind == "merge" and last.why == "collision")
  /// A comparing check fails what a plain check passes.
  val wit_compareFails = not(last.kind == "compare" and last.errs.exclude(Set("hash", "unresolved", "struck")).size() > 0)
  /// A step on main by hand, then a squash there with no merge before it.
  val wit_editOnMain = not(last.branch == MAIN and Set("strike", "addClause", "declare").contains(last.kind) and last.done)
}
