// -*- mode: Bluespec; -*-
/// The model of a clause and its letter (docs/decisions/model.md, pxb8k3rpp): a letter is an
/// address a reader outside the branch may hold, so the letters main held are never given again
/// while their law stays, and `squash` erases only what main's first-parent history never held
/// active, never the parent of a compound it keeps.
///
/// Alone in its file: its rules read the letters of a law, the state of that law and what main's
/// history held, and nothing of an id's rules or of a pointer, so a change to another object's
/// model reruns none of its checks (run.sh). Its laws keep the id of their first sentence, and
/// the steps of a law are its environment as the law model guarantees them (silcrowLaw.qnt): a
/// writer strikes, revives, deletes or declares a law, `compress` takes a struck law the base
/// holds struck, and `squash` erases a struck law main's history never held active. The composed
/// model (silcrow.qnt) runs these rules with the others and checks each step against the rows.

/// The rules of a clause, which the composed model runs as well. parent: squash keeps a letter
/// while a compound it keeps hangs under it (pxb8k3rpp.g, pxb8k3rpp.h). block: squash deletes an
/// erased clause whole, its attached body with it (mstqr8xqs.e). burn: a new clause takes the
/// letter after the last one its law writes or main's history held for it (p3d0xmb3t.b); without
/// it a person writes the first free letter. exempt: a comparing `check` passes a dropped letter
/// `squash` would erase (p3d0xmb3t.c). published: `compress` turns into a tombstone only a letter
/// its base holds struck (wt9yvd3gw.c).
module clause {
  import core.* from "./silcrowCore"

  /// squash keeps letter `k` of law `l` for itself: `held`, the letters main's history held
  /// active, holds it, or it and its law are live.
  pure def keptFor(held, l, k) = held.contains(k) or (l.st == "live" and stOf(l.als.get(k)) == LIVE)
  /// A compound squash keeps for itself hangs under letter `k` of law `l`.
  pure def keptCompoundUnder(held, l, k) = l.als.keys().exists(c => isUnder(c, k) and keptFor(held, l, c))
  /// The letters squash keeps of a law that stays (pxb8k3rpp.g, pxb8k3rpp.h, mstqr8xqs.f): its
  /// own, and with R.parent each that a compound it keeps hangs under.
  pure def keptLetters(held, l) =
    l.als.keys().filter(k => keptFor(held, l, k) or (R.parent and keptCompoundUnder(held, l, k)))

  /// A law after squash: its letters kept, the letters it removed, and the bodies left with no
  /// letter above them. Without R.block a removed letter leaves its body behind.
  type Folded = { als: str -> int, left: int, removed: Set[str] }

  pure def folded(keep, l) =
    LETTERS.foldl({ als: Map(), left: 0, removed: Set() }, (acc, k) =>
      if (not(l.als.keys().contains(k))) acc
      else if (keep.contains(k)) { ...acc, als: acc.als.put(k, l.als.get(k)) }
      // An erased letter goes with its body (pxb8k3rpp.g, mstqr8xqs.e).
      else { ...acc, left: acc.left + (if (R.block) 0 else bodyOf(l.als.get(k))), removed: acc.removed.union(Set(k)) })

  /// The letters a `(+)` clause of `l` may take, first the one `fix` gives: the letters after the
  /// last one the law writes or `wrote`, main's history, held for it, a compound only under a
  /// parent the law writes.
  pure def freeLetters(l, wrote) = {
    val used = range(0, LETTERS.length()).select(i => l.als.keys().contains(LETTERS[i]) or wrote.contains(LETTERS[i]))
    val after = LETTERS.slice(used.foldl(0, (acc, i) => i + 1), LETTERS.length())
      .select(k => LETTER_SET.forall(p => not(isUnder(k, p)) or l.als.keys().contains(p)))
    if (R.burn) after else LETTERS.select(k => not(l.als.keys().contains(k)))
  }

  /// An active clause on a burned letter: a letter the base holds struck or as a tombstone, or
  /// one history `als` wrote for a law the base holds that the base no longer writes. Under a
  /// struck law a letter whose text is unstruck counts too, as the parser reads it.
  pure def burnedIn(base, t, als) = LAWS.exists(n => baseHolds(base, t, n) and t.laws.get(n).als.keys().exists(k =>
    stOf(t.laws.get(n).als.get(k)) == LIVE and
      (if (base.laws.get(n).als.keys().contains(k)) stOf(base.laws.get(n).als.get(k)) != LIVE
       else als.contains(held(n, k)))))

  /// A letter the fork wrote that `t` no longer writes, unless squash would erase its clause at
  /// the point whose history held `live` active (pxb8k3rpp.j, p3d0xmb3t.c).
  pure def droppedIn(base, t, live) = LAWS.exists(n => baseHolds(base, t, n) and {
    val l = t.laws.get(n)
    base.laws.get(n).als.keys().exists(k => not(l.als.keys().contains(k)) and
      not(R.exempt and not(heldLetter(live, l, k)) and not(keptCompoundUnder(heldLetters(live, l), l, k))))
  })

  /// Why `compress <id>.<letter>` refuses letter `k` of `l`, or "tomb" when it turns it into a
  /// tombstone: `baseStruck` says the base holds it struck, `cited` that a cite names it.
  pure def compressLetterWhy(l, k, baseStruck, cited) =
    if (stOf(l.als.get(k)) == TOMB) "tombAlready"
    else if (l.st == "struck") "lawStruck"
    else if (stOf(l.als.get(k)) == LIVE) "active"
    else if (R.published and not(baseStruck)) "unpublished"
    else if (cited) "cited"
    else "tomb"

  /// Every compound the tree writes has its parent above it, whatever their states: the parser
  /// fails a compound with no parent.
  pure def parentsWritten(t) = t.laws.keys().forall(n => t.laws.get(n).als.keys().forall(k =>
    LETTER_SET.forall(p => not(isUnder(k, p)) or t.laws.get(n).als.keys().contains(p))))

  /// What a row of the model of a clause (pxb8k3rpp) reads of the base, of main's history and of
  /// the tree before the step.
  pure def clauseWhen(base, live, t, n, k) = {
    val l = if (t.laws.keys().contains(n)) Set(t.laws.get(n)) else Set()
    {
      letterHeldActive: l.exists(x => heldLetter(live, x, k)),
      letterHeldStruck: baseHoldsLetterStruck(base, t, n, k),
      lawHeldStruck: baseHoldsStruck(base, t, n),
      compound: l.exists(x => keptCompoundUnder(heldLetters(live, x), x, k)),
    }
  }

  /// A row of the model of a clause (pxb8k3rpp): the step `kind` moves a letter from state `s0` to
  /// `s1`. Row g reads a tombstone as struck, as the parser does: squash erases a tombstone main
  /// never held active (fnd_tombErased), and never one with a compound it keeps under it.
  pure def clauseRow(kind, s0, s1, c) =
    if (kind == "declare" or kind == "addClause") s0 == "absent" and s1 == "live"
    else if (kind == "strike") (s0 == "live" and s1 == "struck") or s1 == "retired"
    else if (kind == "unstrike") (s0 == "struck" and s1 == "live") or s0 == "retired"
    else if (kind == "remove") s1 == "absent"
    else if (kind == "squash")
      s1 == "absent" and not(c.letterHeldActive) and not(c.compound) and Set("struck", "tomb", "retired").contains(s0)
    else if (kind == "compress")
      (s0 == "struck" and s1 == "tomb" and c.letterHeldStruck) or (s0 == "retired" and s1 == "absent" and c.lawHeldStruck)
    else false
}

/// The clause's model on its own: the letters of one or two laws across main and work branches,
/// what `fix`, `squash`, `compress` and a comparing `check` do to them, and the law steps as
/// their environment.
module clauseModel {
  import branches.* from "./silcrowCore"
  export branches.*
  import clause.*

  /// Why `fix` refuses tree `h` of branch `b`, or "": an active clause on a burned letter
  /// (pxb8k3rpp.o).
  def fixRefusal(b, h) = if (R.revive and burnedIn(baseOf(b), h, mainAls)) "burned" else ""

  // ---- a law, as the law model moves it ----

  /// A law declared with a first clause, under the id of its sentence `v`, which `fix` refuses
  /// while the tree holds a burned letter. An id the id model refuses as taken or frozen is never
  /// declared here, so a law the base holds comes back under its own id only through the id model.
  action declare(b, n, v, body) = all {
    not(trees.get(b).laws.keys().contains(n)),
    not(frozenFor(b, mint(n, v))),
    val h = trees.get(b)
    val why = fixRefusal(b, h)
    if (why != "") commit(b, h, { ...did("declare", b, n, body, false, why, Set()), ver: v })
    else commit(b, withLaw(h, n, {
      id: mint(n, v), st: "live", ver: v, aliases: List(), als: Map("a" -> al(LIVE, if (body) 1 else 0)),
    }), { ...did("declare", b, n, body, true, "", Set()), ver: v }),
  }

  /// `compress <id>` of a struck law the base holds struck, with its clauses.
  action compressLaw(b, n) = all {
    trees.get(b).laws.keys().contains(n),
    val t = trees.get(b)
    all {
      t.laws.get(n).st == "struck", baseHoldsStruck(baseOf(b), t, n),
      commit(b, { ...t, laws: t.laws.keys().exclude(Set(n)).mapBy(x => t.laws.get(x)) },
        { ...did("compress", b, n, false, true, "removed", Set()), letter: "" }),
    },
  }

  // ---- the steps of a clause ----

  /// A `(+)` clause, then `fix`: the first letter `freeLetters` gives, or a refusal. The step says
  /// "reused" when it writes a letter that history held.
  action addClause(b, n, body) = all {
    trees.get(b).laws.keys().contains(n),
    val h = trees.get(b)
    val l = h.laws.get(n)
    val free = freeLetters(l, wroteFor(mainAls, n))
    val why = fixRefusal(b, h)
    all {
      l.st == "live", free.length() > 0,
      if (why != "") commit(b, h, { ...did("addClause", b, n, body, false, why, Set()), letter: free[0] })
      else commit(b, withLaw(h, n, { ...l, als: l.als.put(free[0], al(LIVE, if (body) 1 else 0)) }),
        { ...did("addClause", b, n, body, true, if (mainAls.contains(held(n, free[0]))) "reused" else "", Set()), letter: free[0] }),
    },
  }

  /// Strike in place, or by mistake undo a strike: letter "" is the law.
  action setStruck(b, n, k, was, now, kind) = all {
    trees.get(b).laws.keys().contains(n),
    val l = trees.get(b).laws.get(n)
    if (k == "") all { l.st == stName(was), commit(b, withLaw(trees.get(b), n, { ...l, st: stName(now) }), did(kind, b, n, false, true, "", Set())) }
    else all {
      l.als.keys().contains(k), stOf(l.als.get(k)) == was,
      commit(b, withLaw(trees.get(b), n, { ...l, als: l.als.set(k, al(now, bodyOf(l.als.get(k)))) }), did(kind, b, n, false, true, "", Set())),
    },
  }

  /// A clause deleted by hand: a law with its letters, or a letter with no compound under it.
  action remove(b, n, k) = all {
    trees.get(b).laws.keys().contains(n),
    val t = trees.get(b)
    val l = t.laws.get(n)
    if (k == "")
      commit(b, { ...t, laws: t.laws.keys().exclude(Set(n)).mapBy(x => t.laws.get(x)) }, did("remove", b, n, false, true, "", Set()))
    else all {
      l.als.keys().contains(k), not(l.als.keys().exists(c => isUnder(c, k))),
      commit(b, withLaw(t, n, { ...l, als: l.als.keys().exclude(Set(k)).mapBy(x => l.als.get(x)) }), did("remove", b, n, false, true, "", Set())),
    },
  }

  /// `compress <id>.<letter>`: a struck clause of a live law the base holds struck becomes a
  /// tombstone without its body. No cite names a letter here.
  action compress(b, n, k) = all {
    trees.get(b).laws.keys().contains(n),
    trees.get(b).laws.get(n).als.keys().contains(k),
    val t = trees.get(b)
    val l = t.laws.get(n)
    val why = compressLetterWhy(l, k, baseHoldsLetterStruck(baseOf(b), t, n, k), false)
    val s = { ...did("compress", b, n, false, why == "tomb", why, Set()), letter: k }
    if (why == "tomb") commit(b, withLaw(t, n, { ...l, als: l.als.set(k, al(TOMB, 0)) }), s)
    else commit(b, t, s),
  }

  /// `squash` against what main's first-parent history held active up to its comparison point:
  /// a struck law it never held active goes whole, as the law model erases it; a law that stays
  /// keeps the letters `keptLetters` gives. Without R.held, what the base tree holds is kept, and
  /// without R.keep a law main held active is written back as the base holds it.
  action squash(b) = {
    val t = trees.get(b)
    val live = pointOf(b).live
    val base = fork.get(b)
    val pub = t.laws.keys().mapBy(n => if (R.held) heldLaw(live, t.laws.get(n)) else baseHolds(base, t, n))
    val gone = t.laws.keys().filter(n => t.laws.get(n).st == "struck" and not(pub.get(n)))
    val folds = t.laws.keys().exclude(gone).mapBy(n => {
      val l = t.laws.get(n)
      val heldK = if (R.held) heldLetters(live, l) else if (pub.get(n)) l.als.keys().filter(k => base.laws.get(n).als.keys().contains(k)) else Set()
      folded(keptLetters(heldK, l), l)
    })
    val left = gone.fold(folds.keys().fold(t.stray, (acc, n) => acc + folds.get(n).left), (acc, n) =>
      t.laws.get(n).als.keys().fold(acc, (a, k) => a + bodyOf(t.laws.get(n).als.get(k))))
    val out = {
      laws: folds.keys().mapBy(n =>
        if (not(R.keep) and pub.get(n) and base.laws.keys().contains(n)) base.laws.get(n)
        else { ...t.laws.get(n), als: folds.get(n).als }),
      ptrs: t.ptrs, stray: if (R.block) t.stray else left,
    }
    commit(b, out, did("squash", b, 0, false, true, if (out == t) "same" else "valid", Set()))
  }

  /// What `check` fails here: a compound with no parent.
  pure def checkErrs(t) = if (parentsWritten(t)) Set() else Set("orphan")

  /// What a comparing `check` on work branch `b` adds of a clause: a live clause on a burned
  /// letter, and a letter the fork wrote that the tree dropped.
  def compareErrs(b) = {
    val base = fork.get(b)
    val t = trees.get(b)
    Set("burned", "dropped").filter(e =>
      if (e == "burned") burnedIn(base, t, point.get(b).als) else droppedIn(base, t, point.get(b).live))
  }

  action check(b) = {
    val errs = checkErrs(trees.get(b))
    observe(did("check", b, 0, false, errs.size() == 0, firstOf(errs), errs))
  }

  action compare(b) = all {
    WORK.contains(b),
    val errs = checkErrs(trees.get(b)).union(if (R.compare) compareErrs(b) else Set())
    observe(did("compare", b, 0, false, errs.size() == 0, firstOf(errs), errs)),
  }

  /// CI merges a work branch whose check and comparing check pass, which git merges cleanly and
  /// which revives no law the fork holds struck, as the law model's comparing check fails it.
  action merge(b) = all {
    WORK.contains(b),
    val base = fork.get(b)
    val work = trees.get(b)
    val m = merged(base, mainTree, work)
    val errs = checkErrs(m)
    all {
      work != base, checkErrs(work).size() == 0, clean(base, mainTree, work),
      not(R.compare) or compareErrs(b).size() == 0,
      // An if, not an or: TLC takes each side of an or in an action as its own branch, so it read
      // the law of a tree that holds none.
      LAWS.forall(n => if (baseHoldsStruck(base, work, n)) work.laws.get(n).st == "struck" else true),
      mergeTo(b, m, did("merge", b, 0, false, errs.size() == 0, firstOf(errs), errs)),
    },
  }

  action step = all {
    steps < MAX_STEPS,
    any {
      {
        nondet e = EDITED.oneOf()
        nondet n = LAWS.oneOf()
        nondet v = 0.to(MAX_VER).oneOf()
        nondet body = Bool.oneOf()
        declare(e, n, v, body)
      },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() nondet body = Bool.oneOf() addClause(e, n, body) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() nondet k = CLAUSES.oneOf() setStruck(e, n, k, LIVE, STRUCK, "strike") },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() nondet k = CLAUSES.oneOf() setStruck(e, n, k, STRUCK, LIVE, "unstrike") },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() nondet k = CLAUSES.oneOf() remove(e, n, k) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() nondet k = LETTER_SET.oneOf() compress(e, n, k) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() compressLaw(e, n) },
      { nondet b = WORK.oneOf() rebranch(b) },
      { nondet br = BRANCHES.oneOf() squash(br) },
      { nondet br = BRANCHES.oneOf() check(br) },
      { nondet b = WORK.oneOf() compare(b) },
      { nondet b = WORK.oneOf() merge(b) },
    },
  }

  // ---- invariants ----

  pure def isTool(kind) = Set("declare", "addClause", "squash", "compress").contains(kind)
  /// The steps that edit one tree.
  pure def isModelStep(kind) = isTool(kind) or Set("strike", "unstrike", "remove").contains(kind)

  /// Each step moves each letter along a row of pxb8k3rpp, or leaves its state.
  val inv_clauseModel = not(isModelStep(last.kind)) or {
    val t = acted
    LAWS.forall(n => LETTER_SET.forall(k => {
      val s0 = letterState(before, n, k)
      val s1 = letterState(t, n, k)
      s0 == s1 or clauseRow(last.kind, s0, s1, clauseWhen(stepBase, stepLive, before, n, k))
    }))
  }
  /// No new clause takes a letter main's history wrote for its law, deleted since or not.
  val inv_letterFresh = not(last.kind == "addClause" and last.why == "reused")
  /// IC1: no tool step, and no `(+)` clause `fix` letters, writes a live clause on a letter main's
  /// history held for its law, except that clause unchanged.
  val inv_heldLetterKept = not(isTool(last.kind)) or {
    val t = acted
    t.laws.keys().forall(n => not(before.laws.keys().contains(n)) or
      t.laws.get(n).als.keys().forall(k =>
        not(stOf(t.laws.get(n).als.get(k)) == LIVE and preAls.contains(held(n, k))) or
          (before.laws.get(n).als.keys().contains(k) and before.laws.get(n).als.get(k) == t.laws.get(n).als.get(k))))
  }
  /// IC3: a live compound of a live law has its parent in every tree.
  val inv_compoundHasParent = trees.keys().forall(b => {
    val t = trees.get(b)
    t.laws.keys().forall(n => t.laws.get(n).st != "live" or t.laws.get(n).als.keys().forall(k =>
      stOf(t.laws.get(n).als.get(k)) != LIVE or LETTER_SET.forall(p => not(isUnder(k, p)) or t.laws.get(n).als.keys().contains(p))))
  })
  /// IC4: a letter becomes a tombstone only along a row of pxb8k3rpp that reaches one:
  /// `compress` of a letter the base holds struck.
  val inv_tombFromPublished = not(isModelStep(last.kind)) or {
    val t = acted
    LAWS.forall(n => LETTER_SET.forall(k => {
      val s0 = letterState(before, n, k)
      val s1 = letterState(t, n, k)
      s1 != "tomb" or s0 == "tomb" or clauseRow(last.kind, s0, s1, clauseWhen(stepBase, stepLive, before, n, k))
    }))
  }
  /// `fix` never passes a tree with an active clause on a burned letter: it refuses one written
  /// by hand, and letters a new clause past every burned one (pxb8k3rpp.o, p3d0xmb3t.b).
  val inv_fixRefusesBurned = not((last.kind == "declare" or last.kind == "addClause") and last.done) or
    not(burnedIn(stepBase, acted, preAls))
  /// No squash leaves a body with no clause.
  val inv_noStray = trees.keys().forall(b => trees.get(b).stray == 0)
  /// A squash on a work branch adds no `dropped` finding to its comparing check: what squash
  /// erases at its point, a comparing check there passes (p3d0xmb3t.c, B2-1).
  val inv_squashThenCompare = not(last.kind == "squash" and last.done and last.branch != MAIN) or
    not(droppedIn(fork.get(last.branch), acted, point.get(last.branch).live)) or
      droppedIn(fork.get(last.branch), before, point.get(last.branch).live)
  /// squash never erases the parent of a compound it keeps, so `check` finds every compound
  /// under its parent after it, under a live law and under a struck one (pxb8k3rpp.g,
  /// wqhsnrn8a.b).
  val inv_squashKeepsParent = not(last.kind == "squash" and last.done) or parentsWritten(acted)
  /// The letters' part of inv_squashKeepsLive (the law model holds the law's): squash changes
  /// neither the text nor the body of a live clause of a live law.
  val inv_squashKeepsLive = not(last.kind == "squash" and last.done) or before.laws.keys().forall(n => {
    val l = before.laws.get(n)
    if (acted.laws.keys().contains(n)) l.als.keys().forall(k => l.st != "live" or stOf(l.als.get(k)) != LIVE or
      (acted.laws.get(n).als.keys().contains(k) and acted.laws.get(n).als.get(k) == l.als.get(k)))
    else true
  })
  /// The letters' part of inv_squashKeepsHeld: squash keeps, as the branch wrote it, every letter
  /// main's first-parent history held active up to its comparison point (pxb8k3rpp.h,
  /// mstqr8xqs.f).
  val inv_squashKeepsHeld = not(last.kind == "squash" and last.done) or before.laws.keys().forall(n => {
    val l = before.laws.get(n)
    not(heldLaw(stepLive, l)) or (acted.laws.keys().contains(n) and l.als.keys().forall(k => not(heldLetter(stepLive, l, k)) or
      (acted.laws.get(n).als.keys().contains(k) and acted.laws.get(n).als.get(k) == l.als.get(k))))
  })
  /// The letters' part of inv_squashErasesUnheld: under a law that stays no struck clause or
  /// tombstone main's history never held active with no compound squash keeps under it, nor such
  /// a clause of a struck law. The tree is the same whether the squash runs before the merge or
  /// after it (m2gcm2ckr.c).
  val inv_squashErasesUnheld = not(last.kind == "squash" and last.done) or acted.laws.keys().forall(n => {
    val l = acted.laws.get(n)
    l.als.keys().forall(k => keptFor(heldLetters(stepLive, l), l, k) or keptCompoundUnder(heldLetters(stepLive, l), l, k))
  })
  /// The letters' part of inv_strikeTerminal: no tool step makes a struck letter or a tombstone
  /// live again.
  val inv_strikeTerminal = not(isTool(last.kind)) or acted.laws.keys().forall(n => not(before.laws.keys().contains(n)) or {
    val b = before.laws.get(n)
    val a = acted.laws.get(n)
    a.als.keys().forall(k => not(b.als.keys().contains(k)) or stOf(b.als.get(k)) == LIVE or stOf(a.als.get(k)) != LIVE)
  })
  /// The letters' part of inv_strikeHeld: a merge leaves live no letter main held struck, as a
  /// tombstone or under a struck law.
  val inv_strikeHeld = not(last.kind == "merge") or LAWS.forall(n => not(baseHolds(mainPrev, mainTree, n)) or
    LETTER_SET.forall(k => not(Set("struck", "tomb", "retired").contains(letterState(mainPrev, n, k))) or letterState(mainTree, n, k) != "live"))

  val inv_all = and {
    inv_clauseModel, inv_letterFresh, inv_heldLetterKept, inv_compoundHasParent, inv_tombFromPublished,
    inv_fixRefusesBurned, inv_noStray, inv_squashThenCompare, inv_squashKeepsParent, inv_squashKeepsLive,
    inv_squashKeepsHeld, inv_squashErasesUnheld, inv_strikeTerminal, inv_strikeHeld,
  }
  /// What a strawman must reach: a letter harmed, a body left behind, a published letter given
  /// again. Every invariant of inv_all is such a harm.
  val inv_harm = inv_all

  // ---- findings: what the tool does today that the laws do not say, each still reached ----

  /// squash erases a tombstone main's history never held active, which no row of pxb8k3rpp
  /// names: row g erases a struck or a retired clause.
  val fnd_tombErased = not(last.kind == "squash" and last.done and before.laws.keys().exists(n =>
    before.laws.get(n).als.keys().exists(k => stOf(before.laws.get(n).als.get(k)) == TOMB and
      not(acted.laws.keys().contains(n) and acted.laws.get(n).als.keys().contains(k)))))

  // ---- witnesses: each must be reached, which quint reports as a violation ----

  /// compress turns a published struck letter with a body into a tombstone, its body deleted.
  val wit_tombstoneBody = not(last.kind == "compress" and last.why == "tomb" and
    bodyOf(before.laws.get(last.law).als.get(last.letter)) > 0)
  /// A law born on the branch and struck is deleted, its clauses with it.
  val wit_bornDeleted = not(last.kind == "squash" and last.why == "valid" and before.laws.keys().exists(n =>
    if (acted.laws.keys().contains(n)) before.laws.get(n).als.keys().exists(k => not(acted.laws.get(n).als.keys().contains(k)))
    else true))
  /// A struck letter born on the branch stays, a live compound under it.
  val wit_keptForCompound = not(last.kind == "squash" and last.done and acted.laws.keys().exists(n =>
    acted.laws.get(n).als.keys().exists(k => stOf(acted.laws.get(n).als.get(k)) == STRUCK and
      acted.laws.get(n).als.keys().exists(c => isUnder(c, k) and stOf(acted.laws.get(n).als.get(c)) == LIVE))))
  /// A letter main never held active stays above a struck compound main held active.
  val wit_keptForHeldCompound = not(last.kind == "squash" and last.done and acted.laws.keys().exists(n => {
    val l = acted.laws.get(n)
    l.als.keys().exists(k => not(heldLetter(stepLive, l, k)) and stOf(l.als.get(k)) != LIVE and
      l.als.keys().exists(c => isUnder(c, k) and stOf(l.als.get(c)) != LIVE and heldLetter(stepLive, l, c)))
  }))
  /// `fix` refuses an active clause written on a burned letter.
  val wit_burnedRefused = not(last.why == "burned" and not(last.done))
}
