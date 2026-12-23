; Document outline for UW (tree-sitter grammar).

(import_statement
  path: (dotted_name) @name) @item

(function_declaration
  name: (identifier) @name) @item

(event_declaration
  event: (dotted_name) @name) @item

(event_definition
  name: (identifier) @name) @item

(const_declaration
  name: (identifier) @name) @item

(let_declaration
  name: (identifier) @name) @item

(var_declaration
  name: (identifier) @name) @item

(class_declaration
  name: (identifier) @name) @item

(class_field
  name: (identifier) @name) @item

(screen_declaration
  name: (identifier) @name) @item

(menu_declaration
  name: (identifier) @name) @item

(option_declaration
  name: (identifier) @name) @item

(extend_declaration
  target: (dotted_name) @name) @item

(talk_declaration
  from: (identifier) @name) @item

(talk_tree
  name: (identifier) @name) @item

(new_declaration
  kind: (identifier) @name) @item

(override_declaration
  target: (dotted_name) @name) @item

(when_declaration) @item

(every_declaration) @item

(item_for_declaration) @item

(migrate_declaration) @item

(legacy_override_menu
  name: (identifier) @name) @item

(legacy_mod_declaration
  name: (identifier) @name) @item

(native_record
  kind: (identifier) @context
  name: (_) @name) @item

; the Pascal text of a `uw new <mod>` project
(pascal_talk
  name: (identifier) @name) @item

(pascal_text
  kind: (identifier) @context
  name: (_) @name) @item

(pascal_game
  kind: (identifier) @name) @item

(pascal_event) @item

(pascal_procedure
  kind: (identifier) @context
  name: (identifier) @name) @item

(pascal_var
  name: (identifier) @name) @item

(pascal_type
  name: (identifier) @name) @item

(pascal_const
  name: (identifier) @name) @item

(pascal_record
  kind: (identifier) @context
  name: (identifier) @name) @item

(pascal_card
  kind: (identifier) @context
  what: (identifier)? @context
  name: (identifier) @name) @item
