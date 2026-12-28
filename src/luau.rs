//! Luau in a `.lua` file. Editors colour `.lua` and not `.luau`, so a project may keep its typed
//! scripts under the first, where the Lua grammar reads a type as a syntax error.

use full_moon::LuaVersion;
use std::cell::Cell;

thread_local! {
    static PARSING: Cell<bool> = const { Cell::new(false) };
}

/// Whether this thread runs the Luau parser, whose panic is an answer and no crash of the run.
pub fn parsing() -> bool {
    PARSING.get()
}

/// Whether `text` parses as `version`. The parser panics on some broken files, so a panic of its
/// own reads as a file that does not parse.
fn parses(text: &str, version: LuaVersion) -> bool {
    PARSING.set(true);
    let read =
        std::panic::catch_unwind(|| full_moon::parse_fallible(text, version).errors().is_empty());
    PARSING.set(false);
    read.unwrap_or(false)
}

/// Whether `text`, the text of a `.lua` file, is Luau: the Lua grammar does not parse it, no parse
/// as plain Lua explains that, and it parses as Luau. A file broken in both stays Lua, whose error
/// names the line.
pub fn holds(text: &str) -> bool {
    // § k6rfj5k37.n@qgdwz
    static LUAU: crate::par::Shared<bool> = std::sync::OnceLock::new();
    let derive = || {
        let path = std::path::Path::new("");
        crate::cache::memo(path, text, &"a .lua file holds Luau", || {
            crate::span_lang::lua_errs(text)
                && !parses(text, LuaVersion::lua51())
                && parses(text, LuaVersion::luau())
        })
    };
    crate::par::shared(&LUAU, blake3::hash(text.as_bytes()), derive)
}

#[cfg(test)]
mod tests {
    use super::holds;

    #[test]
    fn luau_is_what_lua_does_not_parse_and_luau_does() {
        for luau in [
            "local x: string = \"a\"\n",
            "type T = { a: string }\n",
            "local n = 0\nn += 1\n",
            "for i = 1, 2 do\n  if i == 1 then continue end\nend\n",
            "local s = `a {1} b`\n",
            "return function(c: C, input: typeof(Input)) end\n",
        ] {
            assert!(holds(luau), "{luau}");
        }
        for lua in [
            "",
            "local x = \"a\"\nreturn x\n",
            "local a <const> = 1\nreturn a // 2\n",
            "goto done\n::done::\n",
            // Broken in both.
            "local x: string =\n",
            "local x = (\n",
            "function f(\n",
            // The parser panics on this one.
            "type T = { a: tréing }\n",
        ] {
            assert!(!holds(lua), "{lua}");
        }
    }
}
