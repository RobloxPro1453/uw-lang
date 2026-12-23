// Tree-sitter grammar for UW (universal_warband).
//
// The compiler parser (`crates/uw_core/src/parse.rs` + `lex.rs`) is context sensitive:
// most words may be ordinary names in one place and keywords in another (`let after = ...`,
// `let sum = 0`, `screen.map()`).  This grammar mirrors the language rules and keeps every
// keyword an `identifier` node in the tree, so the generated highlight query
// (`editors/zed/languages/uw/highlights.scm`) can colour keywords, types, units and constants
// from the compiler's own vocabulary (`uw words --editor-json`).
//
// The three named declaration tokens `fn_keyword`, `import_keyword` and `on_keyword` keep their
// historical node names (used by the generated highlight and outline queries).

const KEYWORDS = [
  'after', 'all', 'and', 'any', 'as', 'attempt', 'before', 'break', 'cancel', 'class',
  'const', 'continue', 'count', 'else', 'emit', 'event', 'every', 'extend', 'false', 'fn',
  'for', 'if', 'in', 'inline', 'let', 'like', 'max', 'menu', 'min', 'migrate', 'ms', 'new',
  'not', 'of', 'option', 'or', 'otherwise', 'override', 'reply', 'require', 'return', 'screen',
  'start', 'sum', 'talk', 'to', 'true', 'until', 'var', 'wait', 'when', 'where', 'while',
  // the text of a `uw new <mod>` project
  'backwards', 'close', 'delay', 'goto', 'once', 'rearm', 'say', 'with',
];


const TIME_UNITS = [
  'second', 'seconds', 'minute', 'minutes', 'hour', 'hours', 'day', 'days', 'week', 'weeks',
];

const RATE_UNITS = ['second', 'seconds', 'minute', 'minutes', 'hour', 'hours'];

// Every operator a core rule names itself; `native_record` takes them all.
const OPERATORS = [
  '!=', '$', '%', '%=', '&', '*', '*=', '+', '+=', '-', '-=', '->', '..', '/', '/=', '<', '<<',
  '<=', '=', '==', '>', '>=', '>>', '^', '|',
];

module.exports = grammar({
  name: 'uw',

  extras: $ => [/[ \t\r\n\uFEFF]+/, ';', $.comment],

  word: $ => $.identifier,

  conflicts: $ => [
    [$._native_parens, $.arguments, $.tuple_or_paren],
    [$._native_part, $.record_field],
    [$.native_block, $.record_literal],
    [$._native_part, $.record_literal],
    [$.native_list, $.bracket_list],
    [$.pascal_talk, $.talk_tree],
    [$._native_operator, $.talk_declaration],
    [$._name, $._talk_head],
    [$._native_part, $.argument],
    [$._native_parens, $.arguments],
    [$._pascal_path, $._native_part],
    [$._native_part, $.dotted_name, $.function_call],
    [$._native_part, $.dotted_name],
    [$._native_parens, $.tuple_or_paren],
    [$._native_part, $.duration],
    [$._native_part, $._primary_expression],
    [$.pascal_event, $.function_call],
    [$.pascal_event, $.dotted_name, $.function_call],
    [$.pascal_event, $.dotted_name],
    [$.pascal_event, $.duration],
    [$.pascal_event, $._primary_expression],
    [$.record_field, $.dotted_name],
    [$.record_block, $.block],
    [$._name, $.start_statement],
    [$._name, $.ms_statement],
    [$._name, $.for_statement],
    [$._name, $.emit_statement],
    [$._name, $.continue_statement],
    [$._name, $.cancel_statement],
    [$._name, $.break_statement],
    [$._name, $.attempt_statement],
    [$._name, $.after_expression],
    [$._name, $.aggregate_expression],
    [$.argument, $.tuple_or_paren],
    [$.arguments, $.tuple_or_paren],
    [$.aggregate_expression],
    [$._aggregate_iterable],
    [$.if_statement],
    [$._name, $.function_declaration],
    [$.type_expression],
    [$.talk_declaration],
    [$._name, $.when_declaration],
    [$._name, $.every_declaration],
    [$._name, $.record_id],
    [$.dotted_name],
    [$.wait_statement],
    [$.attempt_statement],
    [$._name, $.while_statement],
    [$._name, $.wait_statement],
    [$._name, $.return_statement],
    [$.return_statement],
    [$._name, $.require_statement],
    [$._name, $.let_statement],
    [$._name, $.if_statement],
    [$._name, $.after_statement],
    [$.dotted_name, $.function_call],
    [$.override_declaration],
    [$._name, $.legacy_override_menu],
    [$._name, $.wait_expression],
    [$._name, $.start_expression],
    [$._name, $.anonymous_function],
    [$._native_part, $.field_assignment],
    [$.native_block, $.menu_declaration],
    [$._name, $.option_declaration],
    [$.place, $.index_expression],
    [$._name, $.when_statement, $.when_declaration],
    [$._primary_expression, $.duration],
    [$.talk_line],
    [$._name, $.pascal_vars],
    [$.pascal_vars],
    [$.pascal_consts],
    [$.pascal_types],
    [$._name],
    [$._pascal_one, $.dotted_name, $.function_call],
    [$._pascal_type, $.type_expression],
    [$._name, $.pascal_if],
    [$._name, $.pascal_loop],
    [$._pascal_one, $.dotted_name],
    [$._pascal_one, $._primary_expression],
    [$._name, $._pascal_one],
    [$.pascal_card, $.new_declaration],
    [$.pascal_card, $.dotted_name],
    [$.const_declaration, $.pascal_const],
    [$._name, $.when_statement],
  ],

  rules: {
    source_file: $ => repeat($._item),

    _name: $ => choice($.identifier, ...[...KEYWORDS, ...TIME_UNITS].map(word => alias(word, $.identifier))),

    // `fn ` / `on ` / `import ` keep their trailing whitespace so a name like `fn_value`
    // never splits and these tokens only win when a name follows.
    on_keyword: _ => token(prec(2, /on[ \t]+/)),
    fn_keyword: _ => token(prec(2, /fn[ \t]+/)),
    import_keyword: _ => token(prec(2, /import[ \t]+/)),

    // ---------------------------------------------------------------- literals and tokens
    comment: _ => token(/\/\/[^\n]*/),

    // `"{center.name} is yours"`: what the braces hold is a node of its own.
    string: $ => choice($._double_quoted, $._single_quoted),
    _double_quoted: $ => seq(
      '"',
      repeat(choice(
        token.immediate(prec(1, /[^"\\{]+/)),
        token.immediate(prec(1, /\\(.|\n)/)),
        $.interpolation,
        token.immediate(prec(1, '{')),
      )),
      token.immediate('"'),
    ),
    // the Pascal text's own quotes; `''` is one quote
    _single_quoted: $ => seq(
      "'",
      repeat(choice(
        token.immediate(prec(1, /[^'{\n]+/)),
        token.immediate(prec(1, "''")),
        $.interpolation,
        token.immediate(prec(1, '{')),
      )),
      token.immediate("'"),
    ),
    interpolation: _ => token.immediate(prec(2, /\{[^{}"\n]+\}/)),

    // `12`, `0.5`, `150%` (`lex.rs`).
    number: _ => token(choice(/0x[0-9A-Fa-f]+/, /\d+(\.\d+)?%?/)),

    // `#3FA34D`.
    color: _ => token(/#[0-9A-Fa-f]{6}/),

    identifier: _ => /[A-Za-z_][A-Za-z0-9_]*(?:#[0-9]+)?/,

    // Named token type used through `alias(..., $.operator)` so every operator is an
    // `operator` node in the tree (and `(operator) @operator` highlights them).
    operator: _ => token(/[-+*\/%<>=!&|^~?@$]+/),

    // ---------------------------------------------------------------- top-level items
    _item: $ => choice(
      $.import_statement,
      $.const_declaration,
      $.let_declaration,
      $.var_declaration,
      $.function_declaration,
      $.event_declaration,
      $.event_definition,
      $.screen_declaration,
      $.menu_declaration,
      $.extend_declaration,
      $.class_declaration,
      $.talk_declaration,
      $.talk_tree,
      $.new_declaration,
      $.override_declaration,
      $.legacy_override_menu,
      $.when_declaration,
      $.every_declaration,
      $.item_for_declaration,
      $.migrate_declaration,
      $.legacy_mod_declaration,
      $.native_record,
      $.pascal_procedure,
      $.pascal_vars,
      $.pascal_consts,
      $.pascal_types,
      $.pascal_record,
      $.pascal_card,
      $.pascal_event,
      $.pascal_talk,
      $.pascal_text,
      $.pascal_game,
      $.native_name,
    ),

    // ---------------------------------------------------------------- Native's records as text
    // `uw new <mod>` files: `troop nord_footman { ... }`, `dialog start -> arena_intro_1 { ... }`,
    // `script f(a, b) { ... }`, `string agree "I agree."`. The compiler reads each kind by its own
    // schema (`crates/uw_decomp/src/records`), so the grammar takes any kind and any field, and a
    // core declaration of the same shape wins (`menu x { ... }`).
    native_record: $ => prec.dynamic(-10, seq(
      field('kind', choice($.identifier, alias('menu', $.identifier), alias('item', $.identifier))),
      choice(
        seq(
          field('name', choice($._name, alias($._numbered_name, $.identifier), $.number)),
          choice(
            $.string,
            seq(
              repeat(choice($._name, $.number, $.native_list, $._native_operator, '.', ',')),
              field('body', choice($.native_block, $.pascal_block)),
            ),
          ),
        ),
        seq(field('name', $.string), choice($.string, field('body', $.native_block))),
      ),
    )),

    // `string 1_denar "1 denar"`
    _numbered_name: _ => token(/[0-9]+_[A-Za-z0-9_]*/),

    // `names.uw`: `praven = p_town_6`.
    native_name: $ => prec.dynamic(-10, seq(
      field('name', $.identifier),
      op($, '='),
      field('value', $.identifier),
    )),

    native_block: $ => seq('{', repeat($._native_part), '}'),

    // The Pascal text of a `uw new <mod>` project: `troop NordFootman; begin ... end;`. The compiler
    // knows each kind of record; the grammar takes anything between a `begin` and its `end`.
    pascal_block: $ => seq(kw($, 'begin'), repeat($._pascal_part), kw($, 'end')),

    _pascal_part: $ => choice(
      $.pascal_field,
      $.pascal_block,
      $.pascal_case,
      ...['do', 'then', 'div', 'mod', 'var', 'const', 'array', 'procedure', 'function', 'record'].filter(word => !KEYWORDS.includes(word)).map(word => kw($, word)),
      $._native_part,
      alias(choice($.on_keyword, $.fn_keyword, $.import_keyword), $.identifier),
    ),

    // `case Player.level of 1: ...; end;`
    pascal_case: $ => seq(kw($, 'case'), repeat($._pascal_part), kw($, 'end')),

    // `name := 'Nord Footman'`
    pascal_field: $ => prec(3, seq(
      field('name', choice($._name, $._pascal_path)),
      alias(':=', $.operator),
    )),
    _pascal_path: $ => seq($._name, repeat1(seq('.', $._name))),

    // `on partyEncounter do begin ... end;`, `every 1 hour do Pay(Player);`
    pascal_event: $ => prec.dynamic(-10, seq(
      choice(alias($.on_keyword, $.identifier), kw($, 'every')),
      $._pascal_head,
      choice(field('body', $.pascal_block), seq(kw($, 'do'), choice(field('body', $._pascal_does), seq($.pascal_vars, field('body', $.pascal_block))))),
    )),
    _pascal_head: $ => repeat1(choice($._name, $.number, $.native_list, $._native_operator, '.', ',')),

    // One thing done, with no `begin` around it.
    _pascal_does: $ => choice($.pascal_block, $.pascal_if, $.pascal_loop, $.pascal_does),
    pascal_if: $ => prec.right(seq(
      kw($, 'if'), repeat1($._native_part), kw($, 'then'), $._pascal_does, optional(seq(kw($, 'else'), $._pascal_does)),
    )),
    pascal_loop: $ => seq(choice(kw($, 'for'), kw($, 'while')), repeat1($._native_part), kw($, 'do'), $._pascal_does),
    pascal_does: $ => prec.right(seq(
      $._name,
      repeat(choice(seq('.', $._name), $.native_list)),
      optional(seq(alias(':=', $.operator), $._pascal_value)),
    )),

    // What stands behind `:=` or `=`: values with a sign between each two.
    _pascal_value: $ => prec.right(seq($._pascal_one, repeat(seq(choice($._native_operator, kw($, 'div'), kw($, 'mod')), $._pascal_one)))),
    _pascal_one: $ => prec.right(seq(
      repeat(choice(op($, '-'), kw($, 'not'))),
      choice($.string, $.number, $.color, $.native_list, seq($._name, repeat(choice(seq('.', $._name), $.native_list)))),
    )),

    // `procedure Heal(who: Troop; much: integer);`, `function PriceOf(place: Town): integer;`
    pascal_procedure: $ => seq(
      field('kind', choice(kw($, 'procedure'), kw($, 'function'))),
      field('name', $._name),
      optional(alias($._native_parens, $.native_list)),
      optional(seq(':', field('type', $._name))),
      optional($.pascal_vars),
      field('body', $.pascal_block),
    ),

    // `var` and what follows it: `a, b: integer := 5;`
    pascal_vars: $ => prec.dynamic(-1, seq(kw($, 'var'), repeat1($.pascal_var))),
    pascal_var: $ => prec.right(seq(
      field('name', $._name),
      repeat(seq(',', field('name', $._name))),
      ':',
      field('type', $._pascal_type),
      optional(seq(alias(':=', $.operator), $._pascal_value)),
    )),
    _pascal_type: $ => choice(
      seq($._name, repeat(seq('.', $._name))),
      seq(kw($, 'array'), optional($.native_list), kw($, 'of'), $._name),
    ),

    // `const` with several names under it; one alone is a `const_declaration`
    pascal_consts: $ => prec.dynamic(-1, seq(kw($, 'const'), repeat1($.pascal_const))),
    pascal_const: $ => prec.right(seq(field('name', $._name), op($, '='), field('value', $._pascal_value))),

    // `type Sky = (Clear, Rainy);` and what follows it: `Money = integer;`
    pascal_types: $ => prec.dynamic(-1, seq(kw($, 'type'), repeat1($.pascal_type))),
    pascal_type: $ => prec.right(seq(field('name', $._name), op($, '='), field('value', choice(alias($._native_parens, $.native_list), $._name)))),

    // `record Town; savings: integer; end;`
    pascal_record: $ => seq(field('kind', kw($, 'record')), field('name', $._name), repeat($.pascal_var), kw($, 'end')),

    // `screen Ledger; begin ... end;`, `extend menu Camp; begin ... end;`, `hud Breath over LeadCharge; begin ... end;`
    pascal_card: $ => prec.dynamic(-10, seq(
      choice(
        seq(field('kind', kw($, 'screen')), field('name', $._name)),
        seq(field('kind', choice(kw($, 'extend'), kw($, 'new'), kw($, 'override'))), field('what', $._name), field('name', $._name)),
      ),
      repeat(choice($._name, $.native_list, '.', ',')),
      field('body', $.pascal_block),
    )),

    // `talk start when talkTroop in Kings; begin ... end;`
    pascal_talk: $ => prec.dynamic(-10, seq(
      kw($, 'talk'),
      field('name', $._name),
      optional($._pascal_head),
      optional($.pascal_vars),
      field('body', $.pascal_block),
    )),

    // `string Yes := 'Yes.';`
    pascal_text: $ => prec.dynamic(-10, seq(
      field('kind', $.identifier),
      field('name', choice($._name, alias($._numbered_name, $.identifier), $.string)),
      alias(':=', $.operator),
      field('value', $.string),
    )),

    // `game; begin ... end;`
    pascal_game: $ => prec.dynamic(-10, seq(field('kind', $.identifier), field('body', $.pascal_block))),

    _native_part: $ => choice(
      $.native_field,
      $.native_call,
      $.native_block,
      $.native_list,
      $._name,
      $.number,
      $.string,
      $.color,
      $._native_operator,
      '.',
      ',',
      ':',
    ),

    // `name "Peasant Dress"`, `value 6`, `flags [...]`: a word with its value right after it.
    native_field: $ => prec(2, seq(field('name', $._name), field('value', choice($.string, $.number)))),

    native_call: $ => prec(2, seq(field('name', $._name), field('arguments', alias($._native_parens, $.native_list)))),

    _native_parens: $ => seq('(', repeat($._native_part), ')'),

    native_list: $ => choice($._native_parens, seq('[', repeat($._native_part), ']')),

    _native_operator: $ => choice($.operator, ...OPERATORS.map(symbol => op($, symbol))),

    import_statement: $ => seq(
      $.import_keyword,
      field('path', $.dotted_name),
      optional(seq(kw($, 'as'), field('alias', $._name))),
    ),

    const_declaration: $ => seq(
      kw($, 'const'),
      field('name', $._name),
      op($, '='),
      field('value', $._expression),
    ),

    let_declaration: $ => seq(
      kw($, 'let'),
      field('name', $._name),
      op($, '='),
      field('value', $._expression),
    ),

    var_declaration: $ => seq(
      kw($, 'var'),
      field('name', $._name),
      optional(seq('.', field('field', $._name))),
      optional(seq(':', $.type_expression)),
      optional(seq(op($, '='), field('value', $._expression))),
      optional(seq(
        kw($, 'in'),
        field('from', $._expression),
        op($, '..'),
        field('to', $._expression),
      )),
    ),

    // `fn NAME(params) (-> T)? (max N)? { ... }` and `inline fn ...`.
    function_declaration: $ => seq(
      optional(kw($, 'inline')),
      $.fn_keyword,
      field('name', $._name),
      // a `uw new <mod>` function without parameters has no `()`
      optional($.parameters),
      optional($.return_type),
      optional(seq(kw($, 'max'), field('max', $._expression))),
      field('body', $.block),
    ),

    // `on <event> (bindings)? (when c)? (max n)? { ... }` (listener / screen, menu, record handler).
    event_declaration: $ => seq(
      $.on_keyword,
      field('event', $.dotted_name),
      optional($.on_bindings),
      repeat(choice(
        seq(kw($, 'when'), field('condition', $._expression)),
        seq(kw($, 'max'), field('max', $._expression)),
      )),
      field('body', $.block),
    ),

    on_bindings: $ => seq(
      '(',
      optional(seq($.on_binding, repeat(seq(',', $.on_binding)))),
      ')',
    ),

    on_binding: $ => seq(
      field('name', $._name),
      optional(seq(':', $.type_expression)),
    ),

    // `event NAME(params)` (a modder's own event).
    event_definition: $ => seq(
      kw($, 'event'),
      field('name', $._name),
      $.parameters,
    ),

    screen_declaration: $ => seq(
      kw($, 'screen'),
      field('name', $._name),
      '{',
      repeat(choice($.field_assignment, $.event_declaration)),
      '}',
    ),

    menu_declaration: $ => seq(
      kw($, 'menu'),
      field('name', $._name),
      '{',
      repeat(choice($.field_assignment, $.option_declaration, $.event_declaration)),
      '}',
    ),

    field_assignment: $ => seq(
      field('name', $._name),
      op($, '='),
      field('value', $._expression),
    ),

    // `option ID "Text" (when c)? { ... }`
    option_declaration: $ => seq(
      kw($, 'option'),
      field('name', $._name),
      field('text', $._expression),
      optional(seq(kw($, 'when'), field('condition', $._expression))),
      field('body', $.block),
    ),

    extend_declaration: $ => seq(
      kw($, 'extend'),
      field('target', $.dotted_name),
      '{',
      repeat($.option_declaration),
      '}',
    ),

    class_declaration: $ => seq(
      kw($, 'class'),
      field('name', $._name),
      kw($, 'max'),
      field('size', $._expression),
      '{',
      repeat(choice($.class_field, $.function_declaration)),
      '}',
    ),

    class_field: $ => seq(
      field('name', $._name),
      optional(seq(':', $.type_expression)),
      optional(seq(op($, '='), field('value', $._expression))),
    ),

    // `talk|reply <from> -> <to> "Text" (when c)? ({ ... })?`
    talk_declaration: $ => seq(
      choice(kw($, 'talk'), kw($, 'reply')),
      field('from', $._name),
      op($, '->'),
      field('to', $._name),
      field('text', $._expression),
      optional(seq(kw($, 'when'), field('condition', $._expression))),
      optional(field('body', $.block)),
    ),

    // `talk start with troop.x when c { say "..." reply "..." { goto y } }` of a `uw new <mod>` project.
    talk_tree: $ => seq(
      kw($, 'talk'),
      field('name', $._name),
      optional($.bracket_list),
      repeat($._talk_head),
      field('body', choice($.talk_block, $.pascal_block)),
    ),

    _talk_head: $ => choice(
      seq(kw($, 'with'), field('with', $._expression)),
      seq(kw($, 'when'), field('condition', $._expression)),
    ),

    talk_block: $ => seq('{', repeat(choice($.talk_line, $.talk_goto, $.talk_close, $._statement)), '}'),

    // `say "..."`, `reply "..." when c { ... }`
    talk_line: $ => seq(
      choice(kw($, 'say'), kw($, 'reply')),
      field('text', $.string),
      optional($.bracket_list),
      repeat($._talk_head),
      optional(field('body', $.talk_block)),
    ),

    talk_goto: $ => seq(kw($, 'goto'), field('to', $._name)),

    talk_close: $ => prec.dynamic(1, kw($, 'close')),

    when_statement: $ => seq(kw($, 'when'), choice(field('condition', $._expression), field('body', $.native_block))),

    // `new <kind> <id> like <record> { ... }`, dotted `new kind.id`, `new menu.m.option after ...`.
    new_declaration: $ => seq(
      kw($, 'new'),
      field('target', choice(
        seq(field('kind', $._name), $.record_id),
        seq(field('kind', $._name), repeat1(seq('.', $.record_id))),
      )),
      optional(seq(kw($, 'like'), field('like', choice($.dotted_name, $.record_id)))),
      optional(seq(
        choice(kw($, 'before'), kw($, 'after')),
        field('anchor', $.dotted_name),
      )),
      optional(seq(kw($, 'when'), field('condition', $._expression))),
      field('body', $.record_block),
    ),

    record_id: $ => choice(
      $.identifier,
      $.identity_template,
    ),

    // `guard_{i}` identity template (`record_id_ident` in parse.rs).
    identity_template: $ => seq(
      $.identifier,
      repeat1(seq(token.immediate('{'), $._expression, '}')),
    ),

    record_block: $ => seq(
      '{',
      repeat(choice(
        ',',
        $.record_field,
        $.event_declaration,
        $.every_declaration,
        $.when_declaration,
      )),
      '}',
    ),

    record_field: $ => seq(
      field('name', $._name),
      optional(op($, '=')),
      field('value', $.record_value),
    ),

    record_value: $ => choice(
      $._expression,
      $.record_literal,
      $.bracket_list,
    ),

    record_literal: $ => seq(
      '{',
      repeat(choice(',', $.record_field)),
      '}',
    ),

    bracket_list: $ => seq(
      '[',
      optional(seq($.list_item, repeat(seq(',', $.list_item)))),
      ']',
    ),

    list_item: $ => choice(
      $.record_pair,
      $.record_value,
    ),

    // `rest 123` inside a kit layout list (`parse.rs` `record_list_body`).
    record_pair: $ => prec(1, seq(
      field('name', $._name),
      field('value', $.record_value),
    )),

    // `override ...` (Native entry changed by name), including dialog line index `[n]`.
    override_declaration: $ => seq(
      kw($, 'override'),
      field('target', $.dotted_name),
      optional(seq('[', field('index', $.number), ']')),
      optional($.parameters),
      optional($.return_type),
      optional(field('text', $.string)),
      optional(seq(kw($, 'when'), field('condition', $._expression))),
      optional(field('body', choice($.block, $.record_block))),
    ),

    // Earlier spelling kept in examples: `override menu start_phase_2 { on enter { ... } }`.
    legacy_override_menu: $ => seq(
      kw($, 'override'),
      kw($, 'menu'),
      field('name', $._name),
      '{',
      repeat($.event_declaration),
      '}',
    ),

    when_declaration: $ => seq(
      kw($, 'when'),
      field('condition', $._expression),
      '{',
      repeat(choice($.event_declaration, $.every_declaration, $.when_declaration, ';')),
      '}',
    ),

    every_declaration: $ => seq(
      kw($, 'every'),
      field('period', $._expression),
      // the kit's longer kind of trigger
      repeat(choice(
        kw($, 'once'),
        seq(choice(kw($, 'delay'), kw($, 'rearm')), $._expression),
      )),
      optional(seq(kw($, 'when'), field('condition', $._expression))),
      field('body', $.block),
    ),

    // Item-level compile-time `for` (DIL_V1 section 13).
    item_for_declaration: $ => seq(
      kw($, 'for'),
      field('variable', $._name),
      kw($, 'in'),
      $._for_range,
      '{',
      repeat($._item),
      '}',
    ),

    migrate_declaration: $ => seq(
      kw($, 'migrate'),
      kw($, 'to'),
      $.number,
      field('body', $.block),
    ),

    // Earlier spelling kept in `examples/praven_start`: `mod praven_start`.
    legacy_mod_declaration: $ => seq(
      kw($, 'mod'),
      field('name', $._name),
    ),

    // ---------------------------------------------------------------- types and signatures
    parameters: $ => seq(
      '(',
      optional(seq($.parameter, repeat(seq(',', $.parameter)))),
      ')',
    ),

    parameter: $ => seq(
      field('name', $._name),
      optional(seq(':', $.type_expression)),
      optional(seq(op($, '='), field('default', $._expression))),
    ),

    return_type: $ => seq(
      choice(op($, '->'), ':'),
      choice(
        $.type_expression,
        seq('(', $.type_expression, repeat(seq(',', $.type_expression)), ')'),
      ),
    ),

    type_expression: $ => choice(
      $.function_type,
      seq(
        field('name', $._name),
        optional(seq('[', field('size', $._expression), ']')),
        optional(seq(kw($, 'of'), field('element', $._name))),
        optional(seq(kw($, 'max'), field('max', $._expression))),
      ),
    ),

    function_type: $ => seq(
      kw($, 'fn'),
      '(',
      optional(seq($.type_expression, repeat(seq(',', $.type_expression)))),
      ')',
      optional(seq(
        op($, '->'),
        choice(
          $.type_expression,
          seq('(', $.type_expression, repeat(seq(',', $.type_expression)), ')'),
        ),
      )),
    ),

    // ---------------------------------------------------------------- statements
    block: $ => seq(
      '{',
      repeat($._statement),
      '}',
    ),

    _statement: $ => choice(
      $.let_statement,
      $.assignment,
      $.function_call,
      $.member_expression,
      $.if_statement,
      $.for_statement,
      $.while_statement,
      $.return_statement,
      $.break_statement,
      $.continue_statement,
      $.wait_statement,
      $.start_statement,
      $.emit_statement,
      $.after_statement,
      $.ms_statement,
      $.require_statement,
      $.attempt_statement,
      $.cancel_statement,
      $.when_statement,
    ),

    let_statement: $ => choice(
      // `let (a, b) = f()`
      seq(
        kw($, 'let'),
        '(',
        $._name,
        repeat(seq(',', $._name)),
        ')',
        op($, '='),
        field('value', $._expression),
      ),
      // `let l: list[8] of number = [1, 2]`
      seq(
        kw($, 'let'),
        field('name', $._name),
        ':',
        field('type', $.type_expression),
        optional(seq(op($, '='), choice($.bracket_list, field('value', $._expression)))),
      ),
      // `let name = value`
      seq(
        kw($, 'let'),
        field('name', $._name),
        op($, '='),
        field('value', $._expression),
      ),
    ),

    place: $ => prec.dynamic(1, seq(
      field('path', $.dotted_name),
      optional(seq('[', field('index', $._expression), ']')),
      repeat(seq('.', field('field', $._name))),
    )),

    assignment: $ => seq(
      field('left', choice($.place, $.member_expression)),
      field('operator', choice(
        op($, '='),
        op($, '+='),
        op($, '-='),
        op($, '*='),
        op($, '/='),
        op($, '%='),
      )),
      field('right', $._expression),
    ),

    if_statement: $ => seq(
      kw($, 'if'),
      field('condition', $._expression),
      field('consequence', $.block),
      repeat(seq(
        kw($, 'else'),
        choice(field('alternative', $.if_statement), field('alternative', $.block)),
      )),
    ),

    _for_range: $ => seq(
      $._expression,
      optional(seq(op($, '..'), $._expression)),
    ),

    for_statement: $ => seq(
      kw($, 'for'),
      field('variable', $._name),
      kw($, 'in'),
      $._for_range,
      optional(kw($, 'backwards')),
      optional(seq(kw($, 'where'), field('condition', $._expression))),
      field('body', $.block),
    ),

    while_statement: $ => seq(
      kw($, 'while'),
      field('condition', $._expression),
      optional(seq(kw($, 'max'), field('max', $._expression))),
      field('body', $.block),
    ),

    return_statement: $ => prec.dynamic(2, seq(
      kw($, 'return'),
      optional(field('value', $._expression)),
    )),

    break_statement: $ => seq(kw($, 'break')),

    continue_statement: $ => seq(kw($, 'continue')),

    cancel_statement: $ => seq(
      kw($, 'cancel'),
      field('name', $._name),
    ),

    require_statement: $ => seq(
      kw($, 'require'),
      field('condition', $._expression),
    ),

    attempt_statement: $ => seq(
      kw($, 'attempt'),
      field('body', $.block),
      repeat(seq(
        kw($, 'else'),
        optional(kw($, 'attempt')),
        choice(field('else', $.block), field('else', $.if_statement)),
      )),
    ),

    wait_statement: $ => seq(
      kw($, 'wait'),
      choice(
        seq(kw($, 'until'), field('condition', $._expression)),
        seq(
          field('value', $._expression),
          optional(seq(kw($, 'when'), field('condition', $._expression))),
        ),
      ),
    ),

    start_statement: $ => seq(
      kw($, 'start'),
      field('call', $.function_call),
    ),

    emit_statement: $ => seq(
      kw($, 'emit'),
      field('call', $.function_call),
    ),

    after_statement: $ => seq(
      kw($, 'after'),
      field('delay', $._expression),
      field('body', $.block),
    ),

    // `ms { (op, args...) op(args...) }` raw Module System escape hatch.
    ms_statement: $ => seq(
      kw($, 'ms'),
      '{',
      repeat($.ms_operation),
      '}',
    ),

    ms_operation: $ => choice(
      // Tuple spelling `(op, arg, ...)`.
      seq(
        '(',
        $.ms_operation_name,
        optional(seq(',', $.ms_argument, repeat(seq(',', $.ms_argument)))),
        ')',
      ),
      // Call spelling `op(arg, ...)`.
      seq(
        $.ms_operation_name,
        '(',
        optional(seq($.ms_argument, repeat(seq(',', $.ms_argument)))),
        ')',
      ),
    ),

    ms_operation_name: $ => seq(
      repeat(seq($._name, op($, '|'))),
      field('name', $._name),
    ),

    ms_argument: $ => choice(
      seq(':', field('local', $._name)),
      seq(op($, '$'), field('global', $._name)),
      $._expression,
    ),

    // ---------------------------------------------------------------- expressions
    _expression: $ => $._or_expression,

    _or_expression: $ => choice(
      $._and_expression,
      prec.left(1, seq($._or_expression, kw($, 'or'), $._and_expression)),
    ),

    _and_expression: $ => choice(
      $._not_expression,
      prec.left(2, seq($._and_expression, kw($, 'and'), $._not_expression)),
    ),

    _not_expression: $ => choice(
      $._comparison_expression,
      prec.right(3, seq(kw($, 'not'), $._not_expression)),
    ),

    _comparison_expression: $ => choice(
      $._bit_expression,
      prec.left(4, seq(
        $._bit_expression,
        choice(
          op($, '=='), op($, '!='), op($, '<'), op($, '<='), op($, '>'), op($, '>='),
        ),
        $._bit_expression,
      )),
      // `x in kingdoms`, `x not in [a, b]`, `x in a..b`
      prec.left(4, seq(
        $._bit_expression,
        optional(kw($, 'not')),
        kw($, 'in'),
        choice($.bracket_list, seq($._bit_expression, optional(seq(op($, '..'), $._bit_expression)))),
      )),
    ),

    _bit_expression: $ => choice(
      $._add_expression,
      prec.left(5, seq(
        $._bit_expression,
        choice(op($, '&'), op($, '|'), op($, '^'), op($, '<<'), op($, '>>')),
        $._add_expression,
      )),
    ),

    _add_expression: $ => choice(
      $._mul_expression,
      prec.left(6, seq(
        $._add_expression,
        choice(op($, '+'), op($, '-')),
        $._mul_expression,
      )),
    ),

    _mul_expression: $ => choice(
      $._unary_expression,
      prec.left(7, seq(
        $._mul_expression,
        choice(op($, '*'), op($, '/'), op($, '%')),
        $._unary_expression,
      )),
    ),

    _unary_expression: $ => choice(
      $._primary_expression,
      prec(8, seq(op($, '-'), $._unary_expression)),
    ),

    _primary_expression: $ => choice(
      $.number,
      $.duration,
      $.rate,
      $.color,
      $.string,
      $.dotted_name,
      $.index_expression,
      $.function_call,
      $.member_expression,
      $.tuple_or_paren,
      $.start_expression,
      $.wait_expression,
      $.after_expression,
      $.anonymous_function,
      $.aggregate_expression,
    ),

    duration: $ => seq(
      $.number,
      field('unit', choice(...TIME_UNITS.map(word => alias(word, $.identifier)))),
    ),

    rate: $ => seq(
      $.number,
      kw($, 'per'),
      field('unit', choice(...RATE_UNITS.map(word => alias(word, $.identifier)))),
    ),

    dotted_name: $ => seq(
      field('root', $._name),
      repeat(seq('.', field('member', $._name))),
    ),

    // Calls carry the final name in `name:` so the generated highlight query can colour
    // calls and standard-library names (`function_call name: (identifier)`).
    function_call: $ => seq(
      repeat(seq(field('receiver', $._name), '.')),
      field('name', $._name),
      field('arguments', $.arguments),
    ),

    // `troop(n).lord`, `slots[3].size`, `troop(n).relation(m)`
    member_expression: $ => prec.left(9, seq(
      field('object', choice($.function_call, $.index_expression, $.member_expression)),
      choice(
        seq('.', field('member', $._name), optional(field('arguments', $.arguments))),
        seq('[', field('index', $._expression), ']'),
      ),
    )),

    arguments: $ => seq(
      '(',
      optional(seq($.argument, repeat(seq(',', $.argument)))),
      ')',
    ),

    argument: $ => choice(
      seq(field('name', $._name), op($, '='), field('value', $._expression)),
      $._expression,
    ),

    index_expression: $ => seq(
      field('object', $.dotted_name),
      '[',
      field('index', $._expression),
      ']',
    ),

    tuple_or_paren: $ => seq(
      '(',
      optional(seq($._expression, repeat(seq(',', $._expression)))),
      ')',
    ),

    start_expression: $ => seq(
      kw($, 'start'),
      field('call', $.function_call),
    ),

    wait_expression: $ => seq(
      kw($, 'wait'),
      field('call', $.function_call),
    ),

    // `after <delay> { ... }` as a value (the handle of a flow).
    after_expression: $ => seq(
      kw($, 'after'),
      field('delay', $._expression),
      field('body', $.block),
    ),

    // `fn(x: number) -> number { ... }` as a value.
    anonymous_function: $ => seq(
      kw($, 'fn'),
      field('parameters', $.parameters),
      optional($.return_type),
      field('body', $.block),
    ),

    // `count v in S [where c]`, `sum e for v in S [where c]`, ...
    aggregate_expression: $ => choice(
      seq(
        choice(kw($, 'count'), kw($, 'any'), kw($, 'all')),
        field('variable', $._name),
        kw($, 'in'),
        $._aggregate_iterable,
        optional(seq(kw($, 'where'), field('condition', $._expression))),
      ),
      seq(
        choice(kw($, 'sum'), kw($, 'min'), kw($, 'max')),
        field('value', $._add_expression),
        kw($, 'for'),
        field('variable', $._name),
        kw($, 'in'),
        $._aggregate_iterable,
        optional(seq(kw($, 'where'), field('condition', $._expression))),
      ),
    ),

    _aggregate_iterable: $ => seq(
      $._bit_expression,
      optional(seq(op($, '..'), $._bit_expression)),
    ),
  },
});

function kw($, word) {
  return alias(word, $.identifier);
}

function op($, symbol) {
  return alias(symbol, $.operator);
}
