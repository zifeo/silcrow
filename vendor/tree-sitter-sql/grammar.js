/**
 * The structure every SQL dialect shares, and no dialect's grammar: statements up to their `;`,
 * parenthesised lists and their members, strings, comments and routine bodies. Any other text is
 * a token, so a construct one vendor adds parses.
 */

// Letters both ways, since `word` extraction reads a keyword as one of the words.
const keyword = (...words) =>
  new RegExp(
    words
      .map((word) => [...word].map((c) => `[${c}${c.toUpperCase()}]`).join(""))
      .join("|"),
  );

module.exports = grammar({
  name: "sql",

  word: ($) => $.word,

  externals: ($) => [
    $.block_comment,
    $.hint,
    $.dollar_string,
    $.dollar_start,
    $.dollar_end,
    $._error_sentinel,
  ],

  extras: ($) => [/[\s\uFEFF\u00A0]/, $.line_comment, $.block_comment],

  rules: {
    source_file: ($) => repeat(choice($.statement, ";")),

    statement: ($) =>
      prec.right(
        seq(
          choice(repeat1(choice($._item, ",")), $._create),
          optional(";"),
        ),
      ),

    // § one rr512n5e2.v@7rajv
    // Only a statement that creates a routine or a trigger holds a `;` of its own, between
    // `BEGIN` and `END`: elsewhere `BEGIN` opens a transaction and both are plain words.
    _create: ($) =>
      prec.right(
        seq(
          $.create,
          repeat(choice($._item, ",")),
          optional(
            seq($.routine, repeat(choice($._item, ",", $.block))),
          ),
        ),
      ),

    block: ($) => seq($.begin, repeat($._inner), $.end),

    case: ($) => prec.right(seq($.case_word, repeat($._inner), $.end, optional($.case_word))),

    _inner: ($) =>
      choice(
        $._item,
        ",",
        ";",
        $.block,
        $.case,
        alias($._end_control, $.end_control),
        alias($._begin_transaction, $.begin_transaction),
      ),

    // `IF` and the loops pair with an `END IF` that names them, so neither is counted.
    _end_control: ($) => prec(1, seq($.end, $.control)),
    _begin_transaction: ($) => prec(1, seq($.begin, $.transaction)),

    _item: ($) =>
      choice(
        $.word,
        $.number,
        $.string,
        $.quoted_name,
        $.hint,
        $.dollar_string,
        $.dollar_body,
        $.group,
        $.bracket,
        $.operator,
        $.control,
        $.transaction,
      ),

    // § one k6rfj5k37.m@qwm25
    dollar_body: ($) =>
      seq($.dollar_start, repeat(choice($._item, ",", ";")), $.dollar_end),

    group: ($) => seq("(", repeat(choice($.member, ",")), ")"),

    member: ($) => prec.right(repeat1($._item)),

    bracket: ($) =>
      choice(
        seq("[", repeat(choice($._item, ",")), "]"),
        seq("{", repeat(choice($._item, ",")), "}"),
      ),

    create: () => keyword("create"),
    routine: () =>
      keyword("trigger", "procedure", "proc", "function", "event", "package"),
    begin: () => keyword("begin"),
    end: () => keyword("end"),
    case_word: () => keyword("case"),
    control: () => keyword("if", "loop", "while", "repeat", "for"),
    transaction: () => keyword("tran", "transaction", "work", "distributed"),

    word: () => /[A-Za-z_\u00AA-\u{10FFFF}][\w$\u00AA-\u{10FFFF}]*/u,
    number: () => /\d[\w.]*/,
    string: () =>
      token(choice(/'([^']|'')*'/, /[eE]'([^'\\]|\\[\s\S]|'')*'/)),
    quoted_name: () => token(choice(/"([^"]|"")*"/, /`([^`]|``)*`/)),
    operator: () => /[^\s\w'"`(),;\[\]{}\u00A0\u00AA-\u{10FFFF}]/u,

    line_comment: () => token(seq("--", /[^\r\n]*/)),
  },
});
