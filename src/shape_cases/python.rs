use super::*;

/// pydantic, FastAPI and dataclasses read an annotation at run time, so it enters the shape.
#[test]
fn an_annotation_change_moves() {
    moves(
        &PYTHON,
        "def f(x: int):\n    save(x)\n",
        "def f(x: str):\n    save(x)\n",
        1,
    );
    moves(
        &PYTHON,
        "def f(x) -> int:\n    return save(x)\n",
        "def f(x) -> str:\n    return save(x)\n",
        1,
    );
}

#[test]
fn a_pydantic_field_bound_and_type_move() {
    let model = |field: &str| {
        format!("class Refund(BaseModel):\n    # § abcdefgh1\n    amount: {field}\n    note: str\n")
    };
    moves(
        &PYTHON,
        &model("Annotated[int, Field(le=500)]"),
        &model("Annotated[int, Field(le=50000)]"),
        2,
    );
    moves(&PYTHON, &model("str"), &model("int"), 2);
    moves(
        &PYTHON,
        &model("int = Field(le=500)"),
        &model("str = Field(le=500)"),
        2,
    );
}

#[test]
fn a_fastapi_query_bound_moves_and_a_parameter_rename_stays() {
    let route = |param: &str, bound: &str| {
        format!("@app.get(\"/refunds\")\ndef list_refunds({param}: Annotated[int, Query(le={bound})] = 10, /):\n    # § abcdefgh1\n    return fetch({param})\n")
    };
    moves(&PYTHON, &route("limit", "500"), &route("limit", "50000"), 3);
    stays(&PYTHON, &route("limit", "500"), &route("count", "500"), 3);
}

#[test]
fn a_dataclass_field_type_moves() {
    let class =
        |ty: &str| format!("@dataclass\nclass Refund:\n    # § abcdefgh1\n    amount: {ty} = 0\n");
    moves(&PYTHON, &class("int"), &class("float"), 3);
}

#[test]
fn arg_plus_one_moves() {
    let a = "def f(x: int):\n    save(x)\n";
    let b = "def f(x: int):\n    save(x + 1)\n";
    assert_ne!(pair(&PYTHON, a, 1).shape, pair(&PYTHON, b, 1).shape);
}

#[test]
fn callee_rename_moves() {
    let a = "def f(x: int):\n    save(x)\n";
    let b = "def f(x: int):\n    log(x)\n";
    assert_ne!(pair(&PYTHON, a, 1).shape, pair(&PYTHON, b, 1).shape);
}

#[test]
fn local_rename_stays() {
    let a = "def f(x: int, /):\n    t = x\n    save(t)\n";
    let b = "def f(y: int, /):\n    u = y\n    save(u)\n";
    assert_eq!(pair(&PYTHON, a, 1).shape, pair(&PYTHON, b, 1).shape);
}

#[test]
fn call_order_moves() {
    let a = "def f():\n    debit()\n    credit()\n";
    let b = "def f():\n    credit()\n    debit()\n";
    assert_ne!(pair(&PYTHON, a, 1).shape, pair(&PYTHON, b, 1).shape);
}

#[test]
fn field_access_moves() {
    let a = "def f(obj):\n    save(obj.a)\n";
    let b = "def f(obj):\n    save(obj.b)\n";
    assert_ne!(pair(&PYTHON, a, 1).shape, pair(&PYTHON, b, 1).shape);
}

#[test]
fn swapped_arguments_move() {
    let a = "def f(payer, payee):\n    move_funds(payer, payee)\n";
    let b = "def f(payer, payee):\n    move_funds(payee, payer)\n";
    assert_ne!(pair(&PYTHON, a, 1).shape, pair(&PYTHON, b, 1).shape);
}

#[test]
fn comparison_moves() {
    let a = "def f(amount):\n    if amount < LIMIT:\n        pay()\n";
    let b = "def f(amount):\n    if amount > LIMIT:\n        pay()\n";
    assert_ne!(pair(&PYTHON, a, 1).shape, pair(&PYTHON, b, 1).shape);
}

#[test]
fn enum_member_moves() {
    let a = "def f():\n    grant(Role.ADMIN)\n";
    let b = "def f():\n    grant(Role.GUEST)\n";
    assert_ne!(pair(&PYTHON, a, 1).shape, pair(&PYTHON, b, 1).shape);
}

#[test]
fn assignment_rename_stays() {
    let a = "def f():\n    a = load()\n    for i in a:\n        save(i, key=a)\n";
    let b = "def f():\n    b = load()\n    for j in b:\n        save(j, key=b)\n";
    assert_eq!(pair(&PYTHON, a, 1).shape, pair(&PYTHON, b, 1).shape);
}

#[test]
fn keyword_name_moves() {
    let a = "def f():\n    a = load()\n    save(key=a)\n";
    let b = "def f():\n    a = load()\n    save(value=a)\n";
    assert_ne!(pair(&PYTHON, a, 1).shape, pair(&PYTHON, b, 1).shape);
}

#[test]
fn reassignment_is_one_variable() {
    let a = "def f(c):\n    x = 1\n    if c:\n        x = 2\n    save(x)\n";
    let b = "def f(c):\n    x = 1\n    if c:\n        y = 2\n    save(y)\n";
    assert_ne!(pair(&PYTHON, a, 1).shape, pair(&PYTHON, b, 1).shape);
}

#[test]
fn global_name_moves() {
    let a = "def f():\n    global total\n    total += 1\n";
    let b = "def f():\n    global count\n    count += 1\n";
    assert_ne!(pair(&PYTHON, a, 1).shape, pair(&PYTHON, b, 1).shape);
}

#[test]
fn conversion_moves() {
    let a = "def f(x):\n    save(f\"{x!r}\")\n";
    let b = "def f(x):\n    save(f\"{x!s}\")\n";
    assert_ne!(pair(&PYTHON, a, 1).shape, pair(&PYTHON, b, 1).shape);
}

#[test]
fn parse_error_has_no_digest() {
    assert!(mint_span_digests(&PYTHON, "def f():\n    save(\n", 1, &[]).is_none());
}

/// The marker sits inside the body, after its first statement.
fn body(src: &str) -> String {
    let src = src.replace("    renew", "    prep()\n    # § abcdefgh1\n    renew");
    pair(&PYTHON, &src, src.lines().count() - 1).shape
}

/// The marker sits on the first line of the body, as `silcrow agent code` recommends.
fn first(src: &str) -> String {
    let src = src.replace("    renew", "    # § abcdefgh1\n    renew");
    pair(&PYTHON, &src, src.lines().count() - 1).shape
}

#[test]
fn body_marker_reads_the_parameter_default() {
    let a = "def f(days=14):\n    renew(days)\n";
    let b = "def f(days=30):\n    renew(days)\n";
    assert_ne!(body(a), body(b));
    assert_ne!(first(a), first(b));
}

#[test]
fn body_marker_reads_the_decorator() {
    let a = "@lru_cache(maxsize=10)\ndef f(days):\n    renew(days)\n";
    let b = "@lru_cache(maxsize=None)\ndef f(days):\n    renew(days)\n";
    assert_ne!(body(a), body(b));
    assert_ne!(first(a), first(b));
}

#[test]
fn body_marker_reads_the_annotations_and_ignores_the_name() {
    let a = "def f(days: int = 14) -> bool:\n    renew(days)\n";
    let renamed = "def g(days: int = 14) -> bool:\n    renew(days)\n";
    let retyped = "def f(days: str = 14) -> None:\n    renew(days)\n";
    assert_eq!(body(a), body(renamed));
    assert_ne!(body(a), body(retyped));
}

#[test]
fn a_format_specifier_moves() {
    let f = |spec: &str| format!("def f(x):\n    return f\"{{x:{spec}}}\"\n");
    moves(&PYTHON, &f(".2f"), &f(".3f"), 1);
    moves(&PYTHON, &f(" >10"), &f(">10"), 1);
}

#[test]
fn whitespace_in_a_string_moves() {
    moves(
        &PYTHON,
        "def f(v):\n    return \", \".join(v)\n",
        "def f(v):\n    return \",\".join(v)\n",
        1,
    );
    moves(
        &PYTHON,
        "def f():\n    return \"a\\n  b\"\n",
        "def f():\n    return \"a\\n b\"\n",
        1,
    );
    moves(
        &PYTHON,
        "def f():\n    return \"a\\nb\"\n",
        "def f():\n    return \"x\\nb\"\n",
        1,
    );
}

#[test]
fn quote_style_and_prefix_case_stay() {
    stays(
        &PYTHON,
        "def f():\n    return 'a'\n",
        "def f():\n    return \"a\"\n",
        1,
    );
    stays(
        &PYTHON,
        "def f():\n    return U'a'\n",
        "def f():\n    return \"\"\"a\"\"\"\n",
        1,
    );
    moves(
        &PYTHON,
        "def f():\n    return b'a'\n",
        "def f():\n    return 'a'\n",
        1,
    );
}

#[test]
fn grouping_parentheses_and_continuations_stay() {
    let plain = "def f(a, b):\n    return a + b\n";
    stays(
        &PYTHON,
        plain,
        "def f(a, b):\n    return (\n        a + b\n    )\n",
        1,
    );
    stays(
        &PYTHON,
        plain,
        "def f(a, b):\n    return a + \\\n        b\n",
        1,
    );
    moves(
        &PYTHON,
        "def f(a, b, c):\n    return (a + b) * c\n",
        "def f(a, b, c):\n    return a + b * c\n",
        1,
    );
    moves(
        &PYTHON,
        "def f(a):\n    return (a,)\n",
        "def f(a):\n    return (a)\n",
        1,
    );
}

#[test]
fn a_one_element_subscript_key_is_a_tuple() {
    moves(
        &PYTHON,
        "def f(d):\n    return d[1,]\n",
        "def f(d):\n    return d[1]\n",
        1,
    );
    stays(
        &PYTHON,
        "def f(d):\n    return d[1, 2,]\n",
        "def f(d):\n    return d[1, 2]\n",
        1,
    );
}

#[test]
fn an_assignment_expression_binds_outside_its_comprehension() {
    let f = |name: &str, ret: &str| {
        format!("def f(xs):\n    y = 0\n    [{name} := g(x) for x in xs]\n    return {ret}\n")
    };
    moves(&PYTHON, &f("y", "y"), &f("z", "y"), 1);
    let g =
        |name: &str| format!("def f(xs):\n    [{name} := g(x) for x in xs]\n    return {name}\n");
    stays(&PYTHON, &g("y"), &g("z"), 1);
}

#[test]
fn a_positional_parameter_rename_stays_for_a_span_in_the_body() {
    let f = |p: &str| format!("def f({p}, /):\n    # pin\n    return {p} + 1\n");
    stays(&PYTHON, &f("x"), &f("y"), 2);
    let splat = |p: &str| format!("def f(*{p}, **k{p}):\n    # pin\n    return {p}, k{p}\n");
    stays(&PYTHON, &splat("x"), &splat("y"), 2);
}

#[test]
fn a_keyword_parameter_rename_moves() {
    // A caller may write `f(limit=3)`.
    let f = |p: &str| format!("def f({p}=1):\n    # pin\n    return {p} + 1\n");
    moves(&PYTHON, &f("limit"), &f("maximum"), 2);
    let lam = |p: &str| format!("def f():\n    # pin\n    return lambda {p}: {p}\n");
    moves(&PYTHON, &lam("limit"), &lam("maximum"), 2);
}

#[test]
fn a_class_attribute_rename_moves() {
    let class =
        |name: &str| format!("class A:\n    # pin\n    {name} = 5\n    other = {name} * 2\n");
    moves(&PYTHON, &class("limit"), &class("maximum"), 2);
}

#[test]
fn a_type_statement_is_kept() {
    let alias = |body: &str| format!("def f():\n    # pin\n    {body}\n    go()\n");
    moves(&PYTHON, &alias("type A = int"), &alias("type A = str"), 2);
    moves(&PYTHON, &alias("type A = int"), &alias("pass"), 2);
}

#[test]
fn a_self_documenting_interpolation_keeps_its_bytes() {
    let f = |s: &str| format!("def f(x):\n    # pin\n    return f\"{s}\"\n");
    moves(&PYTHON, &f("{x=}"), &f("{x = }"), 2);
    moves(&PYTHON, &f("{x=}"), &f("{y=}").replace("f(x)", "f(y)"), 2);
    stays(&PYTHON, &f("{x}"), &f("{ x }"), 2);
}

#[test]
fn the_class_around_a_method_reaches_its_body() {
    let class = |head: &str| {
        format!("{head}\n    def f(self):\n        # pin\n        return super().f()\n")
    };
    moves(&PYTHON, &class("class A(B):"), &class("class A(C):"), 3);
    moves(&PYTHON, &class("@d1\nclass A:"), &class("@d2\nclass A:"), 3);
    stays(&PYTHON, &class("class A(B):"), &class("class Z(B):"), 3);
}

#[test]
fn a_docstring_edit_moves() {
    moves(
        &PYTHON,
        "def f():\n    \"\"\"One.\"\"\"\n    go()\n",
        "def f():\n    \"\"\"Two.\"\"\"\n    go()\n",
        1,
    );
}

#[test]
fn the_control_headers_around_a_span_reach_it() {
    let with = |head: &str| format!("def f(u):\n    {head}:\n        # pin\n        act()\n");
    moves(&PYTHON, &with("with lock(u)"), &with("with nolock(u)"), 3);
    moves(&PYTHON, &with("if u"), &with("if not u"), 3);
    moves(
        &PYTHON,
        &with("for i in range(3)"),
        &with("for i in range(4)"),
        3,
    );
    let caught = |kind: &str| {
        format!(
            "def f():\n    try:\n        one()\n    except {kind}:\n        # pin\n        act()\n"
        )
    };
    moves(&PYTHON, &caught("ValueError"), &caught("Exception"), 5);
    let elif = |cond: &str| {
        format!("def f(u, v):\n    if u:\n        one()\n    elif {cond}:\n        # pin\n        act()\n")
    };
    moves(&PYTHON, &elif("v"), &elif("not v"), 5);
    moves(
        &PYTHON,
        &elif("v").replace("if u", "if not u"),
        &elif("v"),
        5,
    );
}

#[test]
fn every_statement_before_the_span_in_its_function_reaches_it() {
    let body = |guard: &str| {
        format!("def refund(amount, approvals):\n    {guard}\n    if amount > 500:\n        # pin\n        return len(approvals) >= 2\n    return True\n")
    };
    let pin = |src: &str| 1 + src.lines().position(|l| l.trim() == "# pin").expect("pin");
    let guarded = |a: &str, b: &str| moves(&PYTHON, &body(a), &body(b), pin(&body(a)));
    guarded(
        "if amount > 10000:\n        return True",
        "if amount > 600:\n        return True",
    );
    guarded(
        "if amount > 1:\n        raise ValueError()",
        "if amount > 2:\n        raise ValueError()",
    );
    guarded("assert amount > 1", "assert amount > 2");
    guarded(
        "if amount > 1:\n        sys.exit(1)",
        "if amount > 2:\n        sys.exit(1)",
    );
    guarded(
        "try:\n        check(amount)\n    except E:\n        return False",
        "try:\n        check(amount)\n    except F:\n        return False",
    );
    guarded("log(amount)", "log(amount + 1)");
    guarded(
        "for a in approvals:\n        if a:\n            break",
        "for a in approvals[1:]:\n        if a:\n            break",
    );
    guarded(
        "def inner():\n        return 1",
        "def inner():\n        return 2",
    );
    guarded(
        "if amount > 1:\n        return 0",
        "if amount > 1:\n        return 'big'",
    );
    guarded(
        "assert amount > 1, 'low'",
        "assert amount > 1, f'low {amount}'",
    );
    let after = |tail: &str| {
        format!(
            "def g(amount):\n    if amount > 5:\n        # pin\n        log(amount)\n    {tail}\n"
        )
    };
    stays(&PYTHON, &after("return 1"), &after("return 2"), 3);
    let stretch = |cond: &str| {
        format!("def g(amount):\n    if {cond}:\n        return True\n    # § abcdefgh1\n    ok = amount >= 2\n    # § end abcdefgh1\n    return ok\n")
    };
    let digest = |src: &str| {
        let tree = parse(&PYTHON, src).expect("parse");
        let start = line_to_byte(src, 4).expect("start");
        let end = line_to_byte(src, 7).expect("end");
        shape_in_span(&PYTHON, src, &tree, start, end, &[], &|_| None)
    };
    assert_ne!(
        digest(&stretch("amount > 9")),
        digest(&stretch("amount > 8"))
    );
}

#[test]
fn a_loop_else_or_a_try_clause_reads_the_code_before_it() {
    let pin = |src: &str| 1 + src.lines().position(|l| l.trim() == "# pin").expect("pin");
    let check = |a: &str, b: &str| {
        let (da, db) = (pair(&PYTHON, a, pin(a)), pair(&PYTHON, b, pin(b)));
        assert_ne!(da.shape, db.shape, "{a:?} vs {b:?}");
    };
    let looped = |cond: &str, other: &str| {
        format!("def f(xs):\n    for x in xs:\n        {other}\n        if {cond}:\n            break\n    else:\n        # pin\n        return 'none'\n    return 'found'\n")
    };
    check(&looped("x < 0", "log(x)"), &looped("x <= 0", "log(x)"));
    check(&looped("x < 0", "log(x)"), &looped("x < 0", "log(x + 1)"));
    let whiled = |cond: &str| {
        format!("def f(xs):\n    i = 0\n    while i < len(xs):\n        if {cond}:\n            break\n        i += 1\n    else:\n        # pin\n        return -1\n    return i\n")
    };
    check(&whiled("xs[i] == 0"), &whiled("xs[i] == 1"));
    let tried = |extra: &str| {
        format!("def f(s):\n    try:\n        v = int(s)\n{extra}    except ValueError:\n        return 0\n    else:\n        # pin\n        return v * 2\n")
    };
    check(
        &tried(""),
        &tried("        if v < 0:\n            raise ValueError()\n"),
    );
    check(&tried(""), &tried("        log(v)\n"));
    let caught = |cond: &str| {
        format!("def f(s):\n    try:\n        if {cond}:\n            raise ValueError()\n    except ValueError:\n        # pin\n        return 0\n")
    };
    check(&caught("s"), &caught("not s"));
    let returned = |value: &str| {
        format!("def f(s):\n    try:\n        if s:\n            return {value}\n        assert s, 'empty'\n    except ValueError:\n        # pin\n        return 0\n")
    };
    check(&returned("0"), &returned("int('x')"));
    check(&returned("0"), &returned("1"));
    let exited = |head: &str, call: &str| {
        format!("{head}\ndef f(x):\n    try:\n        if x < 0:\n            {call}\n        risky(x)\n    finally:\n        # pin\n        release(x)\n")
    };
    for (head, call) in [
        ("from os import _exit", "_exit(1)"),
        ("from os import _exit as die", "die(1)"),
        ("import os\nhalt = os._exit", "halt(1)"),
        ("", "stay(1)"),
    ] {
        let src = exited(head, call);
        check(&src, &src.replace("x < 0", "x < 1"));
    }
    let finished = |cond: &str| {
        format!("def f(s):\n    try:\n        go(s)\n    except E:\n        if {cond}:\n            raise\n    finally:\n        # pin\n        done()\n")
    };
    check(&finished("s"), &finished("not s"));
}

#[test]
fn a_raise_before_a_handler_keeps_what_it_raises() {
    let pin = |src: &str| 1 + src.lines().position(|l| l.trim() == "# pin").expect("pin");
    let caught = |raised: &str| {
        format!("def pay(x):\n    try:\n        if x < 0:\n            raise {raised}\n        charge(x)\n    except ValueError:\n        # pin\n        refund(x)\n")
    };
    let a = caught("ValueError('negative amount')");
    for b in [
        caught("KeyError('negative amount')"),
        caught("ValueError('negative')"),
    ] {
        moves(&PYTHON, &a, &b, pin(&a));
    }
}

#[test]
fn a_local_bound_above_the_span_is_numbered_over_the_prefix() {
    let body = |a: &str, b: &str, read: &str| {
        format!("def f(p, q):\n    {a} = p * 2\n    {b} = q * 3\n    if p > 1:\n        # pin\n        return go({read})\n    {a} = 0\n    return {a}\n")
    };
    stays(
        &PYTHON,
        &body("total", "cap", "total, cap"),
        &body("amount", "ceiling", "amount, ceiling"),
        5,
    );
    moves(
        &PYTHON,
        &body("total", "cap", "total, cap"),
        &body("cap", "total", "total, cap"),
        5,
    );
    moves(
        &PYTHON,
        &body("total", "cap", "total, cap"),
        &body("total", "cap", "cap, total"),
        5,
    );
    moves(
        &PYTHON,
        &body("limit", "floor", "limit"),
        &body("limit", "floor", "floor"),
        5,
    );
    let inside = |a: &str| {
        format!("def f(p):\n    {a} = p * 2\n    if p > 1:\n        # pin\n        {a} = {a} + 1\n        return {a}\n")
    };
    stays(&PYTHON, &inside("total"), &inside("amount"), 4);
    let traced = |extra: &str| {
        format!("def f(p):\n    total = p * 2\n    {extra}\n    if p > 1:\n        # pin\n        return total + 1\n")
    };
    moves(&PYTHON, &traced("pass"), &traced("trace = p"), 5);
    let module = |value: &str| {
        format!(
            "TOTAL = {value}\n\ndef f(p):\n    if p > 1:\n        # pin\n        return TOTAL\n"
        )
    };
    moves(
        &PYTHON,
        &module("1"),
        &module("1").replace("return TOTAL", "return OTHER"),
        5,
    );
}

#[test]
fn formatter_output_stays() {
    let body = |stmt: &str| format!("def f():\n    # pin\n    {stmt}\n");
    stays(
        &PYTHON,
        &body("return 'it\\'s'"),
        &body("return \"it's\""),
        2,
    );
    stays(
        &PYTHON,
        &body("return x(.5, 1.50)"),
        &body("return x(0.5, 1.5)"),
        2,
    );
    moves(&PYTHON, &body("return x(1)"), &body("return x(1.0)"), 2);
    moves(
        &PYTHON,
        &body("return r'it\\'s'"),
        &body("return r\"it's\""),
        2,
    );
    moves(&PYTHON, &body("return b'a'"), &body("return 'a'"), 2);
    moves(&PYTHON, &body("return 'a  b'"), &body("return 'a b'"), 2);
    // ruff format joins an implicit concatenation that fits on one line.
    stays(
        &PYTHON,
        &body("return ('a long '\n            'note')"),
        &body("return 'a long note'"),
        2,
    );
    stays(&PYTHON, &body("return b'a' b'b'"), &body("return b'ab'"), 2);
    moves(&PYTHON, &body("return 'a' 'b'"), &body("return 'a b'"), 2);
    moves(
        &PYTHON,
        &body("return '\\1' '2'"),
        &body("return '\\12'"),
        2,
    );
    moves(
        &PYTHON,
        &body("return 'a' r'\\d'"),
        &body("return 'a\\d'"),
        2,
    );
    // ruff format adds or drops the parentheses of several `with` items.
    let with = |items: &str| {
        format!("def f(a, b):\n    # pin\n    with {items}:\n        g.write(f.read())\n")
    };
    stays(
        &PYTHON,
        &with("open(a) as f, open(b, 'w') as g"),
        &with("(\n        open(a) as f,\n        open(b, 'w') as g,\n    )"),
        2,
    );
    moves(
        &PYTHON,
        &with("open(a) as f, open(b, 'w') as g"),
        &with("(open(a) as f, open(b, 'a') as g)"),
        2,
    );
    moves(
        &PYTHON,
        &with("open(a) as f, open(b, 'w') as g"),
        &with("open(a) as f"),
        2,
    );
}

#[test]
fn a_module_name_keeps_its_text() {
    let shape = |src: &str| {
        let tree = parse(&PYTHON, src).expect("parse");
        pin_shape(&PYTHON, src, &tree, (0, src.len()), &[], &|_| None)
    };
    let settings = |a: &str, b: &str| format!("{a} = True\n{b} = False\nif {b}:\n    go({a})\n");
    assert_ne!(
        shape(&settings("SECURE", "DEBUG")),
        shape(&settings("DEBUG", "SECURE"))
    );
    // A comprehension is a function of its own, so nothing outside it reads its names.
    let listed = |a: &str| format!("ALL = [{a}.id for {a} in rows]\n");
    assert_eq!(shape(&listed("x")), shape(&listed("y")));
    let object = |name: &str, first: u32| {
        let src = format!("{name} = {{\n    'min': {first},\n    'max': 9,\n}}\n");
        let tree = parse(&PYTHON, &src).expect("parse");
        let at = src.find("'max'").expect("max");
        pin_shape(&PYTHON, &src, &tree, (at, at + 8), &[], &|_| None)
    };
    assert_eq!(object("ADMIN", 1), object("GUEST", 1));
    assert_ne!(object("ADMIN", 1), object("ADMIN", 2));
}
