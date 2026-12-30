;; Methods

(method_declaration name: (identifier) @function)
(local_function_statement name: (identifier) @function)

(invocation_expression function: (identifier) @function)
(invocation_expression (member_access_expression name: (identifier) @function))
(invocation_expression (member_binding_expression name: (identifier) @function))

;; Types & namespaces

(interface_declaration name: (identifier) @type)
(class_declaration name: (identifier) @type)
(enum_declaration name: (identifier) @type)
(struct_declaration (identifier) @type)
(record_declaration (identifier) @type)
(union_declaration name: (identifier) @type)
(union_case_list (identifier) @type)
(namespace_declaration name: (identifier) @module)
(file_scoped_namespace_declaration name: (identifier) @module)

(generic_name (identifier) @type)
(type_parameter name: (identifier) @type)
(parameter type: (identifier) @type)
(type_argument_list (identifier) @type)
(type_parameter_constraints_clause (identifier) @type)
(as_expression right: (identifier) @type)
(is_expression right: (identifier) @type)
(_ type: (identifier) @type)
(_ returns: (identifier) @type)
(base_list (identifier) @type)

(constructor_declaration name: (identifier) @constructor)
(destructor_declaration name: (identifier) @constructor)

(predefined_type) @type.builtin

;; Fields, properties, attributes & parameters

(field_declaration (variable_declaration (variable_declarator name: (identifier) @property)))
(property_declaration name: (identifier) @property)
(enum_member_declaration (identifier) @property)
(attribute name: (identifier) @attribute)

(parameter name: (identifier) @variable.parameter)
(implicit_parameter) @variable.parameter

;; Literals & comments

[
  (real_literal)
  (integer_literal)
] @number

[
  (character_literal)
  (string_literal)
  (raw_string_literal)
  (verbatim_string_literal)
  (interpolated_string_expression)
  (interpolation_start)
  (interpolation_quote)
] @string

(escape_sequence) @string.escape

[
  (boolean_literal)
  (null_literal)
] @constant.builtin

(comment) @comment
(documentation_comment) @comment.documentation

;; Punctuation & operators

[
  ";"
  "."
  ","
  "::"
] @punctuation.delimiter

[
  "--"
  "-"
  "-="
  "&"
  "&="
  "&&"
  "+"
  "++"
  "+="
  "<"
  "<="
  "<<"
  "<<="
  "="
  "=="
  "!"
  "!="
  "=>"
  ">"
  ">="
  ">>"
  ">>="
  ">>>"
  ">>>="
  "|"
  "|="
  "||"
  "?"
  "??"
  "??="
  "^"
  "^="
  "~"
  "*"
  "*="
  "/"
  "/="
  "%"
  "%="
  ":"
  ".."
  "->"
] @operator

[
  "("
  ")"
  "["
  "]"
  "{"
  "}"
  (interpolation_brace)
] @punctuation.bracket

;; Keywords & LINQ / preprocessor

"this" @variable.builtin

[
  (modifier)
  (implicit_type)
] @keyword

[
  "add"
  "alias"
  "as"
  "await"
  "base"
  "break"
  "case"
  "catch"
  "checked"
  "class"
  "continue"
  "default"
  "delegate"
  "do"
  "else"
  "enum"
  "event"
  "explicit"
  "extern"
  "finally"
  "for"
  "foreach"
  "get"
  "global"
  "goto"
  "if"
  "implicit"
  "in"
  "init"
  "interface"
  "is"
  "lock"
  "namespace"
  "new"
  "notnull"
  "operator"
  "out"
  "params"
  "record"
  "ref"
  "remove"
  "return"
  "set"
  "sizeof"
  "stackalloc"
  "static"
  "struct"
  "switch"
  "throw"
  "try"
  "typeof"
  "unchecked"
  "union"
  "unsafe"
  "using"
  "when"
  "while"
  "with"
  "yield"
] @keyword

(and_pattern "and" @keyword)
(or_pattern "or" @keyword)
(negated_pattern "not" @keyword)
(fixed_statement "fixed" @keyword)
(scoped_type "scoped" @keyword)
(ref_type "readonly" @keyword)
(function_pointer_parameter "readonly" @keyword)
(calling_convention ["managed" "unmanaged"] @keyword)
(extension_declaration "extension" @keyword)
(type_parameter_constraint "unmanaged" @keyword)

(from_clause "from" @keyword)
(let_clause "let" @keyword)
(where_clause "where" @keyword)
(join_clause ["join" "on" "equals"] @keyword)
(join_into_clause "into" @keyword)
(order_by_clause ["orderby" "ascending" "descending"] @keyword)
(group_clause ["group" "by"] @keyword)
(select_clause "select" @keyword)
(query_expression "into" @keyword)
(type_parameter_constraints_clause "where" @keyword)
(type_parameter_constraint "allows" @keyword)

(preproc_if "if" @keyword)
(preproc_endif "endif" @keyword)
(preproc_region "region" @keyword)
(preproc_endregion "endregion" @keyword)
(preproc_define "define" @keyword)
(preproc_undef "undef" @keyword)
(preproc_error "error" @keyword)
(preproc_warning "warning" @keyword)
(preproc_line ["line" "hidden"] @keyword)
(preproc_pragma ["pragma" "warning" "disable" "restore" "checksum"] @keyword)
(preproc_nullable ["nullable" "enable" "disable" "restore" "annotations" "warnings"] @keyword)
(preproc_else) @comment
"#" @keyword
