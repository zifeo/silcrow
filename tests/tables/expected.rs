//! The findings the current model tables hold, each with its reason. Laws are frozen while the
//! check lands, so these wait for the owner; /tmp/silcrow-tables/findings.md proposes a fix for
//! each. Fixing a table removes its line here in the same change.

/// No row covers the pair, and nothing in the law says a step with no row leaves its object
/// unchanged; the as-built is a no-op or a refusal another law names.
const SILENT: &str =
    "a verb with no row: the table never says that a step without a row leaves the object unchanged";

pub const OVERLAPS: &[(&str, &str)] = &[
    (
        "block qmvyyezgg (c)/(h): current on check, differing on check",
        "a block with an unknown attribute that records no scheme meets both: (c) says unchanged and fails naming the attribute, (h) fails naming `fix --remint`; compatible verdicts, two rows",
    ),
    (
        "law sh08cg85f (o)/(p): struck on edit-struck, struck on reword-strike",
        "editing the struck text of a law the point holds struck makes a text the point lacks and the id does not hash: (o) says struck still, (p) says refused",
    ),
    (
        "pointer tavfa9ps9 (b)/(c): struck-mention/struck on check, struck-mention/tombstone on check",
        "a mention inside `~~` to a struck address is a mention to a struck address: (b) warns, (c) reads it as history with no warning; (b) does not say unstruck",
    ),
];

pub const GAPS: &[(&str, &str)] = &[
    (
        "adoption zrsmexfjm eject-declarer at owed, refused, waiting under (i): no row when adopter_stays=false",
        "(i) covers ejecting the declaring project only while the adopter stays",
    ),
    (
        "adoption zrsmexfjm write-adoption at none under (a)(b): no row when declarer=draft|struck & own=false & project_exists=true",
        "writing an adoption of an address another project holds as a draft or struck: (a) needs it active, (b) needs it absent",
    ),
    (
        "block qmvyyezgg check at absent under (c): no row when always",
        "`check` on a project with no block: (c) needs an unknown attribute, which an absent block cannot have",
    ),
    (
        "block qmvyyezgg check at current, differing under (c)(h): no row when attrs_ok=true & scheme=other|this",
        "`check` on a readable block recording a scheme, including another binary's: no row says it passes or what it says of the other scheme",
    ),
    ("block qmvyyezgg fix-remint at absent: no row", SILENT),
    (
        "block qmvyyezgg fix-remint at current, differing under (g): no row when pins_ok=false ; pins_ok=true & scheme=none|this",
        "(g) covers another scheme with every pin held or named; a pin neither held nor named, and a block already on this scheme or on none, have no row",
    ),
    ("block qmvyyezgg write-pins at absent: no row", SILENT),
    (
        "block qmvyyezgg write-pins at current, differing under (h): no row when scheme=other|this",
        "(h) covers a block recording no scheme; a verb that writes pins under another scheme has no row",
    ),
    ("clause pxb8k3rpp accept at active, draft, provisional, retired, tombstone: no row", SILENT),
    ("clause pxb8k3rpp compress at active, draft, provisional, retired, tombstone: no row", SILENT),
    (
        "clause pxb8k3rpp compress at struck under (i): no row when cited=false & law=active|draft & point=absent|active|draft|retired|tombstone ; law=struck ; cited=true & law=active|draft",
        "(i) names when compress takes the clause, not what it does otherwise (refuses, per tavfa9ps9.k for a cite)",
    ),
    (
        "clause pxb8k3rpp delete at active, draft, tombstone under (j): no row when compound=false & history_active=false ; history_active=true & point=absent ; compound=true & history_active=false & point=absent",
        "deleting a clause the point does not hold, or one (g) would erase if it were struck, has no row: (j) cites (g), whose from is struck or retired only",
    ),
    (
        "clause pxb8k3rpp delete at provisional under (j): no row when always",
        "deleting a provisional clause: no row",
    ),
    (
        "clause pxb8k3rpp delete at retired under (g)(j): no row when history_active=true & point=absent",
        "deleting a retired clause the default branch held active but the point does not hold: neither (g) nor (j)",
    ),
    (
        "clause pxb8k3rpp delete at struck under (g)(j): no row when compound=false & history_active=true & point=absent ; compound=true & law=active|draft & point=absent ; compound=true & history_active=true & law=struck & point=absent",
        "deleting a struck clause the point does not hold, outside (g): neither (g) nor (j)",
    ),
    (
        "clause pxb8k3rpp edit-struck at retired, struck under (n): no row when point=absent|active|draft|tombstone",
        "editing struck text the point does not hold struck or retired (a strike made on the branch): no row",
    ),
    ("clause pxb8k3rpp fix at active, retired, struck, tombstone: no row", SILENT),
    (
        "clause pxb8k3rpp fix at draft under (c): no row when markers=none|other",
        "`fix` on a draft clause no marker of its project names: stays a draft, unsaid",
    ),
    (
        "clause pxb8k3rpp fix at provisional under (b): no row when letter_free=false",
        "`fix` with no letter free before (z): no row says it refuses",
    ),
    ("clause pxb8k3rpp squash at active, draft, provisional, tombstone: no row", SILENT),
    (
        "clause pxb8k3rpp squash at struck under (g)(h): no row when compound=true & history_active=false & law=draft",
        "a struck clause never held active, with an active compound under it, under a draft law: (g) needs a struck law or no compound, (h) an active law",
    ),
    (
        "clause pxb8k3rpp unstrike at struck under (l)(o): no row when point=draft|retired",
        "removing the tildes of a clause the point holds as a draft or retired: (o) covers struck or tombstone, (l) active or absent",
    ),
    (
        "clause pxb8k3rpp write-on-letter at erased under (o): no row when default_held=false",
        "writing an active clause on a letter squash freed: no row says it is free",
    ),
    (
        "clause pxb8k3rpp write-on-letter at struck, tombstone under (o): no row when point=absent|active|draft|retired",
        "writing an active clause over a letter struck or a tombstone only on the branch: no row",
    ),
    (
        "id n78k6apjw law-taken at alias, declared under (g): no row when default_held=false",
        "deleting a law the default branch never held: (g) covers a held id only",
    ),
    (
        "id n78k6apjw remint at alias: no row",
        "a law reminted again while an old id anchors it: what the anchor becomes is unsaid",
    ),
    (
        "id n78k6apjw squash at alias: no row",
        "squash erasing a struck law that carries an alias anchor: no row",
    ),
    ("law sh08cg85f accept at active, draft, provisional: no row", SILENT),
    (
        "law sh08cg85f add-draft-mark at active under (d): no row when markers=other|own",
        "adding `?` to a marked law: no row here, the marker error is tavfa9ps9.e",
    ),
    ("law sh08cg85f compress at active, draft, provisional: no row", SILENT),
    (
        "law sh08cg85f compress at struck under (k): no row when point=absent|active|draft ; cited=true & point=struck",
        "(k) names when compress takes the law, not what it does otherwise (refuses)",
    ),
    (
        "law sh08cg85f edit-struck at struck under (o)(p): no row when id_hashes=false & point=absent|active|draft & point_text=true ; id_hashes=true & point=absent|active|draft",
        "editing struck text the point does not hold struck, back to a text the point or the id knows: no row",
    ),
    ("law sh08cg85f fix at active, struck: no row", SILENT),
    (
        "law sh08cg85f fix at draft under (c): no row when markers=none|other",
        "`fix` on a draft no marker of its project names: stays a draft, unsaid; (d) reads `no marker`, (c) `a marker of its project`",
    ),
    (
        "law sh08cg85f fix at provisional under (b): no row when id_free=false",
        "`fix` on a sentence whose id is taken: the refusal is n78k6apjw.b, not a row here",
    ),
    (
        "law sh08cg85f reword-strike at active, draft under (p): no row when point_text=true ; id_hashes=true & point_text=false",
        "rewording as one strikes, to a text the point or the id knows: no row",
    ),
    (
        "law sh08cg85f reword-strike at struck under (o)(p): no row when id_hashes=false & point=absent|active|draft & point_text=true ; id_hashes=true & point=absent|active|draft",
        "as the edit-struck gap: (o) needs a point that holds it struck, (p) a text nobody knows",
    ),
    ("law sh08cg85f squash at active, draft, provisional: no row", SILENT),
    (
        "law sh08cg85f squash at struck under (j): no row when history_active=true",
        "squash leaves a struck law the default branch held active, unsaid; the clause table has (h) for it",
    ),
    (
        "law sh08cg85f unstrike at struck under (g)(h): no row when point=draft",
        "removing the tildes of a law the point holds as a draft: (g) covers struck, (h) active or absent",
    ),
    ("pin t01d8tt8q accept at bare, pinned: no row", SILENT),
    (
        "pin t01d8tt8q accept-struck at bare, drifted: no row",
        "accepting a struck address deletes its markers (tavfa9ps9.h), but (j) names a pinned marker only",
    ),
    (
        "pin t01d8tt8q compress at bare, drifted: no row",
        "as accept-struck: (j) names a pinned marker only",
    ),
    ("pin t01d8tt8q fix at drifted, pinned: no row", SILENT),
    ("pin t01d8tt8q fix-remint at bare, drifted: no row", SILENT),
    (
        "pin t01d8tt8q fix-remint at pinned under (g): no row when held_at_head=false ; held_at_head=true & moved_since=true",
        "a pin that did not hold at HEAD or whose closure moved since: no row (qmvyyezgg.g says it is named for accept)",
    ),
    (
        "pin t01d8tt8q remint at pinned under (f): no row when moved_else=true",
        "a remint while something else the closure reads moved: no row",
    ),
    (
        "pin t01d8tt8q write-marker at none under (a): no row when span=false",
        "a marker no span holds: no row",
    ),
    (
        "pointer tavfa9ps9 accept at adoption/reminted, cite/reminted, end/reminted, marker/reminted, mention/reminted, refline/reminted, struck-mention/reminted under (g): no row when in_other_carrying=true",
        "a pointer inside another law's carrying sentence stays: (g) excludes it and no row keeps it",
    ),
    (
        "pointer tavfa9ps9 check at cite/draft, marker/tombstone, mention/draft: no row",
        "the check rows name a cite and a mention to a struck address or a tombstone and a marker to a struck address or a draft, never a cite or mention to a draft nor a marker to a tombstone",
    ),
    (
        "pointer tavfa9ps9 check at struck-mention/active, struck-mention/alias, struck-mention/compressed, struck-mention/draft, struck-mention/reminted, struck-mention/squashed under (c): no row when address_held=false",
        "(c) puts the never-held case in its to cell (`check` fails one that names an address never held) instead of a row of its own",
    ),
    (
        "pointer tavfa9ps9 fix at adoption/alias, cite/alias, end/alias, marker/alias, mention/alias, refline/alias, struck-mention/alias under (f): no row when in_minted_carrying=true",
        "a pointer to an alias anchor inside a minted carrying sentence stays: (f) excludes it and no row keeps it",
    ),
    (
        "pointer tavfa9ps9 fix-remint at adoption/reminted, cite/reminted, end/reminted, marker/reminted, mention/reminted, refline/reminted, struck-mention/reminted under (g): no row when in_other_carrying=true",
        "as for accept: (g) excludes it and no row keeps it",
    ),
];

pub const DEAD_ENDS: &[(&str, &str)] = &[
    (
        "clause pxb8k3rpp prose",
        "(m) ejects a clause into its line, and the head names no end",
    ),
    (
        "law sh08cg85f prose",
        "(n) ejects a law into prose: it stays in the tree, so \"until it leaves the tree\" does not end it, and the diagram has no prose",
    ),
    (
        "pin t01d8tt8q deleted",
        "(j) deletes the marker, and the head names bare, pinned, drifted and unreadable with no end",
    ),
    (
        "pin t01d8tt8q unreadable",
        "(i) reaches unreadable and no row leaves it, not even when the unit reads again",
    ),
];

pub const VOCABULARY: &[(&str, &str)] = &[
    (
        "n78k6apjw (c): \"the base holds it\" for \"the comparison point holds it\"",
        "the base is the comparison point, named two ways",
    ),
    (
        "n78k6apjw (d): \"the base does not hold it\" for \"the comparison point does not hold it\"",
        "the base is the comparison point, named two ways",
    ),
    (
        "n78k6apjw (h): \"the default branch held it, even struck for one commit\" for \"the default branch held it\"",
        "a gloss inside the condition; (f) and (g) write the bare predicate",
    ),
    (
        "pxb8k3rpp (i): \"the base holds it struck\" for \"the comparison point holds it struck\"",
        "the base is the comparison point, named two ways",
    ),
    (
        "pxb8k3rpp (j): \"(g) does not erase it\" for \"the first-parent history of the default branch held it active in a commit up to the comparison point, or its law is active or a draft and an active compound hangs under it\"",
        "a condition that cites another row instead of naming predicates; (g)'s from is struck or retired, (j)'s is any state",
    ),
    (
        "sh08cg85f (k): \"the base holds it struck\" for \"the comparison point holds it struck\"",
        "the base is the comparison point, named two ways",
    ),
    (
        "sh08cg85f (p): \"the base lacks that text\" for \"the comparison point lacks that text\"",
        "the base is the comparison point, named two ways",
    ),
];
