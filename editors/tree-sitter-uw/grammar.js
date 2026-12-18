// Tree-sitter grammar for UW (universal_warband), word level.
//
// The compiler's parser (`crates/uw_core/src/parse.rs`) is context sensitive: words such as
// `on`, `fn`, `after`, `all` may be ordinary names in one place and keywords in another.  This
// grammar therefore keeps every word an `identifier` token and only recognises the three
// declaration shapes Zed's outline/highlights use (`on x.y`, `fn name`, `import path`), plus
// function calls.  The keyword, type, constant and std lists are NOT written here: they come
// from `uw words --editor-json` and are generated into `editors/zed/languages/uw/highlights.scm`
// by `tools/gen_editor_assets.py`.

module.exports = grammar({
  name: 'uw',

  extras: $ => [/[ \t\r\n]+/],

  rules: {
    source_file: $ => repeat($._token),

    _token: $ =>
      choice(
        $.comment,
        $.string,
        $.number,
        $.color,
        $.function_call,
        $.function_declaration,
        $.import_statement,
        $.event_declaration,
        $.identifier,
        $.operator,
        $._punctuation,
      ),

    // `//` to the end of the line (`crates/uw_core/src/lex.rs`).
    comment: _ => token(prec(2, /\/\/[^\n]*/)),

    // A double-quoted string; `{expr}` inside the quotes is left as string text.
    string: _ =>
      token(seq('"', repeat(choice(/[^"\\\n]/, /\\./)), '"')),

    // `12`, `0.5`, `150%` (`lex.rs`); durations/rates (`6 hours`, `15 per second`) are a number
    // followed by unit identifiers.
    number: _ => token(/\d+(\.\d+)?%?/),

    // `#3FA34D`.
    color: _ => token(/#[0-9A-Fa-f]{6}/),

    // Words are never split into reserved keywords: any word may be an identifier, so
    // `let before = …` and `fn show(…, on: bool)` stay valid.  Duplicate kit entries carry a
    // `#n` suffix (`item.tutorial_spear#2`).
    identifier: _ => /[A-Za-z_][A-Za-z0-9_]*(?:#[0-9]+)?/,

    // `on game.start`, `on menu.start_game_0.enter`, `on mission.agent_hit`.
    // The trailing whitespace is part of the keyword token so it only wins over `identifier`
    // when a name follows (`on:` / `fn=` stay identifiers).
    on_keyword: _ => token(prec(1, /on[ \t]+/)),
    event_declaration: $ => seq($.on_keyword, field('event', $.dotted_name)),

    // `fn`, `inline fn`.
    fn_keyword: _ => token(prec(1, /fn[ \t]+/)),
    function_declaration: $ => seq($.fn_keyword, field('name', $.identifier)),

    // `import a.b`, `import lib.map_zones as mz`.
    import_keyword: _ => token(prec(1, /import[ \t]+/)),
    import_statement: $ => seq($.import_keyword, field('path', $.dotted_name)),

    dotted_name: $ => prec.right(seq($.identifier, repeat(seq('.', $.identifier)))),

    // `foo(`, `math.clamp(`, `player.add_gold(`, `done(`.  The `(` is a token of its own, so
    // brackets.scm matches it and `name:` captures only the function's name.
    function_call: $ => prec(2, seq(field('name', $.identifier), token.immediate('('))),

    operator: _ => token(/[-+*/%<>=!&|^~?@$]+/),

    _punctuation: _ => choice('{', '}', '(', ')', '[', ']', ',', ':', ';', '.'),
  },
});
