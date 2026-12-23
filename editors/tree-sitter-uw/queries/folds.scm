; Folding regions for UW (tree-sitter grammar).
; Blocks and structured bodies fold from their opening line to their closing brace.

(block) @fold
(record_block) @fold
(record_literal) @fold
(native_block) @fold
(talk_block) @fold
(native_list) @fold
(bracket_list) @fold
(tuple_or_paren) @fold
(arguments) @fold
(parameters) @fold
(on_bindings) @fold

(function_declaration) @fold
(class_declaration) @fold
(screen_declaration) @fold
(menu_declaration) @fold
(extend_declaration) @fold
(when_declaration) @fold
(every_declaration) @fold
(item_for_declaration) @fold
(override_declaration) @fold
(ms_statement) @fold
(pascal_block) @fold
(pascal_record) @fold
(pascal_case) @fold
