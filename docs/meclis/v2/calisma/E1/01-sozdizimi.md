# E1-01 Syntax / parser evidence (uw_core)

Read in full: `crates/uw_core/src/{lex,parse,ast}.rs` (387/1178/295 lines), `docs/dil/CORE-v0.md` §1-4. All refs are file:line.

## (a) What exists today

### Lexer (lex.rs)
- NO keyword list in the lexer: every word is `Tok::Word` (lex.rs:11-17, 129-131); keywords are matched as strings in parse.rs, so any of them can still be a variable name (e.g. `after` parse.rs:695). Effective reserved words (from parse.rs): `import const let var fn on while every screen menu extend new talk reply ui otherwise when option like in of cooldown as if else for where return after cancel and or not true false`.
- Tokens: `{ } ( ) , : [ ] . .. = += -= *= /= == != < <= > >= + - * / |` + Newline/Eof (lex.rs:30-61, 176-206). Missing as tokens: `%` alone (only as number suffix lex.rs:268), `!` alone, `->` (parsed as Minus,Gt parse.rs:439-440), `;`, `&&`, `||`, `<<`, `?`, `@`, `=>`. Any other char -> "unknown character" error (lex.rs:138-140).
- Literals folded in the lexer: `12`=12000 milli, `0.5` (max 3 decimals, lex.rs:261), `150%` (fraction rounded, lex.rs:271), `15 per second|minute|hour` (lex.rs:275-299), `6 hours` duration (lex.rs:301, TimeUnit::from_word), `#RRGGBB` exactly 6 digits (lex.rs:320), strings with `{expr}` and escapes `\n \t \" \\ \{ \}` (parse.rs:1054-1061). Only `//` comments (lex.rs:116). Newline is a token; no indentation, no `;`.
- Consequence: a number followed by a unit-like word is silently swallowed, e.g. `10 hours` is a Duration, `3 day` too (lex.rs:301).

### EBNF reconstructed from parse.rs
```
file    := (NL | import | item)*                         parse.rs:216-243
import  := "import" path                                 :223-230   (not an Item; goes to File.imports)
item    := const|let-item|var|fn|on|while|every|screen|menu|extend|new|talk|ui     :245-281
const   := ("const"|"let") NAME "=" expr                  :480-487   (top-level let == const, :252)
var     := "var" NAME | KIND "." NAME  (":" NAME ("[" expr "]")? ("of" KIND)?)?
           ("=" expr)? ("in" expr ".." expr)? ("cooldown" UNIT?)?       :490-560
fn      := "fn" NAME "(" (NAME (":" KIND)? ("," ...)*)? ")" (":" KIND)? block  :563-597 (newlines allowed in params)
on      := "on" path ("(" NAME (":" KIND)? ")")? ("when" expr)? block           :284-306
while   := "while" "in" path block | "while" expr block ("otherwise" block)?     :600-625 (ITEM only)
every   := "every" expr block                              :471-477
screen  := "screen" NAME "{" ( NAME "=" expr | on-handler(no when) )* "}"       :310-340
menu    := "menu" NAME "{" ( NAME "=" expr | on-handler | option )* "}"         :343-376
option  := "option" NAME expr ("when" expr)? block         :455-468
extend  := "extend" path "{" option* "}"                   :379-397
new     := "new" KIND NAME "like" path "{" raw-text "}"    :400-432 (body kept as raw string, brace-matched)
talk    := ("talk"|"reply") NAME "->" NAME expr ("when" expr)? block?           :435-452
ui      := "ui" "." NAME NAME "{" (NAME "=" expr)* "}"     :628-653
block   := "{" stmt* "}"                                   :657-678
stmt    := "let" NAME "=" expr                             :684-691
         | "if" expr block ("else" (if-stmt | block))?     :773-794 (else may be on next line, :777)
         | "after" expr ("as" NAME)? block | "cancel" NAME  :695-712
         | "for" NAME "in" expr (".." expr)? ("where" expr)? block   :796-821
         | "return" expr?   (value only on same line)      :714-727
         | path ("[" expr "]" ("." NAME)*)? ("="|"+="|"-="|"*="|"/=") expr   :731-761
         | path "(" args ")"                               :766-767
expr    := or > and > not > cmp(== != < <= > >=, left-assoc, chainable) > + - > * / > unary "-" > primary   :825-941
primary := Num|Percent|Rate|Duration|Color|Text|true|false|path|"(" expr ")"|tuple   :943-1012
postfix := primary "[" expr "]"  (only if primary is a path) | primary "(" args ")" (only a path)  :918-938
```
- Block-level handlers inside screen/menu reuse `on_item`, then reject `when` (:331-335, 367-371).
- `scene_prop` events and `global.x` have NO parser support: both are plain `path`s (`on scene_prop.<n>.<ev>` = `on_item` path :286; `global.x` = ident path :171-181); meaning lives in lowering.
- `new` record: the body is never parsed by uw_core, only brace-balanced and stored as `String` (:430).
- ast.rs: Items 23-56, Stmts 137-152, BinOp 232-244 (no Mod, no Pow), Expr 248-268.

### Error reporting / recovery
- `Error{file,line,message}` only; no column, no end span, no "help" (parse.rs:135-137; contrast uw_syntax Diagnostic with_help lib.rs:1876). Messages "expected X, found Y" (:140-145).
- Recovery: on item failure `recover()` skips to line end past braces (:184-212, :233-240); inside a block a failed stmt recovers per statement (:673-676), so several errors per file. But the `?` inside a stmt aborts the whole stmt; failed `block()` (unclosed `{`) returns Err and kills the enclosing item (:668-669). Lexer errors are merged in (:15) and parse still runs; `parse` returns `Err` if any error (:18).
- `otherwise` stray at item level has a dedicated message (:271-274); `elif` has none in uw_core (only uw_syntax lib.rs:1876).

## (b) Said in docs, not (exactly) in code (CORE-v0 §2-3)
1. §2 "Keywords (fixed list): const var let fn on while in otherwise if else for where return and or not true false per" (CORE-v0:25-26). Lexer has no keyword list (lex.rs:11-13 says so); the list omits ~16 parser words listed in (a), and `per` is only a lexer-level suffix (lex.rs:275).
2. §3 item list `const|var|fn|on|while|every|ui` (CORE-v0:35-36) lacks import, screen, menu, extend, new, talk/reply, let; those appear only as later prose sections (:203-246) and `ITEM_LIST` in code (parse.rs:78).
3. §3 `var` omits `: list[N] of KIND` and `cooldown` (parse.rs:500-551). `fn` omits return kind `: KIND` (:589-593). `on` omits `(NAME : KIND)` bound kind (:292-295).
4. §3 `for ... in (KIND ("(" args ")")? | "(" expr "," expr ")")`: code just parses `expr` (a call/path/tuple, :804) and `lo..hi` converted to a Tuple (:805-811); meaning of `KIND(args)` is not syntactic.
5. §3 `range 0..100 (only after in in a var declaration)` (CORE-v0:28): false, `for i in 0..10` also uses `..` (parse.rs:805), and `0..hi` after any expr at for-iter only.
6. §3 `call := path "(" ...` as primary: `a.b(1).c` / `(x)(1)` are errors, "only a name can be called" (:930-936); indexing only on a bare path (:919-921).
7. §3 stmt `place`: code also allows `list[i].field op expr` (:741-743, ast SetIndex) - undocumented in the grammar.
8. §3 says `"while" ... block` is a statement-context "continuous state"; in code `while` is ONLY an item (:256); inside a block `while` goes to path() and errors "expected '=' ... after this name" (:769). Actual inside-block loops: only `for`.
9. §3 "expr ... not": `not` binds above `and`, below comparison (:841-858) as documented; but comparison is chainable `a < b < c` -> ((a<b)<c) silently (:861-877).

## (c) In code, wrong/half/missing from docs
- Undocumented-in-grammar items: import, screen/menu/extend/new/talk/reply, top-level `let`, `ui` props (listed above).
- `screen` fields `NAME = expr` accepted (:321-325) but ITEM text says only events (:308); `ast::ScreenOn` drops `bound_kind` (:331, `..`) - `on x(a: agent)` kind is silently discarded in screen/menu handlers.
- `new ... like path` keeps only the LAST path segment (:409-410): `like troop.tutorial_fighter` == `like tutorial_fighter` (info silently lost).
- Keyword-as-name ambiguity: `after`, `cancel` handled by peek (:695, 707, 113-127); `screen`, `menu`, `new`, `talk`, `reply` are items only if followed by a Word (:258-268) so `screen = 3` at top level gives the generic ITEM_LIST error; `ui` only if followed by `.` (:275). `let`, `if`, `for`, `return` at stmt start are always keywords (:684-713) so a variable named `if/for/return/let` cannot be assigned.
- `-` unary vs binary across newline: expression operators skip newlines AFTER the operator (:833, 874, 889, 904) but a trailing-operator line is required (a line starting with `+` is a new stmt error). `return` followed by newline = no value (:717).
- `return`/`let` use `let name = expr` only (no type annotation, no destructuring, `let` of a non-Word errors).
- Text parts: nested `{expr}` parsed by a sub-Parser (:1091); inner errors get correct lines via `lex_from`. Unclosed `{` in text -> error but parse continues (:1081-1086).
- Numbers: `Percent` of a fractional is rounded (lex.rs:271); more than 3 decimals truncated silently (:261). A number glued to a following Word that is a time unit changes meaning (lex.rs:301).
- Statements `a.b(...)` with args `Tuple` and `Call` inside tuples work; trailing comma in call: `f(1,)` -> expr() fails on `)` (":call" :1019-1028), also in fn params (:571-587).
- `matching_brace` for text underflows `depth -= 1` on usize if a stray `}` is first (parse.rs:1153-1154; only reached from a `{` start, so likely safe) - low risk, note only.

## (d) Gaps for a v1 grammar (each: missing in parser, evidence)
1. Loop control: no `break`/`continue` (no such word anywhere in parse.rs; grep empty). `for` is the only statement loop (:713).
2. Statement-level `while cond { }` loop: not parsed (item-only, :256; stmt falls to path, :731, error :769). The doc §3 reuses the same word for a continuous state, so v1 must split "loop" from "continuous state".
3. Tuple destructuring / multi-assign: `a, b = f()` impossible; stmt starts with `path()` then expects an op (:731-770); `let` takes one NAME (:686). Tuples exist only as values (Expr::Tuple ast:262).
4. `else if` exists (:781-783); `elif`, `match`/`switch`/ternary/`if` as expression: absent (Expr has no If, ast:248-268).
5. No `%` modulo, no `**`, no bit ops (`and/or` are logical only; lex.rs punct list; BinOp ast:232-244). `a ?? b`, `in` as membership expr: absent.
6. No `class`/`struct`/method syntax: `fn` takes bound KIND tags only (:573-578); field access chain only through `path` of names; no `x.method(...)` chaining on a call result (:930-936), no calling a path with index `a[i].f()`.
7. No `wait`/`yield`/`sleep`; time is `after d {}` (:695) and `every` (:471) only, no `await`-style sequential time.
8. No `override`/`replace` of a kit item; only `extend` for menus (:379, `extend` takes `menu.<name>` path but parser accepts any path). No `export`/`pub`/visibility, import only whole-file `import a.b` with no `as`/selective import (:223-230).
9. No generics/types for params beyond `NAME : KIND` (one ident, :575), no default arguments, no named arguments in calls (:1015-1034), no variadics, no `fn` as expression/closure/lambda, no function-typed values.
10. No literal list/dict syntax: `[...]` only as list size/index (:507, :732); `var x: list[N]` size-only.
11. No `;` / multiple stmts per line, no line continuation except after binary operators/commas (:833...); no multi-line string; no block comments; no `!`-style not (`not` only).
12. No column info or multi-span error; no warnings from parser; single `Error` struct (parse.rs:135).
13. No `const` with kind/type annotation, no `static`/`global var` visibility keyword (global.x is a path only).
14. Items inside blocks (nested `fn`, `on` inside `fn`) are not allowed: `block()` only calls `stmt()` (:673).
15. Event handlers: `on` has one `when` expr, no `else`/multi-clause, no priority/ordering syntax.

## Old front end `crates/uw_syntax` (lib.rs, 2938 lines, single file)
- Still alive: used by `uw_check` (uw_check/src/lib.rs:3141, 4086...) and `uw_cli` (Cargo.toml:20), so not dead code; per CORE-v0:11-12 "old-syntax files elsewhere keep compiling with the old front end".
- Parses things uw_core cannot (lib.rs): `mod NAME` (777), `override kind name {...}` (785), `in` blocks (805), `new <id> "text" {...}` (821), `save NAME = v` (892), `test fn` condition-fns (876), `area NAME [(x,y),..]` + `on enter area` (918, ast 102/AreaEnter), `dialog troop name { speaker: "text" }` (956), `<kind> id like existing { field value }` field-lines (Item::Like), statements `require`, `attempt {} else attempt {}` (Stmt::Require/Attempt, 178-219), `for :i in range(0,10)` with kit loop kinds `range|range_backwards|parties|agents|prop_instances|players` (For, 206-212), `$global`/`:local`/register assignment, Native op calls, `/* */` and `#` comments, `;` separators (lib.rs:1-2), and `elif`/`else` diagnostics with help text (1876-1877).
- uw_core has parse-time equivalents only for some: `like` records (via `new ... like`, parse.rs:400), dialog (`talk/reply`, :435), `every N hours` (:471); NOT for `area`, `attempt/require` (raw try_begin), `save` (uw_core `var` is saved), `test fn`, `override`.
