use super::*;

#[test]
fn arg_change_moves() {
    let a = "f() {\n  save \"$1\" a\n}\n";
    let b = "f() {\n  save \"$1\" b\n}\n";
    assert_ne!(pair(&BASH, a, 1).shape, pair(&BASH, b, 1).shape);
}

#[test]
fn callee_rename_moves() {
    let a = "f() {\n  save \"$1\"\n}\n";
    let b = "f() {\n  log \"$1\"\n}\n";
    assert_ne!(pair(&BASH, a, 1).shape, pair(&BASH, b, 1).shape);
}

#[test]
fn variable_rename_moves() {
    let a = "f() {\n  local x=1\n  save \"$x\"\n}\n";
    let b = "f() {\n  local y=1\n  save \"$y\"\n}\n";
    assert_ne!(pair(&BASH, a, 1).shape, pair(&BASH, b, 1).shape);
}

#[test]
fn call_order_moves() {
    let a = "f() {\n  debit\n  credit\n}\n";
    let b = "f() {\n  credit\n  debit\n}\n";
    assert_ne!(pair(&BASH, a, 1).shape, pair(&BASH, b, 1).shape);
}

#[test]
fn quoting_is_not_formatting() {
    let a = "f() {\n  rm \"$1\"\n}\n";
    let b = "f() {\n  rm $1\n}\n";
    assert_ne!(pair(&BASH, a, 1).shape, pair(&BASH, b, 1).shape);
}

#[test]
fn parse_error_has_no_digest() {
    assert!(mint_span_digests(&BASH, "f() {\n  if then\n}\n", 1, &[]).is_none());
}

#[test]
fn whitespace_in_a_string_or_heredoc_moves() {
    moves(
        &BASH,
        "f() {\n  echo \"a  b\"\n}\n",
        "f() {\n  echo \"a b\"\n}\n",
        1,
    );
    moves(
        &BASH,
        "f() {\n  cat <<EOF\n  hi  $x\nEOF\n}\n",
        "f() {\n  cat <<EOF\nhi  $x\nEOF\n}\n",
        1,
    );
}

#[test]
fn a_line_continuation_stays() {
    stays(
        &BASH,
        "f() {\n  curl -X POST u\n}\n",
        "f() {\n  curl -X POST \\\n    u\n}\n",
        1,
    );
}
