; Indentation hints for UW (tree-sitter grammar).
; Braced blocks and bracketed/parenthesised lists open and close an indent level.

(block
  "{" @indent.begin
  "}" @indent.end)

(record_block
  "{" @indent.begin
  "}" @indent.end)

(record_literal
  "{" @indent.begin
  "}" @indent.end)

(native_block
  "{" @indent.begin
  "}" @indent.end)

(talk_block
  "{" @indent.begin
  "}" @indent.end)

(native_list
  "[" @indent.begin
  "]" @indent.end)

(bracket_list
  "[" @indent.begin
  "]" @indent.end)

(arguments
  "(" @indent.begin
  ")" @indent.end)

(parameters
  "(" @indent.begin
  ")" @indent.end)

(on_bindings
  "(" @indent.begin
  ")" @indent.end)

(tuple_or_paren
  "(" @indent.begin
  ")" @indent.end)

(if_statement
  (identifier) @indent.branch)

(attempt_statement
  (identifier) @indent.branch)

(comment) @indent.ignore

; `begin` … `end` of the Pascal text
(pascal_block
  .
  (identifier) @indent.begin
  (identifier) @indent.end
  .)
