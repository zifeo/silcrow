// -*- mode: Bluespec; -*-
/// Silcrow's register across branches (README.md, "How this surfaces with git"): the default
/// branch `main` and work branches. Each branch holds a tree: laws, their lettered clauses and the
/// pointers that name them. People edit any branch, `main` included (declare, add a letter,
/// strike, reword, add or drop a pointer, and by mistake unstrike or delete); the tool runs `fix`,
/// `accept`, `fix --remint`, `compress`, `squash`, `check` and the `post-merge` hook on any
/// branch, `squash` and `compress` on `main` with `--on-default-branch`. CI merges a work branch
/// only when its comparing `check` passes. Each rule of the tool is a field of R, so a strawman
/// drops one.
///
/// No text: a law is a number and a version of its carrying sentence, a clause a letter whose
/// text never changes, a body (table, fence, continuation) a count. An id hashes the sentence:
/// `10 * law + version`, or SHARED for the one sentence any law may take, so two laws can mint
/// one id, or `10 * law + 9`, the id an older scheme minted. The replayer (tests/replay.rs)
/// renders every state as notes and code, runs each step with the binary and compares its answer
/// and the tree.
///
/// What the model leaves out, which tests of the code cover: more than one project, the worktree
/// and the index apart from `HEAD` (every step commits), pins and digests, adoptions, the block of
/// `AGENTS.md`, drafts, `§!`, eject, mentions, the text of a clause, heads written by hand, and a
/// merge of two branches that each minted one id for different laws, which post-merge reports.
module silcrow {
  /// block: squash deletes a removed clause whole: its head, its attached body and, for a law, its
  /// clauses (mstqr8xqs.e). dangling: squash refuses while a pointer names a clause it would
  /// erase (mstqr8xqs.g). alias: accept and `fix --remint` keep a published id as an alias anchor
  /// in the head (b73qzqyt9). join: post-merge joins a law change and a marker change on the id
  /// across every file either parent changed (dveb6b5vj.a). burn: a new clause takes the letter
  /// after the last one its law writes or main's history held for it (p3d0xmb3t.b); without it a
  /// person writes the first free letter. published: `compress` waits for the strike its base
  /// holds (wt9yvd3gw.c). keep: squash leaves a law main held active as the branch wrote it,
  /// struck text included (mstqr8xqs.f), and accept refuses a law the base holds struck whose
  /// text moved (sh08cg85f.o); without it both write the base's version back. parent: squash
  /// keeps a struck letter while a live compound hangs under it (pxb8k3rpp.h). frozen: `fix`,
  /// `accept` and `fix --remint` refuse an id a removed law carried (cmx8g7zp2.b, n78k6apjw.g).
  /// follow: a remint rewrites every pointer to the new id (tavfa9ps9.g). compare: CI's
  /// comparing `check` fails a strike its point holds and the branch undid or rewrote, a burned
  /// letter written live, a letter its point wrote and the tree dropped, and a taken id
  /// (sh08cg85f.g, sh08cg85f.o, pxb8k3rpp.j, pxb8k3rpp.k, cmx8g7zp2.b). held: squash erases a
  /// struck law or clause the first-parent history of main held active in no commit up to its
  /// comparison point, the same on a branch and on main (m2gcm2ckr.c); without it squash keeps
  /// what its base tree holds, main's the first parent of its last merge. exempt: a comparing
  /// `check` passes a dropped letter `squash` would erase (p3d0xmb3t.c). revive: `fix` refuses an
  /// active clause on a letter the base holds struck or main's history wrote (pxb8k3rpp.k).
  /// dup: `fix`, `accept` and `fix --remint` refuse an id another law carries, and `fix` and
  /// `accept` one another law keeps as an alias anchor (cmx8g7zp2.a, cmx8g7zp2.d).
  type Rules = {
    block: bool, dangling: bool, alias: bool, join: bool, burn: bool,
    published: bool, keep: bool, parent: bool, frozen: bool, follow: bool, compare: bool,
    held: bool, exempt: bool, revive: bool, dup: bool,
  }

  /// st: "live" or "struck". aliases: the alias anchors of the head, newest first. als: each
  /// letter's state, `st + 3 * body` (see `al`), so the types stay small enough for Apalache.
  type Law = { id: int, st: str, ver: int, aliases: List[int], als: str -> int }
  /// A marker (in a code slot) or a cite (in a note slot), see `slotKind` and `ptr`.
  type Ptr = int
  /// Laws by number, one note each; pointers by slot, one file each. stray: body blocks a squash
  /// left with no clause above them.
  type Tree = { laws: int -> Law, ptrs: str -> Ptr, stray: int }
  /// The last step and the tool's answer, which the replayer compares: done or refused, why, and
  /// for check and post-merge every kind of error reported. letter: the clause a step named or
  /// the letter `fix` gave; ver: the sentence `declare` wrote.
  type Step = { kind: str, branch: str, law: int, letter: str, ver: int, flag: bool, done: bool, why: str, errs: Set[str] }
  /// What main's first-parent history held up to a branch's comparison point, the newest commit
  /// of that history its fork point holds (m2gcm2ckr.a): ids as a head or an alias anchor, letters
  /// by `held(n, k)`, what it held active as `ptr(id, k)`, and the ids that commit names.
  type Point = { ids: Set[int], als: Set[int], live: Set[int], names: Set[int] }

  const R: Rules
  const LAWS: Set[int]
  const WORK: Set[str]
  /// Authoring order of the letters; "aa" is a compound of "a".
  const LETTERS: List[str]
  const LAND_SLOTS: Set[str]
  const CITE_SLOTS: Set[str]
  /// Below SHARED, which marks the shared sentence.
  const MAX_VER: int
  /// The steps of a run, so TLC can explore every state of a small instance within them.
  const MAX_STEPS: int
  /// Whether the verbs that edit a tree act on main too, or on the work branches alone; squash
  /// and check act on every branch either way.
  const MAIN_EDITS: bool
  /// Whether a run stops at a compound with no parent, the state fnd_orphanCompound reaches,
  /// which the laws disagree on, so the invariants after it check no promise: TLC stops there,
  /// the simulator goes on so the finding stays reached.
  const STOP_AT_ORPHAN: bool

  pure val MAIN = "main"
  pure val LEGACY = 9
  /// The sentence any law may take, so its id is the same whatever law carries it.
  pure val SHARED = 8
  pure val LETTER_SET: Set[str] = LETTERS.foldl(Set(), (s, l) => s.union(Set(l)))
  pure val SLOTS: Set[str] = LAND_SLOTS.union(CITE_SLOTS)
  pure val NO_LAWS: int -> Law = Map()
  pure val NO_PTRS: str -> Ptr = Map()
  pure val NO_TREE: Tree = { laws: NO_LAWS, ptrs: NO_PTRS, stray: 0 }
  /// The sentences a writer may give a law, the shared one only where a second law can take it.
  pure val SHARING: Set[int] = if (LAWS.size() > 1) Set(SHARED) else Set()
  pure val VERS: Set[int] = 0.to(MAX_VER).union(SHARING)

  /// A letter's state: LIVE, STRUCK or TOMB, the `(x) **Retired.**` line; and its body, the
  /// blocks (table, fence, continuation) attached under it.
  pure val LIVE = 0
  pure val STRUCK = 1
  pure val TOMB = 2
  pure def al(st, body) = st + 3 * body
  pure def stOf(a) = a % 3
  pure def bodyOf(a) = a / 3
  pure def stName(st) = if (st == LIVE) "live" else if (st == STRUCK) "struck" else "tomb"

  pure def mint(n, ver) = if (ver == SHARED) SHARED else 10 * n + ver

  /// A pointer is `10 * id + c`, c the code of the letter it names, 0 for the law itself.
  pure def code(k) = if (k == "") 0 else if (k == "a") 1 else if (k == "aa") 2 else 3
  pure def ptr(id, k) = 10 * id + code(k)
  pure def idOf(p) = p / 10
  pure def letterOf(p) = if (p % 10 == 0) "" else if (p % 10 == 1) "a" else if (p % 10 == 2) "aa" else "b"
  pure def has(l, x) = l.foldl(false, (acc, y) => acc or y == x)
  pure def isUnder(c, p) = c == "aa" and p == "a"
  pure def slotKind(slot) = if (CITE_SLOTS.contains(slot)) "cite" else "land"
  pure def withLaw(t, n, l) = { ...t, laws: t.laws.put(n, l) }
  /// The law carries `id` now or keeps it as an alias anchor.
  pure def names(l, id) = l.id == id or has(l.aliases, id)
  pure def lawIds(l) = Set(l.id).union(l.aliases.foldl(Set(), (s, a) => s.union(Set(a))))
  pure def idsOf(t) = t.laws.keys().fold(Set(), (acc, n) => acc.union(lawIds(t.laws.get(n))))
  pure def namedIn(t, id) = t.laws.keys().exists(n => names(t.laws.get(n), id))
  /// The lowest law number of `ns`, 0 when it is empty: the notes are read in that order.
  pure def lowest(ns) = ns.fold(0, (acc, n) => if (acc == 0 or n < acc) n else acc)
  /// The law an id resolves to: the first that carries it, else the first that keeps it as an
  /// alias anchor (b73qzqyt9.b), 0 for none.
  pure def holder(t, id) = {
    val carrying = t.laws.keys().filter(n => t.laws.get(n).id == id)
    if (carrying.size() > 0) lowest(carrying) else lowest(t.laws.keys().filter(n => has(t.laws.get(n).aliases, id)))
  }
  /// No id is carried or kept by two laws (cmx8g7zp2.a, cmx8g7zp2.d).
  pure def uniqueNames(t) = t.laws.keys().forall(n => t.laws.keys().forall(m =>
    n == m or lawIds(t.laws.get(n)).intersect(lawIds(t.laws.get(m))).size() == 0))

  pure def did(kind, b, n, flag, done, why, errs) =
    { kind: kind, branch: b, law: n, letter: "", ver: 0, flag: flag, done: done, why: why, errs: errs }

  // ---- the graph as check reads it ----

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

  /// A published law is found again by its id or by an alias anchor, never by its sentence
  /// (b73qzqyt9.e, Published::letters_of).
  pure def found(bl, nl) = names(nl, bl.id)

  /// The kinds of error `check` reports on `t`, which it reads alone.
  pure def checkErrs(t) = {
    val targets = t.ptrs.keys().map(s => { kind: slotKind(s), at: target(t, t.ptrs.get(s)) })
    Set("hash", "unresolved", "struck", "duplicate", "orphan").filter(e =>
      if (e == "hash") t.laws.keys().exists(n => t.laws.get(n).id != mint(n, t.laws.get(n).ver))
      else if (e == "unresolved") targets.exists(x => x.at == "none")
      else if (e == "struck") targets.exists(x => x.kind == "land" and x.at != "none" and x.at != "live")
      else if (e == "duplicate") not(uniqueNames(t))
      else not(parentsWritten(t)))
  }

  /// Every compound the tree writes has its parent above it, whatever their states: the parser
  /// fails a compound with no parent.
  pure def parentsWritten(t) = t.laws.keys().forall(n => t.laws.get(n).als.keys().forall(k =>
    LETTER_SET.forall(p => not(isUnder(k, p)) or t.laws.get(n).als.keys().contains(p))))

  /// parentsWritten in set sizes, for the step's guard: TLC runs a quantifier in a step as it runs
  /// a choice, which made it about twenty times the work.
  pure def noOrphan(t) = t.laws.keys().filter(n => t.laws.get(n).als.keys().filter(k =>
    LETTER_SET.filter(p => isUnder(k, p) and not(t.laws.get(n).als.keys().contains(p))).size() > 0).size() > 0).size() == 0

  pure def firstOf(errs) =
    if (errs.contains("collision")) "collision"
    else if (errs.contains("revived")) "revived"
    else if (errs.contains("struckText")) "struckText"
    else if (errs.contains("burned")) "burned"
    else if (errs.contains("dropped")) "dropped"
    else if (errs.contains("taken")) "taken"
    else if (errs.contains("duplicate")) "duplicate"
    else if (errs.contains("orphan")) "orphan"
    else if (errs.contains("hash")) "hash"
    else if (errs.contains("unresolved")) "unresolved"
    else if (errs.contains("struck")) "struck"
    else "valid"

  // ---- what main's history held ----

  /// The letter `k` of law `n`, as main's history holds it.
  pure def held(n, k) = 10 * n + code(k)

  pure def heldAls(t) =
    t.laws.keys().fold(Set(), (acc, n) => acc.union(t.laws.get(n).als.keys().map(k => held(n, k))))

  /// What a commit holds active: each id and alias anchor of a live law as `ptr(id, "")`, and
  /// per such id each live letter as `ptr(id, k)` (published::held_active).
  pure def liveHeld(t) = t.laws.keys().fold(Set(), (acc, n) => {
    val l = t.laws.get(n)
    if (l.st != "live") acc
    else lawIds(l).fold(acc, (a, id) => a.union(Set(ptr(id, "")))
      .union(l.als.keys().filter(k => stOf(l.als.get(k)) == LIVE).map(k => ptr(id, k))))
  })

  /// `l` was held active, by its id or an alias anchor, in the history `live` reads.
  pure def heldLaw(live, l) = lawIds(l).exists(id => live.contains(ptr(id, "")))
  pure def heldLetter(live, l, k) = lawIds(l).exists(id => live.contains(ptr(id, k)))

  // ---- squash ----

  /// A law after squash: its letters kept, the letters it removed, and the bodies left with no
  /// letter above them. Without R.block a removed letter leaves its body behind.
  type Folded = { als: str -> int, above: str, left: int, removed: Set[str] }

  pure def squashLaw(keep, l) =
    LETTERS.foldl({ als: Map(), above: "", left: 0, removed: Set() }, (acc, k) =>
      if (not(l.als.keys().contains(k))) acc
      else if (keep.contains(k)) { ...acc, als: acc.als.put(k, l.als.get(k)), above: k }
      // An erased letter goes with its body (pxb8k3rpp.g, mstqr8xqs.e).
      else { ...acc, left: acc.left + (if (R.block) 0 else bodyOf(l.als.get(k))), removed: acc.removed.union(Set(k)) })

  pure def liveCompoundUnder(t, n, k) =
    if (t.laws.keys().contains(n)) t.laws.get(n).als.keys().exists(c => isUnder(c, k) and stOf(t.laws.get(n).als.get(c)) == LIVE)
    else false

  /// What squash erases with R.held, from what main's first-parent history held active up to
  /// its comparison point: a struck law it never held active, with its clauses; under a struck
  /// law it held active, each clause it never held active; under a live law, each struck clause
  /// or tombstone it never held active with no live compound under it (sh08cg85f.j,
  /// pxb8k3rpp.g, pxb8k3rpp.h, mstqr8xqs.f). Without R.held, what the base tree holds is kept:
  /// a law it finds, with the letters it writes.
  pure def erasure(live, base, t) = {
    val pub = t.laws.keys().mapBy(n =>
      if (R.held) heldLaw(live, t.laws.get(n))
      else if (base.laws.keys().contains(n)) found(base.laws.get(n), t.laws.get(n)) else false)
    val gone = t.laws.keys().filter(n => t.laws.get(n).st == "struck" and not(pub.get(n)))
    val keeps = t.laws.keys().exclude(gone).mapBy(n => {
      val l = t.laws.get(n)
      l.als.keys().filter(k => {
        val heldK = if (R.held) heldLetter(live, l, k)
          else if (pub.get(n)) base.laws.get(n).als.keys().contains(k) else false
        if (l.st == "live") stOf(l.als.get(k)) == LIVE or heldK or (R.parent and liveCompoundUnder(t, n, k))
        else heldK
      })
    })
    { pub: pub, gone: gone, keeps: keeps }
  }

  /// squash: the tree it writes, and whether a pointer would dangle.
  pure def squashed(live, base, t) = {
    val e = erasure(live, base, t)
    val folds = e.keeps.keys().mapBy(n => squashLaw(e.keeps.get(n), t.laws.get(n)))
    val left = e.gone.fold(folds.keys().fold(t.stray, (acc, n) => acc + folds.get(n).left), (acc, n) =>
      t.laws.get(n).als.keys().fold(acc, (a, k) => a + bodyOf(t.laws.get(n).als.get(k))))
    {
      tree: {
        laws: folds.keys().mapBy(n =>
          if (not(R.keep) and e.pub.get(n) and base.laws.keys().contains(n)) base.laws.get(n)
          else { ...t.laws.get(n), als: folds.get(n).als }),
        ptrs: t.ptrs,
        stray: if (R.block) t.stray else left,
      },
      dangles: t.ptrs.keys().exists(s => {
        val p = t.ptrs.get(s)
        val n = holder(t, idOf(p))
        if (n == 0) false
        else if (e.gone.contains(n)) true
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
  /// Each branch's fork point, the merge-base of its `HEAD` with main, which a comparing check,
  /// accept and compress read; main's the first parent of its last merge.
  var fork: str -> Tree
  /// What main's history held up to each work branch's comparison point, read by squash and by
  /// CI's comparing check there.
  var point: str -> Point
  /// Ghost: the acted branch's tree before the last step that edited one tree, which the
  /// invariants compare, each step's pair of states a row of its object's model; NO_TREE after
  /// `check`, `compare`, `rebranch` and `merge`, which move no object along a row.
  var before: Tree
  /// For a merge, `flag` says it joined a law change of one parent and a marker change of the
  /// other, whatever the hook found.
  var last: Step
  var steps: int
  /// main's first-parent history before its current commit: each id its notes held as a law's
  /// id or an alias anchor (published::removed_at), each letter they wrote (held_letters), and
  /// what they held active (held_active). The current commit adds its own (`mainIds`, ...).
  var hist: Set[int]
  var histAls: Set[int]
  var histLive: Set[int]

  def mainTree: Tree = trees.get(MAIN)
  def mainAls: Set[int] = histAls.union(heldAls(mainTree))
  /// What main's history held up to its current commit, the comparison point of main itself.
  def pointNow: Point = {
    ids: hist.union(idsOf(mainTree)), als: mainAls, live: histLive.union(liveHeld(mainTree)),
    names: idsOf(mainTree),
  }
  def pointOf(b) = if (b == MAIN) pointNow else point.get(b)
  /// The tree a verb compares with on branch `b`: its fork point, or on main `HEAD`, the tree
  /// itself (f46qcnawn).
  def baseOf(b) = if (b == MAIN) mainTree else fork.get(b)
  def mainPrev: Tree = fork.get(MAIN)

  /// An id a removed law carried: main's history held it, and main declares it as no law's id
  /// or alias anchor (n78k6apjw.g).
  def taken(id) = hist.contains(id) and not(namedIn(mainTree, id))
  /// An id `fix`, `accept` and `fix --remint` refuse on branch `b`: one `HEAD` does not name that
  /// is taken, or that the fork point names and the branch took out (published::frozen).
  def frozenFor(b, id) =
    not(namedIn(trees.get(b), id)) and (taken(id) or (b != MAIN and namedIn(fork.get(b), id)))

  /// An active clause on a burned letter: a letter the base holds struck or as a tombstone, or
  /// one history `als` wrote for a law the base holds that the base no longer writes. Under a
  /// struck law a letter whose text is unstruck counts too, as the parser reads it.
  pure def burnedIn(base, t, als) = LAWS.exists(n => baseHolds(base, t, n) and t.laws.get(n).als.keys().exists(k =>
    stOf(t.laws.get(n).als.get(k)) == LIVE and
      (if (base.laws.get(n).als.keys().contains(k)) stOf(base.laws.get(n).als.get(k)) != LIVE
       else als.contains(held(n, k)))))

  /// main starts with one published law, minted by this scheme or, after an upgrade, an older one.
  action initWith(legacy) = {
    val t = { stray: 0, ptrs: NO_PTRS, laws: Map(1 -> {
      id: mint(1, if (legacy) LEGACY else 0), st: "live", ver: 0, aliases: List(),
      als: Map("a" -> al(LIVE, 0)),
    }) }
    all {
      trees' = WORK.union(Set(MAIN)).mapBy(_ => t), fork' = WORK.union(Set(MAIN)).mapBy(_ => t),
      point' = WORK.mapBy(_ => { ids: idsOf(t), als: heldAls(t), live: liveHeld(t), names: idsOf(t) }),
      before' = NO_TREE, last' = did("init", MAIN, 1, legacy, true, "", Set()), steps' = 0,
      hist' = Set(), histAls' = Set(), histLive' = Set(),
    }
  }

  action init = { nondet legacy = Bool.oneOf() initWith(legacy) }

  /// A step that leaves `t` on branch `b`, as a commit. A new commit on main moves its last one
  /// into its history.
  action commit(b, t, s) = {
    val moved = b == MAIN and t != mainTree
    all {
      trees' = trees.set(b, t), fork' = fork, point' = point,
      before' = trees.get(b), last' = s, steps' = steps + 1,
      hist' = if (moved) hist.union(idsOf(mainTree)) else hist,
      histAls' = if (moved) histAls.union(heldAls(mainTree)) else histAls,
      histLive' = if (moved) histLive.union(liveHeld(mainTree)) else histLive,
    }
  }

  // ---- people, on any branch ----

  /// A pointer on an alias anchor, as `fix` rewrites it: on the id the law that keeps it carries
  /// now (tavfa9ps9.f).
  pure def current(t, p) = {
    val keepers = t.laws.keys().filter(n => has(t.laws.get(n).aliases, idOf(p)))
    if (keepers.size() > 0) ptr(t.laws.get(lowest(keepers)).id, letterOf(p)) else p
  }
  pure def follow(t) = { ...t, ptrs: t.ptrs.keys().mapBy(s => current(t, t.ptrs.get(s))) }

  /// Why `fix` refuses tree `h` of branch `b`, minting `fresh` when it is not 0, or "": a duplicate
  /// id or an alias anchor of another law (cmx8g7zp2.a, cmx8g7zp2.d), a taken id (n78k6apjw.a),
  /// then an active clause on a burned letter (pxb8k3rpp.k).
  def fixRefusal(b, h, fresh) =
    if (R.dup and fresh != 0 and h.laws.keys().exists(m => h.laws.get(m).id == fresh)) "duplicate"
    else if (R.dup and fresh != 0 and h.laws.keys().exists(m => has(h.laws.get(m).aliases, fresh))) "aliasTaken"
    else if (R.frozen and fresh != 0 and frozenFor(b, fresh)) "frozen"
    else if (R.revive and burnedIn(baseOf(b), h, mainAls)) "burned"
    else ""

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

  /// A `(+)` clause, then `fix`: the letter after the last one the law writes or main's history
  /// held for it, a compound only under a parent the law writes. The step says "reused" when it
  /// writes a letter that history held. `fix` refuses as it does for `declare`.
  action addClause(b, n, body) = all {
    trees.get(b).laws.keys().contains(n),
    val h = trees.get(b)
    val l = h.laws.get(n)
    val used = range(0, LETTERS.length()).select(i =>
      l.als.keys().contains(LETTERS[i]) or mainAls.contains(held(n, LETTERS[i])))
    val after = LETTERS.slice(used.foldl(0, (acc, i) => i + 1), LETTERS.length())
      .select(k => LETTER_SET.forall(p => not(isUnder(k, p)) or l.als.keys().contains(p)))
    val free = if (R.burn) after else LETTERS.select(k => not(l.als.keys().contains(k)))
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
      commit(b, follow({ ...t, ptrs: t.ptrs.keys().exclude(Set(slot)).mapBy(x => t.ptrs.get(x)) }),
        did("removePointer", b, 0, false, true, "", Set())),
    },
  }

  /// A new work branch from main.
  action rebranch(b) = all {
    WORK.contains(b),
    trees' = trees.set(b, mainTree), fork' = fork.set(b, mainTree), point' = point.set(b, pointNow),
    before' = NO_TREE,
    last' = did("rebranch", b, 0, false, true, "", Set()), steps' = steps + 1, hist' = hist,
    histAls' = histAls, histLive' = histLive,
  }

  // ---- the tool ----

  /// The address `n` of tree `t` is the one a verb resolves: no lower law carries its id, or
  /// keeps it when no law carries it.
  pure def addressed(t, n) = holder(t, t.laws.get(n).id) == n

  /// A law reminted to `fresh`: its id kept as an alias anchor when `alias`, and the alias
  /// anchor of `fresh` dropped, which it carries as its id again (n78k6apjw.e).
  pure def reminted(l, fresh, alias) =
    { ...l, id: fresh, aliases: (if (alias) List(l.id) else List()).concat(l.aliases.select(a => a != fresh)) }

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
      val alias = R.alias and base.laws.keys().exists(k => base.laws.get(k).id == l.id)
      val out = {
        laws: t.laws.put(n, reminted(l, fresh, alias)),
        ptrs: if (R.follow) renamed(t.ptrs, Map(l.id -> fresh)) else t.ptrs, stray: t.stray,
      }
      if (fresh == l.id) commit(b, t, did("accept", b, n, false, true, "same", Set()))
      else if (struckTextMoved(base, t, n))
        if (R.keep) commit(b, t, did("accept", b, n, false, false, "struckAtBase", Set()))
        else commit(b, withLaw(t, n, base.laws.get(n)), did("accept", b, n, false, true, "restored", Set()))
      else if (R.dup and t.laws.keys().exists(m => t.laws.get(m).id == fresh))
        commit(b, t, did("accept", b, n, false, false, "duplicate", Set()))
      else if (R.dup and t.laws.keys().exists(m => m != n and has(t.laws.get(m).aliases, fresh)))
        commit(b, t, did("accept", b, n, false, false, "aliasTaken", Set()))
      else if (R.frozen and frozenFor(b, fresh))
        commit(b, t, did("accept", b, n, false, false, "frozen", Set()))
      else commit(b, out, did("accept", b, n, false, true, if (alias) "alias" else "remint", Set()))
    },
  }

  /// `accept <id>` on a struck law, or `accept <id>.<letter>` on a struck clause or a clause of a
  /// struck law: its markers go, and its text stays wherever it runs (a74wk4ecd, sh08cg85f.i,
  /// pxb8k3rpp.f). A struck law reworded as it was struck is refused first (sh08cg85f.p).
  action unmark(b, n, k) = {
    val t = trees.get(b)
    val l = t.laws.get(n)
    val naming = t.ptrs.keys().filter(s => slotKind(s) == "land" and names(l, idOf(t.ptrs.get(s))) and
      (k == "" or letterOf(t.ptrs.get(s)) == k))
    commit(b, { ...t, ptrs: t.ptrs.keys().exclude(naming).mapBy(s => t.ptrs.get(s)) },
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
    val naming = t.ptrs.keys().filter(s => slotKind(s) == "land" and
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
      else commit(b, { ...t, ptrs: t.ptrs.keys().exclude(naming).mapBy(x => t.ptrs.get(x)) }, s),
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
    val held = baseHolds(base, t, n)
    val naming = t.ptrs.keys().filter(s => names(l, idOf(t.ptrs.get(s))) and (k == "" or letterOf(t.ptrs.get(s)) == k))
    val unmarked = { ...t, ptrs: t.ptrs.keys().filter(s => not(naming.contains(s) and slotKind(s) == "land")).mapBy(s => t.ptrs.get(s)) }
    val s = { ...did("compress", b, n, false, true, "", Set()), letter: k }
    all {
      addressed(t, n),
      if (k == "")
        if (l.st == "live") commit(b, t, { ...s, done: false, why: "active" })
        else if (R.published and not(held and base.laws.get(n).st == "struck"))
          commit(b, t, { ...s, done: false, why: "unpublished" })
        else if (naming.exists(x => slotKind(x) == "cite"))
          commit(b, t, { ...s, done: false, why: "cited" })
        else commit(b, { ...unmarked, laws: t.laws.keys().exclude(Set(n)).mapBy(x => t.laws.get(x)) }, { ...s, why: "removed" })
      else if (stOf(l.als.get(k)) == TOMB) commit(b, t, { ...s, done: false, why: "tombAlready" })
      else if (l.st == "struck") commit(b, t, { ...s, done: false, why: "lawStruck" })
      else if (stOf(l.als.get(k)) == LIVE) commit(b, t, { ...s, done: false, why: "active" })
      else if (R.published and not(baseHoldsLetterStruck(base, t, n, k)))
        commit(b, t, { ...s, done: false, why: "unpublished" })
      else if (naming.exists(x => slotKind(x) == "cite"))
        commit(b, t, { ...s, done: false, why: "cited" })
      else commit(b, withLaw(unmarked, n, { ...l, als: l.als.set(k, al(TOMB, 0)) }), { ...s, why: "tomb" }),
    },
  }

  /// Every pointer on an old id of `remap` moved to its new id at once.
  pure def renamed(ptrs, remap) =
    ptrs.keys().mapBy(s => if (remap.keys().contains(idOf(ptrs.get(s)))) ptr(remap.get(idOf(ptrs.get(s))), letterOf(ptrs.get(s))) else ptrs.get(s))

  /// `fix --remint`: every id that does not hash its sentence is minted again, and an id the base
  /// declares stays as an alias anchor, as accept keeps it. It refuses, and writes nothing, as it
  /// reads each law in turn: a law the base holds struck whose text moved, which it reads for
  /// every law, a struck law reworded as it was struck, and an id a law keeping its id carries or
  /// an earlier law mints; then an alias anchor of a law, then a taken id.
  action schemeRemint(b) = {
    val t = trees.get(b)
    val base = baseOf(b)
    val stale = t.laws.keys().filter(n => t.laws.get(n).id != mint(n, t.laws.get(n).ver))
    val fresh = stale.mapBy(n => mint(n, t.laws.get(n).ver))
    val owners = t.laws.keys().exclude(stale).map(n => t.laws.get(n).id)
    val minting = stale.filter(n => not(has(t.laws.get(n).aliases, fresh.get(n))))
    val out = {
      laws: t.laws.keys().mapBy(n => if (stale.contains(n)) reminted(t.laws.get(n), fresh.get(n),
        R.alias and base.laws.keys().exists(k => base.laws.get(k).id == t.laws.get(n).id)) else t.laws.get(n)),
      ptrs: if (R.follow) renamed(t.ptrs, stale.map(n => t.laws.get(n).id).mapBy(id => fresh.get(lowest(stale.filter(n => t.laws.get(n).id == id))))) else t.ptrs,
      stray: t.stray,
    }
    val s = did("schemeRemint", b, 0, false, true, if (stale.size() == 0) "same" else "valid", Set())
    val refusal = firstWhy(t.laws.keys().mapBy(n =>
      if (struckTextMoved(base, t, n)) "struckAtBase"
      else if (not(stale.contains(n))) ""
      else if (struckMoved(base, t, n)) "struckMoved"
      else if (R.dup and (owners.contains(fresh.get(n)) or stale.exists(m => m < n and fresh.get(m) == fresh.get(n)))) "duplicate"
      else ""))
    // An id a law keeps as an alias anchor, or one a law reminted in the same run keeps as its
    // anchor since the base declares it.
    val kept = t.laws.keys().fold(Set(), (acc, m) => acc.union(lawIds(t.laws.get(m)).exclude(Set(t.laws.get(m).id))))
      .union(stale.filter(m => R.alias and base.laws.keys().exists(k => base.laws.get(k).id == t.laws.get(m).id)).map(m => t.laws.get(m).id))
    if (refusal != "") commit(b, t, { ...s, done: false, why: refusal })
    else if (R.dup and minting.exists(n => kept.contains(fresh.get(n))))
      commit(b, t, { ...s, done: false, why: "aliasTaken" })
    else if (R.frozen and minting.exists(n => frozenFor(b, fresh.get(n))))
      commit(b, t, { ...s, done: false, why: "frozen" })
    else commit(b, out, s)
  }

  /// `squash` on a work branch, or on main with `--on-default-branch`, against what main's
  /// first-parent history held active up to its comparison point: on main `HEAD`, on a branch
  /// the newest commit of that history its fork point holds (m2gcm2ckr.a).
  action squash(b) = {
    val t = trees.get(b)
    val q = squashed(pointOf(b).live, fork.get(b), t)
    val refused = R.dangling and q.dangles
    val out = if (refused) t else q.tree
    commit(b, out, did("squash", b, 0, false, not(refused), if (refused) "dangling" else if (out == t) "same" else "valid", Set()))
  }

  /// `check` on any branch: the tree alone.
  action check(b) = {
    val errs = checkErrs(trees.get(b))
    all {
      trees' = trees, fork' = fork, point' = point, before' = NO_TREE,
      last' = did("check", b, 0, false, errs.size() == 0, firstOf(errs), errs), steps' = steps + 1,
      hist' = hist, histAls' = histAls, histLive' = histLive,
    }
  }

  /// CI's comparing `check` on a work branch, against its fork point: `check`'s errors and, under
  /// R.compare, what the comparison adds.
  action compare(b) = {
    val errs = checkErrs(trees.get(b)).union(if (R.compare) compareErrs(b) else Set())
    all {
      WORK.contains(b),
      trees' = trees, fork' = fork, point' = point, before' = NO_TREE,
      last' = did("compare", b, 0, false, errs.size() == 0, firstOf(errs), errs), steps' = steps + 1,
      hist' = hist, histAls' = histAls, histLive' = histLive,
    }
  }

  /// CI merges a work branch whose check and comparing check pass and which git merges cleanly;
  /// post-merge then checks main and looks for a collision. A merge whose two sides minted one id
  /// for two laws is left out.
  action merge(b) = all {
    WORK.contains(b),
    val base = fork.get(b)
    val main = mainTree
    val work = trees.get(b)
    val m = merged(base, main, work)
    val hit = collides(base, main, work)
    val errs = checkErrs(m).union(if (R.join and hit) Set("collision") else Set())
    all {
      work != base, checkErrs(work).size() == 0, clean(base, main, work), uniqueNames(m),
      not(R.compare) or compareErrs(b).size() == 0,
      trees' = trees.set(MAIN, m), fork' = fork.set(b, work).set(MAIN, main), point' = point,
      before' = NO_TREE, hist' = hist.union(idsOf(main)), histAls' = histAls.union(heldAls(main)),
      histLive' = histLive.union(liveHeld(main)),
      last' = did("merge", b, 0, hit, errs.size() == 0, firstOf(errs), errs), steps' = steps + 1,
    },
  }

  pure val BRANCHES = WORK.union(Set(MAIN))
  pure val EDITED = if (MAIN_EDITS) BRANCHES else WORK
  pure val CLAUSES = LETTER_SET.union(Set(""))

  /// Each verb binds only the choices it reads: bound once for every verb, they made TLC run each
  /// verb once per choice of every other, about 14 times the work for the same states.
  action step = all {
    steps < MAX_STEPS,
    not(STOP_AT_ORPHAN) or BRANCHES.filter(x => not(noOrphan(trees.get(x)))).size() == 0,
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

  // ---- what each step read ----

  /// main's tree before the last step: the first parent of a merge, the tree a step on main
  /// found, or main as it stands.
  def preMain: Tree =
    if (last.kind == "merge") mainPrev else if (last.branch == MAIN) before else mainTree
  /// main's history before the last step, up to the commit it then stood at.
  def preAls: Set[int] = histAls.union(heldAls(preMain))
  def preLive: Set[int] = histLive.union(liveHeld(preMain))
  /// An id taken before the last step, which `hist` keeps: a step on main moves only ids
  /// `preMain` names into it.
  def preTaken(x) = hist.contains(x) and not(namedIn(preMain, x))
  /// The base the last step read: `HEAD` on main, else the fork point of its branch.
  def stepBase: Tree = if (last.branch == MAIN) before else fork.get(last.branch)
  /// What main's history held active up to the comparison point the last step read.
  def stepLive: Set[int] = if (last.branch == MAIN) preLive else point.get(last.branch).live

  // ---- invariants ----

  /// squash changes neither the text nor the body of a live clause of a live law.
  val inv_squashKeepsLive = not(last.kind == "squash" and last.done) or {
    val t = trees.get(last.branch)
    before.laws.keys().forall(n => {
      val l = before.laws.get(n)
      and {
        if (l.st == "live") t.laws.keys().contains(n) and { ...t.laws.get(n), als: l.als } == l else true,
        if (t.laws.keys().contains(n)) l.als.keys().forall(k => l.st != "live" or stOf(l.als.get(k)) != LIVE or
          (t.laws.get(n).als.keys().contains(k) and t.laws.get(n).als.get(k) == l.als.get(k)))
        else true,
      }
    })
  }
  /// After a squash, every pointer names what it named before: nothing removed under it.
  val inv_noDangling = not(last.kind == "squash" and last.done) or {
    val t = trees.get(last.branch)
    t.ptrs.keys().forall(s => target(before, t.ptrs.get(s)) == target(t, t.ptrs.get(s)))
  }
  /// II2: after an accept or a scheme remint, every law of the base found before is found again:
  /// an id published and reminted resolves through its alias, down a chain of remints.
  val inv_aliasResolves = not(last.kind == "accept" or last.kind == "acceptMany" or last.kind == "schemeRemint") or {
    val base = stepBase
    val t = trees.get(last.branch)
    base.laws.keys().forall(n =>
      if (before.laws.keys().contains(n) and found(base.laws.get(n), before.laws.get(n)))
        t.laws.keys().contains(n) and found(base.laws.get(n), t.laws.get(n))
      else true)
  }
  /// `accept`, of one address or several, moves no law and no letter to another state of its
  /// model, a remint (sh08cg85f.e) or an unmark (sh08cg85f.i, pxb8k3rpp.f) alike, and keeps each
  /// law's sentence and letters as the step found them: a strike the base holds is refused,
  /// never written back.
  val inv_acceptKeepsText = not(last.kind == "accept" or last.kind == "acceptMany") or {
    val t = trees.get(last.branch)
    LAWS.forall(n => and {
      lawState(before, n) == lawState(t, n),
      LETTER_SET.forall(k => letterState(before, n, k) == letterState(t, n, k)),
      lawState(t, n) == "absent" or (t.laws.get(n).ver == before.laws.get(n).ver and t.laws.get(n).als == before.laws.get(n).als),
    })
  }
  /// squash keeps, as the branch wrote them, every law and every letter main's first-parent
  /// history held active up to its comparison point, so it never erases what a reader outside
  /// the branch held in force, before the merge or after it (sh08cg85f.j, pxb8k3rpp.h,
  /// mstqr8xqs.f).
  val inv_squashKeepsHeld = not(last.kind == "squash" and last.done) or {
    val t = trees.get(last.branch)
    before.laws.keys().forall(n => {
      val l = before.laws.get(n)
      not(heldLaw(stepLive, l)) or (t.laws.keys().contains(n) and t.laws.get(n).st == l.st and
        l.als.keys().forall(k => not(heldLetter(stepLive, l, k)) or
          (t.laws.get(n).als.keys().contains(k) and t.laws.get(n).als.get(k) == l.als.get(k))))
    })
  }
  /// After a squash, nothing it may erase is left: no struck law main's history never held
  /// active, and under a law that stays no struck clause or tombstone it never held active with
  /// no live compound under it, nor a clause of a struck law it never held active. The tree is
  /// the same whether the squash runs before the merge or after it (m2gcm2ckr.c).
  val inv_squashErasesUnheld = not(last.kind == "squash" and last.done) or {
    val t = trees.get(last.branch)
    t.laws.keys().forall(n => {
      val l = t.laws.get(n)
      if (l.st == "struck") heldLaw(stepLive, l) and l.als.keys().forall(k => heldLetter(stepLive, l, k))
      else l.als.keys().forall(k => stOf(l.als.get(k)) == LIVE or heldLetter(stepLive, l, k) or liveCompoundUnder(t, n, k))
    })
  }
  /// A squash on a work branch adds no `dropped` finding to its comparing check: what squash
  /// erases at its point, a comparing check there passes (p3d0xmb3t.c, B2-1). The parent that
  /// fnd_orphanCompound erases from under a compound it keeps is that finding, dropped as well.
  val inv_squashThenCompare = not(last.kind == "squash" and last.done and last.branch != MAIN) or
    not(parentsWritten(trees.get(last.branch))) or
    not(droppedIn(fork.get(last.branch), trees.get(last.branch), point.get(last.branch))) or
      droppedIn(fork.get(last.branch), before, point.get(last.branch))
  /// After an unmark or a compress, no marker names what it acted on, every pointer left names
  /// what it named before, and a compress acted on a strike the base holds.
  val inv_removedClean = not((last.kind == "accept" or last.kind == "acceptMany") and last.why == "unmarked" or
      (last.kind == "compress" and last.done)) or {
    val t = trees.get(last.branch)
    val base = stepBase
    val acted = if (last.kind == "acceptMany") before.laws.keys().filter(n => before.laws.get(n).st == "struck") else Set(last.law)
    and {
      t.ptrs.keys().forall(s => target(before, t.ptrs.get(s)) == target(t, t.ptrs.get(s))),
      acted.forall(n => t.ptrs.keys().forall(s => not(slotKind(s) == "land" and
        names(before.laws.get(n), idOf(t.ptrs.get(s))) and (last.letter == "" or letterOf(t.ptrs.get(s)) == last.letter)))),
      last.kind != "compress" or (base.laws.keys().contains(last.law) and found(base.laws.get(last.law), before.laws.get(last.law))),
    }
  }
  /// A merge where one parent changed a law and the other a marker of its id is flagged.
  val inv_mergeFlagged = not(last.kind == "merge" and last.flag) or (not(last.done) and last.errs.contains("collision"))
  /// No squash leaves a body with no clause.
  val inv_noStray = trees.keys().forall(b => trees.get(b).stray == 0)
  /// No new clause takes a letter main's history wrote for its law, deleted since or not.
  val inv_letterFresh = not(last.kind == "addClause" and last.why == "reused")
  /// `fix` never passes a tree with an active clause on a burned letter: it refuses one written
  /// by hand, and letters a new clause past every burned one (pxb8k3rpp.k, p3d0xmb3t.b).
  val inv_fixRefusesBurned = not((last.kind == "declare" or last.kind == "addClause") and last.done) or
    not(burnedIn(stepBase, trees.get(last.branch), preAls))
  /// `fix`, `accept` and `fix --remint` give no id to a second law: none carries or keeps an id
  /// another law carries or keeps after they mint (cmx8g7zp2.a, cmx8g7zp2.d).
  val inv_mintUnique = not((last.kind == "declare" or last.kind == "accept" or last.kind == "schemeRemint") and last.done) or
    not(uniqueNames(before)) or uniqueNames(trees.get(last.branch))

  // ---- the models (docs/decisions/model.md): each step moves each object along a row ----

  /// The steps the tool takes: `fix` (which ends `declare` and `addClause`), `accept` of one
  /// address or several, `fix --remint`, `squash` and `compress`.
  pure def isTool(kind) = Set("declare", "accept", "acceptMany", "schemeRemint", "squash", "compress").contains(kind)
  /// The steps that edit one tree.
  pure def isModelStep(kind) = isTool(kind) or
    Set("addClause", "strike", "unstrike", "remove", "editLaw", "addPointer", "removePointer").contains(kind)

  /// The base holds law `n` of `t`: it finds it again by id or alias anchor.
  pure def baseHolds(base, t, n) =
    if (base.laws.keys().contains(n) and t.laws.keys().contains(n)) found(base.laws.get(n), t.laws.get(n)) else false
  pure def baseHoldsStruck(base, t, n) = if (baseHolds(base, t, n)) base.laws.get(n).st == "struck" else false
  pure def baseHoldsLetter(base, t, n, k) =
    if (baseHolds(base, t, n)) base.laws.get(n).als.keys().contains(k) else false
  /// The base holds letter `k` struck or as a tombstone: what `compress` turns into a tombstone.
  pure def baseHoldsLetterStruck(base, t, n, k) =
    if (baseHoldsLetter(base, t, n, k)) stOf(base.laws.get(n).als.get(k)) != LIVE else false

  /// The fork holds law `n` struck and `t` has it live, or struck with another sentence: a
  /// published strike is terminal (sh08cg85f.o).
  pure def struckTextMoved(base, t, n) =
    if (baseHoldsStruck(base, t, n)) not(t.laws.get(n).st == "struck" and t.laws.get(n).ver == base.laws.get(n).ver)
    else false

  /// A letter the fork wrote that `t` no longer writes, unless squash would erase its clause at
  /// the point (pxb8k3rpp.j, p3d0xmb3t.c).
  pure def droppedIn(base, t, p) = LAWS.exists(n => baseHolds(base, t, n) and
    base.laws.get(n).als.keys().exists(k => not(t.laws.get(n).als.keys().contains(k)) and
      not(R.exempt and not(heldLetter(p.live, t.laws.get(n), k)) and not(liveCompoundUnder(t, n, k)))))

  /// The kinds of error a comparing `check` on work branch `b` adds to `check`'s: a strike
  /// undone (revived) or its text changed (struckText), a live clause on a burned letter
  /// (burned), a letter the fork wrote that the tree dropped (dropped), and a head the fork and
  /// the point do not declare whose id main's history held up to the point (taken).
  def compareErrs(b) = {
    val base = fork.get(b)
    val t = trees.get(b)
    val p = point.get(b)
    Set("revived", "struckText", "burned", "dropped", "taken").filter(e =>
      if (e == "revived") LAWS.exists(n => baseHoldsStruck(base, t, n) and t.laws.get(n).st == "live")
      else if (e == "struckText") LAWS.exists(n => baseHoldsStruck(base, t, n) and t.laws.get(n).st == "struck" and
        t.laws.get(n).ver != base.laws.get(n).ver)
      else if (e == "burned") burnedIn(base, t, p.als)
      else if (e == "dropped") droppedIn(base, t, p)
      else t.laws.keys().exists(n => {
        val id = t.laws.get(n).id
        not(namedIn(base, id)) and not(p.names.contains(id)) and p.ids.contains(id)
      }))
  }

  /// A law's state in `t`: "absent" (never written, erased, abrogated or deleted), "live" or
  /// "struck". The spec has no draft, so a draft reads as live.
  pure def lawState(t, n) = if (t.laws.keys().contains(n)) t.laws.get(n).st else "absent"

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

  /// A letter's state in `t`: "absent", "retired" under a struck law, or its own.
  pure def letterState(t, n, k) =
    if (not(t.laws.keys().contains(n))) "absent"
    else if (not(t.laws.get(n).als.keys().contains(k))) "absent"
    else if (t.laws.get(n).st == "struck") "retired"
    else stName(stOf(t.laws.get(n).als.get(k)))

  /// The refusal of the lowest law number that has one, or "": a verb reads the notes in that
  /// order and stops at the first.
  pure def firstWhy(whys: int -> str): str = {
    val refusing = whys.keys().filter(n => whys.get(n) != "")
    refusing.fold("", (acc, n) => if (refusing.forall(m => n <= m)) whys.get(n) else acc)
  }

  /// Law `n` of `t` is struck and its sentence no longer hashes its id, and the base does not
  /// hold that sentence: reworded as it was struck, not reminted by a scheme change
  /// (sh08cg85f.p).
  pure def struckMoved(base, t, n) = {
    val l = t.laws.get(n)
    l.st == "struck" and l.id != mint(n, l.ver) and not(baseHolds(base, t, n) and base.laws.get(n).ver == l.ver)
  }

  /// What a row of the model of a clause (pxb8k3rpp) reads of the base, of main's history and of
  /// the tree before the step.
  pure def clauseWhen(base, live, t, n, k) = {
    letterHeldActive: if (t.laws.keys().contains(n)) heldLetter(live, t.laws.get(n), k) else false,
    letterHeldStruck: baseHoldsLetterStruck(base, t, n, k),
    lawHeldStruck: baseHoldsStruck(base, t, n),
    compound: liveCompoundUnder(t, n, k),
  }

  /// A row of the model of a clause (pxb8k3rpp): the step `kind` moves a letter from state `s0` to
  /// `s1`. Row g reads a tombstone as struck, as the parser does: squash erases a tombstone main
  /// never held active (fnd_tombErased).
  pure def clauseRow(kind, s0, s1, c) =
    if (kind == "declare" or kind == "addClause") s0 == "absent" and s1 == "live"
    else if (kind == "strike") (s0 == "live" and s1 == "struck") or s1 == "retired"
    else if (kind == "unstrike") (s0 == "struck" and s1 == "live") or s0 == "retired"
    else if (kind == "remove") s1 == "absent"
    else if (kind == "squash")
      s1 == "absent" and not(c.letterHeldActive) and
        (((s0 == "struck" or s0 == "tomb") and not(c.compound)) or s0 == "retired")
    else if (kind == "compress")
      (s0 == "struck" and s1 == "tomb" and c.letterHeldStruck) or (s0 == "retired" and s1 == "absent" and c.lawHeldStruck)
    else false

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

  /// IL1: each step moves each law along a row of sh08cg85f, or leaves its state.
  val inv_lawModel = not(isModelStep(last.kind)) or {
    val t = trees.get(last.branch)
    val base = stepBase
    LAWS.forall(n => {
      val s0 = lawState(before, n)
      val s1 = lawState(t, n)
      s0 == s1 or lawRow(last.kind, s0, s1, s0 != "absent" and heldLaw(stepLive, before.laws.get(n)), baseHoldsStruck(base, before, n))
    })
  }
  /// Each step moves each letter along a row of pxb8k3rpp, or leaves its state.
  val inv_clauseModel = not(isModelStep(last.kind)) or {
    val t = trees.get(last.branch)
    val base = stepBase
    LAWS.forall(n => LETTER_SET.forall(k => {
      val s0 = letterState(before, n, k)
      val s1 = letterState(t, n, k)
      s0 == s1 or clauseRow(last.kind, s0, s1, clauseWhen(base, stepLive, before, n, k))
    }))
  }
  /// Each step moves each id along a row of n78k6apjw, or leaves its state.
  val inv_idModel = not(isModelStep(last.kind)) or {
    val t = trees.get(last.branch)
    val base = stepBase
    val h = hist.union(idsOf(preMain))
    idsOf(before).union(idsOf(t)).forall(x => {
      val s0 = idState(before, x, h)
      val s1 = idState(t, x, h)
      val n = if (holder(before, x) != 0) holder(before, x) else holder(t, x)
      s0 == s1 or idRow(last.kind, s0, s1, base.laws.keys().exists(m => base.laws.get(m).id == x),
        n != 0 and before.laws.keys().contains(n) and heldLaw(stepLive, before.laws.get(n)), namedIn(preMain, x))
    })
  }
  /// IL2: a tool step other than squash keeps the state, the sentence and each letter of a law
  /// the base holds, except a `compress`, which abrogates a published strike; a remint moves only
  /// its id. What squash keeps is inv_squashKeepsHeld.
  val inv_toolKeepsPublished = not(isTool(last.kind) and last.kind != "squash" and not(last.kind == "compress" and last.done)) or {
    val base = stepBase
    val t = trees.get(last.branch)
    LAWS.forall(n => not(baseHolds(base, before, n)) or (t.laws.keys().contains(n) and {
      val b = before.laws.get(n)
      val a = t.laws.get(n)
      and {
        a.st == b.st, a.ver == b.ver,
        base.laws.get(n).als.keys().forall(k => not(b.als.keys().contains(k)) or a.als.get(k) == b.als.get(k)),
      }
    }))
  }
  /// IL3: of the tool's steps, only `compress` takes a law the base holds out of the tree, one
  /// the base holds struck, and `squash` one it holds struck that main's history never held
  /// active.
  val inv_onlyCompressRemoves = not(isTool(last.kind)) or {
    val base = stepBase
    val t = trees.get(last.branch)
    LAWS.forall(n => not(baseHolds(base, before, n)) or t.laws.keys().contains(n) or
      (last.kind == "compress" and baseHoldsStruck(base, before, n)) or
      (last.kind == "squash" and before.laws.get(n).st == "struck" and not(heldLaw(stepLive, before.laws.get(n)))))
  }
  /// IL4: no tool step makes a struck law, a struck letter or a tombstone live again.
  val inv_strikeTerminal = not(isTool(last.kind)) or {
    val t = trees.get(last.branch)
    t.laws.keys().forall(n => not(before.laws.keys().contains(n)) or {
      val b = before.laws.get(n)
      val a = t.laws.get(n)
      and {
        not(b.st == "struck" and a.st == "live"),
        a.als.keys().forall(k => not(b.als.keys().contains(k)) or stOf(b.als.get(k)) == LIVE or stOf(a.als.get(k)) != LIVE),
      }
    })
  }
  /// IC1: no tool step, and no `(+)` clause `fix` letters, writes a live clause on a letter main's
  /// history held for its law, except that clause unchanged.
  val inv_heldLetterKept = not(isTool(last.kind) or last.kind == "addClause") or {
    val t = trees.get(last.branch)
    t.laws.keys().forall(n => not(before.laws.keys().contains(n)) or
      t.laws.get(n).als.keys().forall(k =>
        not(stOf(t.laws.get(n).als.get(k)) == LIVE and preAls.contains(held(n, k))) or
          (before.laws.get(n).als.keys().contains(k) and before.laws.get(n).als.get(k) == t.laws.get(n).als.get(k))))
  }
  /// IC3: a live compound of a live law has its parent in every tree. Under a struck law every
  /// clause is retired, and squash erases a parent main never held active above a compound it
  /// held (pxb8k3rpp.g).
  val inv_compoundHasParent = trees.keys().forall(b => {
    val t = trees.get(b)
    t.laws.keys().forall(n => t.laws.get(n).st != "live" or t.laws.get(n).als.keys().forall(k =>
      stOf(t.laws.get(n).als.get(k)) != LIVE or LETTER_SET.forall(p => not(isUnder(k, p)) or t.laws.get(n).als.keys().contains(p))))
  })
  /// IC4: a letter becomes a tombstone only along a row of pxb8k3rpp that reaches one:
  /// `compress` of a letter the base holds struck.
  val inv_tombFromPublished = not(isModelStep(last.kind)) or {
    val t = trees.get(last.branch)
    val base = stepBase
    LAWS.forall(n => LETTER_SET.forall(k => {
      val s0 = letterState(before, n, k)
      val s1 = letterState(t, n, k)
      s1 != "tomb" or s0 == "tomb" or clauseRow(last.kind, s0, s1, clauseWhen(base, stepLive, before, n, k))
    }))
  }
  /// II1: `fix`, `accept` and `fix --remint` never give a law an id a removed law carried.
  val inv_takenNotMinted = not(last.kind == "declare" or last.kind == "accept" or last.kind == "schemeRemint") or
    idsOf(trees.get(last.branch)).exclude(idsOf(before)).forall(x => not(preTaken(x)))
  /// A merge leaves live no law or letter main held struck or as a tombstone, and keeps the
  /// sentence of each law main held struck: a published strike is terminal. A law is the one
  /// main held when main finds it again by id or alias anchor: a law deleted and another
  /// declared under a fresh id is another law.
  val inv_strikeHeld = not(last.kind == "merge") or {
    val t = mainTree
    LAWS.forall(n => not(baseHolds(mainPrev, t, n)) or and {
      if (lawState(mainPrev, n) == "struck")
        lawState(t, n) == "struck" and t.laws.get(n).ver == mainPrev.laws.get(n).ver
      else true,
      LETTER_SET.forall(k => not(Set("struck", "tomb", "retired").contains(letterState(mainPrev, n, k))) or letterState(t, n, k) != "live"),
    })
  }
  /// IP1: after `fix`, `accept` or `fix --remint`, each pointer names the law and the letter it
  /// named, which reads as before. A pointer that named no law may resolve once a law takes
  /// its id.
  val inv_pointersFollow = not((last.kind == "declare" or last.kind == "schemeRemint" or last.kind == "accept") and last.why != "unmarked") or {
    val t = trees.get(last.branch)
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

  val inv_all = and {
    inv_squashKeepsLive, inv_noDangling, inv_aliasResolves, inv_mergeFlagged, inv_noStray,
    inv_removedClean, inv_letterFresh, inv_acceptKeepsText, inv_squashKeepsHeld,
    inv_squashErasesUnheld, inv_squashThenCompare, inv_fixRefusesBurned, inv_mintUnique,
    inv_lawModel, inv_clauseModel, inv_idModel, inv_toolKeepsPublished, inv_onlyCompressRemoves,
    inv_strikeTerminal, inv_heldLetterKept, inv_compoundHasParent, inv_tombFromPublished,
    inv_takenNotMinted, inv_strikeHeld, inv_pointersFollow,
  }
  /// What a strawman must reach: a live clause or a pointer harmed by squash, a body left behind,
  /// a published id lost by accept, a collision merged silently, a published letter given again.
  /// Every invariant of inv_all is such a harm.
  val inv_harm = inv_all

  // ---- findings: what the tool does today that the laws do not say, each still reached ----

  /// squash on a struck law main held active erases a parent it never held active and keeps the
  /// compound under it it held, as pxb8k3rpp.g says, and `check` then fails the compound with no
  /// parent: the row and the grammar of compounds disagree. On a work branch the comparing check
  /// also finds the parent dropped.
  val fnd_orphanCompound = not(last.kind == "squash" and last.done) or parentsWritten(trees.get(last.branch))
  /// squash erases a tombstone main's history never held active, which no row of pxb8k3rpp
  /// names: row g erases a struck or a retired clause.
  val fnd_tombErased = not(last.kind == "squash" and last.done and before.laws.keys().exists(n =>
    before.laws.get(n).als.keys().exists(k => stOf(before.laws.get(n).als.get(k)) == TOMB and
      not(trees.get(last.branch).laws.keys().contains(n) and trees.get(last.branch).laws.get(n).als.keys().contains(k)))))
  /// A work branch merged and continued keeps its first comparison point, the commit of main
  /// its fork point holds, so its squash erases a struck law main held active through the merge
  /// (m2gcm2ckr.a): the merge after it deletes that law from main.
  val fnd_squashAfterOwnMerge = not(last.kind == "squash" and last.done and last.branch != MAIN and
    before.laws.keys().exists(n => heldLaw(preLive, before.laws.get(n)) and not(trees.get(last.branch).laws.keys().contains(n))))

  // ---- witnesses: each must be reached, which quint reports as a violation ----

  def acted: Tree = trees.get(last.branch)
  def squashDid: bool = last.kind == "squash" and last.why == "valid"

  val wit_squashRefused = not(last.kind == "squash" and last.why == "dangling")
  /// compress turns a published struck letter with a body into a tombstone, its body deleted.
  val wit_tombstoneBody = not(last.kind == "compress" and last.why == "tomb" and
    bodyOf(before.laws.get(last.law).als.get(last.letter)) > 0)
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
  val wit_aliasChain = not(mainTree.laws.keys().exists(n => mainTree.laws.get(n).aliases.length() >= 2))
  /// A scheme remint reaches main, held to a base whose id was the older scheme's.
  val wit_remintMerged = not(last.kind == "merge" and last.done and mainPrev.laws.keys().exists(n =>
    mainPrev.laws.get(n).id % 10 == LEGACY and mainTree.laws.keys().contains(n) and
      mainTree.laws.get(n).id % 10 != LEGACY))
  val wit_squashOnMain = not(last.kind == "squash" and last.branch == MAIN and last.why == "valid")
  /// A struck law removed by compress, and one whose markers accept takes.
  val wit_removed = not(last.kind == "compress" and last.why == "removed")
  val wit_unmarked = not(last.kind == "accept" and last.why == "unmarked")
  /// `accept <id>.<letter>` takes the markers of a struck clause.
  val wit_unmarkedClause = not(last.kind == "accept" and last.why == "unmarked" and last.letter != "")
  /// A removed law's id refused when it is declared again.
  val wit_frozen = not(last.why == "frozen")
  /// A remint back to a wording the law had: its id was an alias anchor of the law (n78k6apjw.e).
  val wit_remintBack = not((last.kind == "accept" or last.kind == "schemeRemint") and last.done and
    LAWS.exists(n => before.laws.keys().contains(n) and acted.laws.keys().contains(n) and
      has(before.laws.get(n).aliases, acted.laws.get(n).id)))
  /// A squash on main erases a law main held for one commit: its id reads taken.
  val wit_heldOnce = not(last.kind == "squash" and last.branch == MAIN and
    idsOf(before).exclude(idsOf(acted)).exists(x => idState(acted, x, hist.union(idsOf(before))) == "taken"))
  /// A comparing check fails what a plain check passes.
  val wit_compareFails = not(last.kind == "compare" and last.errs.exclude(Set("hash", "unresolved", "struck")).size() > 0)
  /// squash erases a struck law its base holds struck that main never held active.
  val wit_erasedHeldStruck = not(squashDid and before.laws.keys().exists(n =>
    baseHoldsStruck(stepBase, before, n) and not(acted.laws.keys().contains(n))))
  /// A step on main by hand, then a squash there with no merge before it.
  val wit_editOnMain = not(last.branch == MAIN and Set("strike", "addClause", "declare").contains(last.kind) and last.done)
  /// `fix` refuses an active clause written on a burned letter.
  val wit_burnedRefused = not(last.why == "burned" and not(last.done))
  /// `fix` or `accept` refuses an id another law carries, and one another law keeps.
  val wit_duplicate = not(last.why == "duplicate" and not(last.done))
  val wit_aliasTaken = not(last.why == "aliasTaken" and not(last.done))
  /// `compress` refuses an active address.
  val wit_compressActive = not(last.kind == "compress" and last.why == "active")
}
