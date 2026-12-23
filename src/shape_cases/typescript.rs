use super::*;

#[test]
fn type_change_is_technical() {
    let a = "function f(x: number) { save(x); }\n";
    let b = "function f(x: string) { save(x); }\n";
    let pa = pair(&TYPESCRIPT, a, 1);
    let pb = pair(&TYPESCRIPT, b, 1);
    assert_ne!(pa.complete, pb.complete);
    assert_eq!(pa.shape, pb.shape);
}

#[test]
fn arg_plus_one_moves() {
    let a = "function f(x: number) { save(x); }\n";
    let b = "function f(x: number) { save(x + 1); }\n";
    assert_ne!(pair(&TYPESCRIPT, a, 1).shape, pair(&TYPESCRIPT, b, 1).shape);
}

#[test]
fn callee_rename_moves() {
    let a = "function f(x: number) { save(x); }\n";
    let b = "function f(x: number) { log(x); }\n";
    assert_ne!(pair(&TYPESCRIPT, a, 1).shape, pair(&TYPESCRIPT, b, 1).shape);
}

#[test]
fn local_rename_stays() {
    let a = "function f(x: number) { save(x); }\n";
    let b = "function f(y: number) { save(y); }\n";
    assert_eq!(pair(&TYPESCRIPT, a, 1).shape, pair(&TYPESCRIPT, b, 1).shape);
}

#[test]
fn as_cast_is_technical() {
    let a = "function f(x: unknown) { save(x); }\n";
    let b = "function f(x: unknown) { save(x as string); }\n";
    let pa = pair(&TYPESCRIPT, a, 1);
    let pb = pair(&TYPESCRIPT, b, 1);
    assert_ne!(pa.complete, pb.complete);
    assert_eq!(pa.shape, pb.shape);
}

#[test]
fn call_order_moves() {
    let a = "function f() { debit(); credit(); }\n";
    let b = "function f() { credit(); debit(); }\n";
    assert_ne!(pair(&TYPESCRIPT, a, 1).shape, pair(&TYPESCRIPT, b, 1).shape);
}

#[test]
fn swapped_arguments_move() {
    let a = "function f(payer: A, payee: B) { moveFunds(payer, payee); }\n";
    let b = "function f(payer: A, payee: B) { moveFunds(payee, payer); }\n";
    assert_ne!(pair(&TYPESCRIPT, a, 1).shape, pair(&TYPESCRIPT, b, 1).shape);
}

#[test]
fn cast_operand_moves() {
    let a = "function f(x: unknown, y: unknown) { save(x as string); }\n";
    let b = "function f(x: unknown, y: unknown) { save(y as string); }\n";
    assert_ne!(pair(&TYPESCRIPT, a, 1).shape, pair(&TYPESCRIPT, b, 1).shape);
}

#[test]
fn enum_member_moves() {
    let a = "function f() { grant(Role.Admin); }\n";
    let b = "function f() { grant(Role.Guest); }\n";
    assert_ne!(pair(&TYPESCRIPT, a, 1).shape, pair(&TYPESCRIPT, b, 1).shape);
}

#[test]
fn optional_parameter_rename_stays() {
    let a = "function f(x?: number) { const k = (n: number) => n; save(k(x)); }\n";
    let b = "function f(y?: number) { const m = (p: number) => p; save(m(y)); }\n";
    assert_eq!(pair(&TYPESCRIPT, a, 1).shape, pair(&TYPESCRIPT, b, 1).shape);
}

fn body(src: &str) -> String {
    pair(&TYPESCRIPT, src, src.lines().count() - 1).shape
}

#[test]
fn body_marker_reads_the_parameter_default() {
    let a = "function f(days: number = 14) {\n  renew(days);\n}\n";
    let b = "function f(days: number = 30) {\n  renew(days);\n}\n";
    assert_ne!(body(a), body(b));
}

#[test]
fn body_marker_reads_a_method_decorator() {
    let a = "class A {\n  @memo(10)\n  m(days) {\n    renew(days);\n  }\n}\n";
    let b = "class A {\n  @memo(20)\n  m(days) {\n    renew(days);\n  }\n}\n";
    let at = |s: &str| pair(&TYPESCRIPT, s, 4).shape;
    assert_ne!(at(a), at(b));
}

#[test]
fn body_marker_keeps_types_erased() {
    let a = "function f(days: number): boolean {\n  renew(days);\n}\n";
    let b = "function g(days: string): void {\n  renew(days);\n}\n";
    assert_eq!(body(a), body(b));
}

#[test]
fn a_non_null_assertion_and_as_const_stay() {
    stays(
        &TYPESCRIPT,
        "function f(s) {\n  g(s!);\n}\n",
        "function f(s) {\n  g(s);\n}\n",
        1,
    );
    stays(
        &TYPESCRIPT,
        "function f() {\n  g([1] as const);\n}\n",
        "function f() {\n  g([1]);\n}\n",
        1,
    );
}

#[test]
fn an_enum_is_a_span() {
    moves(
        &TYPESCRIPT,
        "enum E {\n  // pin\n  A = 1,\n}\n",
        "enum E {\n  // pin\n  A = 2,\n}\n",
        2,
    );
}

#[test]
fn an_arrow_parameter_in_parentheses_stays() {
    stays(
        &TYPESCRIPT,
        "function f() {\n  g(a => a);\n}\n",
        "function f() {\n  g((a: number) => a);\n}\n",
        1,
    );
    moves(
        &TYPESCRIPT,
        "function f() {\n  g(a => a);\n}\n",
        "function f() {\n  g((a = 1) => a);\n}\n",
        1,
    );
}

#[test]
fn module_extensions_read_their_grammar() {
    for ext in ["mts", "cts"] {
        assert_eq!(lang_for_extension(ext).map(|l| l.id), Some("typescript"));
    }
    for ext in ["mjs", "cjs"] {
        assert_eq!(lang_for_extension(ext).map(|l| l.id), Some("javascript"));
    }
}

#[test]
fn a_default_parameter_value_is_read_by_name() {
    let f =
        |value: &str| format!("function f(limit = {value}) {{\n  // pin\n  return limit;\n}}\n");
    moves(&TYPESCRIPT, &f("LIMIT"), &f("OTHER"), 2);
    moves(&TSX, &f("LIMIT"), &f("OTHER"), 2);
    let g = |p: &str| format!("function f({p} = LIMIT) {{\n  // pin\n  return {p};\n}}\n");
    stays(&TYPESCRIPT, &g("limit"), &g("max"), 2);
}

#[test]
fn the_call_that_receives_a_closure_reaches_its_span() {
    let call = |head: &str| {
        format!("export function cb(xs: number[]): number[] {{\n  return {head}(\n    (x: number) => {{\n    // pin\n    return x > 3;\n  }});\n}}\n")
    };
    moves(&TYPESCRIPT, &call("xs.filter"), &call("xs.some"), 4);
    stays(
        &TYPESCRIPT,
        &call("xs.filter<number>"),
        &call("xs.filter"),
        4,
    );
    let effect = |deps: &str| {
        format!("function f(a: number, b: number): void {{\n  useEffect(() => {{\n    // pin\n    log(a);\n  }}, {deps});\n}}\n")
    };
    moves(&TYPESCRIPT, &effect("[a, b]"), &effect("[a]"), 3);
    moves(&TSX, &effect("[a, b]"), &effect("[a]"), 3);
    let jsx = |attr: &str| {
        format!("function f() {{\n  return <b {attr}={{() => {{\n    // pin\n    go();\n  }}}} />;\n}}\n")
    };
    moves(&TSX, &jsx("onClick"), &jsx("onDoubleClick"), 3);
}

#[test]
fn a_closure_in_an_object_or_array_argument_reads_the_call() {
    let bag = |enabled: &str| {
        format!("export function gc(flag: boolean): number {{\n  let n = 0;\n  run({{\n    enabled: {enabled},\n    fn: () => {{\n      // pin\n      n += 7;\n    }},\n  }});\n  return n;\n}}\n")
    };
    moves(&TYPESCRIPT, &bag("flag"), &bag("false"), 6);
    moves(&TSX, &bag("flag"), &bag("false"), 6);
    let method = |enabled: &str| {
        format!("function f(flag: boolean): void {{\n  run({{\n    enabled: {enabled},\n    fn() {{\n      // pin\n      go();\n    }},\n  }});\n}}\n")
    };
    moves(&TYPESCRIPT, &method("flag"), &method("!flag"), 5);
    let array = |head: &str| {
        format!("function f(): void {{\n  {head}([() => {{\n    // pin\n    go();\n  }}]);\n}}\n")
    };
    moves(&TYPESCRIPT, &array("all"), &array("race"), 3);
    let other = |sibling: &str| {
        format!("function f(): void {{\n  run({{\n    fn: () => {{\n      // pin\n      go();\n    }},\n    other: () => {{\n      {sibling}\n    }},\n  }});\n}}\n")
    };
    moves(&TYPESCRIPT, &other("one();"), &other("two();"), 4);
}

#[test]
fn a_try_handler_or_finally_reads_the_try_before_it() {
    let caught = |cond: &str| {
        format!("function f(s: string): number {{\n  try {{\n    if ({cond}) {{\n      throw new Error('bad');\n    }}\n    log(s);\n  }} catch (e) {{\n    // pin\n    return 0;\n  }}\n  return 1;\n}}\n")
    };
    moves(&TYPESCRIPT, &caught("s"), &caught("!s"), 8);
    moves(
        &TYPESCRIPT,
        &caught("s"),
        &caught("s").replace("log(s)", "log(s, 1)"),
        8,
    );
    let finished = |cond: &str| {
        format!("function f(s: string): number {{\n  try {{\n    go(s);\n  }} catch (e) {{\n    if ({cond}) {{\n      return 1;\n    }}\n  }} finally {{\n    // pin\n    done();\n  }}\n  return 0;\n}}\n")
    };
    moves(&TYPESCRIPT, &finished("s"), &finished("!s"), 9);
    let exits = |cond: &str| {
        format!("function f(s: string): number {{\n  try {{\n    if ({cond}) {{\n      process.exit(1);\n    }}\n  }} catch (e) {{\n    throw e;\n  }} finally {{\n    // pin\n    done();\n  }}\n  return 0;\n}}\n")
    };
    moves(&TYPESCRIPT, &exits("s"), &exits("!s"), 10);
    let thrown = |class: &str| {
        format!("class Refusal extends Error {{}}\nfunction f(x: number): void {{\n  try {{\n    if (x < 0) throw new {class}('negative');\n    charge(x);\n  }} catch (e) {{\n    if (!(e instanceof Refusal)) throw e;\n    // pin\n    refund(x);\n  }}\n}}\n")
    };
    moves(&TYPESCRIPT, &thrown("Refusal"), &thrown("Error"), 8);
    let returned = |value: &str| {
        format!("function f(x: string): number {{\n  try {{\n    if (x) {{\n      return {value};\n    }}\n  }} catch (e) {{\n    // pin\n    return 0;\n  }}\n  return 1;\n}}\n")
    };
    moves(&TYPESCRIPT, &returned("x"), &returned("JSON.parse(x)"), 7);
    let exited = |head: &str, call: &str| {
        format!("{head}\nfunction f(s: string): void {{\n  try {{\n    if (s) {{\n      {call};\n    }}\n  }} finally {{\n    // pin\n    done();\n  }}\n}}\n")
    };
    for (head, call) in [
        ("const { exit } = process;", "exit(0)"),
        ("const { exit: leave } = process;", "leave(0)"),
        ("const p = process;", "p.exit(0)"),
        ("const quit = process.exit;", "quit(0)"),
        ("import { exit as bye } from 'node:process';", "bye(0)"),
        ("import * as proc from 'process';", "proc.abort()"),
        ("const p = require('process');", "p.exit(1)"),
    ] {
        let src = exited(head, call);
        moves(&TYPESCRIPT, &src, &src.replace("(s)", "(!s)"), 8);
    }
    let src = exited("const { exit } = other;", "exit(0)");
    moves(&TYPESCRIPT, &src, &src.replace("(s)", "(!s)"), 8);
}

#[test]
fn a_local_bound_above_the_span_is_numbered_over_the_prefix() {
    let body = |a: &str, b: &str, read: &str| {
        format!("function f(p: number, q: number): number {{\n  const {a} = p * 2;\n  let {b} = q * 3;\n  if (p > 3) {{\n    // pin\n    return go({read});\n  }}\n  return 0;\n}}\n")
    };
    moves(
        &TYPESCRIPT,
        &body("lim", "cap", "lim"),
        &body("lim", "cap", "cap"),
        5,
    );
    stays(
        &TYPESCRIPT,
        &body("lim", "cap", "lim, cap"),
        &body("limit", "ceiling", "limit, ceiling"),
        5,
    );
    moves(
        &TYPESCRIPT,
        &body("lim", "cap", "lim, cap"),
        &body("cap", "lim", "lim, cap"),
        5,
    );
    moves(
        &TYPESCRIPT,
        &body("lim", "cap", "lim, cap"),
        &body("lim", "cap", "cap, lim"),
        5,
    );
}

#[test]
fn every_statement_before_the_span_in_its_loop_reaches_it() {
    let looped = |guard: &str| {
        format!("export function pay(items: {{ amount: number }}[]): number {{\n  let n = 0;\n  for (const it of items) {{\n    {guard}\n    if (it.amount > 500) {{\n      // pin\n      n += 1;\n    }}\n  }}\n  return n;\n}}\n")
    };
    let after = |tail: &str| {
        format!("export function pay(items: {{ amount: number }}[]): number {{\n  let n = 0;\n  for (const it of items) {{\n    if (it.amount > 500) {{\n      // pin\n      n += 1;\n    }}\n    {tail}\n  }}\n  return n;\n}}\n")
    };
    moves(&TYPESCRIPT, &after("n *= 2;"), &after("n *= 3;"), 5);
    let guarded = |a: &str, b: &str| moves(&TYPESCRIPT, &looped(a), &looped(b), 6);
    guarded(
        "if (it.amount > 10000) { continue; }",
        "if (it.amount > 600) { continue; }",
    );
    guarded("if (it.amount > 1) throw e;", "if (it.amount > 2) throw e;");
    guarded(
        "if (it.amount > 1) return 0;",
        "if (it.amount > 1) { log(); }",
    );
    guarded(
        "if (it.amount > 1) process.exit(1);",
        "if (it.amount > 2) process.exit(1);",
    );
    guarded(
        "switch (it.amount) { case 1: log(); break; }",
        "switch (it.amount) { case 2: log(); break; }",
    );
    guarded(
        "const g = () => { return 1; };",
        "const g = () => { return 2; };",
    );
    guarded(
        "while (it.amount > 1) { break; }",
        "while (it.amount > 2) { break; }",
    );
}

#[test]
fn a_tagged_template_with_type_arguments_parses_and_its_types_are_technical() {
    let bare =
        "function f(sql: Q) {\n  // pin\n  return sql`select id from users where id = ${1}`;\n}\n";
    let typed = "function f(sql: Q) {\n  // pin\n  return sql<Array<Usér>>`select id from users where id = ${1}`;\n}\n";
    let other = "function f(sql: Q) {\n  // pin\n  return sql<Row>`select id from users where id = ${1}`;\n}\n";
    let moved = "function f(sql: Q) {\n  // pin\n  return sql<Row>`select id from users where id = ${2}`;\n}\n";
    assert!(!parse(&TYPESCRIPT, typed).unwrap().root_node().has_error());
    let (a, b) = (pair(&TYPESCRIPT, typed, 2), pair(&TYPESCRIPT, other, 2));
    assert_ne!(a.complete, b.complete);
    assert_eq!(a.shape, b.shape);
    assert_eq!(a.shape, pair(&TYPESCRIPT, bare, 2).shape);
    assert_ne!(b.shape, pair(&TYPESCRIPT, moved, 2).shape);
}

#[test]
fn a_tagged_template_with_an_object_type_argument_parses() {
    let f = |args: &str, id: &str| {
        format!("function f(sql: Q) {{\n  // pin\n  return sql<{args}>`select a, b from t where id = ${{{id}}}`;\n}}\n")
    };
    for args in [
        "{ a: number; b: string }",
        "{ a: number, b: { c: string; d?: Array<number> } }",
        "{ a: (x: number) => string; b: 'x' | \"y\" }",
        "Array<{ a: number; b: string }>",
    ] {
        for lang in [&TYPESCRIPT, &TSX] {
            let src = f(args, "1");
            assert!(!parse(lang, &src).unwrap().root_node().has_error(), "{src}");
            stays(lang, &src, &f("Row", "1"), 2);
            moves(lang, &src, &f(args, "2"), 2);
        }
    }
    let cmp = "function f(a: number, b: { c: number }) {\n  // pin\n  if (a < b.c) { g(); }\n  return h(a > b.c ? `x` : `y`);\n}\n";
    assert!(!parse(&TYPESCRIPT, cmp).unwrap().root_node().has_error());
    moves(
        &TYPESCRIPT,
        cmp,
        &cmp.replace("if (a < b.c) { g(); }", "if (a < b.c) { k(); }"),
        2,
    );
}

/// A known false reading, a stated limit: a comparison whose `<` follows a name at once and
/// whose `>` frames text a type argument may hold before a template reads as a tagged template
/// with type arguments, whose blanked bytes the shape erases.
#[test]
fn a_comparison_framing_a_template_reads_as_type_arguments() {
    let src = "function f() {\n  // pin\n  return a<b ? {x} : y > `t`;\n}\n";
    assert!(!parse(&TYPESCRIPT, src).unwrap().root_node().has_error());
    stays(
        &TYPESCRIPT,
        src,
        &src.replace("b ? {x} : y", "c ? {z} : w"),
        2,
    );
    moves(&TYPESCRIPT, src, &src.replace("`t`", "`u`"), 2);
}

#[test]
fn a_comparison_before_a_parenthesis_keeps_its_operators() {
    let src = "function f(a: number, b: number) {\n  // pin\n  return a < b && b > (a + 1);\n}\n";
    assert!(!parse(&TYPESCRIPT, src).unwrap().root_node().has_error());
    let swapped =
        "function f(a: number, b: number) {\n  // pin\n  return a > b && b < (a + 1);\n}\n";
    assert_ne!(
        pair(&TYPESCRIPT, src, 2).shape,
        pair(&TYPESCRIPT, swapped, 2).shape
    );
}

#[test]
fn a_labelled_tuple_type_parses_in_every_position() {
    let forms = [
        "function f(p: [a: string, b?: number, ...rest: boolean[]]): [x: number, y?: string] {\n  // pin\n  return g(p);\n}\n",
        "function f<T extends [a: string, ...b: number[]]>(t: T): Promise<[ok: boolean]> {\n  // pin\n  return g(t);\n}\n",
        "function f() {\n  // pin\n  const m = new Map<string, [k: string, v?: number]>();\n  const [s] = useState<[a: number, b?: string]>([1]);\n  return g<[first: string, ...more: number[]]>(m, s) as [r: number];\n}\n",
        "const f = <T,>(x: [a: T, ...b: T[]]): [c: T] => {\n  // pin\n  return g(x) satisfies [d: T];\n};\n",
        "class C {\n  p: [a: string] = [\"x\"];\n  m(...args: [a: string, b?: number]): void {\n    // pin\n    g(args);\n  }\n}\n",
        "function f(sql: Q) {\n  // pin\n  return sql<[id: number, name?: string]>`select id, name from t`;\n}\n",
    ];
    for lang in [&TYPESCRIPT, &TSX] {
        for src in forms {
            let tree = parse(lang, src).unwrap();
            assert!(!tree.root_node().has_error(), "{}: {src}", lang.id);
            let marker = src.lines().position(|l| l.contains("// pin")).unwrap() + 1;
            assert!(
                mint_span_digests(lang, src, marker, &[]).is_some(),
                "{}: {src}",
                lang.id
            );
        }
    }
}

/// A tuple label or a parameter of a function type names a part of a type and binds nothing: a
/// body name it spells is free.
#[test]
fn a_name_inside_a_type_binds_no_name_of_the_body() {
    let h = |name: &str| {
        format!("function f(cb: (x: number, {name}: string) => void) {{\n  // pin\n  return {name}(cb);\n}}\n")
    };
    for lang in [&TYPESCRIPT, &TSX] {
        moves(lang, &h("rest"), &h("other"), 2);
    }
    let f = |name: &str| {
        format!("function f(p: [a: number, b?: number, ...{name}: number[]]) {{\n  // pin\n  return {name}(p);\n}}\n")
    };
    for lang in [&TYPESCRIPT, &TSX] {
        moves(lang, &f("rest"), &f("other"), 2);
    }
    let g = |name: &str| {
        format!("function f(p: [{name}: number, b?: number]): [{name}?: number] {{\n  // pin\n  return {name}(p);\n}}\n")
    };
    for lang in [&TYPESCRIPT, &TSX] {
        moves(lang, &g("rest"), &g("other"), 2);
    }
}

#[test]
fn a_labelled_tuple_type_parses_and_its_labels_are_technical() {
    let labelled = |label: &str, value: &str| {
        format!("type F = (...args: [{label}: number, name?: string]) => void;\nfunction f(r: [{label}: number, name?: string], ...rest: [first: string, ...more: number[]]) {{\n  // pin\n  const y = r as readonly [{label}: number, name?: string];\n  return y[0] + {value};\n}}\n")
    };
    let src = labelled("id", "1");
    assert!(!parse(&TYPESCRIPT, &src).unwrap().root_node().has_error());
    assert_eq!(
        pair(&TYPESCRIPT, &src, 3).shape,
        pair(&TYPESCRIPT, &labelled("key", "1"), 3).shape
    );
    assert_ne!(
        pair(&TYPESCRIPT, &src, 3).shape,
        pair(&TYPESCRIPT, &labelled("id", "2"), 3).shape
    );
}

fn shape_of(src: &str) -> String {
    let tree = parse(&TYPESCRIPT, src).expect("parse");
    pin_shape(&TYPESCRIPT, src, &tree, (0, src.len()), &[], &|_| None)
}

/// The grammar reads the name of a class as a type, and the class is a value.
#[test]
fn a_class_name_is_no_type() {
    let errors = |a: &str, b: &str| {
        format!("export class {a} extends HttpError {{ status = 404 }}\nexport abstract class {b} extends HttpError {{ status = 403 }}\n")
    };
    assert_ne!(
        shape_of(&errors("NotFound", "Forbidden")),
        shape_of(&errors("Forbidden", "NotFound"))
    );
    let interface = |name: &str| format!("interface {name} {{ a: string }}\n");
    assert_eq!(shape_of(&interface("A")), shape_of(&interface("B")));
}

#[test]
fn a_parameter_property_keeps_its_name() {
    let class = |a: &str, b: &str| {
        format!("class Reports {{\n  constructor(private {a}: AdminGuard, readonly {b}: GuestGuard) {{}}\n}}\n")
    };
    assert_ne!(
        shape_of(&class("admin", "guest")),
        shape_of(&class("guest", "admin"))
    );
    let plain =
        |a: &str| format!("class Reports {{\n  constructor({a}: AdminGuard) {{ go({a}); }}\n}}\n");
    assert_eq!(shape_of(&plain("admin")), shape_of(&plain("guest")));
}

#[test]
fn a_namespace_constant_keeps_its_name() {
    let space = |a: &str, b: &str| {
        format!("export namespace N {{\n  export const {a} = 1;\n  export const {b} = 2;\n}}\n")
    };
    assert_ne!(shape_of(&space("A", "B")), shape_of(&space("B", "A")));
}

/// A `!` does nothing at run time, and the parentheses under it still end an optional chain.
#[test]
fn parentheses_under_a_non_null_assertion_end_an_optional_chain() {
    let f = |b: &str| format!("function f(u) {{\n  return {b};\n}}\n");
    for (one, two) in [
        ("(u?.profile)!.name", "u?.profile!.name"),
        ("(u?.profile)!.name", "u?.profile.name"),
        ("(u?.run)!(1)", "u?.run!(1)"),
        ("(u?.items)!!.length", "u?.items.length"),
    ] {
        moves(&TYPESCRIPT, &f(one), &f(two), 1);
    }
    stays(
        &TYPESCRIPT,
        &f("(u?.profile)!.name"),
        &f("(u?.profile).name"),
        1,
    );
    stays(&TYPESCRIPT, &f("go((u)!)"), &f("go(u!)"), 1);
}
