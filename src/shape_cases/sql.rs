use super::*;

const SCHEMA: &str = concat!(
    "-- it's the schema\n",
    "BEGIN;\n",
    "-- pin\n",
    "CREATE TABLE users (\n",
    "  id uuid PRIMARY KEY DEFAULT gen_random_uuid(),\n",
    "  -- § one abcdefgh1\n",
    "  email text NOT NULL UNIQUE,\n",
    "  -- pin\n",
    "  tags text[] DEFAULT ARRAY['a', 'b;'],\n",
    "  created_at timestamptz(6) NOT NULL\n",
    ");\n",
    "-- pin\n",
    "CREATE POLICY own ON users USING (auth.uid() = id);\n",
    "COMMIT;\n",
);

const FUNCTION: &str = concat!(
    "-- pin\n",
    "CREATE FUNCTION guard() RETURNS trigger LANGUAGE plpgsql AS $body$\n",
    "-- it's checked here\n",
    "BEGIN\n",
    "  IF NEW.total < 0 THEN\n",
    "    RAISE EXCEPTION 'no; %', E'it\\'s';\n",
    "  END IF;\n",
    "  RETURN NEW;\n",
    "END\n",
    "$body$;\n",
    "SELECT 1;\n",
);

const TRIGGER: &str = concat!(
    "-- pin\n",
    "CREATE TRIGGER count AFTER INSERT ON a BEGIN\n",
    "  UPDATE b SET n = CASE WHEN n > 9 THEN 0 ELSE n + 1 END;\n",
    "  DELETE FROM c WHERE id = new.id;\n",
    "END;\n",
    "SELECT 1;\n",
);

fn spanned(src: &str, line: usize) -> Option<&str> {
    let tree = parse(&SQL, src).expect("parse");
    assert!(!tree.root_node().has_error(), "{src}");
    span_range(&SQL, src, &tree, line).map(|(s, e)| &src[s..e])
}

fn between<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
    let start = src.find(from).unwrap();
    &src[start..start + src[start..].find(to).unwrap() + to.len()]
}

#[test]
fn a_marker_spans_the_statement_below_or_around_it_and_a_one_marker_the_column() {
    let table = between(SCHEMA, "CREATE TABLE", "\n);");
    assert_eq!(spanned(SCHEMA, 3), Some(table));
    assert_eq!(spanned(SCHEMA, 8), Some(table));
    assert_eq!(spanned(SCHEMA, 6), Some("email text NOT NULL UNIQUE"));
    let array = SCHEMA.replace("  -- pin\n  tags", "  -- § one abcdefgh1\n  tags");
    assert_eq!(
        spanned(&array, 8),
        Some("tags text[] DEFAULT ARRAY['a', 'b;']")
    );
    assert_eq!(
        spanned(SCHEMA, 12),
        Some("CREATE POLICY own ON users USING (auth.uid() = id);")
    );
}

/// A `;` inside a routine ends no statement, whether its body is quoted with dollars, as in
/// PostgreSQL, or opened by `BEGIN`, as in SQLite, MySQL and SQL Server.
#[test]
fn a_routine_is_one_statement_through_the_end_of_its_body() {
    assert_eq!(
        spanned(FUNCTION, 1),
        Some(between(FUNCTION, "CREATE", "$body$;"))
    );
    assert_eq!(
        spanned(TRIGGER, 1),
        Some(between(TRIGGER, "CREATE", "END;\nSELECT").trim_end_matches("\nSELECT"))
    );
    for body in [
        "CREATE PROCEDURE p(a INT) BEGIN IF a > 1 THEN SET b = 1; END IF; CASE a WHEN 1 THEN SELECT 1; END CASE; WHILE b < 3 DO SET b = b + 1; END WHILE; END;",
        "CREATE PROCEDURE [dbo].[P] @a INT AS BEGIN BEGIN TRY BEGIN TRANSACTION; UPDATE t SET a = N'x'; COMMIT; END TRY BEGIN CATCH ROLLBACK; END CATCH; END;",
        "CREATE FUNCTION g() RETURNS int BEGIN ATOMIC SELECT (CASE WHEN a THEN 1 END); SELECT 2; END;",
        "CREATE FUNCTION h() RETURNS text AS $$\nimport re\n# don't; (\nreturn 1\n$$ LANGUAGE plpython3u;",
    ] {
        let src = format!("-- pin\n{body}\nSELECT 1;\n");
        assert_eq!(spanned(&src, 1), Some(body));
    }
    // Outside a routine, `BEGIN` and `END` are words and a transaction holds its statements apart.
    let plain = "BEGIN;\n-- pin\nSELECT CASE WHEN begin THEN 1 END;\nEND;\n";
    assert_eq!(
        spanned(plain, 2),
        Some("SELECT CASE WHEN begin THEN 1 END;")
    );
}

#[test]
fn a_constraint_a_type_or_a_condition_drifts_and_a_comment_or_layout_does_not() {
    for (from, to) in [
        (" UNIQUE", ""),
        ("text NOT NULL", "citext NOT NULL"),
        ("(6)", "(3)"),
        ("'b;'", "'b ;'"),
        ("CREATE TABLE users", "CREATE TABLE people"),
    ] {
        moves(&SQL, SCHEMA, &SCHEMA.replace(from, to), 3);
    }
    moves(&SQL, SCHEMA, &SCHEMA.replace("uid() =", "uid() <>"), 12);
    stays(
        &SQL,
        SCHEMA,
        &SCHEMA
            .replace("it's the schema", "the schema")
            .replace("(6) NOT NULL\n", "( 6 )   NOT NULL -- when\n")
            .replace("auth.uid()", "auth.role()"),
        3,
    );
    stays(&SQL, SCHEMA, &SCHEMA.replace("(6)", "(3)"), 6);
    stays(&SQL, SCHEMA, &SCHEMA.replace(" UNIQUE", ""), 12);
}

/// The body of a SQL routine reads as code, so its comments and layout move nothing. One in a
/// language Silcrow cannot tell reads as its bytes, since its indentation may decide.
#[test]
fn a_dollar_quoted_body_reads_as_code_only_when_it_is_sql() {
    moves(
        &SQL,
        FUNCTION,
        &FUNCTION.replace("total < 0", "total < 1"),
        1,
    );
    moves(&SQL, FUNCTION, &FUNCTION.replace("'no; %'", "'no;  %'"), 1);
    stays(
        &SQL,
        FUNCTION,
        &FUNCTION
            .replace("-- it's checked here\n", "/* and /* here */ */")
            .replace("  RETURN NEW;", "RETURN   NEW;"),
        1,
    );
    let python = "-- pin\nCREATE FUNCTION f() RETURNS int AS $$\nif a:\n  b()\nc()\n$$ LANGUAGE plpython3u;\n";
    moves(&SQL, python, &python.replace("\nc()", "\n  c()"), 1);
    moves(&SQL, TRIGGER, &TRIGGER.replace("n > 9", "n > 8"), 1);
    moves(&SQL, TRIGGER, &TRIGGER.replace("new.id", "old.id"), 1);
}

#[test]
fn a_hint_the_engine_runs_is_code() {
    let mysql = "-- pin\nCREATE TABLE a (b int) /*!50100 PARTITION BY HASH (b) */;\n";
    moves(&SQL, mysql, &mysql.replace("HASH", "KEY"), 1);
    let plain = mysql.replace("/*!50100", "/*");
    stays(&SQL, &plain, &plain.replace("HASH", "KEY"), 1);
}
