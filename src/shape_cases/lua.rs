use super::*;

const SCRIPT: &str = concat!(
    "-- it's the create\n",
    "local ms = tonumber(ARGV[5])\n",
    "local function stamp(t)\n",
    "  -- pin\n",
    "  return t[1] * 1000 + math.floor(t[2] / 1000)\n",
    "end\n",
    "if ms == 0 then\n",
    "  -- pin\n",
    "  redis.call('SET', KEYS[1], ARGV[2], 'NX')\n",
    "  -- § one abcdefgh1\n",
    "  redis.call('ZADD', KEYS[2], 0, ARGV[1])\n",
    "else\n",
    "  for _, k in ipairs(redis.call('ZRANGEBYSCORE', KEYS[4], '-inf', 16)) do\n",
    "    -- pin\n",
    "    redis.call('ZREM', KEYS[2], k)\n",
    "  end\n",
    "  redis.call('HDEL', KEYS[5], ARGV[1])\n",
    "end\n",
    "local t = {\n",
    "  -- § one abcdefgh1\n",
    "  px = 'PX',\n",
    "  [[a long\n",
    "string]],\n",
    "}\n",
    "return 1\n",
);

fn spanned(src: &str, line: usize) -> Option<&str> {
    let tree = parse(&LUA, src).expect("parse");
    span_range(&LUA, src, &tree, line).map(|(s, e)| &src[s..e])
}

#[test]
fn a_marker_spans_its_block_and_a_one_marker_the_statement_or_field_below_it() {
    assert!(!parse(&LUA, SCRIPT).unwrap().root_node().has_error());
    assert_eq!(
        spanned(SCRIPT, 4),
        Some("return t[1] * 1000 + math.floor(t[2] / 1000)")
    );
    // Tree-sitter Lua hangs the comment that opens a body on the `if`: the marker spans the body.
    assert_eq!(
        spanned(SCRIPT, 8),
        Some("redis.call('SET', KEYS[1], ARGV[2], 'NX')\n  -- § one abcdefgh1\n  redis.call('ZADD', KEYS[2], 0, ARGV[1])")
    );
    assert_eq!(
        spanned(SCRIPT, 10),
        Some("redis.call('ZADD', KEYS[2], 0, ARGV[1])")
    );
    assert_eq!(spanned(SCRIPT, 14), Some("redis.call('ZREM', KEYS[2], k)"));
    assert_eq!(spanned(SCRIPT, 20), Some("px = 'PX'"));
    let one = SCRIPT.replace(
        "  -- pin\n  redis.call('SET'",
        "  -- § one abcdefgh1\n  redis.call('SET'",
    );
    assert_eq!(
        spanned(&one, 8),
        Some("redis.call('SET', KEYS[1], ARGV[2], 'NX')")
    );
}

/// A chunk is no construct, as a Python module body is not: a marker there spans the function
/// right below it, and any other needs its `§ end`.
#[test]
fn a_marker_in_the_chunk_spans_the_function_below_it_or_nothing() {
    let above = SCRIPT.replace("local function stamp", "-- pin\nlocal function stamp");
    assert!(spanned(&above, 3)
        .is_some_and(|s| s.starts_with("local function stamp(t)") && s.ends_with("end")));
    let global = SCRIPT.replace("local function stamp", "-- pin\nfunction stamp");
    assert!(spanned(&global, 3).is_some_and(|s| s.starts_with("function stamp(t)")));
    let bare = SCRIPT.replace("local ms =", "-- pin\nlocal ms =");
    assert_eq!(spanned(&bare, 2), None);
}

#[test]
fn an_edit_of_the_span_or_the_code_before_it_drifts_and_a_comment_does_not() {
    for (from, to) in [
        ("'NX'", "'XX'"),
        ("ARGV[2], 'NX'", "ARGV[3], 'NX'"),
        ("0, ARGV[1])\nelse", "1, ARGV[1])\nelse"),
        // The code before a span, from the top-level statement that holds it.
        ("if ms == 0", "if ms ~= 0"),
    ] {
        moves(&LUA, SCRIPT, &SCRIPT.replace(from, to), 8);
    }
    stays(&LUA, SCRIPT, &SCRIPT.replace("return 1\n", "return 0\n"), 8);
    stays(
        &LUA,
        SCRIPT,
        &SCRIPT
            .replace("it's the create", "the create")
            .replace("redis.call('SET', KEYS[1]", "redis.call( 'SET',KEYS[1]"),
        8,
    );
    // A span in a loop reads its header.
    moves(&LUA, SCRIPT, &SCRIPT.replace("'-inf'", "'+inf'"), 14);
    moves(
        &LUA,
        SCRIPT,
        &SCRIPT.replace("for _, k in", "for k, _ in"),
        14,
    );
    // A table field below a `§ one` marker.
    moves(&LUA, SCRIPT, &SCRIPT.replace("'PX'", "'EX'"), 20);
    every_byte_reaches_the_walk(&LUA, SCRIPT, 8);
}

/// A local keeps its name: Lua reads `local x = x` with the outer `x` on the right.
#[test]
fn a_local_keeps_its_name() {
    let src = "local function f(a)\n  -- pin\n  local x = a\n  return x + 1\nend\n";
    moves(
        &LUA,
        src,
        &src.replace("local x = a", "local y = a")
            .replace("x + 1", "y + 1"),
        2,
    );
}

/// A closure passed to a call reads that call whole, its arguments after the closure included.
#[test]
fn a_span_in_a_closure_reads_the_call_that_receives_it() {
    let src = "local id = timer.every(function()\n  -- pin\n  poll()\nend, 5)\n";
    moves(&LUA, src, &src.replace("5)", "500)"), 2);
    let bare = "timer.every(function()\n  -- pin\n  poll()\nend, 5)\n";
    moves(&LUA, bare, &bare.replace("5)", "500)"), 2);
}

/// A table constructor separates its fields with `,` or `;`, and either one trailing is formatting.
#[test]
fn a_trailing_field_separator_stays() {
    let src = "local function f()\n  -- pin\n  return { a = 1, b = 2 }\nend\n";
    stays(&LUA, src, &src.replace("b = 2 }", "b = 2, }"), 2);
    stays(&LUA, src, &src.replace("b = 2 }", "b = 2; }"), 2);
}

/// `t:f` declares an implicit `self`, so it is another function than `t.f`.
#[test]
fn a_method_separator_of_the_function_around_drifts_and_its_name_does_not() {
    let src = "function M.check(user)\n  -- pin\n  return user.admin\nend\n";
    moves(&LUA, src, &src.replace("M.check", "M:check"), 2);
    stays(&LUA, src, &src.replace("M.check", "M.verify"), 2);
}

#[test]
fn a_line_inside_a_long_string_is_text_and_a_comment_is_none() {
    let src = "-- it's here\n-- § abcdefgh1\nlocal s = [[\n-- § abcdefgh1\n]]\n";
    let tree = parse(&LUA, src).expect("parse");
    assert_eq!(
        literal_lines(&LUA, src, &tree),
        [false, false, false, true, false]
    );
}
