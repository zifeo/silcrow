use std::path::Path;

use crate::scheme;
use crate::walk::Patterns;

/// The `code` list a block that omits it reads: every file.
pub const DEFAULT_CODE: &str = "**/*";

/// The words a decision note holds at most as a block that omits `note-words` reads: about a
/// quarter of an hour of reading.
pub const DEFAULT_NOTE_WORDS: usize = 3000;

/// The attributes of the block that decide what the tree is held to, in the order the block
/// writes them, each with the value a block that omits it reads.
pub const DEFAULTS: [(&str, &str); 9] = [
    // § mx2v8eyd9.d@fvxys
    ("notes", crate::walk::DEFAULT_NOTES),
    ("default-branch", "main"),
    ("code", DEFAULT_CODE),
    ("docs", ""),
    ("tests", TESTS_CONVENTIONS),
    ("test-markers", "error"),
    ("note-words", "error:3000"),
    ("drafts", "allow"),
    ("sealed", ""),
];

/// The attributes of the block a pin reads, which say what is a note, code, documentation and
/// test code, and which files no run reads: the default branch, the scheme and the verdicts are
/// read by no pin.
const READ_BY_PINS: [&str; 5] = ["notes", "code", "docs", "tests", "sealed"];

/// The value of each attribute of the block of `text` a pin reads, a default written and one
/// omitted alike. `None` when `text` holds no block.
pub fn read_by_pins(text: Option<&str>) -> Option<Vec<String>> {
    // § z0xqn70bp.a@wzqyk
    let text = text?;
    READ_BY_PINS
        .iter()
        .map(|attr| attr_or_default(text, attr))
        .collect()
}

/// The value a block that omits `attr` reads.
pub fn default_of(attr: &str) -> &'static str {
    DEFAULTS
        .iter()
        .find(|(name, _)| *name == attr)
        .map(|(_, value)| *value)
        .unwrap_or_else(|| panic!("`{attr}` is no attribute of the block"))
}

/// The value of `attr` in the block of `text`, or its default when the block omits it. `None`
/// when `text` holds no block.
pub fn attr_or_default(text: &str, attr: &str) -> Option<String> {
    if !scheme::has_block(text) {
        return None;
    }
    Some(scheme::attr_from_agents(text, attr).unwrap_or_else(|| default_of(attr).to_string()))
}

/// The words a decision note holds at most, and whether `check` fails or warns past them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteWords {
    pub limit: usize,
    pub warn: bool,
}

/// What `check` does with a marker in test code: fails it, warns on it, or admits it. Under
/// `Warn` and `Allow` it pays the code duty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Error,
    Warn,
    Allow,
}

impl Verdict {
    fn read(value: &str) -> Option<Self> {
        match value {
            "error" => Some(Self::Error),
            "warn" => Some(Self::Warn),
            "allow" => Some(Self::Allow),
            _ => None,
        }
    }
}

/// What a comparing `check` does with a draft the tree holds: admits it, or fails on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drafts {
    Allow,
    Error,
}

impl Drafts {
    /// The value as `install` writes it.
    pub fn attr(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Error => "error",
        }
    }
}

/// The `test-markers` attribute: a verdict, and rules `<glob>:<value>`, the last that matches
/// a file setting its verdict.
#[derive(Clone, Debug, PartialEq)]
pub struct TestMarkers {
    default: Verdict,
    rules: Vec<(String, Patterns, Verdict)>,
    attr: String,
}

impl TestMarkers {
    /// The verdict for a marker in the test file at `rel`, with the rule that set it.
    pub fn at(&self, rel: &Path) -> (Verdict, Option<&str>) {
        // § xs2e8kj86.l@x0hn4
        self.rules
            .iter()
            .rev()
            .find(|(_, glob, _)| glob.matches(rel))
            .map_or((self.default, None), |(rule, _, verdict)| {
                (*verdict, Some(rule.as_str()))
            })
    }

    /// The value as `install` writes it: as the block writes it, or `error`.
    pub fn attr(&self) -> &str {
        &self.attr
    }
}

/// The test code of a project by its path: the files its `tests` list matches, or each
/// language's own convention when the block omits it.
#[derive(Clone, Debug, PartialEq)]
pub struct TestPaths {
    list: Option<Patterns>,
}

impl TestPaths {
    /// Each language's own convention, as a block that omits `tests` reads.
    pub fn conventions() -> Self {
        Self { list: None }
    }

    /// The test paths of the project at `root`, as its block declares them.
    pub fn at(root: &Path) -> anyhow::Result<Self> {
        ProjectPolicy::from_root(root)
            .map(|policy| policy.tests)
            .map_err(anyhow::Error::msg)
    }

    /// Whether the file at `rel` is test code by its path.
    pub fn holds(&self, rel: &Path) -> bool {
        // § kwxna1ebv@tx986
        match &self.list {
            Some(list) => list.matches(rel),
            None => by_convention(rel),
        }
    }
}

/// Whether the file at `rel` is test code by the convention of its language: under a `tests/`
/// directory in any language, Go `*_test.go`, Python `test_*.py` and `*_test.py`, JavaScript
/// and TypeScript `*.test.*`, `*.spec.*` and under `__tests__/`, Java and Kotlin under
/// `src/test/`.
fn by_convention(rel: &Path) -> bool {
    // § kwxna1ebv.a@whm28
    let dirs: Vec<&str> = rel
        .parent()
        .into_iter()
        .flat_map(Path::components)
        .filter_map(|c| c.as_os_str().to_str())
        .collect();
    let name = rel.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let ext = rel.extension().and_then(|e| e.to_str()).unwrap_or_default();
    let script = matches!(
        ext,
        "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "mts" | "cts"
    );
    dirs.contains(&"tests")
        || (ext == "go" && name.ends_with("_test.go"))
        || (ext == "py" && (name.starts_with("test_") || name.ends_with("_test.py")))
        || (script
            && (dirs.contains(&"__tests__")
                || name
                    .split('.')
                    .skip(1)
                    .any(|part| part == "test" || part == "spec")))
        || (matches!(ext, "java" | "kt" | "kts") && dirs.windows(2).any(|w| w == ["src", "test"]))
}

/// What an active law owes: a marker in a file `code` matches, and one in a file `docs`
/// matches for a public promise. Which code is test code is `tests`.
#[derive(Clone, Debug)]
pub struct ProjectPolicy {
    pub code: Patterns,
    pub docs: Patterns,
    pub tests: TestPaths,
    /// What `check` does with a marker in test code.
    pub test_markers: TestMarkers,
    /// The words a decision note of the project holds at most.
    pub note_words: NoteWords,
    /// What a comparing `check` does with a draft of the project.
    pub drafts: Drafts,
    /// The records no verb reads or writes.
    pub sealed: Patterns,
    note_words_attr: String,
    code_list: String,
    docs_list: String,
    tests_list: String,
    sealed_list: String,
}

impl ProjectPolicy {
    pub fn defaults() -> Self {
        Self::of(DEFAULT_CODE, "").expect("the default lists are valid")
    }

    pub fn from_root(root: &Path) -> Result<Self, String> {
        let text = crate::side::read_to_string(root.join("AGENTS.md")).ok();
        Self::from_agents(text.as_deref())
    }

    /// The policy of the worktree block at `root`, which records its scheme: a block that
    /// records none fails, naming `fix --remint`.
    pub fn explicit_at(root: &Path) -> Result<Self, String> {
        let text = crate::side::read_to_string(root.join("AGENTS.md")).ok();
        let policy = Self::from_agents(text.as_deref())?;
        if let Some(text) = &text {
            // § one sz5rb62rg.c@qbe6w, qmvyyezgg.h@f16t2
            if !records_scheme(text) {
                return Err(format!("AGENTS.md: {}", unrecorded_scheme()));
            }
        }
        Ok(policy)
    }

    // § one xs2e8kj86.o@x4ps9, qmvyyezgg.c@fkdba
    pub fn from_agents(text: Option<&str>) -> Result<Self, String> {
        let Some(text) = text else {
            return Ok(Self::defaults());
        };
        let malformed = scheme::malformed_attrs(text);
        if !malformed.is_empty() {
            return Err(format!(
                "AGENTS.md: the Silcrow block writes {}. Write each attribute once, as `name=\"value\"`.",
                malformed.join(", ")
            ));
        }
        // silcrow:follow
        refuse_unknown(text)?;
        scheme::recorded(text).map_err(|e| format!("AGENTS.md: {e}"))?;
        crate::walk::Notes::from_agents(Some(text)).map_err(|e| format!("AGENTS.md: {e}"))?;
        let code = scheme::attr_from_agents(text, "code");
        let docs = scheme::attr_from_agents(text, "docs");
        let code = code.unwrap_or_else(|| DEFAULT_CODE.to_string());
        if code.split_whitespace().next().is_none() {
            return Err(format!(
                "AGENTS.md: the `code` list is empty, so no marker could pay a law's code duty. Name the code, or write `code=\"{DEFAULT_CODE}\"` for every file."
            ));
        }
        let note_words_attr = scheme::attr_from_agents(text, "note-words");
        let note_words = note_words(note_words_attr.as_deref())?;
        let tests = tests(scheme::attr_from_agents(text, "tests").as_deref())?;
        let test_markers = test_markers(scheme::attr_from_agents(text, "test-markers").as_deref())?;
        let drafts = drafts(scheme::attr_from_agents(text, "drafts").as_deref())?;
        let policy = Self::of(&code, docs.as_deref().unwrap_or(""))
            .map_err(|e| format!("AGENTS.md: {e}"))?;
        let words = |attr: &str| {
            scheme::attr_from_agents(text, attr)
                .map(|v| v.split_whitespace().collect::<Vec<_>>().join(" "))
                .unwrap_or_default()
        };
        let (tests_list, sealed_list) = (words("tests"), words("sealed"));
        let sealed = sealed(&sealed_list)?;
        Ok(Self {
            note_words,
            note_words_attr: note_words_attr
                .map(|v| v.trim().to_string())
                .unwrap_or_default(),
            tests,
            test_markers,
            drafts,
            tests_list,
            sealed,
            sealed_list,
            ..policy
        })
    }

    fn of(code: &str, docs: &str) -> anyhow::Result<Self> {
        let words = |list: &str| list.split_whitespace().collect::<Vec<_>>().join(" ");
        Ok(Self {
            code: Patterns::parse("code", code)?,
            docs: Patterns::parse("docs", docs)?,
            note_words: NoteWords {
                limit: DEFAULT_NOTE_WORDS,
                warn: false,
            },
            note_words_attr: String::new(),
            drafts: drafts(None).map_err(anyhow::Error::msg)?,
            tests: TestPaths::conventions(),
            test_markers: test_markers(None).map_err(anyhow::Error::msg)?,
            code_list: words(code),
            docs_list: words(docs),
            tests_list: String::new(),
            sealed: Patterns::parse("sealed", "")?,
            sealed_list: String::new(),
        })
    }

    pub fn code_attr(&self) -> &str {
        &self.code_list
    }

    pub fn docs_attr(&self) -> &str {
        &self.docs_list
    }

    pub fn sealed_attr(&self) -> &str {
        &self.sealed_list
    }

    /// The `note-words` value as `install` writes it: as the block writes it, or the default.
    pub fn note_words_attr(&self) -> String {
        match self.note_words_attr.is_empty() {
            true => default_of("note-words").to_string(),
            false => self.note_words_attr.clone(),
        }
    }

    /// The `tests` value as `install` writes it: the list, or `conventions`.
    pub fn tests_attr(&self) -> String {
        match self.tests.list {
            Some(_) => self.tests_list.clone(),
            None => TESTS_CONVENTIONS.to_string(),
        }
    }
}

/// The `tests` value that names each language's convention, as an omitted list does.
const TESTS_CONVENTIONS: &str = "conventions";

/// The test paths a block's `tests` list declares, each language's convention when it omits it.
fn tests(value: Option<&str>) -> Result<TestPaths, String> {
    // § kwxna1ebv.f@tzncq
    let Some(value) = value.filter(|v| v.trim() != TESTS_CONVENTIONS) else {
        return Ok(TestPaths::conventions());
    };
    let list = Patterns::parse("tests", value).map_err(|e| format!("AGENTS.md: {e}"))?;
    if list.is_empty() {
        return Err("AGENTS.md: the `tests` list is empty. Name the test code, such as `tests=\"spec/**\"`, or write `tests=\"conventions\"` for the convention of each language.".to_string());
    }
    Ok(TestPaths { list: Some(list) })
}

/// The records a block's `sealed` list names, none when it omits it.
fn sealed(list: &str) -> Result<Patterns, String> {
    // § fdx2semgz.b@rtzh7
    let sealed = Patterns::parse("sealed", list).map_err(|e| format!("AGENTS.md: {e}"))?;
    if sealed.matches(Path::new("AGENTS.md")) {
        return Err("AGENTS.md: the `sealed` list matches `AGENTS.md`, whose block Silcrow writes. Exclude it with `!AGENTS.md`, or name the records alone.".to_string());
    }
    Ok(sealed)
}

/// Fails on each attribute the block writes that this binary does not know.
fn refuse_unknown(text: &str) -> Result<(), String> {
    // § xs2e8kj86.d@yshza
    let unknown: Vec<String> = scheme::attr_names(text)
        .into_iter()
        .filter(|attr| !DEFAULTS.iter().any(|(name, _)| name == attr) && attr != "scheme")
        .collect();
    if !unknown.is_empty() {
        return Err(unknown_attrs(&unknown));
    }
    Ok(())
}

/// What a block's `test-markers` does with a marker in test code, `error` when it omits it.
fn test_markers(value: Option<&str>) -> Result<TestMarkers, String> {
    // § xs2e8kj86.p@xcqk3
    let value = value.unwrap_or(default_of("test-markers"));
    let (first, rest) = value.split_once(char::is_whitespace).unwrap_or((value, ""));
    let Some(default) = Verdict::read(first) else {
        return Err(format!(
            "AGENTS.md: `test-markers=\"{first}\"` is neither `error`, `warn` nor `allow`. Write `test-markers=\"allow\"` where a test carries a law the tree decides nowhere else, `test-markers=\"warn\"` to warn on a marker in test code, or `test-markers=\"error\"` to fail it."
        ));
    };
    // § xs2e8kj86.l@e6n8m
    let mut rules = Vec::new();
    for rule in rest.split_whitespace() {
        let read = rule.rsplit_once(':').and_then(|(glob, verdict)| {
            Some((
                Patterns::parse("test-markers", glob).ok()?,
                Verdict::read(verdict)?,
            ))
        });
        let Some((glob, verdict)) = read.filter(|(glob, _)| !glob.is_empty()) else {
            return Err(format!(
                "AGENTS.md: the `test-markers` rule `{rule}` is not `<glob>:<value>`, a glob of the project and a value of `error`, `warn` or `allow`, such as `tests/conformance/**:allow`."
            ));
        };
        rules.push((rule.to_string(), glob, verdict));
    }
    // § end xs2e8kj86.l
    Ok(TestMarkers {
        default,
        rules,
        attr: value.split_whitespace().collect::<Vec<_>>().join(" "),
    })
}

/// What a block's `drafts` does with a draft at the merge, `allow` when it omits it.
fn drafts(value: Option<&str>) -> Result<Drafts, String> {
    // § k4b5m9ywj.a@0yqvj
    match value.unwrap_or(default_of("drafts")) {
        "allow" => Ok(Drafts::Allow),
        "error" => Ok(Drafts::Error),
        other => Err(format!(
            "AGENTS.md: `drafts=\"{other}\"` is neither `allow` nor `error`. Write `drafts=\"allow\"` to admit a draft at the merge, or `drafts=\"error\"` to fail a comparing `check` while the tree holds one."
        )),
    }
}

/// The `note-words` limit a block writes, or the default when it omits it.
fn note_words(value: Option<&str>) -> Result<NoteWords, String> {
    // § ht00zbbhg.b@fte5g
    // § mx2v8eyd9.d@yqnyp
    let Some(value) = value else {
        return Ok(NoteWords {
            limit: DEFAULT_NOTE_WORDS,
            warn: false,
        });
    };
    // § end mx2v8eyd9.d
    let written = value.trim();
    let (warn, count) = match written.split_once(':') {
        Some(("error", count)) => (false, Some(count)),
        Some(("warn", count)) => (true, Some(count)),
        _ => (false, None),
    };
    let limit = count
        .filter(|count| count.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|count| count.parse::<usize>().ok());
    match limit {
        Some(limit) if limit > 0 => Ok(NoteWords { limit, warn }),
        _ => Err(format!(
            "AGENTS.md: `note-words=\"{value}\"` is not a positive integer after `error:` or `warn:`. Write `note-words=\"error:{DEFAULT_NOTE_WORDS}\"` to fail a note past {DEFAULT_NOTE_WORDS} words, or `note-words=\"warn:{DEFAULT_NOTE_WORDS}\"` to warn on it."
        )),
    }
}

/// Whether the block of `text`, an `AGENTS.md`, records the hashing scheme of its pins.
pub fn records_scheme(text: &str) -> bool {
    crate::scheme::attr_names(text)
        .iter()
        .any(|w| w == "scheme")
}

/// The error of a worktree block that records no hashing scheme: nothing then tells which scheme
/// wrote its pins, and reading them as this binary's would hide the remint a scheme change needs.
pub fn unrecorded_scheme() -> String {
    "the Silcrow block records no hashing scheme, so nothing tells which scheme wrote its pins. Run `silcrow fix --remint`, which re-pins each pin it can show held, names the others for `accept` and records this binary's scheme as `scheme`, then commit that change alone.".to_string()
}

/// Refuses a verb that writes pins in a project whose worktree block records no scheme, as `fix`
/// does: the pins it writes would be read under a scheme nothing records.
pub fn require_scheme(dir: &std::path::Path) -> anyhow::Result<()> {
    // § sz5rb62rg.f@p0ys7
    let agents = dir.join("AGENTS.md");
    let text = crate::side::read_to_string(&agents)
        .map_err(|e| anyhow::anyhow!("cannot read `{}`: {e}", agents.display()))?;
    if crate::scheme::has_block(&text) && !records_scheme(&text) {
        anyhow::bail!("{}: {}", agents.display(), unrecorded_scheme());
    }
    // § end sz5rb62rg.f
    Ok(())
}

fn unknown_attrs(attrs: &[String]) -> String {
    let known =
        "The block reads `notes`, `default-branch`, `code`, `docs`, `tests`, `test-markers`, `note-words`, `drafts` and `scheme`, and a newer Silcrow may read more: if one wrote the block, upgrade this binary, `silcrow upgrade`, rather than remove what it wrote";
    let names: Vec<String> = attrs.iter().map(|attr| format!("`{attr}`")).collect();
    match names.as_slice() {
        [one] => format!("AGENTS.md: {one} is not an attribute of the block. {known}."),
        [rest @ .., last] => format!(
            "AGENTS.md: {} and {last} are not attributes of the block. {known}.",
            rest.join(", ")
        ),
        [] => unreachable!("an unknown attribute is named"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omitted_attrs_use_defaults() {
        let policy = ProjectPolicy::from_agents(Some("<silcrow>\n</silcrow>\n")).unwrap();
        assert!(policy.code.matches(Path::new("src/a.rs")));
        assert!(policy.code.matches(Path::new("a.py")));
        assert!(policy.docs.is_empty());
        assert_eq!((policy.code_attr(), policy.docs_attr()), ("**/*", ""));
    }

    #[test]
    fn a_block_writing_each_default_reads_as_one_that_omits_them() {
        // § mx2v8eyd9.d@ebrqw
        let written: String = DEFAULTS
            .iter()
            .map(|(attr, value)| format!(" {attr}=\"{value}\""))
            .collect();
        let full = format!("<silcrow{written}>\n</silcrow>\n");
        let empty = "<silcrow>\n</silcrow>\n";
        let read = |text: &str| {
            let p = ProjectPolicy::from_agents(Some(text)).unwrap();
            (
                p.code_attr().to_string(),
                p.docs_attr().to_string(),
                p.tests.clone(),
                p.tests_attr(),
                p.test_markers.at(Path::new("tests/a.rs")).0,
                p.note_words,
                p.note_words_attr(),
                p.drafts,
            )
        };
        assert_eq!(read(&full), read(empty));
        for (attr, value) in DEFAULTS {
            assert_eq!(attr_or_default(empty, attr).as_deref(), Some(value));
        }
        let notes = |text: &str| crate::walk::Notes::from_agents(Some(text)).unwrap().roots();
        assert_eq!(notes(&full), notes(empty));
        assert_eq!(attr_or_default("# no block\n", "code"), None);
    }

    #[test]
    fn code_and_docs_are_lists_of_patterns() {
        let policy = ProjectPolicy::from_agents(Some(
            "<silcrow code=\"src/** !src/gen/**\" docs=\"website/docs/**/*.html  README.md\">\n</silcrow>\n",
        ))
        .unwrap();
        assert!(policy.code.matches(Path::new("src/a.rs")));
        assert!(!policy.code.matches(Path::new("src/gen/a.rs")));
        assert!(!policy.code.matches(Path::new("lib/a.rs")));
        assert!(policy.docs.matches(Path::new("website/docs/a/b.html")));
        assert!(policy.docs.matches(Path::new("README.md")));
        assert!(!policy.docs.matches(Path::new("docs/arch.md")));
        assert_eq!(policy.docs_attr(), "website/docs/**/*.html README.md");
    }

    #[test]
    fn an_empty_code_list_or_an_invalid_glob_is_a_defect() {
        let err =
            ProjectPolicy::from_agents(Some("<silcrow code=\"\">\n</silcrow>\n")).unwrap_err();
        assert!(err.contains("`code` list is empty"), "{err}");
        let err =
            ProjectPolicy::from_agents(Some("<silcrow docs=\"web/[\">\n</silcrow>\n")).unwrap_err();
        assert!(err.contains("is not a glob"), "{err}");
        let err = ProjectPolicy::from_agents(Some("<silcrow code=\"!src/**\">\n</silcrow>\n"))
            .unwrap_err();
        assert!(err.contains("includes no path"), "{err}");
    }

    #[test]
    fn note_words_is_a_positive_integer_after_a_severity() {
        let policy = ProjectPolicy::from_agents(Some("<silcrow>\n</silcrow>\n")).unwrap();
        let fail = |limit| NoteWords { limit, warn: false };
        assert_eq!(policy.note_words, fail(DEFAULT_NOTE_WORDS));
        for (value, words) in [
            ("error:1", fail(1)),
            ("error:4000", fail(4000)),
            (" error:120 ", fail(120)),
            ("error:3000", fail(3000)),
            (
                "warn:3000",
                NoteWords {
                    limit: 3000,
                    warn: true,
                },
            ),
        ] {
            let policy = ProjectPolicy::from_agents(Some(&format!(
                "<silcrow note-words=\"{value}\">\n</silcrow>\n"
            )))
            .unwrap();
            assert_eq!(policy.note_words, words, "{value}");
        }
        for value in [
            "1",
            "3000",
            " 120 ",
            "0",
            "-3",
            "+3",
            "3.5",
            "abc",
            "",
            "3000 words",
            "warn:",
            "warn:0",
            "info:3000",
            "warn:+3",
            "Warn:3000",
            "warn: 3000",
            "error:warn:3000",
        ] {
            let err = ProjectPolicy::from_agents(Some(&format!(
                "<silcrow note-words=\"{value}\">\n</silcrow>\n"
            )))
            .unwrap_err();
            assert!(
                err.contains("is not a positive integer after `error:` or `warn:`")
                    && err.contains("`note-words=\"error:3000\"`")
                    && err.contains("`note-words=\"warn:3000\"`"),
                "{value}: {err}"
            );
        }
    }

    #[test]
    fn test_code_is_each_language_convention_unless_the_tests_list_names_it() {
        let conventions = TestPaths::conventions();
        for (path, test) in [
            ("tests/it.rs", true),
            ("crates/a/tests/it.rs", true),
            ("src/lib.rs", false),
            ("pkg/pay_test.go", true),
            ("pkg/pay.go", false),
            ("app/test_pay.py", true),
            ("app/pay_test.py", true),
            ("app/testing.py", false),
            ("web/pay.test.ts", true),
            ("web/pay.spec.jsx", true),
            ("web/__tests__/pay.js", true),
            ("web/test.ts", false),
            ("web/pay.ts", false),
            ("svc/src/test/java/PayTest.java", true),
            ("svc/src/test/kotlin/PayTest.kt", true),
            ("svc/src/main/java/Pay.java", false),
        ] {
            assert_eq!(conventions.holds(Path::new(path)), test, "{path}");
        }
        let policy = ProjectPolicy::from_agents(Some(
            "<silcrow tests=\"spec/** !spec/fixtures/**\">\n</silcrow>\n",
        ))
        .unwrap();
        assert!(policy.tests.holds(Path::new("spec/pay.rb")));
        assert!(!policy.tests.holds(Path::new("spec/fixtures/a.rb")));
        assert!(!policy.tests.holds(Path::new("tests/it.rs")));
        assert_eq!(policy.tests_attr(), "spec/** !spec/fixtures/**");
        assert_eq!(ProjectPolicy::defaults().tests_attr(), "conventions");
        let written =
            ProjectPolicy::from_agents(Some("<silcrow tests=\"conventions\">\n</silcrow>\n"))
                .unwrap();
        assert!(written.tests.holds(Path::new("tests/it.rs")));
        assert!(!written.tests.holds(Path::new("conventions")));
        assert_eq!(written.tests_attr(), "conventions");
        let err =
            ProjectPolicy::from_agents(Some("<silcrow tests=\"\">\n</silcrow>\n")).unwrap_err();
        assert!(err.contains("the `tests` list is empty"), "{err}");
    }

    #[test]
    fn test_markers_is_error_warn_or_allow_and_error_when_omitted() {
        let read = |attrs: &str| {
            ProjectPolicy::from_agents(Some(&format!("<silcrow{attrs}>\n</silcrow>\n")))
        };
        let test = Path::new("tests/unit.rs");
        for (attrs, verdict) in [
            ("", Verdict::Error),
            (" test-markers=\"error\"", Verdict::Error),
            (" test-markers=\"warn\"", Verdict::Warn),
            (" test-markers=\"allow\"", Verdict::Allow),
        ] {
            assert_eq!(
                read(attrs).unwrap().test_markers.at(test),
                (verdict, None),
                "{attrs}"
            );
        }
        for value in ["", "yes", "true", "false", "Warn", " warn"] {
            let err = read(&format!(" test-markers=\"{value}\"")).unwrap_err();
            assert!(
                err.contains("is neither `error`, `warn` nor `allow`"),
                "{value}: {err}"
            );
        }
    }

    /// k4b5m9ywj.a: `drafts` is `allow` or `error`, `allow` when omitted, and any other value
    /// fails, naming both forms.
    #[test]
    fn drafts_is_allow_or_error_and_allow_when_omitted() {
        let read = |attrs: &str| {
            ProjectPolicy::from_agents(Some(&format!("<silcrow{attrs}>\n</silcrow>\n")))
        };
        for (attrs, drafts) in [
            ("", Drafts::Allow),
            (" drafts=\"allow\"", Drafts::Allow),
            (" drafts=\"error\"", Drafts::Error),
        ] {
            assert_eq!(read(attrs).unwrap().drafts, drafts, "{attrs}");
        }
        for value in ["", "warn", "true", "Error", " error"] {
            let err = read(&format!(" drafts=\"{value}\"")).unwrap_err();
            assert!(
                err.contains("is neither `allow` nor `error`")
                    && err.contains("`drafts=\"allow\"`")
                    && err.contains("`drafts=\"error\"`"),
                "{value}: {err}"
            );
        }
    }

    #[test]
    fn a_test_markers_rule_sets_the_value_of_the_files_its_glob_matches_and_the_last_wins() {
        let markers = test_markers(Some(
            "error tests/conformance/**:allow  tests/conformance/flaky/**:warn",
        ))
        .unwrap();
        assert_eq!(
            markers.attr(),
            "error tests/conformance/**:allow tests/conformance/flaky/**:warn"
        );
        for (rel, verdict, rule) in [
            ("tests/unit.rs", Verdict::Error, None),
            (
                "tests/conformance/a.rs",
                Verdict::Allow,
                Some("tests/conformance/**:allow"),
            ),
            (
                "tests/conformance/flaky/b.rs",
                Verdict::Warn,
                Some("tests/conformance/flaky/**:warn"),
            ),
        ] {
            assert_eq!(markers.at(Path::new(rel)), (verdict, rule), "{rel}");
        }
        for value in [
            "error tests/**",
            "error tests/**:maybe",
            "error :allow",
            "error !tests/**:allow",
            "error /abs/**:allow",
        ] {
            let err = test_markers(Some(value)).unwrap_err();
            assert!(err.contains("is not `<glob>:<value>`"), "{value}: {err}");
        }
    }

    #[test]
    fn an_unknown_attribute_fails_naming_the_known_ones() {
        let err =
            ProjectPolicy::from_agents(Some("<silcrow color=\"red\">\n</silcrow>\n")).unwrap_err();
        assert!(err.contains("`color` is not an attribute"), "{err}");
        assert!(err.contains("`silcrow upgrade`"), "{err}");
    }

    #[test]
    fn an_invalid_decisions_glob_is_a_defect() {
        let err = ProjectPolicy::from_agents(Some("<silcrow notes=\"docs/[\">\n</silcrow>\n"))
            .unwrap_err();
        assert!(err.contains("is not a glob"), "{err}");
    }
}
