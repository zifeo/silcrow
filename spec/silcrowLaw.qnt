// -*- mode: Bluespec; -*-
/// The model of a law (docs/decisions/model.md, sh08cg85f): a law is declared, struck and, much
/// later, abrogated; a strike the comparison point holds is terminal, a strike only the branch
/// holds is its writer's to undo, and `squash` erases a struck law main's first-parent history
/// never held active.
///
/// Alone in its file: its rules read the state and the sentence of a law, its base and what
/// main's history held, and nothing of a letter's or a pointer's rules, so a change to another
/// object's model reruns none of its checks (run.sh). Each law keeps one clause, and the rules of
/// an id are its environment as the id model guarantees them (silcrowId.qnt): a remint keeps the
/// old id as an alias anchor when the base declares it, so the base finds the law again, and no
/// verb gives a law an id another law carries. The composed model (silcrow.qnt) runs these rules
/// with the others and checks each step against the rows.

/// The rules of a law, which the composed model runs as well. published: `compress` waits for
/// the strike its base holds (wt9yvd3gw.c). keep: squash leaves a law main held active as the
/// branch wrote it, struck text included (mstqr8xqs.f), and accept refuses a law the base holds
/// struck whose text moved (sh08cg85f.o); without it both write the base's version back. held:
/// squash erases a struck law the first-parent history of main held active in no commit up to its
/// comparison point, the same on a branch and on main (m2gcm2ckr.c); without it squash keeps what
/// its base tree holds, main's the first parent of its last merge. compare: CI's comparing
/// `check` fails a strike its point holds and the branch undid or rewrote (sh08cg85f.g,
/// sh08cg85f.o).
module law {
  import core.* from "./silcrowCore"

  /// The fork holds law `n` struck and `t` has it live, or struck with another sentence: a
  /// published strike is terminal (sh08cg85f.o).
  pure def struckTextMoved(base, t, n) =
    if (baseHoldsStruck(base, t, n)) not(t.laws.get(n).st == "struck" and t.laws.get(n).ver == base.laws.get(n).ver)
    else false

  /// Law `n` of `t` is struck and its sentence no longer hashes its id, and the base does not
  /// hold that sentence: reworded as it was struck, not reminted by a scheme change
  /// (sh08cg85f.p).
  pure def struckMoved(base, t, n) = {
    val l = t.laws.get(n)
    l.st == "struck" and l.id != mint(n, l.ver) and not(baseHolds(base, t, n) and base.laws.get(n).ver == l.ver)
  }

  /// Why `compress <id>` refuses law `l`, or "removed" when it abrogates it: `heldStruck` says the
  /// base holds it struck, `cited` that a cite names it (wt9yvd3gw.c).
  pure def compressLawWhy(l, heldStruck, cited) =
    if (l.st == "live") "active"
    else if (R.published and not(heldStruck)) "unpublished"
    else if (cited) "cited"
    else "removed"

  /// The laws of `t` squash keeps for main's history, `pub` by law number: what main's
  /// first-parent history held active with R.held, what the base finds without it.
  pure def published(live, base, t) =
    t.laws.keys().mapBy(n => if (R.held) heldLaw(live, t.laws.get(n)) else baseHolds(base, t, n))
  /// The laws squash erases: struck, and not published (sh08cg85f.j).
  pure def erased(pub, t) = t.laws.keys().filter(n => t.laws.get(n).st == "struck" and not(pub.get(n)))

  /// The kinds of error a comparing `check` adds for a law the fork holds struck: a strike undone
  /// (revived) or its text changed (struckText).
  pure def lawCompareErrs(base, t) = Set("revived", "struckText").filter(e =>
    if (e == "revived") LAWS.exists(n => baseHoldsStruck(base, t, n) and t.laws.get(n).st == "live")
    else LAWS.exists(n => baseHoldsStruck(base, t, n) and t.laws.get(n).st == "struck" and
      t.laws.get(n).ver != base.laws.get(n).ver))

  /// A row of the model of a law (sh08cg85f): the step `kind` moves a law from state `s0` to `s1`.
  pure def lawRow(kind, s0, s1, heldActive, heldStruck) =
    if (kind == "declare") s0 == "absent" and s1 == "live"
    else if (kind == "strike") s0 == "live" and s1 == "struck"
    // Rows g and h: back to its state before the strike, which a comparing check fails once
    // the comparison point holds the strike (`compareErrs`, inv_strikeHeld).
    else if (kind == "unstrike") s0 == "struck" and s1 == "live"
    else if (kind == "remove") s1 == "absent"
    else if (kind == "squash") s0 == "struck" and s1 == "absent" and not(heldActive)
    else if (kind == "compress") s0 == "struck" and s1 == "absent" and heldStruck
    else false
}

/// The law's model on its own: laws across main and work branches, what a writer and each verb
/// do to them, each with its first clause.
module lawModel {
  import branches.* from "./silcrowCore"
  export branches.*
  import law.*

  /// A law reminted to `fresh`, its id kept as an alias anchor when `alias`, and the alias anchor
  /// of `fresh` dropped, which it carries as its id again, as the id model writes it.
  pure def reminted(l, fresh, alias) =
    { ...l, id: fresh, aliases: (if (alias) List(l.id) else List()).concat(l.aliases.select(a => a != fresh)) }
  /// The base declares the id `l` carries, so a remint keeps it as an alias anchor.
  pure def declares(base, l) = base.laws.keys().exists(k => base.laws.get(k).id == l.id)

  /// A provisional `+name` law with one letter and sentence `v`, then `fix`, which mints its id. An
  /// id the id model refuses as taken or frozen is never declared here.
  action declare(b, n, v, body) = all {
    not(trees.get(b).laws.keys().contains(n)),
    not(frozenFor(b, mint(n, v))),
    commit(b, withLaw(trees.get(b), n, {
      id: mint(n, v), st: "live", ver: v, aliases: List(), als: Map("a" -> al(LIVE, if (body) 1 else 0)),
    }), { ...did("declare", b, n, body, true, "", Set()), ver: v }),
  }

  action edit(b, n, l, kind) = commit(b, withLaw(trees.get(b), n, l), did(kind, b, n, false, true, "", Set()))

  /// Strike in place, or by mistake undo a strike.
  action setStruck(b, n, was, now, kind) = all {
    trees.get(b).laws.keys().contains(n),
    trees.get(b).laws.get(n).st == was,
    edit(b, n, { ...trees.get(b).laws.get(n), st: now }, kind),
  }

  /// A law deleted by hand, with its clause.
  action remove(b, n) = all {
    trees.get(b).laws.keys().contains(n),
    val t = trees.get(b)
    commit(b, { ...t, laws: t.laws.keys().exclude(Set(n)).mapBy(x => t.laws.get(x)) }, did("remove", b, n, false, true, "", Set())),
  }

  /// The carrying sentence reworded to version `v`, between its tildes too when struck, an
  /// earlier wording included: its id no longer matches until accept.
  action reword(b, n, v) = all {
    trees.get(b).laws.keys().contains(n),
    val l = trees.get(b).laws.get(n)
    all { v != l.ver, 0.to(MAX_VER).contains(v), edit(b, n, { ...l, ver: v }, "editLaw") },
  }

  /// `accept <id>`: a law whose sentence moved gets the id of its sentence, the base's id kept
  /// as an alias anchor. A struck law reworded as it was struck is refused (sh08cg85f.p), and a
  /// law the base holds struck whose text moved (sh08cg85f.o); without R.keep, accept writes it
  /// back as the base holds it instead. Of a struck law it takes the markers, here none.
  action accept(b, n) = all {
    trees.get(b).laws.keys().contains(n),
    addressed(trees.get(b), n),
    val t = trees.get(b)
    val l = t.laws.get(n)
    val base = baseOf(b)
    if (l.st == "struck")
      if (struckMoved(base, t, n)) commit(b, t, did("accept", b, n, false, false, "struckMoved", Set()))
      else commit(b, t, did("accept", b, n, false, true, "unmarked", Set()))
    else {
      val fresh = mint(n, l.ver)
      if (fresh == l.id) commit(b, t, did("accept", b, n, false, true, "same", Set()))
      else if (struckTextMoved(base, t, n))
        if (R.keep) commit(b, t, did("accept", b, n, false, false, "struckAtBase", Set()))
        else commit(b, withLaw(t, n, base.laws.get(n)), did("accept", b, n, false, true, "restored", Set()))
      else commit(b, withLaw(t, n, reminted(l, fresh, declares(base, l))),
        did("accept", b, n, false, true, if (declares(base, l)) "alias" else "remint", Set()))
    },
  }

  /// `accept <id> <id>`, every law of the tree in one call: a struck law reworded as it was
  /// struck refuses it, and a law to remint is accepted alone (xnsbksxv6.k).
  action acceptAll(b) = all {
    val t = trees.get(b)
    val s = did("acceptMany", b, 0, false, true,
      if (t.laws.keys().exists(n => t.laws.get(n).st == "struck")) "unmarked" else "same", Set())
    val refusal = firstWhy(t.laws.keys().mapBy(n =>
      if (t.laws.get(n).st == "struck") (if (struckMoved(baseOf(b), t, n)) "struckMoved" else "")
      else if (t.laws.get(n).id != mint(n, t.laws.get(n).ver)) "alone"
      else ""))
    all {
      t.laws.keys().size() >= 2,
      if (refusal != "") commit(b, t, { ...s, done: false, why: refusal }) else commit(b, t, s),
    },
  }

  /// `compress <id>`: a struck law the base holds struck leaves the tree with its clauses.
  action compress(b, n) = all {
    trees.get(b).laws.keys().contains(n),
    addressed(trees.get(b), n),
    val t = trees.get(b)
    val why = compressLawWhy(t.laws.get(n), baseHoldsStruck(baseOf(b), t, n), false)
    val s = { ...did("compress", b, n, false, why == "removed", why, Set()), letter: "" }
    if (why == "removed") commit(b, { ...t, laws: t.laws.keys().exclude(Set(n)).mapBy(x => t.laws.get(x)) }, s)
    else commit(b, t, s),
  }

  /// `fix --remint`: every id that does not hash its sentence is minted again, the base's id kept
  /// as an alias anchor. It refuses, and writes nothing, on a law the base holds struck whose text
  /// moved and on a struck law reworded as it was struck.
  action schemeRemint(b) = {
    val t = trees.get(b)
    val base = baseOf(b)
    val stale = t.laws.keys().filter(n => t.laws.get(n).id != mint(n, t.laws.get(n).ver))
    val out = { ...t, laws: t.laws.keys().mapBy(n =>
      if (stale.contains(n)) reminted(t.laws.get(n), mint(n, t.laws.get(n).ver), declares(base, t.laws.get(n))) else t.laws.get(n)) }
    val s = did("schemeRemint", b, 0, false, true, if (stale.size() == 0) "same" else "valid", Set())
    val refusal = firstWhy(t.laws.keys().mapBy(n =>
      if (struckTextMoved(base, t, n)) "struckAtBase"
      else if (stale.contains(n) and struckMoved(base, t, n)) "struckMoved"
      else ""))
    if (refusal != "") commit(b, t, { ...s, done: false, why: refusal }) else commit(b, out, s)
  }

  /// `squash`: a struck law main's history never held active goes, and without R.keep a law it
  /// keeps for main's history is written back as the base holds it.
  action squash(b) = {
    val t = trees.get(b)
    val base = fork.get(b)
    val pub = published(pointOf(b).live, base, t)
    val gone = erased(pub, t)
    val out = { ...t, laws: t.laws.keys().exclude(gone).mapBy(n =>
      if (not(R.keep) and pub.get(n) and base.laws.keys().contains(n)) base.laws.get(n) else t.laws.get(n)) }
    commit(b, out, did("squash", b, 0, false, true, if (out == t) "same" else "valid", Set()))
  }

  /// What `check` fails here: an id that does not hash its sentence.
  pure def checkErrs(t) =
    if (t.laws.keys().exists(n => t.laws.get(n).id != mint(n, t.laws.get(n).ver))) Set("hash") else Set()

  action check(b) = {
    val errs = checkErrs(trees.get(b))
    observe(did("check", b, 0, false, errs.size() == 0, firstOf(errs), errs))
  }

  action compare(b) = all {
    WORK.contains(b),
    val errs = checkErrs(trees.get(b)).union(if (R.compare) lawCompareErrs(fork.get(b), trees.get(b)) else Set())
    observe(did("compare", b, 0, false, errs.size() == 0, firstOf(errs), errs)),
  }

  /// CI merges a work branch whose check and comparing check pass and which git merges cleanly.
  action merge(b) = all {
    WORK.contains(b),
    val base = fork.get(b)
    val work = trees.get(b)
    val m = merged(base, mainTree, work)
    val errs = checkErrs(m)
    all {
      work != base, checkErrs(work).size() == 0, clean(base, mainTree, work),
      not(R.compare) or lawCompareErrs(base, work).size() == 0,
      mergeTo(b, m, did("merge", b, 0, false, errs.size() == 0, firstOf(errs), errs)),
    },
  }

  action step = all {
    steps < MAX_STEPS,
    any {
      {
        nondet e = EDITED.oneOf()
        nondet n = LAWS.oneOf()
        nondet body = Bool.oneOf()
        declare(e, n, 0, body)
      },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() setStruck(e, n, "live", "struck", "strike") },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() setStruck(e, n, "struck", "live", "unstrike") },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() remove(e, n) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() nondet v = 0.to(MAX_VER).oneOf() reword(e, n, v) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() accept(e, n) },
      { nondet e = EDITED.oneOf() acceptAll(e) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() compress(e, n) },
      { nondet e = EDITED.oneOf() schemeRemint(e) },
      { nondet b = WORK.oneOf() rebranch(b) },
      { nondet br = BRANCHES.oneOf() squash(br) },
      { nondet br = BRANCHES.oneOf() check(br) },
      { nondet b = WORK.oneOf() compare(b) },
      { nondet b = WORK.oneOf() merge(b) },
    },
  }

  // ---- invariants ----

  /// The steps the tool takes: `fix` (which ends `declare`), `accept` of one address or several,
  /// `fix --remint`, `squash` and `compress`.
  pure def isTool(kind) = Set("declare", "accept", "acceptMany", "schemeRemint", "squash", "compress").contains(kind)
  /// The steps that edit one tree.
  pure def isModelStep(kind) = isTool(kind) or Set("strike", "unstrike", "remove", "editLaw").contains(kind)

  /// IL1: each step moves each law along a row of sh08cg85f, or leaves its state.
  val inv_lawModel = not(isModelStep(last.kind)) or LAWS.forall(n => {
    val s0 = lawState(before, n)
    val s1 = lawState(acted, n)
    s0 == s1 or lawRow(last.kind, s0, s1, s0 != "absent" and heldLaw(stepLive, before.laws.get(n)), baseHoldsStruck(stepBase, before, n))
  })
  /// IL3: of the tool's steps, only `compress` takes a law the base holds out of the tree, one
  /// the base holds struck, and `squash` one it holds struck that main's history never held
  /// active.
  val inv_onlyCompressRemoves = not(isTool(last.kind)) or LAWS.forall(n =>
    not(baseHolds(stepBase, before, n)) or acted.laws.keys().contains(n) or
      (last.kind == "compress" and baseHoldsStruck(stepBase, before, n)) or
      (last.kind == "squash" and before.laws.get(n).st == "struck" and not(heldLaw(stepLive, before.laws.get(n)))))
  /// `accept`, of one address or several, moves no law and no letter to another state of its
  /// model, a remint (sh08cg85f.e) or an unmark (sh08cg85f.i, pxb8k3rpp.f) alike, and keeps each
  /// law's sentence and letters as the step found them: a strike the base holds is refused,
  /// never written back.
  val inv_acceptKeepsText = not(last.kind == "accept" or last.kind == "acceptMany") or LAWS.forall(n => and {
    lawState(before, n) == lawState(acted, n),
    LETTER_SET.forall(k => letterState(before, n, k) == letterState(acted, n, k)),
    lawState(acted, n) == "absent" or (acted.laws.get(n).ver == before.laws.get(n).ver and acted.laws.get(n).als == before.laws.get(n).als),
  })
  /// IL2: a tool step other than squash keeps the state, the sentence and each letter of a law
  /// the base holds, except a `compress`, which abrogates a published strike; a remint moves only
  /// its id. What squash keeps is inv_squashKeepsHeld.
  val inv_toolKeepsPublished = not(isTool(last.kind) and last.kind != "squash" and not(last.kind == "compress" and last.done)) or
    LAWS.forall(n => not(baseHolds(stepBase, before, n)) or (acted.laws.keys().contains(n) and {
      val b = before.laws.get(n)
      val a = acted.laws.get(n)
      and {
        a.st == b.st, a.ver == b.ver,
        stepBase.laws.get(n).als.keys().forall(k => not(b.als.keys().contains(k)) or a.als.get(k) == b.als.get(k)),
      }
    }))
  /// The law's part of inv_strikeTerminal (the clause model holds the letters'): no tool step
  /// makes a struck law live again.
  val inv_strikeTerminal = not(isTool(last.kind)) or acted.laws.keys().forall(n =>
    not(before.laws.keys().contains(n)) or not(before.laws.get(n).st == "struck" and acted.laws.get(n).st == "live"))
  /// The law's part of inv_squashKeepsHeld: squash keeps every law main's first-parent history
  /// held active up to its comparison point, in its state, so it never erases what a reader
  /// outside the branch held in force, before the merge or after it (sh08cg85f.j, mstqr8xqs.f).
  val inv_squashKeepsHeld = not(last.kind == "squash" and last.done) or before.laws.keys().forall(n => {
    val l = before.laws.get(n)
    not(heldLaw(stepLive, l)) or (acted.laws.keys().contains(n) and acted.laws.get(n).st == l.st)
  })
  /// The law's part of inv_squashErasesUnheld: after a squash no struck law main's history never
  /// held active is left (m2gcm2ckr.c).
  val inv_squashErasesUnheld = not(last.kind == "squash" and last.done) or acted.laws.keys().forall(n =>
    acted.laws.get(n).st == "live" or heldLaw(stepLive, acted.laws.get(n)))
  /// The law's part of inv_squashKeepsLive: squash keeps a live law as it stands.
  val inv_squashKeepsLive = not(last.kind == "squash" and last.done) or before.laws.keys().forall(n => {
    val l = before.laws.get(n)
    l.st != "live" or (acted.laws.keys().contains(n) and { ...acted.laws.get(n), als: l.als } == l)
  })
  /// The law's part of inv_strikeHeld: a merge keeps struck, with its sentence, each law main
  /// held struck. A law is the one main held when main finds it again by id or alias anchor: a
  /// law deleted and another declared under a fresh id is another law.
  val inv_strikeHeld = not(last.kind == "merge") or LAWS.forall(n =>
    not(baseHolds(mainPrev, mainTree, n)) or lawState(mainPrev, n) != "struck" or
      (lawState(mainTree, n) == "struck" and mainTree.laws.get(n).ver == mainPrev.laws.get(n).ver))

  val inv_all = and {
    inv_lawModel, inv_onlyCompressRemoves, inv_acceptKeepsText, inv_toolKeepsPublished, inv_strikeTerminal,
    inv_squashKeepsHeld, inv_squashErasesUnheld, inv_squashKeepsLive, inv_strikeHeld,
  }
  /// What a strawman must reach: a law harmed. Every invariant of inv_all is such a harm.
  val inv_harm = inv_all

  // ---- findings: what the tool does today that the laws do not say, each still reached ----

  /// A work branch merged and continued keeps its first comparison point, the commit of main
  /// its fork point holds, so its squash erases a struck law main held active through the merge
  /// (m2gcm2ckr.a): the merge after it deletes that law from main.
  val fnd_squashAfterOwnMerge = not(last.kind == "squash" and last.done and last.branch != MAIN and
    before.laws.keys().exists(n => heldLaw(preLive, before.laws.get(n)) and not(acted.laws.keys().contains(n))))

  // ---- witnesses: each must be reached, which quint reports as a violation ----

  /// A struck law removed by compress.
  val wit_removed = not(last.kind == "compress" and last.why == "removed")
  /// squash erases a struck law its base holds struck that main never held active.
  val wit_erasedHeldStruck = not(last.kind == "squash" and last.why == "valid" and before.laws.keys().exists(n =>
    baseHoldsStruck(stepBase, before, n) and not(acted.laws.keys().contains(n))))
  val wit_squashOnMain = not(last.kind == "squash" and last.branch == MAIN and last.why == "valid")
  /// `compress` refuses an active address.
  val wit_compressActive = not(last.kind == "compress" and last.why == "active")
}
