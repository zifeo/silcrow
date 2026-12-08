// -*- mode: Bluespec; -*-
/// The model of a pointer (docs/decisions/model.md, tavfa9ps9): a cite or a marker names an
/// address, and what `check` and each verb do with it follows from the state of that address, not
/// from the verb: a remint moves every pointer to the new id, `accept` of a struck address takes
/// its markers, `compress` takes its markers and refuses while a cite names it, and `squash`
/// refuses while a pointer names what it would erase.
///
/// Alone in its file: its rules read the pointers and the address each names, and nothing of the
/// rules that decide an address's state, so a change to another object's model reruns none of its
/// checks (run.sh). Those decisions are its environment: a writer moves laws and letters freely,
/// a remint gives a live law the id of its sentence and keeps the base's id as an alias anchor,
/// and a squash may erase any struck law, struck letter or tombstone, one per step, which covers
/// whatever the law and clause models erase. The composed model (silcrow.qnt) runs these rules
/// with the others.

/// The rules of a pointer, which the composed model runs as well. dangling: squash refuses while
/// a pointer names a clause it would erase (mstqr8xqs.g). follow: a remint rewrites every pointer
/// to the new id (tavfa9ps9.g).
module pointer {
  import core.* from "./silcrowCore"

  /// What a pointer names: "none", or the law's or the clause's st.
  pure def target(t, p) = {
    val n = holder(t, idOf(p))
    val k = letterOf(p)
    if (n == 0) "none"
    else if (k == "") t.laws.get(n).st
    else if (not(t.laws.get(n).als.keys().contains(k))) "none"
    else if (t.laws.get(n).st != "live") "struck"
    else stName(stOf(t.laws.get(n).als.get(k)))
  }

  /// The kinds of error `check` reports of a pointer: one that names nothing, and a marker on a
  /// struck address.
  pure def pointerErrs(t) = {
    val targets = t.ptrs.keys().map(s => { kind: slotKind(s), at: target(t, t.ptrs.get(s)) })
    Set("unresolved", "struck").filter(e =>
      if (e == "unresolved") targets.exists(x => x.at == "none")
      else targets.exists(x => x.kind == "land" and x.at != "none" and x.at != "live"))
  }

  /// A pointer on an alias anchor, as `fix` rewrites it: on the id the law that keeps it carries
  /// now (tavfa9ps9.f).
  pure def current(t, p) = {
    val keepers = t.laws.keys().filter(n => has(t.laws.get(n).aliases, idOf(p)))
    if (keepers.size() > 0) ptr(t.laws.get(lowest(keepers)).id, letterOf(p)) else p
  }
  pure def follow(t) = { ...t, ptrs: t.ptrs.keys().mapBy(s => current(t, t.ptrs.get(s))) }

  /// Every pointer on an old id of `remap` moved to its new id at once, with R.follow.
  pure def renamed(ptrs, remap) =
    if (not(R.follow)) ptrs
    else ptrs.keys().mapBy(s => if (remap.keys().contains(idOf(ptrs.get(s)))) ptr(remap.get(idOf(ptrs.get(s))), letterOf(ptrs.get(s))) else ptrs.get(s))

  /// The slots of `t` whose pointer names law `l`, or its letter `k` when `k` is not "", and
  /// that are markers when `land`.
  pure def naming(t, l, k, land) = t.ptrs.keys().filter(s => names(l, idOf(t.ptrs.get(s))) and
    (k == "" or letterOf(t.ptrs.get(s)) == k) and (not(land) or slotKind(s) == "land"))
  /// `t` without the pointers of `slots`.
  pure def without(t, slots) = { ...t, ptrs: t.ptrs.keys().exclude(slots).mapBy(s => t.ptrs.get(s)) }

  /// A pointer of `t` names a law of `gone` or a letter `removed` takes from its law, so squash
  /// refuses with R.dangling (tavfa9ps9.j).
  pure def dangles(t, gone, removed) = R.dangling and t.ptrs.keys().exists(s => {
    val p = t.ptrs.get(s)
    val n = holder(t, idOf(p))
    if (n == 0) false
    else if (gone.contains(n)) true
    else letterOf(p) != "" and removed.keys().contains(n) and removed.get(n).contains(letterOf(p))
  })
}

/// The pointer's model on its own: markers and cites across main and a work branch, the
/// addresses they name, and what each verb does to them.
module pointerModel {
  import branches.* from "./silcrowCore"
  export branches.*
  import pointer.*

  /// A tree step by a writer, which `fix` ends by rewriting each pointer on an alias anchor.
  action edit(b, t, kind, n) = commit(b, follow(t), did(kind, b, n, false, true, "", Set()))

  /// A law declared, which `fix` refuses on an id the id model refuses as taken or frozen.
  action declare(b, n) = all {
    not(trees.get(b).laws.keys().contains(n)),
    not(frozenFor(b, mint(n, 0))),
    commit(b, follow(withLaw(trees.get(b), n, { id: mint(n, 0), st: "live", ver: 0, aliases: List(), als: Map("a" -> al(LIVE, 0)) })),
      did("declare", b, n, false, true, "", Set())),
  }

  /// A clause on the first letter the law does not write, a compound only under its parent.
  action addClause(b, n) = all {
    trees.get(b).laws.keys().contains(n),
    val l = trees.get(b).laws.get(n)
    val free = LETTERS.select(k => not(l.als.keys().contains(k)) and LETTER_SET.forall(p => not(isUnder(k, p)) or l.als.keys().contains(p)))
    all { l.st == "live", free.length() > 0, edit(b, withLaw(trees.get(b), n, { ...l, als: l.als.put(free[0], al(LIVE, 0)) }), "addClause", n) },
  }

  /// A writer strikes a law or a letter, or undoes a strike: letter "" is the law.
  action setStruck(b, n, k, was, now, kind) = all {
    trees.get(b).laws.keys().contains(n),
    val l = trees.get(b).laws.get(n)
    if (k == "") all { l.st == stName(was), edit(b, withLaw(trees.get(b), n, { ...l, st: stName(now) }), kind, n) }
    else all {
      l.als.keys().contains(k), stOf(l.als.get(k)) == was,
      edit(b, withLaw(trees.get(b), n, { ...l, als: l.als.set(k, al(now, 0)) }), kind, n),
    },
  }

  /// A writer rewords a law: its id no longer matches until a remint.
  action reword(b, n) = all {
    trees.get(b).laws.keys().contains(n),
    val l = trees.get(b).laws.get(n)
    all { l.ver < MAX_VER, edit(b, withLaw(trees.get(b), n, { ...l, ver: l.ver + 1 }), "editLaw", n) },
  }

  /// A marker (code) or a cite (a note) naming the law's id as written now.
  action addPointer(b, slot, n, k) = all {
    val t = trees.get(b)
    all {
      t.laws.keys().contains(n), not(t.ptrs.keys().contains(slot)),
      k == "" or (slotKind(slot) == "land" and t.laws.get(n).als.keys().contains(k)),
      edit(b, { ...t, ptrs: t.ptrs.put(slot, ptr(t.laws.get(n).id, k)) }, "addPointer", n),
    },
  }

  action removePointer(b, slot) = all {
    trees.get(b).ptrs.keys().contains(slot),
    edit(b, without(trees.get(b), Set(slot)), "removePointer", 0),
  }

  /// A live law reminted to the id of its sentence, the base's id kept as an alias anchor, as
  /// the id model writes it.
  pure def reminted(base, l, fresh) = {
    val alias = base.laws.keys().exists(k => base.laws.get(k).id == l.id)
    { ...l, id: fresh, aliases: (if (alias) List(l.id) else List()).concat(l.aliases.select(a => a != fresh)) }
  }

  /// `accept <id>`: of a struck law, its markers go (tavfa9ps9.h); of a live law whose sentence
  /// moved, a remint, every pointer following it (tavfa9ps9.g).
  action accept(b, n) = all {
    trees.get(b).laws.keys().contains(n),
    addressed(trees.get(b), n),
    val t = trees.get(b)
    val l = t.laws.get(n)
    val fresh = mint(n, l.ver)
    if (l.st == "struck")
      commit(b, without(t, naming(t, l, "", true)), did("accept", b, n, false, true, "unmarked", Set()))
    else if (fresh == l.id) commit(b, t, did("accept", b, n, false, true, "same", Set()))
    else commit(b, { ...withLaw(t, n, reminted(baseOf(b), l, fresh)), ptrs: renamed(t.ptrs, Map(l.id -> fresh)) },
      did("accept", b, n, false, true, "remint", Set())),
  }

  /// `accept <id>.<letter>` on a struck clause or a clause of a struck law: its markers go.
  action acceptClause(b, n, k) = all {
    trees.get(b).laws.keys().contains(n),
    addressed(trees.get(b), n),
    trees.get(b).laws.get(n).als.keys().contains(k),
    val t = trees.get(b)
    val l = t.laws.get(n)
    if (l.st == "struck" or stOf(l.als.get(k)) != LIVE)
      commit(b, without(t, naming(t, l, k, true)), { ...did("accept", b, n, false, true, "unmarked", Set()), letter: k })
    else commit(b, t, { ...did("accept", b, n, false, true, "same", Set()), letter: k }),
  }

  /// `accept <id> <id>`, every law of the tree in one call: each struck law loses its markers.
  action acceptAll(b) = all {
    val t = trees.get(b)
    val struck = t.laws.keys().filter(n => t.laws.get(n).st == "struck")
    val gone = t.ptrs.keys().filter(s => slotKind(s) == "land" and struck.exists(n => names(t.laws.get(n), idOf(t.ptrs.get(s)))))
    all {
      t.laws.keys().size() >= 2,
      commit(b, without(t, gone), did("acceptMany", b, 0, false, true, if (struck.size() > 0) "unmarked" else "same", Set())),
    },
  }

  /// `fix --remint`: every stale id minted again, every pointer following it.
  action schemeRemint(b) = {
    val t = trees.get(b)
    val stale = t.laws.keys().filter(n => t.laws.get(n).id != mint(n, t.laws.get(n).ver))
    val laws = t.laws.keys().mapBy(n => if (stale.contains(n)) reminted(baseOf(b), t.laws.get(n), mint(n, t.laws.get(n).ver)) else t.laws.get(n))
    val remap = stale.map(n => t.laws.get(n).id).mapBy(x => mint(lowest(stale.filter(n => t.laws.get(n).id == x)), t.laws.get(lowest(stale.filter(n => t.laws.get(n).id == x))).ver))
    commit(b, { ...t, laws: laws, ptrs: renamed(t.ptrs, remap) },
      did("schemeRemint", b, 0, false, true, if (stale.size() == 0) "same" else "valid", Set()))
  }

  /// `compress <id>` or `compress <id>.<letter>`: a struck law the base holds struck leaves the
  /// tree with its markers, refused while a cite names it, and a struck clause of a live law the
  /// base holds struck becomes a tombstone, its markers gone (tavfa9ps9.k, tavfa9ps9.l). Without
  /// R.published it acts on a strike the base does not hold.
  action compress(b, n, k) = all {
    trees.get(b).laws.keys().contains(n),
    addressed(trees.get(b), n),
    k == "" or trees.get(b).laws.get(n).als.keys().contains(k),
    val t = trees.get(b)
    val l = t.laws.get(n)
    val base = baseOf(b)
    val cited = naming(t, l, k, false).exists(x => slotKind(x) == "cite")
    val unmarked = without(t, naming(t, l, k, true))
    val s = { ...did("compress", b, n, false, true, "", Set()), letter: k }
    if (k == "")
      if (l.st == "live") commit(b, t, { ...s, done: false, why: "active" })
      else if (R.published and not(baseHoldsStruck(base, t, n))) commit(b, t, { ...s, done: false, why: "unpublished" })
      else if (cited) commit(b, t, { ...s, done: false, why: "cited" })
      else commit(b, { ...unmarked, laws: t.laws.keys().exclude(Set(n)).mapBy(x => t.laws.get(x)) }, { ...s, why: "removed" })
    else if (stOf(l.als.get(k)) == TOMB) commit(b, t, { ...s, done: false, why: "tombAlready" })
    else if (l.st == "struck") commit(b, t, { ...s, done: false, why: "lawStruck" })
    else if (stOf(l.als.get(k)) == LIVE) commit(b, t, { ...s, done: false, why: "active" })
    else if (R.published and not(baseHoldsLetterStruck(base, t, n, k))) commit(b, t, { ...s, done: false, why: "unpublished" })
    else if (cited) commit(b, t, { ...s, done: false, why: "cited" })
    else commit(b, withLaw(unmarked, n, { ...l, als: l.als.set(k, al(TOMB, 0)) }), { ...s, why: "tomb" }),
  }

  /// `squash` erasing a struck law, or a struck letter or a tombstone with nothing under it, as
  /// the law and clause models may: refused while a pointer names it.
  action squash(b, n, k) = all {
    trees.get(b).laws.keys().contains(n),
    val t = trees.get(b)
    val l = t.laws.get(n)
    val gone = if (k == "") Set(n) else Set()
    val removed = if (k == "") Map() else Map(n -> Set(k))
    all {
      if (k == "") l.st == "struck"
      else l.als.keys().contains(k) and (l.st == "struck" or stOf(l.als.get(k)) != LIVE) and not(l.als.keys().exists(c => isUnder(c, k))),
      if (dangles(t, gone, removed)) commit(b, t, did("squash", b, 0, false, false, "dangling", Set()))
      else commit(b,
        if (k == "") { ...t, laws: t.laws.keys().exclude(Set(n)).mapBy(x => t.laws.get(x)) }
        else withLaw(t, n, { ...l, als: l.als.keys().exclude(Set(k)).mapBy(x => l.als.get(x)) }),
        did("squash", b, 0, false, true, "valid", Set())),
    },
  }

  action check(b) = {
    val errs = pointerErrs(trees.get(b))
    observe(did("check", b, 0, false, errs.size() == 0, firstOf(errs), errs))
  }

  /// CI merges a work branch whose check passes and which git merges cleanly.
  action merge(b) = all {
    WORK.contains(b),
    val base = fork.get(b)
    val work = trees.get(b)
    val m = merged(base, mainTree, work)
    val errs = pointerErrs(m)
    all {
      work != base, pointerErrs(work).size() == 0, clean(base, mainTree, work),
      mergeTo(b, m, did("merge", b, 0, false, errs.size() == 0, firstOf(errs), errs)),
    },
  }

  action step = all {
    steps < MAX_STEPS,
    any {
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() declare(e, n) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() addClause(e, n) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() nondet k = CLAUSES.oneOf() setStruck(e, n, k, LIVE, STRUCK, "strike") },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() nondet k = CLAUSES.oneOf() setStruck(e, n, k, STRUCK, LIVE, "unstrike") },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() reword(e, n) },
      {
        nondet e = EDITED.oneOf()
        nondet slot = SLOTS.oneOf()
        nondet n = LAWS.oneOf()
        nondet k = CLAUSES.oneOf()
        addPointer(e, slot, n, k)
      },
      { nondet e = EDITED.oneOf() nondet slot = SLOTS.oneOf() removePointer(e, slot) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() accept(e, n) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() nondet c = LETTER_SET.oneOf() acceptClause(e, n, c) },
      { nondet e = EDITED.oneOf() schemeRemint(e) },
      { nondet e = EDITED.oneOf() acceptAll(e) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() nondet k = CLAUSES.oneOf() compress(e, n, k) },
      { nondet br = BRANCHES.oneOf() nondet n = LAWS.oneOf() nondet k = CLAUSES.oneOf() squash(br, n, k) },
      { nondet b = WORK.oneOf() rebranch(b) },
      { nondet br = BRANCHES.oneOf() check(br) },
      { nondet b = WORK.oneOf() merge(b) },
    },
  }

  // ---- invariants ----

  /// After a squash, every pointer names what it named before: nothing removed under it.
  val inv_noDangling = not(last.kind == "squash" and last.done) or
    acted.ptrs.keys().forall(s => target(before, acted.ptrs.get(s)) == target(acted, acted.ptrs.get(s)))
  /// After an unmark or a compress, no marker names what it acted on, every pointer left names
  /// what it named before, and a compress acted on a strike the base holds.
  val inv_removedClean = not((last.kind == "accept" or last.kind == "acceptMany") and last.why == "unmarked" or
      (last.kind == "compress" and last.done)) or {
    val t = acted
    val actedOn = if (last.kind == "acceptMany") before.laws.keys().filter(n => before.laws.get(n).st == "struck") else Set(last.law)
    and {
      t.ptrs.keys().forall(s => target(before, t.ptrs.get(s)) == target(t, t.ptrs.get(s))),
      actedOn.forall(n => t.ptrs.keys().forall(s => not(slotKind(s) == "land" and
        names(before.laws.get(n), idOf(t.ptrs.get(s))) and (last.letter == "" or letterOf(t.ptrs.get(s)) == last.letter)))),
      last.kind != "compress" or (stepBase.laws.keys().contains(last.law) and found(stepBase.laws.get(last.law), before.laws.get(last.law))),
    }
  }
  /// IP1: after `fix`, `accept` or `fix --remint`, each pointer names the law and the letter it
  /// named, which reads as before. A pointer that named no law may resolve once a law takes
  /// its id.
  val inv_pointersFollow = not((last.kind == "declare" or last.kind == "schemeRemint" or last.kind == "accept") and last.why != "unmarked") or {
    val t = acted
    t.ptrs.keys() == before.ptrs.keys() and t.ptrs.keys().forall(s => {
      val p0 = before.ptrs.get(s)
      val p1 = t.ptrs.get(s)
      and {
        letterOf(p0) == letterOf(p1),
        target(before, p0) == "none" or
          (holder(before, idOf(p0)) == holder(t, idOf(p1)) and target(before, p0) == target(t, p1)),
      }
    })
  }

  val inv_all = and { inv_noDangling, inv_removedClean, inv_pointersFollow }
  /// What a strawman must reach: a pointer harmed. Every invariant of inv_all is such a harm.
  val inv_harm = inv_all

  // ---- witnesses: each must be reached, which quint reports as a violation ----

  val wit_squashRefused = not(last.kind == "squash" and last.why == "dangling")
  val wit_unmarked = not(last.kind == "accept" and last.why == "unmarked")
  /// `accept <id>.<letter>` takes the markers of a struck clause.
  val wit_unmarkedClause = not(last.kind == "accept" and last.why == "unmarked" and last.letter != "")
}
