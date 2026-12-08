// -*- mode: Bluespec; -*-
/// What every model of this folder shares: Silcrow's register across branches (README.md, "How
/// this surfaces with git"), the default branch `main` and work branches, each holding a tree of
/// laws, their lettered clauses and the pointers that name them; how a verb finds a law again by
/// its id or an alias anchor; and what main's first-parent history held.
///
/// No text: a law is a number and a version of its carrying sentence, a clause a letter whose
/// text never changes, a body (table, fence, continuation) a count. An id hashes the sentence:
/// `10 * law + version`, or SHARED for the one sentence any law may take, so two laws can mint
/// one id, or `10 * law + 9`, the id an older scheme minted.
///
/// Alone in its file: each object's model (silcrowLaw.qnt, silcrowClause.qnt, silcrowId.qnt,
/// silcrowPointer.qnt) and the composed model (silcrow.qnt) read it, and it holds no rule of an
/// object, so an object's rules change in that object's file and rerun only the checks that
/// read it (run.sh).

/// The encodings, the identity of a law, and what a commit of main holds.
module core {
  const LAWS: Set[int]
  /// Authoring order of the letters; "aa" is a compound of "a".
  const LETTERS: List[str]
  const LAND_SLOTS: Set[str]
  const CITE_SLOTS: Set[str]
  /// Below SHARED, which marks the shared sentence.
  const MAX_VER: int
  /// The rules in force: a strawman drops one.
  const R: Rules

  /// Each rule of the tool, so a strawman drops one; the field's object model says what it does.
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
  pure val CLAUSES = LETTER_SET.union(Set(""))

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
  /// The address `n` of tree `t` is the one a verb resolves: no lower law carries its id, or
  /// keeps it when no law carries it.
  pure def addressed(t, n) = holder(t, t.laws.get(n).id) == n

  pure def did(kind, b, n, flag, done, why, errs) =
    { kind: kind, branch: b, law: n, letter: "", ver: 0, flag: flag, done: done, why: why, errs: errs }

  /// The refusal of the lowest law number that has one, or "": a verb reads the notes in that
  /// order and stops at the first.
  pure def firstWhy(whys: int -> str): str = {
    val refusing = whys.keys().filter(n => whys.get(n) != "")
    refusing.fold("", (acc, n) => if (refusing.forall(m => n <= m)) whys.get(n) else acc)
  }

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

  // ---- a law found again ----

  /// A published law is found again by its id or by an alias anchor, never by its sentence
  /// (b73qzqyt9.e, Published::letters_of).
  pure def found(bl, nl) = names(nl, bl.id)
  /// The base holds law `n` of `t`: it finds it again by id or alias anchor.
  pure def baseHolds(base, t, n) =
    if (base.laws.keys().contains(n) and t.laws.keys().contains(n)) found(base.laws.get(n), t.laws.get(n)) else false
  pure def baseHoldsStruck(base, t, n) = if (baseHolds(base, t, n)) base.laws.get(n).st == "struck" else false
  pure def baseHoldsLetter(base, t, n, k) =
    if (baseHolds(base, t, n)) base.laws.get(n).als.keys().contains(k) else false
  /// The base holds letter `k` struck or as a tombstone: what `compress` turns into a tombstone.
  pure def baseHoldsLetterStruck(base, t, n, k) =
    if (baseHoldsLetter(base, t, n, k)) stOf(base.laws.get(n).als.get(k)) != LIVE else false

  /// A law's state in `t`: "absent" (never written, erased, abrogated or deleted), "live" or
  /// "struck". The spec has no draft, so a draft reads as live.
  pure def lawState(t, n) = if (t.laws.keys().contains(n)) t.laws.get(n).st else "absent"
  /// A letter's state in `t`: "absent", "retired" under a struck law, or its own.
  pure def letterState(t, n, k) =
    if (not(t.laws.keys().contains(n))) "absent"
    else if (not(t.laws.get(n).als.keys().contains(k))) "absent"
    else if (t.laws.get(n).st == "struck") "retired"
    else stName(stOf(t.laws.get(n).als.get(k)))

  // ---- what main's history held ----

  /// The letter `k` of law `n`, as main's history holds it.
  pure def held(n, k) = 10 * n + code(k)

  pure def heldAls(t) =
    t.laws.keys().fold(Set(), (acc, n) => acc.union(t.laws.get(n).als.keys().map(k => held(n, k))))
  /// The letters history `als` wrote for law `n`, whatever its id.
  pure def wroteFor(als, n) = LETTER_SET.filter(k => als.contains(held(n, k)))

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
  /// The letters of `l` the history `live` held active.
  pure def heldLetters(live, l) = l.als.keys().filter(k => heldLetter(live, l, k))

  // ---- a merge ----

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
}

/// The branches and main's history, which every model's steps commit to: each model adds the
/// steps of its object and of what it reads.
module branches {
  import core.*
  export core.*

  const WORK: Set[str]
  /// The steps of a run, so TLC can explore every state of a small instance within them.
  const MAX_STEPS: int
  /// Whether the verbs that edit a tree act on main too, or on the work branches alone; squash
  /// and check act on every branch either way.
  const MAIN_EDITS: bool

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

  pure val BRANCHES = WORK.union(Set(MAIN))
  pure val EDITED = if (MAIN_EDITS) BRANCHES else WORK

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
  def frozenFor(b, x) =
    not(namedIn(trees.get(b), x)) and (taken(x) or (b != MAIN and namedIn(fork.get(b), x)))

  /// main starts with one published law, minted by this scheme or, after an upgrade, an older one.
  action initWith(legacy) = {
    val t = { stray: 0, ptrs: NO_PTRS, laws: Map(1 -> {
      id: mint(1, if (legacy) LEGACY else 0), st: "live", ver: 0, aliases: List(),
      als: Map("a" -> al(LIVE, 0)),
    }) }
    all {
      trees' = BRANCHES.mapBy(_ => t), fork' = BRANCHES.mapBy(_ => t),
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

  /// A step that reads the trees and changes none, `check` or a comparing `check`.
  action observe(s) = all {
    trees' = trees, fork' = fork, point' = point, before' = NO_TREE, last' = s, steps' = steps + 1,
    hist' = hist, histAls' = histAls, histLive' = histLive,
  }

  /// A new work branch from main.
  action rebranch(b) = all {
    WORK.contains(b),
    trees' = trees.set(b, mainTree), fork' = fork.set(b, mainTree), point' = point.set(b, pointNow),
    before' = NO_TREE,
    last' = did("rebranch", b, 0, false, true, "", Set()), steps' = steps + 1, hist' = hist,
    histAls' = histAls, histLive' = histLive,
  }

  /// CI merges work branch `b` into main, which becomes `m`: main's last commit moves into its
  /// history and becomes main's first parent, the branch's tip its fork point.
  action mergeTo(b, m, s) = all {
    trees' = trees.set(MAIN, m), fork' = fork.set(b, trees.get(b)).set(MAIN, mainTree), point' = point,
    before' = NO_TREE, hist' = hist.union(idsOf(mainTree)), histAls' = histAls.union(heldAls(mainTree)),
    histLive' = histLive.union(liveHeld(mainTree)), last' = s, steps' = steps + 1,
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
  /// The acted branch's tree after the last step.
  def acted: Tree = trees.get(last.branch)
}
