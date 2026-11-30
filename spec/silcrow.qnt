// -*- mode: Bluespec; -*-
/// Silcrow's register across branches (README.md, "How this surfaces with git"): an integration
/// branch `main` and work branches. Each branch holds a tree: laws, their lettered clauses and the
/// pointers that name them. `squash` and `accept` read a work branch's fork point with main, and
/// main's first parent of its last merge; `check` reads the tree alone. People edit the work branches (declare, add a letter, strike, reword,
/// add or drop a pointer, and by mistake unstrike or delete); the tool runs `fix`, `accept`,
/// `fix --remint`, `squash`, `check` and the `post-merge` hook. CI merges a work branch only when
/// its `check` passes. Each rule of the tool is a field of R, so a strawman drops one.
///
/// No text: a law is a number and a version of its carrying sentence, a clause a letter whose
/// text never changes, a body (table, fence, continuation) a count. An id is `10 * law + version`,
/// the hash of that sentence, or `10 * law + 9`, the id an older scheme minted. The replayer
/// (tests/replay.rs) renders every state as notes and code, runs each step with the binary and
/// compares its answer and the tree.
module silcrow {
  /// block: squash deletes a removed clause whole: its head, its attached body and, for a law, its
  /// clauses (mstqr8xqs.a, mstqr8xqs.b). dangling: squash refuses while a pointer names a clause
  /// it would remove or tombstone (mstqr8xqs.c). alias: accept and `fix --remint` keep a published
  /// id as an alias anchor in the head (b73qzqyt9). join: post-merge joins a law
  /// change and a marker change on the id across every file either parent changed (dveb6b5vj.a).
  /// `check` holds a tree to no published base (f46qcnawn.a): a deletion passes it, and `diff`,
  /// which this model leaves out, lists it as removed or deleted (n4fbh9vd4.b). `accept` on a
  /// struck law removes it with its markers once the fork holds it struck or never held it, and
  /// only its markers before (vw7bmw3s3); `fix` and `accept` never mint an id main's history held
  /// and main no longer declares (cmx8g7zp2.b). burn: a new clause takes the letter after the last
  /// one its law writes or main's history held for it, so no letter main ever wrote is given again
  /// (s6aqqwvmc.b); without it a person writes the first free letter. Ids are minted
  /// per law number, so no law mints another's alias anchor (cmx8g7zp2.d) and the model has no
  /// such collision; a head written by hand, the docs base and a comparing `check`
  /// (cmx8g7zp2.b, s6aqqwvmc.c) are left out with diff.
  type Rules = { block: bool, dangling: bool, alias: bool, join: bool, burn: bool }

  /// st: "live" or "struck". aliases: the alias anchors of the head, newest first. als: each
  /// letter's state, `st + 3 * body` (see `al`), so the types stay small enough for Apalache.
  type Law = { id: int, st: str, ver: int, aliases: List[int], als: str -> int }
  /// A marker (in a code slot) or a cite (in a note slot), see `slotKind` and `ptr`.
  type Ptr = int
  /// Laws by number, one note each; pointers by slot, one file each. stray: body blocks a squash
  /// left with no clause above them.
  type Tree = { laws: int -> Law, ptrs: str -> Ptr, stray: int }
  /// The last step and the tool's answer, which the replayer compares: done or refused, why, and
  /// for check and post-merge every kind of error reported.
  type Step = { kind: str, branch: str, law: int, flag: bool, done: bool, why: str, errs: Set[str] }

  const R: Rules
  const LAWS: Set[int]
  const WORK: Set[str]
  /// Authoring order of the letters; "aa" is a compound of "a".
  const LETTERS: List[str]
  const LAND_SLOTS: Set[str]
  const CITE_SLOTS: Set[str]
  /// Below 9, which marks a legacy id.
  const MAX_VER: int
  /// The steps of a run, so TLC can explore every state of a small instance within them.
  const MAX_STEPS: int

  pure val MAIN = "main"
  pure val LEGACY = 9
  pure val LETTER_SET: Set[str] = LETTERS.foldl(Set(), (s, l) => s.union(Set(l)))
  pure val SLOTS: Set[str] = LAND_SLOTS.union(CITE_SLOTS)
  pure val NO_LAWS: int -> Law = Map()
  pure val NO_PTRS: str -> Ptr = Map()
  pure val NO_TREE: Tree = { laws: NO_LAWS, ptrs: NO_PTRS, stray: 0 }

  /// A letter's state: LIVE, STRUCK or TOMB, the `(x) **Retired.**` line; and its body, the
  /// blocks (table, fence, continuation) attached under it.
  pure val LIVE = 0
  pure val STRUCK = 1
  pure val TOMB = 2
  pure def al(st, body) = st + 3 * body
  pure def stOf(a) = a % 3
  pure def bodyOf(a) = a / 3
  pure def stName(st) = if (st == LIVE) "live" else if (st == STRUCK) "struck" else "tomb"

  pure def mint(n, ver) = 10 * n + ver

  /// A pointer is `10 * id + c`, c the code of the letter it names, 0 for the law itself.
  pure def code(k) = if (k == "") 0 else if (k == "a") 1 else if (k == "aa") 2 else 3
  pure def ptr(id, k) = 10 * id + code(k)
  pure def idOf(p) = p / 10
  pure def letterOf(p) = if (p % 10 == 0) "" else if (p % 10 == 1) "a" else if (p % 10 == 2) "aa" else "b"
  pure def lawOf(id) = id / 10
  pure def has(l, x) = l.foldl(false, (acc, y) => acc or y == x)
  pure def isUnder(c, p) = c == "aa" and p == "a"
  pure def slotKind(slot) = if (CITE_SLOTS.contains(slot)) "cite" else "land"
  pure def withLaw(t, n, l) = { ...t, laws: t.laws.put(n, l) }
  /// The law carries `id` now or keeps it as an alias anchor.
  pure def names(l, id) = l.id == id or has(l.aliases, id)

  pure def did(kind, b, n, flag, done, why, errs) =
    { kind: kind, branch: b, law: n, flag: flag, done: done, why: why, errs: errs }

  // ---- the graph as check reads it ----

  /// What a pointer names: "none", or the law's or the clause's st. A pointer resolves by the id
  /// of its law or by an alias anchor the law keeps (b73qzqyt9.b).
  pure def target(t, p) = {
    val n = lawOf(idOf(p))
    val k = letterOf(p)
    if (not(t.laws.keys().contains(n))) "none"
    else if (not(names(t.laws.get(n), idOf(p)))) "none"
    else if (k == "") t.laws.get(n).st
    else if (not(t.laws.get(n).als.keys().contains(k))) "none"
    else if (t.laws.get(n).st != "live") "struck"
    else stName(stOf(t.laws.get(n).als.get(k)))
  }

  /// A published law is found again by its id or by an alias anchor, never by its sentence
  /// (b73qzqyt9.e, Published::letters_of).
  pure def found(bl, nl) = names(nl, bl.id)

  /// The kinds of error `check` reports on `t`, which it reads alone.
  pure def checkErrs(t) = {
    val targets = t.ptrs.keys().map(s => { kind: slotKind(s), at: target(t, t.ptrs.get(s)) })
    Set("hash", "unresolved", "struck").filter(e =>
      if (e == "hash") t.laws.keys().exists(n => t.laws.get(n).id != mint(n, t.laws.get(n).ver))
      else if (e == "unresolved") targets.exists(x => x.at == "none")
      else targets.exists(x => x.kind == "land" and x.at != "none" and x.at != "live"))
  }

  pure def firstOf(errs) =
    if (errs.contains("collision")) "collision"
    else if (errs.contains("hash")) "hash"
    else if (errs.contains("unresolved")) "unresolved"
    else if (errs.contains("struck")) "struck"
    else "valid"

  // ---- squash ----

  /// A law after squash: its letters kept or tombstoned, the letters it removed or tombstoned,
  /// and the bodies left with no letter above them. Without R.block a tombstone keeps its body.
  type Folded = { als: str -> int, above: str, left: int, removed: Set[str] }

  /// `pub` says the law is published at the base, `letters` which of its letters the base has.
  pure def squashLaw(pub, letters, l) =
    LETTERS.foldl({ als: Map(), above: "", left: 0, removed: Set() }, (acc, k) =>
      if (not(l.als.keys().contains(k))) acc
      else {
        val a = l.als.get(k)
        val burned = pub and letters.contains(k)
        val compound = l.als.keys().exists(c => isUnder(c, k) and stOf(l.als.get(c)) == LIVE)
        if (stOf(a) == LIVE or (not(burned) and compound)) { ...acc, als: acc.als.put(k, a), above: k }
        // Published or born on the branch, a struck letter of a law that stays is a tombstone
        // (mstqr8xqs.b).
        else { ...acc, als: acc.als.put(k, al(TOMB, if (R.block) 0 else bodyOf(a))), above: k, removed: acc.removed.union(Set(k)) }
      })

  /// squash against `base`: the tree it writes, and whether a pointer would dangle. A law is
  /// published when the base's law is found again in it, by id or alias anchor. A struck law
  /// the base published stays as it is, its letters with it (mstqr8xqs.a).
  pure def squashed(base, t) = {
    val pub = t.laws.keys().mapBy(n => if (base.laws.keys().contains(n)) found(base.laws.get(n), t.laws.get(n)) else false)
    val gone = t.laws.keys().filter(n => t.laws.get(n).st == "struck" and not(pub.get(n)))
    val folds = t.laws.keys().exclude(gone).mapBy(n =>
      if (t.laws.get(n).st == "struck") { als: t.laws.get(n).als, above: "", left: 0, removed: Set() }
      else squashLaw(pub.get(n), if (base.laws.keys().contains(n)) base.laws.get(n).als.keys() else Set(), t.laws.get(n)))
    val left = gone.fold(folds.keys().fold(t.stray, (acc, n) => acc + folds.get(n).left), (acc, n) =>
      t.laws.get(n).als.keys().fold(acc, (a, k) => a + bodyOf(t.laws.get(n).als.get(k))))
    {
      tree: {
        laws: folds.keys().mapBy(n => { ...t.laws.get(n), als: folds.get(n).als }),
        ptrs: t.ptrs,
        stray: if (R.block) t.stray else left,
      },
      dangles: t.ptrs.keys().exists(s => {
        val p = t.ptrs.get(s)
        val n = lawOf(idOf(p))
        if (not(t.laws.keys().contains(n))) false
        else if (not(names(t.laws.get(n), idOf(p)))) false
        else if (gone.contains(n)) true
        else letterOf(p) != "" and folds.get(n).removed.contains(letterOf(p))
      }),
    }
  }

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

  /// The laws and slots each side changed from the base: one file each.
  pure def lawsMoved(t0, t1) = LAWS.filter(n =>
    if (t0.laws.keys().contains(n) and t1.laws.keys().contains(n)) t0.laws.get(n) != t1.laws.get(n)
    else t0.laws.keys().contains(n) or t1.laws.keys().contains(n))

  pure def ptrsMoved(t0, t1) = SLOTS.filter(s =>
    if (t0.ptrs.keys().contains(s) and t1.ptrs.keys().contains(s)) t0.ptrs.get(s) != t1.ptrs.get(s)
    else t0.ptrs.keys().contains(s) or t1.ptrs.keys().contains(s))

  /// Each file changed on at most one side, so git merges without a conflict.
  pure def clean(base, left, right) =
    lawsMoved(base, left).intersect(lawsMoved(base, right)).size() == 0 and
      ptrsMoved(base, left).intersect(ptrsMoved(base, right)).size() == 0

  pure def merged(base, left, right) = {
    val ln = lawsMoved(base, right)
    val ps = ptrsMoved(base, right)
    {
      laws: LAWS.filter(n => (if (ln.contains(n)) right else left).laws.keys().contains(n))
        .mapBy(n => (if (ln.contains(n)) right else left).laws.get(n)),
      ptrs: SLOTS.filter(s => (if (ps.contains(s)) right else left).ptrs.keys().contains(s))
        .mapBy(s => (if (ps.contains(s)) right else left).ptrs.get(s)),
      stray: left.stray + right.stray,
    }
  }

  // ---- state ----

  var trees: str -> Tree
  /// Each branch's published base: a work branch's merge-base with main, main's the first parent
  /// of its last merge.
  var fork: str -> Tree
  /// main's last commit is a merge: squash may run there.
  var justMerged: bool
  /// Ghost: the acted branch's tree before the last step when it was a squash or an accept,
  /// which the invariants compare, and NO_TREE after any other step, so TLC does not count every
  /// step's predecessor as a state of its own.
  var before: Tree
  /// For a merge, `flag` says it joined a law change of one parent and a marker change of the
  /// other, whatever the hook found.
  var last: Step
  var steps: int
  /// Every id main's notes ever held, as a law's id, an alias anchor or a cite: what
  /// `git log -S` finds in its first-parent history.
  var hist: Set[int]
  /// Every letter main's notes ever wrote for a law, as `held(n, k)`: what `fix` reads from each
  /// version of the notes in its first-parent history.
  var histAls: Set[int]

  pure def held(n, k) = 10 * n + code(k)

  pure def heldAls(t) =
    t.laws.keys().fold(Set(), (acc, n) => acc.union(t.laws.get(n).als.keys().map(k => held(n, k))))

  pure def notedIds(t) =
    t.laws.keys().fold(Set(), (acc, n) => acc.union(Set(t.laws.get(n).id)).union(t.laws.get(n).aliases.foldl(Set(), (s, a) => s.union(Set(a)))))
      .union(CITE_SLOTS.filter(s => t.ptrs.keys().contains(s)).map(s => idOf(t.ptrs.get(s))))

  /// An id a removed law carried: main's history held it, and main declares it as no law's id
  /// or alias anchor.
  def frozen(id) = hist.contains(id) and not(trees.get(MAIN).laws.keys().exists(n => names(trees.get(MAIN).laws.get(n), id)))

  def mainPrev: Tree = fork.get(MAIN)

  /// main starts with one published law, minted by this scheme or, after an upgrade, an older one.
  action initWith(legacy) = {
    val t = { stray: 0, ptrs: NO_PTRS, laws: Map(1 -> {
      id: mint(1, if (legacy) LEGACY else 0), st: "live", ver: 0, aliases: List(),
      als: Map("a" -> al(LIVE, 0)),
    }) }
    all {
      trees' = WORK.union(Set(MAIN)).mapBy(_ => t), fork' = WORK.union(Set(MAIN)).mapBy(_ => t),
      justMerged' = false, before' = NO_TREE,
      last' = did("init", MAIN, 1, legacy, true, "", Set()), steps' = 0, hist' = notedIds(t),
      histAls' = heldAls(t),
    }
  }

  action init = { nondet legacy = Bool.oneOf() initWith(legacy) }

  /// A commit on a work branch, or none when `t` is its tree.
  action commit(b, t, s) = all {
    WORK.contains(b),
    trees' = trees.set(b, t), fork' = fork, justMerged' = justMerged,
    before' = if (s.kind == "squash" or s.kind == "accept") trees.get(b) else NO_TREE, last' = s,
    steps' = steps + 1, hist' = hist, histAls' = histAls,
  }

  // ---- people, on a work branch ----

  /// A pointer on an alias anchor, as `fix` rewrites it: on the id its law carries now.
  pure def current(t, p) = {
    val n = lawOf(idOf(p))
    if (t.laws.keys().contains(n) and has(t.laws.get(n).aliases, idOf(p))) ptr(t.laws.get(n).id, letterOf(p))
    else p
  }

  /// A provisional `+name` law with one letter, then `fix`, which mints its id and rewrites every
  /// pointer on an alias anchor to the current id, or refuses an id a removed law carried.
  action declare(b, n, body) = all {
    not(trees.get(b).laws.keys().contains(n)),
    val t = withLaw(trees.get(b), n, {
      id: mint(n, 0), st: "live", ver: 0, aliases: List(),
      als: Map("a" -> al(LIVE, if (body) 1 else 0)),
    })
    if (frozen(mint(n, 0))) commit(b, trees.get(b), did("declare", b, n, body, false, "frozen", Set()))
    else commit(b, { ...t, ptrs: t.ptrs.keys().mapBy(s => current(t, t.ptrs.get(s))) },
      did("declare", b, n, body, true, "", Set())),
  }

  /// Edit law `n` of branch `b` by hand; the step is done.
  action edit(b, n, l, kind, flag) =
    commit(b, withLaw(trees.get(b), n, l), did(kind, b, n, flag, true, "", Set()))

  /// A `(+)` clause, then `fix`: the letter after the last one the law writes or main's history
  /// held for it, a compound only under a parent the law writes. The step says "reused" when it
  /// writes a letter that history held.
  action addClause(b, n, body) = all {
    trees.get(b).laws.keys().contains(n),
    val l = trees.get(b).laws.get(n)
    val used = range(0, LETTERS.length()).select(i =>
      l.als.keys().contains(LETTERS[i]) or histAls.contains(held(n, LETTERS[i])))
    val after = LETTERS.slice(used.foldl(0, (acc, i) => i + 1), LETTERS.length())
      .select(k => LETTER_SET.forall(p => not(isUnder(k, p)) or l.als.keys().contains(p)))
    val free = if (R.burn) after else LETTERS.select(k => not(l.als.keys().contains(k)))
    all {
      l.st == "live", free.length() > 0,
      commit(b, withLaw(trees.get(b), n, { ...l, als: l.als.put(free[0], al(LIVE, if (body) 1 else 0)) }),
        did("addClause", b, n, body, true, if (histAls.contains(held(n, free[0]))) "reused" else "", Set())),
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
      commit(b, { ...t, laws: t.laws.keys().exclude(Set(n)).mapBy(x => t.laws.get(x)) }, did("remove", b, n, false, true, "", Set()))
    else all {
      l.als.keys().contains(k), not(l.als.keys().exists(c => isUnder(c, k))),
      edit(b, n, { ...l, als: l.als.keys().exclude(Set(k)).mapBy(x => l.als.get(x)) }, "remove", false),
    },
  }

  /// The carrying sentence reworded: its id no longer matches until accept.
  action editLaw(b, n) = all {
    trees.get(b).laws.keys().contains(n),
    val l = trees.get(b).laws.get(n)
    all { l.st == "live", l.ver < MAX_VER, edit(b, n, { ...l, ver: l.ver + 1 }, "editLaw", false) },
  }

  /// A marker (code) or a cite (a note) naming the law's id as written now.
  action addPointer(b, slot, n, k) = all {
    val t = trees.get(b)
    all {
      t.laws.keys().contains(n), not(t.ptrs.keys().contains(slot)),
      k == "" or (slotKind(slot) == "land" and t.laws.get(n).als.keys().contains(k)),
      commit(b, { ...t, ptrs: t.ptrs.put(slot, ptr(t.laws.get(n).id, k)) },
        did("addPointer", b, n, false, true, "", Set())),
    },
  }

  action removePointer(b, slot) = all {
    val t = trees.get(b)
    all {
      t.ptrs.keys().contains(slot),
      commit(b, { ...t, ptrs: t.ptrs.keys().exclude(Set(slot)).mapBy(x => t.ptrs.get(x)) },
        did("removePointer", b, 0, false, true, "", Set())),
    },
  }

  /// A new work branch from main.
  action rebranch(b) = all {
    WORK.contains(b),
    trees' = trees.set(b, trees.get(MAIN)), fork' = fork.set(b, trees.get(MAIN)), justMerged' = justMerged,
    before' = NO_TREE,
    last' = did("rebranch", b, 0, false, true, "", Set()), steps' = steps + 1, hist' = hist,
    histAls' = histAls,
  }

  // ---- the tool ----

  pure def renamed(ptrs, old, fresh) =
    ptrs.keys().mapBy(s => if (idOf(ptrs.get(s)) == old) ptr(fresh, letterOf(ptrs.get(s))) else ptrs.get(s))

  /// `accept <id>`: a law whose sentence moved gets the id of its sentence, every pointer
  /// follows, and an id published at the fork point stays as an alias anchor. An id a removed
  /// law carried is refused.
  action accept(b, n) = all {
    trees.get(b).laws.keys().contains(n),
    val t = trees.get(b)
    val l = t.laws.get(n)
    if (l.st == "struck") removal(b, n) else {
      val fresh = mint(n, l.ver)
      val alias = R.alias and fork.get(b).laws.keys().exists(k => fork.get(b).laws.get(k).id == l.id)
      val out = {
        laws: t.laws.put(n, { ...l, id: fresh, aliases: if (alias) List(l.id).concat(l.aliases) else l.aliases }),
        ptrs: renamed(t.ptrs, l.id, fresh), stray: t.stray,
      }
      if (fresh != l.id and not(names(l, fresh)) and frozen(fresh))
        commit(b, t, did("accept", b, n, false, false, "frozen", Set()))
      else commit(b, if (fresh == l.id) t else out,
        did("accept", b, n, false, true, if (fresh == l.id) "same" else if (alias) "alias" else "remint", Set()))
    },
  }

  /// `accept <id>` on a struck law: its markers go. The law goes too when the fork holds it
  /// struck or never held it, and that refuses while a cite names it.
  action removal(b, n) = {
    val t = trees.get(b)
    val l = t.laws.get(n)
    val base = fork.get(b)
    val active = base.laws.keys().contains(n) and found(base.laws.get(n), l) and base.laws.get(n).st == "live"
    val naming = t.ptrs.keys().filter(s => lawOf(idOf(t.ptrs.get(s))) == n and names(l, idOf(t.ptrs.get(s))))
    val unmarked = { ...t, ptrs: t.ptrs.keys().filter(s => not(naming.contains(s) and slotKind(s) == "land")).mapBy(s => t.ptrs.get(s)) }
    if (active) commit(b, unmarked, did("accept", b, n, false, true, "unmarked", Set()))
    else if (naming.exists(s => slotKind(s) == "cite")) commit(b, t, did("accept", b, n, false, false, "cited", Set()))
    else commit(b, { ...unmarked, laws: t.laws.keys().exclude(Set(n)).mapBy(x => t.laws.get(x)) },
      did("accept", b, n, false, true, "removed", Set()))
  }

  /// `fix --remint`: every id that does not hash its sentence is minted again, and an id
  /// published at the fork point stays as an alias anchor, as accept keeps it.
  action schemeRemint(b) = {
    val t = trees.get(b)
    val stale = t.laws.keys().filter(n => t.laws.get(n).id != mint(n, t.laws.get(n).ver))
    val out = stale.fold(t, (acc, n) => {
      val l = acc.laws.get(n)
      val fresh = mint(n, l.ver)
      val alias = R.alias and fork.get(b).laws.keys().exists(k => fork.get(b).laws.get(k).id == l.id)
      {
        laws: acc.laws.put(n, { ...l, id: fresh, aliases: if (alias) List(l.id).concat(l.aliases) else l.aliases }),
        ptrs: renamed(acc.ptrs, l.id, fresh), stray: acc.stray,
      }
    })
    commit(b, out, did("schemeRemint", b, 0, false, true, if (stale.size() == 0) "same" else "valid", Set()))
  }

  /// `squash` on a work branch against its fork point, or on main right after a merge against
  /// the merge's first parent.
  action squash(b) = {
    val t = trees.get(b)
    val q = squashed(fork.get(b), t)
    val refused = R.dangling and q.dangles
    val out = if (refused) t else q.tree
    val s = did("squash", b, 0, false, not(refused), if (refused) "dangling" else if (out == t) "same" else "valid", Set())
    if (b == MAIN) all {
      justMerged,
      trees' = trees.set(MAIN, out), fork' = fork, justMerged' = (out == t), before' = t, last' = s,
      steps' = steps + 1, hist' = hist, histAls' = histAls,
    } else commit(b, out, s)
  }

  /// `check` on any branch: the tree alone.
  action check(b) = {
    val errs = checkErrs(trees.get(b))
    all {
      trees' = trees, fork' = fork, justMerged' = justMerged, before' = NO_TREE,
      last' = did("check", b, 0, false, errs.size() == 0, firstOf(errs), errs), steps' = steps + 1,
      hist' = hist, histAls' = histAls,
    }
  }

  /// CI merges a work branch whose check passes and which git merges cleanly; post-merge then
  /// checks main and looks for a collision.
  action merge(b) = all {
    WORK.contains(b),
    val base = fork.get(b)
    val main = trees.get(MAIN)
    val work = trees.get(b)
    val m = merged(base, main, work)
    val hit = collides(base, main, work)
    val errs = checkErrs(m).union(if (R.join and hit) Set("collision") else Set())
    all {
      work != base, checkErrs(work).size() == 0, clean(base, main, work),
      trees' = trees.set(MAIN, m), fork' = fork.set(b, work).set(MAIN, main),
      justMerged' = true, before' = NO_TREE, hist' = hist.union(notedIds(m)),
      histAls' = histAls.union(heldAls(m)),
      last' = did("merge", b, 0, hit, errs.size() == 0, firstOf(errs), errs), steps' = steps + 1,
    },
  }

  action step = {
    nondet b = WORK.oneOf()
    nondet br = WORK.union(Set(MAIN)).oneOf()
    nondet n = LAWS.oneOf()
    nondet k = LETTER_SET.union(Set("")).oneOf()
    nondet slot = SLOTS.oneOf()
    nondet body = Bool.oneOf()
    all {
      steps < MAX_STEPS,
      any {
        declare(b, n, body), addClause(b, n, body), strike(b, n, k), unstrike(b, n, k), remove(b, n, k),
        editLaw(b, n), addPointer(b, slot, n, k), removePointer(b, slot), rebranch(b), accept(b, n),
        schemeRemint(b), squash(br), check(br), merge(b),
      },
    }
  }

  // ---- invariants ----

  /// squash changes neither the text nor the body of a live clause.
  val inv_squashKeepsLive = not(last.kind == "squash" and last.done) or {
    val t = trees.get(last.branch)
    before.laws.keys().forall(n => {
      val l = before.laws.get(n)
      and {
        if (l.st == "live") t.laws.keys().contains(n) and { ...t.laws.get(n), als: l.als } == l else true,
        if (t.laws.keys().contains(n)) l.als.keys().forall(k => stOf(l.als.get(k)) != LIVE or t.laws.get(n).als.get(k) == l.als.get(k))
        else true,
      }
    })
  }
  /// After a squash, every pointer names what it named before: nothing removed under it.
  val inv_noDangling = not(last.kind == "squash" and last.done) or {
    val t = trees.get(last.branch)
    t.ptrs.keys().forall(s => target(before, t.ptrs.get(s)) == target(t, t.ptrs.get(s)))
  }
  /// After an accept, every law of the base found before is found again, but the law it
  /// removed: an id published and reminted resolves through its alias, down a chain of accepts.
  val inv_aliasResolves = not(last.kind == "accept") or {
    val base = fork.get(last.branch)
    val t = trees.get(last.branch)
    base.laws.keys().forall(n =>
      if (before.laws.keys().contains(n) and found(base.laws.get(n), before.laws.get(n)) and
          not(last.why == "removed" and n == last.law))
        t.laws.keys().contains(n) and found(base.laws.get(n), t.laws.get(n))
      else true)
  }
  /// After a removal, no marker names the struck law, a removed law left while the fork held it
  /// active, and every pointer left names what it named before.
  val inv_removedClean = not(last.kind == "accept" and (last.why == "removed" or last.why == "unmarked")) or {
    val t = trees.get(last.branch)
    val l = before.laws.get(last.law)
    val base = fork.get(last.branch)
    and {
      t.ptrs.keys().forall(s => target(before, t.ptrs.get(s)) == target(t, t.ptrs.get(s))),
      t.ptrs.keys().forall(s => not(slotKind(s) == "land" and lawOf(idOf(t.ptrs.get(s))) == last.law and names(l, idOf(t.ptrs.get(s))))),
      last.why == "unmarked" or not(base.laws.keys().contains(last.law) and found(base.laws.get(last.law), l) and base.laws.get(last.law).st == "live"),
    }
  }
  /// A merge where one parent changed a law and the other a marker of its id is flagged.
  val inv_mergeFlagged = not(last.kind == "merge" and last.flag) or (not(last.done) and last.errs.contains("collision"))
  /// No squash leaves a body with no clause.
  val inv_noStray = trees.keys().forall(b => trees.get(b).stray == 0)
  /// No new clause takes a letter main's history wrote for its law, deleted since or not.
  val inv_letterFresh = not(last.kind == "addClause" and last.why == "reused")

  val inv_all = and {
    inv_squashKeepsLive, inv_noDangling, inv_aliasResolves, inv_mergeFlagged, inv_noStray,
    inv_removedClean, inv_letterFresh,
  }
  /// What a strawman must reach: a live clause or a pointer harmed by squash, a body left behind,
  /// a published id lost by accept, a collision merged silently, a published letter given again. Every invariant of inv_all is
  /// such a harm.
  val inv_harm = inv_all

  // ---- witnesses: each must be reached, which quint reports as a violation ----

  def acted: Tree = trees.get(last.branch)
  def squashDid: bool = last.kind == "squash" and last.why == "valid"

  val wit_squashRefused = not(last.kind == "squash" and last.why == "dangling")
  /// A struck letter of a published law, with a body, becomes a tombstone, its body deleted.
  val wit_tombstoneBody = not(squashDid and acted.laws.keys().exists(n => acted.laws.get(n).als.keys().exists(k =>
    stOf(acted.laws.get(n).als.get(k)) == TOMB and stOf(before.laws.get(n).als.get(k)) == STRUCK and
      bodyOf(before.laws.get(n).als.get(k)) > 0)))
  /// A law born on the branch and struck is deleted, its clauses with it.
  val wit_bornDeleted = not(squashDid and before.laws.keys().exists(n =>
    if (acted.laws.keys().contains(n)) before.laws.get(n).als.keys().exists(k => not(acted.laws.get(n).als.keys().contains(k)))
    else true))
  /// A struck letter born on the branch stays, a live compound under it.
  val wit_keptForCompound = not(last.kind == "squash" and last.done and acted.laws.keys().exists(n =>
    acted.laws.get(n).als.keys().exists(k => stOf(acted.laws.get(n).als.get(k)) == STRUCK and
      acted.laws.get(n).als.keys().exists(c => isUnder(c, k) and stOf(acted.laws.get(n).als.get(c)) == LIVE))))
  val wit_alias = not(last.kind == "accept" and last.why == "alias")
  val wit_collision = not(last.kind == "merge" and last.why == "collision")
  /// Two accepts of one law, each of a published id: two aliases on main.
  val wit_aliasChain = not(trees.get(MAIN).laws.keys().exists(n => trees.get(MAIN).laws.get(n).aliases.length() >= 2))
  /// A scheme remint reaches main, held to a base whose id was the older scheme's.
  val wit_remintMerged = not(last.kind == "merge" and last.done and mainPrev.laws.keys().exists(n =>
    mainPrev.laws.get(n).id % 10 == LEGACY and trees.get(MAIN).laws.keys().contains(n) and
      trees.get(MAIN).laws.get(n).id % 10 != LEGACY))
  val wit_squashOnMain = not(last.kind == "squash" and last.branch == MAIN and last.why == "valid")
  /// A struck law removed by accept, and one whose markers only go while the fork holds it active.
  val wit_removed = not(last.kind == "accept" and last.why == "removed")
  val wit_unmarked = not(last.kind == "accept" and last.why == "unmarked")
  /// A removed law's id refused when it is declared again.
  val wit_frozen = not(last.why == "frozen")
}
