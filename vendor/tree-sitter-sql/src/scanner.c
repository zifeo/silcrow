#include "tree_sitter/alloc.h"
#include "tree_sitter/parser.h"

#include <string.h>
#include <wctype.h>

/* Block comments, which nest in some dialects, and dollar-quoted strings, whose close repeats the
 * tag of their open. The state is the tag of the routine body around the position, if any. */

enum TokenType {
    BLOCK_COMMENT,
    HINT,
    DOLLAR_STRING,
    DOLLAR_START,
    DOLLAR_END,
    ERROR_SENTINEL,
};

#define TAG_MAX 64
#define DEPTH_MAX 128

typedef struct {
    int32_t chars[TAG_MAX];
    unsigned length;
} Tag;

typedef struct {
    bool in_body;
    Tag tag;
} Scanner;

void *tree_sitter_sql_external_scanner_create(void) { return ts_calloc(1, sizeof(Scanner)); }

void tree_sitter_sql_external_scanner_destroy(void *payload) { ts_free(payload); }

unsigned tree_sitter_sql_external_scanner_serialize(void *payload, char *buffer) {
    Scanner *scanner = payload;
    if (!scanner->in_body) return 0;
    unsigned size = scanner->tag.length * sizeof(int32_t);
    buffer[0] = 1;
    memcpy(buffer + 1, scanner->tag.chars, size);
    return size + 1;
}

void tree_sitter_sql_external_scanner_deserialize(void *payload, const char *buffer, unsigned length) {
    Scanner *scanner = payload;
    memset(scanner, 0, sizeof(Scanner));
    if (length == 0) return;
    scanner->in_body = true;
    scanner->tag.length = (length - 1) / sizeof(int32_t);
    memcpy(scanner->tag.chars, buffer + 1, length - 1);
}

static inline void advance(TSLexer *lexer) { lexer->advance(lexer, false); }

static inline bool tag_start(int32_t c) { return c == '_' || c > 127 || iswalpha((wint_t)c); }

static inline bool word_char(int32_t c) { return tag_start(c) || (c >= '0' && c <= '9'); }

static bool same_tag(const Tag *a, const Tag *b) {
    return a->length == b->length && memcmp(a->chars, b->chars, a->length * sizeof(int32_t)) == 0;
}

/* Reads `$tag$` from its first `$`. On failure the second `$`, if any, is not consumed. */
static bool read_tag(TSLexer *lexer, Tag *tag) {
    memset(tag, 0, sizeof(Tag));
    advance(lexer);
    if (lexer->lookahead != '$' && !tag_start(lexer->lookahead)) return false;
    while (word_char(lexer->lookahead)) {
        if (tag->length == TAG_MAX) return false;
        tag->chars[tag->length++] = lexer->lookahead;
        advance(lexer);
    }
    if (lexer->lookahead != '$') return false;
    advance(lexer);
    return true;
}

/* A comment from its `/`. It nests as PostgreSQL and SQL Server read it, and ends at its first
 * close when the nesting never ends, as SQLite, MySQL and Oracle read it. */
static bool scan_block_comment(TSLexer *lexer, const bool *valid) {
    advance(lexer);
    if (lexer->lookahead != '*') return false;
    advance(lexer);
    /* MySQL runs the text of `/ *! * /`, and a planner reads `/ *+ * /`. */
    bool hint = lexer->lookahead == '!' || lexer->lookahead == '+';
    if (!valid[hint ? HINT : BLOCK_COMMENT]) return false;
    lexer->result_symbol = hint ? HINT : BLOCK_COMMENT;
    unsigned depth = 1;
    bool closed = false;
    while (!lexer->eof(lexer)) {
        int32_t c = lexer->lookahead;
        advance(lexer);
        if (c == '*' && lexer->lookahead == '/') {
            advance(lexer);
            depth--;
            if (!closed || depth == 0) lexer->mark_end(lexer);
            closed = true;
            if (depth == 0 || hint) return true;
        } else if (c == '/' && lexer->lookahead == '*') {
            advance(lexer);
            depth++;
        }
    }
    return closed;
}

/* The words that open the body of a SQL or PL/pgSQL routine. `with` is left out: Python has it,
 * and a body in another language must keep its whitespace. */
static bool opens_code(const char *word) {
    static const char *const WORDS[] = {"begin",  "declare", "select", "insert", "update",  "delete",
                                        "merge",  "values",  "create", "alter",  "drop",    "perform"};
    for (unsigned i = 0; i < sizeof(WORDS) / sizeof(WORDS[0]); i++) {
        if (strcmp(word, WORDS[i]) == 0) return true;
    }
    return false;
}

/* Reads from after the opening tag through the closing one. `code` says whether the text between
 * is SQL whose quotes, comments and brackets all close in it, so that the parser reads it whole. */
static bool read_dollar(TSLexer *lexer, const Tag *tag, bool *code) {
    enum { NORMAL, QUOTE, ESCAPED_QUOTE, NAME, TICK, LINE, BLOCK, NESTED } in = NORMAL;
    char open[DEPTH_MAX], word[16];
    unsigned depth = 0, letters = 0, comments = 0;
    bool first_read = false, after_word = false;
    int32_t previous = 0;
    Tag nested = {0};
    *code = true;
    while (!lexer->eof(lexer)) {
        int32_t c = lexer->lookahead;
        if (c == '$' && (in != NORMAL || !after_word)) {
            Tag found;
            /* A failed tag may stop on a `$` that opens the next one. */
            if (!read_tag(lexer, &found)) {
                previous = '$';
                after_word = false;
                continue;
            }
            if (same_tag(&found, tag)) {
                if ((in != NORMAL && in != LINE) || depth > 0 || !first_read) *code = false;
                /* The close would read as part of the comment. */
                if (in == LINE) *code = false;
                return true;
            }
            if (in == NORMAL) {
                in = NESTED;
                nested = found;
                if (!first_read) *code = false;
            } else if (in == NESTED && same_tag(&found, &nested)) {
                in = NORMAL;
            }
            previous = '$';
            after_word = false;
            continue;
        }
        advance(lexer);
        switch (in) {
            case NORMAL:
                if (!first_read) {
                    if (letters < sizeof(word) - 1 && c < 128 && iswalpha((wint_t)c)) {
                        word[letters++] = (char)towlower((wint_t)c);
                    } else if (letters > 0 || !(iswspace((wint_t)c) || c == '-' || c == '/')) {
                        word[letters] = 0;
                        first_read = true;
                        if (word_char(c) || !opens_code(word)) *code = false;
                    }
                }
                if (c == '\'') {
                    in = (previous == 'e' || previous == 'E') && !after_word ? ESCAPED_QUOTE : QUOTE;
                } else if (c == '"') {
                    in = NAME;
                } else if (c == '`') {
                    in = TICK;
                } else if (c == '-' && lexer->lookahead == '-') {
                    in = LINE;
                } else if (c == '/' && lexer->lookahead == '*') {
                    advance(lexer);
                    in = BLOCK;
                    comments = 1;
                } else if (c == '(' || c == '[' || c == '{') {
                    if (depth == DEPTH_MAX) {
                        *code = false;
                    } else {
                        open[depth++] = c == '(' ? ')' : c == '[' ? ']' : '}';
                    }
                } else if (c == ')' || c == ']' || c == '}') {
                    if (depth == 0 || open[depth - 1] != c) {
                        *code = false;
                    } else {
                        depth--;
                    }
                } else if (c == ';' && depth > 0) {
                    *code = false;
                }
                break;
            case QUOTE:
                if (c == '\'') in = NORMAL;
                break;
            case ESCAPED_QUOTE:
                if (c == '\\' && !lexer->eof(lexer)) {
                    advance(lexer);
                } else if (c == '\'') {
                    in = NORMAL;
                }
                break;
            case NAME:
                if (c == '"') in = NORMAL;
                break;
            case TICK:
                if (c == '`') in = NORMAL;
                break;
            case LINE:
                if (c == '\n' || c == '\r') in = NORMAL;
                break;
            case BLOCK:
                if (c == '*' && lexer->lookahead == '/') {
                    advance(lexer);
                    if (--comments == 0) in = NORMAL;
                } else if (c == '/' && lexer->lookahead == '*') {
                    advance(lexer);
                    comments++;
                }
                break;
            case NESTED:
                break;
        }
        /* `E` opens an escaped string only as a word of its own. */
        after_word = in == NORMAL && word_char(c) && (word_char(previous) || !(c == 'e' || c == 'E'));
        previous = c;
    }
    return false;
}

static bool scan_dollar(Scanner *scanner, TSLexer *lexer, const bool *valid) {
    Tag tag;
    if (!read_tag(lexer, &tag)) return false;
    lexer->mark_end(lexer);
    if (scanner->in_body && same_tag(&tag, &scanner->tag)) {
        if (!valid[DOLLAR_END]) return false;
        scanner->in_body = false;
        lexer->result_symbol = DOLLAR_END;
        return true;
    }
    if (!valid[DOLLAR_STRING]) return false;
    bool code;
    if (!read_dollar(lexer, &tag, &code)) return false;
    if (code && !scanner->in_body && valid[DOLLAR_START]) {
        scanner->in_body = true;
        scanner->tag = tag;
        lexer->result_symbol = DOLLAR_START;
        return true;
    }
    lexer->mark_end(lexer);
    lexer->result_symbol = DOLLAR_STRING;
    return true;
}

bool tree_sitter_sql_external_scanner_scan(void *payload, TSLexer *lexer, const bool *valid) {
    if (valid[ERROR_SENTINEL]) return false;
    while (iswspace((wint_t)lexer->lookahead) || lexer->lookahead == 0xFEFF || lexer->lookahead == 0xA0) {
        lexer->advance(lexer, true);
    }
    if (lexer->lookahead == '/') return scan_block_comment(lexer, valid);
    if (lexer->lookahead == '$') return scan_dollar(payload, lexer, valid);
    return false;
}
