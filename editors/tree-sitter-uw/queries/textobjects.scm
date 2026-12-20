; Text objects for UW (tree-sitter grammar).

(function_declaration) @function.outer
(function_declaration
  body: (block) @function.inner)

(native_record) @class.outer
(native_record
  body: (native_block) @class.inner)

(class_declaration) @class.outer
(class_declaration) @class.inner

(screen_declaration) @class.outer
(menu_declaration) @class.outer
(new_declaration) @class.outer
(override_declaration) @class.outer

(block) @block.outer
(block) @block.inner
(record_block) @block.outer
(record_block) @block.inner
(record_literal) @block.outer
(record_literal) @block.inner

(if_statement) @conditional.outer
(if_statement consequence: (block) @conditional.inner)
(if_statement alternative: (block) @conditional.inner)

(for_statement) @loop.outer
(for_statement body: (block) @loop.inner)
(while_statement) @loop.outer
(while_statement body: (block) @loop.inner)
(every_declaration) @loop.outer
(every_declaration body: (block) @loop.inner)

(function_call) @call.outer
(function_call arguments: (arguments) @call.inner)

(parameters) @parameter.outer
(parameter) @parameter.inner
(argument) @argument.outer
(argument) @argument.inner

[ (comment) (string) ] @comment.outer
