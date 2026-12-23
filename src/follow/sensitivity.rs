//! What a pin reads, held to what moves it: a token `pin_reads` reports is one whose edit moves
//! the digest, and the reverse, over the units of kv22y3ap6 in each language it names.

use super::*;
use crate::span::digest_at;

/// The unit the row shows, the files, the pin being the first marker of the first one, the
/// tokens the law reads and tokens it does not.
type Row = (
    &'static str,
    &'static [(&'static str, &'static str)],
    &'static [&'static str],
    &'static [&'static str],
);

struct Project {
    files: Vec<CodeFile>,
    follow: FollowIndex,
}

impl Project {
    fn of(files: &[(String, String)]) -> Self {
        let files: Vec<CodeFile> = files
            .iter()
            .map(|(path, text)| CodeFile::new(PathBuf::from(path), text.clone()))
            .collect();
        let follow = FollowIndex::from_files(&files, &TestPaths::conventions());
        Self { files, follow }
    }

    fn digest(&self) -> Option<String> {
        let marker = self.files[0].span_markers().into_iter().next()?;
        digest_at(&self.files[0], marker.line - 1, "t", &self.follow, false)
    }

    fn reads(&self) -> Vec<PinRead<'_>> {
        let markers = self.files[0].span_markers();
        let marker = markers.first().expect("the first file holds the pin");
        let punch = crate::span::punch_of(&markers, marker.line);
        self.follow.pin_reads(
            &self.files[0],
            (marker.start, marker.end),
            &punch,
            &|path| self.files.iter().find(|f| f.rel == path),
        )
    }
}

/// Every number of `text` that is a token of its own, by its bytes.
fn numbers(text: &str) -> Vec<(usize, usize)> {
    let word = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '§' | '-' | '/');
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(from) = text[at..].find(|c: char| c.is_ascii_digit()) {
        let from = at + from;
        let to = text[from..]
            .find(|c: char| !c.is_ascii_digit())
            .map_or(text.len(), |n| from + n);
        if !text[..from].ends_with(word) && !text[to..].starts_with(word) {
            out.push((from, to));
        }
        at = to;
    }
    out
}

/// The rows of `rows` where a token moves the pin and is not reported read, or the reverse, or
/// where the pin does not read what the law lists.
fn failures(rows: &[Row]) -> Vec<String> {
    let mut out = Vec::new();
    for (unit, files, read, unread) in rows {
        let texts: Vec<(String, String)> = files
            .iter()
            .map(|(path, text)| (path.to_string(), text.to_string()))
            .collect();
        let project = Project::of(&texts);
        let Some(before) = project.digest() else {
            out.push(format!("{unit}: no digest"));
            continue;
        };
        let reads = project.reads();
        let mut tokens: Vec<(usize, usize, usize, Option<bool>)> = Vec::new();
        for (file, (_, text)) in texts.iter().enumerate() {
            tokens.extend(numbers(text).into_iter().map(|(s, e)| (file, s, e, None)));
        }
        for (named, listed) in read
            .iter()
            .map(|t| (*t, true))
            .chain(unread.iter().map(|t| (*t, false)))
        {
            let found: Vec<(usize, usize)> = texts
                .iter()
                .enumerate()
                .flat_map(|(file, (_, text))| {
                    text.match_indices(named).map(move |(at, _)| (file, at))
                })
                .collect();
            let [(file, at)] = found.as_slice() else {
                panic!("{unit}: `{named}` stands {} times", found.len());
            };
            tokens.retain(|&(f, s, ..)| (f, s) != (*file, *at));
            tokens.push((*file, *at, at + named.len(), Some(listed)));
        }
        for (file, start, end, listed) in tokens {
            let mut after = texts.clone();
            after[file].1.insert(end, '7');
            let token = &texts[file].1[start..end];
            let path = Path::new(&texts[file].0);
            let drifts = Project::of(&after).digest().as_ref() != Some(&before);
            let reported = reads
                .iter()
                .filter(|r| r.path == path)
                .flat_map(|r| r.bytes.iter())
                .any(|&(from, to)| from < end && start < to);
            if drifts != reported {
                out.push(format!(
                    "{unit}: `{token}` of {}: drifts {drifts}, reported read {reported}",
                    path.display()
                ));
            }
            if listed.is_some_and(|listed| listed != drifts) {
                out.push(format!(
                    "{unit}: `{token}` of {}: drifts {drifts}, against the law",
                    path.display()
                ));
            }
        }
    }
    out
}

fn hold(rows: &[Row]) {
    let failed = failures(rows);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// (b), (ba), (c), (ca), (cb) and (g): the code around a span.
#[test]
fn the_code_around_a_span_is_read_as_it_moves_the_pin() {
    hold(&[
        (
            "b rust",
            &[("a.rs", "const CAP: u32 = 11;\n\n#[cfg(feature = \"x\")]\nimpl Fee<12> {\n    fn other(&self) -> u32 {\n        13\n    }\n\n    // a comment, 14\n    fn run(&self, x: u32) -> u32 {\n        let y = x.min(CAP + 15);\n        // § one abcdefgh1\n        let z = y + 16;\n        z + 17\n    }\n}\n")],
            &["11", "\"x\"", "12", "15", "16"],
            &["13", "14", "17"],
        ),
        (
            "b rust loop",
            &[("a.rs", "fn run(xs: &[u32]) {\n    for x in xs.iter().take(11) {\n        let y = x + 12;\n        // § one abcdefgh1\n        save(y);\n        skip(13);\n    }\n    done(14);\n}\n")],
            &["11", "12", "13"],
            &["14"],
        ),
        (
            "ba rust",
            &[("a.rs", "fn run(x: u32) -> u32 {\n    match x {\n        11 => 12,\n        13 if x > 14 => {\n            // § one abcdefgh1\n            save(x)\n        }\n        _ => 15,\n    }\n}\n")],
            &["11", "13", "14"],
            &["12", "15"],
        ),
        (
            "b python",
            &[("a.py", "class Fee(Base, rate=11):\n    OTHER = 12\n\n    def get(self, x):\n        # a comment, 13\n        y = x + 14\n        # § one abcdefgh1\n        z = y + 15\n        return z + 16\n")],
            &["11", "14", "15"],
            &["12", "13", "16"],
        ),
        (
            "b python loop",
            &[("a.py", "def run(xs):\n    while len(xs) < 11:\n        # § one abcdefgh1\n        save(xs)\n        skip(12)\n    done(13)\n")],
            &["11", "12"],
            &["13"],
        ),
        (
            "ba python",
            &[("a.py", "def run(x):\n    match x:\n        case 11:\n            return 12\n        case 13:\n            # § one abcdefgh1\n            save(x)\n")],
            &["11", "13"],
            &["12"],
        ),
        (
            "b javascript",
            &[("a.js", "class Fee extends base(11) {\n  other = 12;\n  get(x) {\n    const y = x + 13;\n    // § one abcdefgh1\n    save(y + 14);\n    return 15;\n  }\n}\n")],
            &["11", "13", "14"],
            &["12", "15"],
        ),
        (
            "ba javascript",
            &[("a.js", "function run(x) {\n  switch (x) {\n    case 11:\n      return 12;\n    case 13:\n      skip(14);\n    case 15:\n      // § one abcdefgh1\n      save(x);\n  }\n}\n")],
            &["11", "13", "14", "15"],
            &["12"],
        ),
        (
            "b typescript",
            &[("a.ts", "class Fee extends base(11) {\n  other = 12;\n  get(\n    x: Cap<\"narrow\">,\n    y = 13,\n  ): number {\n    // § one abcdefgh1\n    save(y + 14);\n    return 15;\n  }\n}\n")],
            &["11", "13", "14"],
            &["12", "15", "narrow"],
        ),
        (
            "ba typescript",
            &[("a.ts", "function run(x: number) {\n  switch (x) {\n    case 11:\n      return 12;\n    case 15:\n      // § one abcdefgh1\n      save(x);\n  }\n}\n")],
            &["11", "15"],
            &["12"],
        ),
        (
            "b tsx",
            &[("a.tsx", "function View({ cap = 11 }) {\n  const max = cap + 12;\n  // § one abcdefgh1\n  const low = max - 13;\n  return <p>{low + 14}</p>;\n}\n")],
            &["11", "12", "13"],
            &["14"],
        ),
        (
            "b bash",
            &[("a.sh", "CAP=11\n\nrun() {\n  local x=12\n  # § one abcdefgh1\n  save \"$x\" 13\n  done_ 14\n}\n")],
            &["12", "13"],
            &["11", "14"],
        ),
        (
            "b css",
            &[("a.css", "@media (min-width: 11px) {\n  .fee {\n    width: 12px;\n    /* § one abcdefgh1 */\n    height: 13px;\n    margin: 14px;\n  }\n}\n")],
            &["11", "12", "13"],
            &["14"],
        ),
        (
            "b kcl",
            &[("a.k", "schema Fee:\n    cap: int = 11\n    # § one abcdefgh1\n    low: int = 12\n    top: int = 13\n")],
            &["11", "12"],
            &["13"],
        ),
        (
            "b lua",
            &[("a.lua", "local cap = 11\n\nfunction run(x)\n  local y = x + 12\n  -- § one abcdefgh1\n  save(y + 13)\n  skip(14)\nend\n")],
            &["12", "13"],
            &["11", "14"],
        ),
        (
            "c rust",
            &[("a.rs", "struct Fee {\n    low: [u32; 11],\n    // § one abcdefgh1\n    cap: [u32; 12],\n    top: [u32; 13],\n}\n")],
            &["11", "12"],
            &["13"],
        ),
        (
            "c javascript",
            &[("a.js", "for (const x of take(11)) {\n  const y = x + 12;\n  // § one abcdefgh1\n  save(y);\n  skip(13);\n}\ndone(14);\n")],
            &["11", "12", "13"],
            &["14"],
        ),
        (
            "c bash",
            &[("a.sh", "low 11\nfor x in 12; do\n  y=13\n  # § one abcdefgh1\n  save \"$y\" 14\n  skip 15\ndone\ntop 16\n")],
            &["12", "13", "14", "15"],
            &["11", "16"],
        ),
        (
            "c css",
            &[("a.css", ".low {\n  width: 11px;\n}\n.fee {\n  width: 12px;\n  /* § one abcdefgh1 */\n  height: 13px;\n  margin: 14px;\n}\n")],
            &["12", "13"],
            &["11", "14"],
        ),
        (
            "c kcl",
            &[("a.k", "low = 11\nshop = {\n    cap = 12\n    # § one abcdefgh1\n    port = 13\n    top = 14\n}\n")],
            &["12", "13"],
            &["11", "14"],
        ),
        (
            "c lua",
            &[("a.lua", "low(11)\nwhile cap(12) do\n  local y = 13\n  -- § one abcdefgh1\n  save(y)\n  skip(14)\nend\ndone(15)\n")],
            &["12", "13", "14"],
            &["11", "15"],
        ),
        (
            "ca javascript",
            &[("a.js", "app\n  .get(\"/a\", 11, (c) => c.text(12))\n  .post(\"/b\", 13, (c) => {\n    const x = 14;\n    // § one abcdefgh1\n    save(x);\n  });\n")],
            &["13", "14"],
            &["11", "12"],
        ),
        (
            "cb typescript",
            &[("a.ts", "serve({\n  port: 11,\n  fetch: (r: Request) => {\n    const x = 12;\n    // § one abcdefgh1\n    save(x);\n    skip(13);\n  },\n  low: 14,\n});\n")],
            &["12"],
            &["11", "13", "14"],
        ),
        (
            "c python",
            &[("a.py", "import x\n\nif cap > 11:\n    y = 12\n    # § one abcdefgh1\n    save(13)\n    skip(14)\n")],
            &["11", "12", "13"],
            &["14"],
        ),
        (
            "c typescript",
            &[("a.ts", "effect(11, () => {\n  const x = 12;\n  // § one abcdefgh1\n  save(x);\n  skip(13);\n}, [14]);\n")],
            &["11", "12", "13", "14"],
            &[],
        ),
        (
            "ca typescript",
            &[("a.ts", "app\n  .get(\"/a\", 11, (c) => c.text(12))\n  .post(\"/b\", 13, (c) => {\n    const x = 14;\n    // § one abcdefgh1\n    save(x);\n  });\n")],
            &["13", "14"],
            &["11", "12"],
        ),
        (
            "cb javascript",
            &[("a.js", "serve({\n  port: 11,\n  fetch: (r) => {\n    const x = 12;\n    // § one abcdefgh1\n    save(x);\n    skip(13);\n  },\n  low: 14,\n});\n")],
            &["12"],
            &["11", "13", "14"],
        ),
        (
            "header of a class, its body on the next line",
            &[("a.py", "class FeeB:\n    CAPS = {'x': 11}\n\n    def get(self, k):\n        # § one abcdefgh1\n        return k + 12\n")],
            &["12"],
            &["11"],
        ),
    ]);
}

/// (d), (e) and (f): the declarations a name denotes.
#[test]
fn a_followed_declaration_is_read_as_it_moves_the_pin() {
    hold(&[
        (
            "d rust",
            &[
                ("src/a.rs", "fn run(x: u32) {\n    // § one abcdefgh1\n    save(fee(x));\n}\n"),
                ("src/b.rs", "/// 11\n#[cfg(feature = \"x\")]\npub(in crate::v12) fn fee(x: u32) -> u32 {\n    // a comment, 13\n    base(x) + 14\n}\n\nfn base(x: u32) -> u32 {\n    x + CAP + 15\n}\n\npub const CAP: u32 = 16;\npub const LOW: u32 = 17;\n"),
            ],
            &["\"x\"", "14", "15", "16"],
            &["11", "v12", "13", "17"],
        ),
        (
            "d python class",
            &[
                ("a.py", "def run(x):\n    # § one abcdefgh1\n    save(Fee(x))\n"),
                ("b.py", "@frozen(11)\nclass Fee(Base, k=12):\n    \"\"\"Text.\"\"\"\n    CAP = 13\n\n    def __init__(self, x):\n        self.x = x + 14\n\n    def low(self):\n        return 15\n"),
            ],
            &["11", "12", "13", "14"],
            &["15"],
        ),
        (
            "d python decorators",
            &[
                ("a.py", "def run(x):\n    # § one abcdefgh1\n    save(fee(x))\n"),
                ("b.py", "@cached(11)\ndef fee(x):\n    # a comment, 12\n    return x + 13\n"),
            ],
            &["11", "13"],
            &["12"],
        ),
        (
            "d javascript",
            &[
                ("a.js", "import { fee, Low } from \"./b.js\";\n\nfunction run(x) {\n  // § one abcdefgh1\n  save(fee(x), new Low(x));\n}\n"),
                ("b.js", "export function fee(x) {\n  return x + CAP + 11;\n}\n\nexport const CAP = 12;\nexport const TOP = 13;\n\nexport class Low extends make(14) {\n  cap = 15;\n  constructor(x) {\n    super(x + 16);\n  }\n  run() {\n    return 17;\n  }\n}\n"),
            ],
            &["11", "12", "14", "15", "16"],
            &["13", "17"],
        ),
        (
            "d typescript",
            &[
                ("a.ts", "import { fee } from \"./b\";\n\nfunction run(x: number) {\n  // § one abcdefgh1\n  save(fee(x));\n}\n"),
                ("b.ts", "export function fee(\n  x: Cap<\"narrow\">,\n): number {\n  return x + 11;\n}\n"),
            ],
            &["11"],
            &["narrow"],
        ),
        (
            "d tsx",
            &[
                ("a.tsx", "import { Row } from \"./b\";\n\nfunction View() {\n  // § one abcdefgh1\n  return <Row cap={11} />;\n}\n"),
                ("b.tsx", "export function Row({ cap }) {\n  return <p>{cap + 12}</p>;\n}\n"),
            ],
            &["11", "12"],
            &[],
        ),
        (
            "d bash",
            &[("a.sh", "fee() {\n  echo 11\n}\n\nlow() {\n  echo 12\n}\n\nrun() {\n  # § one abcdefgh1\n  save \"$(fee)\"\n}\n")],
            &["11"],
            &["12"],
        ),
        (
            "d a cycle the span calls into",
            &[("a.py", "def run(x):\n    # § one abcdefgh1\n    y = back(x)\n    return tail(y)\n\n\ndef back(x):\n    return run(x - 11)\n\n\ndef tail(x):\n    return x + 12\n")],
            &["11", "12"],
            &[],
        ),
        (
            "e rust",
            &[("a.rs", "static CAP: u32 = 11;\n\nstruct Fee;\n\nimpl Fee {\n    const LOW: u32 = 12;\n    const TOP: u32 = 13;\n    fn run(&self) -> u32 {\n        // § one abcdefgh1\n        CAP + Self::LOW\n    }\n}\n")],
            &["11", "12"],
            &["13"],
        ),
        (
            "e python",
            &[("a.py", "class Fee:\n    LIMITS = {'x': 11}\n    LOW = 12\n\n    def get(self, k):\n        # § one abcdefgh1\n        return self.LIMITS[k]\n")],
            &["11"],
            &["12"],
        ),
        (
            "e typescript",
            &[("a.ts", "class Fee {\n  static CAP = 11;\n  static LOW = 12;\n  get() {\n    // § one abcdefgh1\n    return Fee.CAP;\n  }\n}\n")],
            &["11"],
            &["12"],
        ),
        (
            "e javascript private",
            &[("a.js", "class Fee {\n  static #CAP = 11;\n  #low = () => 12;\n  #top = () => 13;\n  get() {\n    // § one abcdefgh1\n    return Fee.#CAP + this.#low();\n  }\n}\n")],
            &["11", "12"],
            &["13"],
        ),
        (
            "f python",
            &[("a.py", "CAPS = [11]\nCAPS.append(12)\nLOWS = [13]\n\n\ndef run(x):\n    # § one abcdefgh1\n    return x in CAPS\n")],
            &["11", "12"],
            &["13"],
        ),
        (
            "f javascript",
            &[("a.js", "let cap = 11;\nif (dev) {\n  cap = 12;\n}\nlet low = 13;\n\nfunction run(x) {\n  // § one abcdefgh1\n  return x + cap;\n}\n")],
            &["11", "12"],
            &["13"],
        ),
        (
            "f typescript",
            &[("a.ts", "const CAPS = [11];\nCAPS.push(12);\nconst LOWS = [13];\n\nfunction run(x: number) {\n  // § one abcdefgh1\n  return CAPS.includes(x);\n}\n")],
            &["11", "12"],
            &["13"],
        ),
        (
            "g rust",
            &[("a.rs", "const CAP: u32 = 11;\n\nfn low(x: u32) -> u32 {\n    x + 12\n}\n\nfn run(x: u32) {\n    let y = low(x) + CAP;\n    // § one abcdefgh1\n    save(y);\n}\n")],
            &["11"],
            &["12"],
        ),
    ]);
}

/// (i), (j), (jb), (jc) and (n): what a pin reads around a span of data or prose, and imports.
#[test]
fn what_stands_away_from_the_span_is_read_as_it_moves_the_pin() {
    hold(&[
        (
            "i",
            &[("a.md", "# T\n\n<!-- § one abcdefgh1 -->\nSee [the page][p] and a note[^n].\n\n[p]: https://a.test/one \"Title\"\n[q]: https://a.test/two\n\n[^n]: A cited text.\n\n[^m]: Another text.\n")],
            &["/one", "Title", "cited"],
            &["/two", "Another"],
        ),
        (
            "j",
            &[("a.yaml", "# a comment, 11\njobs:\n  test:\n    runs-on: 12\n    env:\n      cap: 13\n    steps:\n      - run: 14\n      # § one abcdefgh1\n      - run: 15\n        with:\n          low: 16\n      - run: 17\n")],
            &["12", "15", "16", "test"],
            &["11", "13", "14", "17"],
        ),
        (
            "jb",
            &[("templates/a.yaml", "low: 11\n{{- define \"fee\" }}\ncap: 12\n# § one abcdefgh1\ntop: 13\n{{- end }}\n")],
            &["13"],
            &[],
        ),
        (
            "jc toml",
            &[("a.toml", "low = 11\n\n[fee.cap]\n# a comment, 12\nmin = 13\n# § one abcdefgh1\nmax = 14\n")],
            &["fee", "cap", "14"],
            &["11", "12", "13"],
        ),
        (
            "jc systemd",
            &[("a.service", "[Unit]\nAfter=11\n\n[Service]\nMin=12\n# § one abcdefgh1\nMax=13\n")],
            &["Service", "13"],
            &["Unit", "11", "12"],
        ),
        (
            "n rust",
            &[("src/a.rs", "use std::fmt;\nuse dep::{\n    fee_one,\n    low_two,\n};\n\nfn run(x: u32) {\n    // § one abcdefgh1\n    save(fee_one(x));\n}\n")],
            &["dep"],
            &["low_two", "std"],
        ),
        (
            "n python",
            &[("a.py", "import os\nfrom dep.cap import (\n    fee,\n    low as top,\n)\n\n\ndef run(x):\n    # § one abcdefgh1\n    save(fee(x))\n")],
            &["dep"],
            &["low", "os"],
        ),
        (
            "n javascript",
            &[("a.js", "import os from \"os\";\nimport {\n  fee,\n  low as top,\n} from \"dep\";\n\nfunction run(x) {\n  // § one abcdefgh1\n  save(fee(x));\n}\n")],
            &["dep"],
            &["low", "\"os"],
        ),
        (
            "n typescript",
            &[("a.ts", "import money = require(\"dep\");\nimport os = require(\"os\");\n\nfunction run(x: number) {\n  // § one abcdefgh1\n  save(money.fee(x));\n}\n")],
            &["dep"],
            &["\"os"],
        ),
    ]);
}

/// The names of (d) a pin once left unread.
#[test]
fn a_name_in_a_chain_a_receiver_or_a_macro_is_read() {
    hold(&[
        (
            "a method of a class attribute",
            &[("a.py", "class Fee:\n    LIMITS = {'x': 11}\n    LOW = 12\n\n    def get(self, k):\n        # § one abcdefgh1\n        return self.LIMITS.get(k)\n")],
            &["11"],
            &["12"],
        ),
        (
            "a method of an attribute of a named class",
            &[("a.py", "class Color:\n    RED = 11\n\n\ndef get():\n    # § one abcdefgh1\n    return Color.RED.value.real\n")],
            &["11"],
            &[],
        ),
        (
            "a method of a module constant",
            &[
                ("a.py", "import rates\n\n\ndef get(k):\n    # § one abcdefgh1\n    return rates.LIMIT.get(k)\n"),
                ("rates.py", "LIMIT = {'x': 11}\nLOW = 12\n"),
            ],
            &["11"],
            &["12"],
        ),
        (
            "a field of a static field",
            &[("a.ts", "class Fee {\n  static LIMIT = { a: 11 };\n  get() {\n    // § one abcdefgh1\n    return Fee.LIMIT.a;\n  }\n}\n")],
            &["11"],
            &[],
        ),
        (
            "a field of a module constant",
            &[
                ("a.ts", "import * as rates from \"./rates\";\n\nfunction get() {\n  // § one abcdefgh1\n  return rates.LIMIT.a;\n}\n"),
                ("rates.ts", "export const LIMIT = { a: 11 };\n"),
            ],
            &["11"],
            &[],
        ),
        (
            "a method bound to its receiver",
            &[("a.js", "class Fee {\n  cap() {\n    return 11;\n  }\n  get() {\n    // § one abcdefgh1\n    return this.cap.bind(this);\n  }\n}\n")],
            &["11"],
            &[],
        ),
        (
            "a python class of the name of another",
            &[
                ("a.py", "class Command:\n    CAP = 11\n\n    def handle(self):\n        return 12\n\n    def run(self):\n        # § one abcdefgh1\n        return self.handle() + self.CAP\n"),
                ("b.py", "class Command:\n    CAP = 13\n\n    def handle(self):\n        return 14\n"),
            ],
            &["11", "12"],
            &["13", "14"],
        ),
        (
            "a typescript class of the name of another",
            &[
                ("a.ts", "class Row {\n  cap() {\n    return 11;\n  }\n  get() {\n    // § one abcdefgh1\n    return this.cap();\n  }\n}\n"),
                ("b.ts", "class Row {\n  cap() {\n    return 12;\n  }\n}\n"),
            ],
            &["11"],
            &["12"],
        ),
        (
            "a rust type of the name of another",
            &[
                ("src/a.rs", "impl Row {\n    fn cap(&self) -> u32 {\n        11\n    }\n    fn get(&self) -> u32 {\n        // § one abcdefgh1\n        self.cap()\n    }\n}\n"),
                ("src/b.rs", "impl Row {\n    fn cap(&self) -> u32 {\n        12\n    }\n}\n"),
            ],
            &["11"],
            &["12"],
        ),
        (
            "a rust type over several impl blocks and files",
            &[
                ("src/a.rs", "struct Row;\n\nimpl Row {\n    fn get(&self) -> u32 {\n        // § one abcdefgh1\n        self.cap() + self.low()\n    }\n}\n\nimpl Row {\n    fn cap(&self) -> u32 {\n        11\n    }\n}\n"),
                ("src/b.rs", "impl Row {\n    fn low(&self) -> u32 {\n        12\n    }\n}\n"),
            ],
            &["11", "12"],
            &[],
        ),
        (
            "a rust receiver in a macro",
            &[("a.rs", "struct Fee;\n\nimpl Fee {\n    const CAP: u32 = 11;\n    fn low(&self, x: u32) -> u32 {\n        x + 12\n    }\n    fn top(x: u32) -> u32 {\n        x + 13\n    }\n    fn run(&self, x: u32) {\n        // § one abcdefgh1\n        assert!(self.low(x) > Self::top(x) + Self::CAP);\n    }\n}\n")],
            &["11", "12", "13"],
            &[],
        ),
        (
            "a class in a constructed class",
            &[
                ("a.py", "def run(x):\n    # § one abcdefgh1\n    save(Fee(x))\n"),
                ("b.py", "class Fee(Model):\n    cap: int\n\n    class Config:\n        extra = 11\n\n    def low(self):\n        return 12\n"),
            ],
            &["11"],
            &["12"],
        ),
        (
            "a call in a class a followed function holds",
            &[("a.py", "def low(x):\n    return x + 11\n\n\ndef make(x):\n    class Fee:\n        def get(self):\n            return low(x)\n\n    return Fee()\n\n\ndef run(x):\n    # § one abcdefgh1\n    return make(x)\n")],
            &["11"],
            &[],
        ),
        (
            "a call in a function a followed function never names",
            &[("a.py", "def low(x):\n    return x + 11\n\n\ndef make(app):\n    @app.route(\"/a\")\n    def view(x):\n        return low(x)\n\n    return app\n\n\ndef run(app):\n    # § one abcdefgh1\n    return make(app)\n")],
            &["11"],
            &[],
        ),
        (
            "a rust call through a turbofish",
            &[("a.rs", "impl Fee {\n    fn low<T>(&self, x: T) -> u32 {\n        11\n    }\n    fn run(&self, x: u32) -> u32 {\n        // § one abcdefgh1\n        self.low::<u32>(x)\n    }\n}\n")],
            &["11"],
            &[],
        ),
        (
            "a python value pattern",
            &[("a.py", "class Fee:\n    LIMIT = 11\n\n\ndef run(x):\n    # § one abcdefgh1\n    match x:\n        case Fee.LIMIT:\n            return 12\n")],
            &["11"],
            &[],
        ),
        (
            "an aliased import with an extension",
            &[
                ("src/a.ts", "import { fee } from \"@/lib/money.ts\";\n\nfunction run(x: number) {\n  // § one abcdefgh1\n  return fee(x);\n}\n"),
                ("src/lib/money.ts", "export function fee(x: number) {\n  return x + 11;\n}\n"),
                ("tsconfig.json", "{ \"compilerOptions\": { \"paths\": { \"@/*\": [\"./src/*\"] } } }\n"),
            ],
            &["11"],
            &[],
        ),
        (
            "an aliased directory with a dot, by the name its build gives",
            &[
                ("app.core/a.ts", "import { fee } from \"~/money.js\";\n\nfunction run(x: number) {\n  // § one abcdefgh1\n  return fee(x);\n}\n"),
                ("app.core/money.ts", "export function fee(x: number) {\n  return x + 11;\n}\n"),
                ("tsconfig.json", "{ \"compilerOptions\": { \"paths\": { \"~/*\": [\"./app.core/*\"] } } }\n"),
            ],
            &["11"],
            &[],
        ),
    ]);
}
