// -*- mode: Bluespec; -*-
/// The model of an id and its alias anchors (docs/decisions/model.md, n78k6apjw): an id is minted
/// from a sentence, so two laws never share one, and an id a reader outside the branch held keeps
/// naming its law after a remint and after the law leaves.
///
/// Alone in its file: its rules read the ids and alias anchors of the laws, their sentences, the
/// base and what main's history held, and nothing of a letter's or a pointer's rules, so a change
/// to another object's model reruns none of its checks (run.sh). Each law keeps one clause, and
/// the steps of a law are its environment as the law model guarantees them (silcrowLaw.qnt): a
/// writer strikes, revives, rewords or deletes a law, `compress` takes a struck law the base
/// holds struck, and `squash` erases a struck law main's history never held active. The composed
/// model (silcrow.qnt) runs these rules with the others and checks each step against the rows.

/// The rules of an id, which the composed model runs as well. alias: accept and `fix --remint`
/// keep a published id as an alias anchor in the head (b73qzqyt9). frozen: `fix`, `accept` and
/// `fix --remint` refuse an id a removed law carried (cmx8g7zp2.b, n78k6apjw.g). dup: `fix`,
/// `accept` and `fix --remint` refuse an id another law carries, and `fix` and `accept` one
/// another law keeps as an alias anchor (cmx8g7zp2.a, cmx8g7zp2.d).
module id {
  import core.* from "./silcrowCore"

  /// No id is carried or kept by two laws (cmx8g7zp2.a, cmx8g7zp2.d).
  pure def uniqueNames(t) = t.laws.keys().forall(n => t.laws.keys().forall(m =>
    n == m or lawIds(t.laws.get(n)).intersect(lawIds(t.laws.get(m))).size() == 0))

  /// Why `fix` refuses to mint `fresh` in tree `h`, `frozen` saying the id is taken, or "": a
  /// duplicate id, an alias anchor of another law, then a taken id (n78k6apjw.a).
  pure def mintRefusal(h, fresh, frozen) =
    if (R.dup and h.laws.keys().exists(m => h.laws.get(m).id == fresh)) "duplicate"
    else if (R.dup and h.laws.keys().exists(m => has(h.laws.get(m).aliases, fresh))) "aliasTaken"
    else if (R.frozen and frozen) "frozen"
    else ""

  /// Why `accept` refuses to remint law `n` of `t` to `fresh`, or "".
  pure def remintRefusal(t, n, fresh, frozen) =
    if (R.dup and t.laws.keys().exists(m => t.laws.get(m).id == fresh)) "duplicate"
    else if (R.dup and t.laws.keys().exists(m => m != n and has(t.laws.get(m).aliases, fresh))) "aliasTaken"
    else if (R.frozen and frozen) "frozen"
    else ""

  /// A remint keeps the id `l` carries as an alias anchor: the base declares it.
  pure def keepsAlias(base, l) = R.alias and base.laws.keys().exists(k => base.laws.get(k).id == l.id)

  /// A law reminted to `fresh`: its id kept as an alias anchor when `alias`, and the alias
  /// anchor of `fresh` dropped, which it carries as its id again (n78k6apjw.e).
  pure def reminted(l, fresh, alias) =
    { ...l, id: fresh, aliases: (if (alias) List(l.id) else List()).concat(l.aliases.select(a => a != fresh)) }

  /// `fix --remint` of tree `t` against `base`: the laws whose id does not hash their sentence,
  /// the tree it writes, and the refusals it reads as it reads each law in turn, by its id rules:
  /// an id a law keeping its id carries or an earlier law mints, then an alias anchor, then a
  /// taken id, `frozen` telling which.
  pure def schemeRemintOf(t, base) = {
    val stale = t.laws.keys().filter(n => t.laws.get(n).id != mint(n, t.laws.get(n).ver))
    val fresh = stale.mapBy(n => mint(n, t.laws.get(n).ver))
    val owners = t.laws.keys().exclude(stale).map(n => t.laws.get(n).id)
    val minting = stale.filter(n => not(has(t.laws.get(n).aliases, fresh.get(n))))
    // An id a law keeps as an alias anchor, or one a law reminted in the same run keeps as its
    // anchor since the base declares it.
    val kept = t.laws.keys().fold(Set(), (acc, m) => acc.union(lawIds(t.laws.get(m)).exclude(Set(t.laws.get(m).id))))
      .union(stale.filter(m => keepsAlias(base, t.laws.get(m))).map(m => t.laws.get(m).id))
    {
      stale: stale, fresh: fresh, minting: minting,
      dup: stale.filter(n => R.dup and (owners.contains(fresh.get(n)) or stale.exists(m => m < n and fresh.get(m) == fresh.get(n)))),
      aliasTaken: R.dup and minting.exists(n => kept.contains(fresh.get(n))),
      out: { ...t, laws: t.laws.keys().mapBy(n => if (stale.contains(n)) reminted(t.laws.get(n), fresh.get(n),
        keepsAlias(base, t.laws.get(n))) else t.laws.get(n)) },
    }
  }

  /// An id's state in `t`: "declared" by a law, an "alias" anchor of one, "taken" when main's
  /// history `h` held it, or "free".
  pure def idState(t, x, h) =
    if (t.laws.keys().exists(n => t.laws.get(n).id == x)) "declared"
    else if (t.laws.keys().exists(n => has(t.laws.get(n).aliases, x))) "alias"
    else if (h.contains(x)) "taken"
    else "free"

  /// A row of the model of an id (n78k6apjw). A remint keeps an id the base declares as an alias
  /// anchor and lets any other go; an id leaves the tree free only when main never held it, even
  /// for one commit, and taken otherwise (rows f, g and h). A taken id is declared again only
  /// while main still names it: the same law, which a branch had deleted.
  pure def idRow(kind, s0, s1, baseDeclares, lawHeldActive, mainNames) = {
    val gone = s1 == "free" or s1 == "taken"
    val back = s0 == "free" or s0 == "alias" or (s0 == "taken" and mainNames)
    if (kind == "declare") (s0 == "free" or (s0 == "taken" and mainNames)) and s1 == "declared"
    else if (kind == "accept" or kind == "schemeRemint")
      (back and s1 == "declared") or (s0 == "declared" and s1 == "alias" and baseDeclares) or
        (s0 == "declared" and gone and not(baseDeclares))
    else if (kind == "squash") gone and not(lawHeldActive)
    else if (kind == "compress" or kind == "remove") gone
    else false
  }
}

/// The id's model on its own: the ids and alias anchors of laws across main and work branches,
/// what `fix`, `accept`, `fix --remint` and a comparing `check` do to them, and the law steps as
/// their environment.
module idModel {
  import branches.* from "./silcrowCore"
  export branches.*
  import id.*

  /// A provisional `+name` law with one letter and sentence `v`, then `fix`, which mints its id
  /// or refuses.
  action declare(b, n, v) = all {
    not(trees.get(b).laws.keys().contains(n)),
    val h = trees.get(b)
    val why = mintRefusal(h, mint(n, v), frozenFor(b, mint(n, v)))
    if (why != "") commit(b, h, { ...did("declare", b, n, false, false, why, Set()), ver: v })
    else commit(b, withLaw(h, n, {
      id: mint(n, v), st: "live", ver: v, aliases: List(), als: Map("a" -> al(LIVE, 0)),
    }), { ...did("declare", b, n, false, true, "", Set()), ver: v }),
  }

  action edit(b, n, l, kind) = commit(b, withLaw(trees.get(b), n, l), did(kind, b, n, false, true, "", Set()))

  /// A writer strikes a law or undoes its strike.
  action setStruck(b, n, was, now, kind) = all {
    trees.get(b).laws.keys().contains(n),
    trees.get(b).laws.get(n).st == was,
    edit(b, n, { ...trees.get(b).laws.get(n), st: now }, kind),
  }

  /// A law deleted by hand.
  action remove(b, n) = all {
    trees.get(b).laws.keys().contains(n),
    val t = trees.get(b)
    commit(b, { ...t, laws: t.laws.keys().exclude(Set(n)).mapBy(x => t.laws.get(x)) }, did("remove", b, n, false, true, "", Set())),
  }

  /// The carrying sentence reworded to version `v`, an earlier wording or the shared one
  /// included: its id no longer matches until accept, which then takes back the alias anchor of
  /// that wording (n78k6apjw.e).
  action reword(b, n, v) = all {
    trees.get(b).laws.keys().contains(n),
    val l = trees.get(b).laws.get(n)
    all { v != l.ver, VERS.contains(v), edit(b, n, { ...l, ver: v }, "editLaw") },
  }

  /// `accept <id>` of a live law: its id becomes the id of its sentence, an id the base declares
  /// kept as an alias anchor, or the verb refuses. Of a struck law it moves no id.
  action accept(b, n) = all {
    trees.get(b).laws.keys().contains(n),
    addressed(trees.get(b), n),
    val t = trees.get(b)
    val l = t.laws.get(n)
    val fresh = mint(n, l.ver)
    val alias = keepsAlias(baseOf(b), l)
    val why = remintRefusal(t, n, fresh, frozenFor(b, fresh))
    if (l.st == "struck") commit(b, t, did("accept", b, n, false, true, "unmarked", Set()))
    else if (fresh == l.id) commit(b, t, did("accept", b, n, false, true, "same", Set()))
    else if (why != "") commit(b, t, did("accept", b, n, false, false, why, Set()))
    else commit(b, withLaw(t, n, reminted(l, fresh, alias)), did("accept", b, n, false, true, if (alias) "alias" else "remint", Set())),
  }

  /// `fix --remint`: every id that does not hash its sentence is minted again, or the verb
  /// refuses and writes nothing.
  action schemeRemint(b) = {
    val t = trees.get(b)
    val r = schemeRemintOf(t, baseOf(b))
    val s = did("schemeRemint", b, 0, false, true, if (r.stale.size() == 0) "same" else "valid", Set())
    if (r.dup.size() > 0) commit(b, t, { ...s, done: false, why: "duplicate" })
    else if (r.aliasTaken) commit(b, t, { ...s, done: false, why: "aliasTaken" })
    else if (R.frozen and r.minting.exists(n => frozenFor(b, r.fresh.get(n))))
      commit(b, t, { ...s, done: false, why: "frozen" })
    else commit(b, r.out, s)
  }

  /// `compress <id>` of a struck law the base holds struck, as the law model abrogates it.
  action compress(b, n) = all {
    trees.get(b).laws.keys().contains(n),
    addressed(trees.get(b), n),
    val t = trees.get(b)
    all {
      t.laws.get(n).st == "struck", baseHoldsStruck(baseOf(b), t, n),
      commit(b, { ...t, laws: t.laws.keys().exclude(Set(n)).mapBy(x => t.laws.get(x)) },
        { ...did("compress", b, n, false, true, "removed", Set()), letter: "" }),
    },
  }

  /// `squash`: a struck law main's history never held active goes, as the law model erases it.
  action squash(b) = {
    val t = trees.get(b)
    val live = pointOf(b).live
    val gone = t.laws.keys().filter(n => t.laws.get(n).st == "struck" and not(heldLaw(live, t.laws.get(n))))
    val out = { ...t, laws: t.laws.keys().exclude(gone).mapBy(n => t.laws.get(n)) }
    commit(b, out, did("squash", b, 0, false, true, if (out == t) "same" else "valid", Set()))
  }

  /// What `check` fails here: an id that does not hash its sentence, and two laws on one id.
  pure def checkErrs(t) = Set("hash", "duplicate").filter(e =>
    if (e == "hash") t.laws.keys().exists(n => t.laws.get(n).id != mint(n, t.laws.get(n).ver))
    else not(uniqueNames(t)))

  /// A comparing `check` on work branch `b` adds a head the fork and the point do not declare
  /// whose id main's history held up to the point (taken).
  def compareErrs(b) = {
    val p = point.get(b)
    val t = trees.get(b)
    if (t.laws.keys().exists(n => {
      val x = t.laws.get(n).id
      not(namedIn(fork.get(b), x)) and not(p.names.contains(x)) and p.ids.contains(x)
    })) Set("taken") else Set()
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

  /// CI merges a work branch whose check and comparing check pass and which git merges cleanly.
  /// A merge whose two sides minted one id for two laws is left out, which post-merge reports.
  action merge(b) = all {
    WORK.contains(b),
    val base = fork.get(b)
    val work = trees.get(b)
    val m = merged(base, mainTree, work)
    val errs = checkErrs(m)
    all {
      work != base, checkErrs(work).size() == 0, clean(base, mainTree, work), uniqueNames(m),
      not(R.compare) or compareErrs(b).size() == 0,
      mergeTo(b, m, did("merge", b, 0, false, errs.size() == 0, firstOf(errs), errs)),
    },
  }

  action step = all {
    steps < MAX_STEPS,
    any {
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() nondet v = Set(0).union(SHARING).oneOf() declare(e, n, v) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() setStruck(e, n, "live", "struck", "strike") },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() setStruck(e, n, "struck", "live", "unstrike") },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() remove(e, n) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() nondet v = VERS.oneOf() reword(e, n, v) },
      { nondet e = EDITED.oneOf() nondet n = LAWS.oneOf() accept(e, n) },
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

  /// The steps that edit one tree.
  pure def isModelStep(kind) =
    Set("declare", "accept", "schemeRemint", "squash", "compress", "strike", "unstrike", "remove", "editLaw").contains(kind)

  /// Each step moves each id along a row of n78k6apjw, or leaves its state.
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
  /// `fix`, `accept` and `fix --remint` give no id to a second law: none carries or keeps an id
  /// another law carries or keeps after they mint (cmx8g7zp2.a, cmx8g7zp2.d).
  val inv_mintUnique = not((last.kind == "declare" or last.kind == "accept" or last.kind == "schemeRemint") and last.done) or
    not(uniqueNames(before)) or uniqueNames(acted)
  /// II1: `fix`, `accept` and `fix --remint` never give a law an id a removed law carried.
  val inv_takenNotMinted = not(last.kind == "declare" or last.kind == "accept" or last.kind == "schemeRemint") or
    idsOf(acted).exclude(idsOf(before)).forall(x => not(preTaken(x)))
  /// II2: after an accept or a scheme remint, every law of the base found before is found again:
  /// an id published and reminted resolves through its alias, down a chain of remints.
  val inv_aliasResolves = not(last.kind == "accept" or last.kind == "schemeRemint") or
    stepBase.laws.keys().forall(n =>
      if (before.laws.keys().contains(n) and found(stepBase.laws.get(n), before.laws.get(n)))
        acted.laws.keys().contains(n) and found(stepBase.laws.get(n), acted.laws.get(n))
      else true)

  val inv_all = and { inv_idModel, inv_mintUnique, inv_takenNotMinted, inv_aliasResolves }
  /// What a strawman must reach: a published id lost or given again. Every invariant of inv_all
  /// is such a harm.
  val inv_harm = inv_all

  // ---- witnesses: each must be reached, which quint reports as a violation ----

  val wit_alias = not(last.kind == "accept" and last.why == "alias")
  /// Two accepts of one law, each of a published id: two aliases on main.
  val wit_aliasChain = not(mainTree.laws.keys().exists(n => mainTree.laws.get(n).aliases.length() >= 2))
  /// A scheme remint reaches main, held to a base whose id was the older scheme's.
  val wit_remintMerged = not(last.kind == "merge" and last.done and mainPrev.laws.keys().exists(n =>
    mainPrev.laws.get(n).id % 10 == LEGACY and mainTree.laws.keys().contains(n) and
      mainTree.laws.get(n).id % 10 != LEGACY))
  /// A removed law's id refused when it is declared again.
  val wit_frozen = not(last.why == "frozen")
  /// A remint back to a wording the law had: its id was an alias anchor of the law (n78k6apjw.e).
  val wit_remintBack = not((last.kind == "accept" or last.kind == "schemeRemint") and last.done and
    LAWS.exists(n => before.laws.keys().contains(n) and acted.laws.keys().contains(n) and
      has(before.laws.get(n).aliases, acted.laws.get(n).id)))
  /// A squash on main erases a law main held for one commit: its id reads taken.
  val wit_heldOnce = not(last.kind == "squash" and last.branch == MAIN and
    idsOf(before).exclude(idsOf(acted)).exists(x => idState(acted, x, hist.union(idsOf(before))) == "taken"))
  /// `fix` or `accept` refuses an id another law carries, and one another law keeps.
  val wit_duplicate = not(last.why == "duplicate" and not(last.done))
  val wit_aliasTaken = not(last.why == "aliasTaken" and not(last.done))
}
