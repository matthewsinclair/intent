; Intent's symbol query for Swift (issues I85e1516 and I438d73c). It replaces
; tree-sitter-swift's own tags.scm for this language. Swift gives definitions
; only.
;
; The capture vocabulary is the one `queries/rust.scm` states, and
; `index::symbols` reads it the same way for every language. Where two
; patterns match one name node for one row kind, the EARLIER pattern in this
; file wins, so the narrower pattern is written first.
;
; What the grammar's own query did, and this one does not:
;   - It put a member's row on its type's node, so each method and property
;     took the type's span. Here each member is its own node.
;   - It named a constant in a function body as a property. Here a property is
;     a member of a type, a variable is at the top of a file, and a constant in
;     a body is neither.
;   - It called every type a class and every protocol an interface. Here the
;     keyword that declares a type is its subkind.

; ---- types, each a container of its members

(class_declaration
  declaration_kind: "class"
  name: (type_identifier) @name) @definition.class @container.class

(class_declaration
  declaration_kind: "struct"
  name: (type_identifier) @name) @definition.struct @container.struct

(class_declaration
  declaration_kind: "enum"
  name: (type_identifier) @name) @definition.enum @container.enum

(class_declaration
  declaration_kind: "actor"
  name: (type_identifier) @name) @definition.actor @container.actor

(protocol_declaration
  name: (type_identifier) @name) @definition.protocol @container.protocol

; `extension Foo` and `extension Outer.Foo` add members to `Foo`, so those
; members are in `Foo`. An extension defines no type of its own.
(class_declaration
  declaration_kind: "extension"
  name: (user_type (type_identifier) @name .)) @container.extension

(typealias_declaration
  name: (type_identifier) @name) @definition.typealias

; ---- the members of a type or an extension, each at its own span

(class_body
  (function_declaration
    name: (simple_identifier) @name) @definition.method)

(enum_class_body
  (function_declaration
    name: (simple_identifier) @name) @definition.method)

(class_body
  (init_declaration "init" @name) @definition.init)

(enum_class_body
  (init_declaration "init" @name) @definition.init)

(class_body
  (deinit_declaration "deinit" @name) @definition.deinit)

(enum_class_body
  (deinit_declaration "deinit" @name) @definition.deinit)

(class_body
  (subscript_declaration "subscript" @name) @definition.subscript)

(enum_class_body
  (subscript_declaration "subscript" @name) @definition.subscript)

(class_body
  (property_declaration
    name: (pattern
      bound_identifier: (simple_identifier) @name)) @definition.property)

(enum_class_body
  (property_declaration
    name: (pattern
      bound_identifier: (simple_identifier) @name)) @definition.property)

(enum_class_body
  (enum_entry
    name: (simple_identifier) @name) @definition.case)

; ---- the requirements of a protocol

(protocol_body
  (protocol_function_declaration
    name: (simple_identifier) @name) @definition.method)

(protocol_body
  (protocol_property_declaration
    name: (pattern
      bound_identifier: (simple_identifier) @name)) @definition.property)

(protocol_body
  (init_declaration "init" @name) @definition.init)

(protocol_body
  (subscript_declaration "subscript" @name) @definition.subscript)

(protocol_body
  (associatedtype_declaration
    name: (type_identifier) @name) @definition.associatedtype)

; ---- functions: everywhere else

(function_declaration
  name: (simple_identifier) @name) @definition.function

; ---- variables: at the top of a file, and nowhere else

(source_file
  (property_declaration
    name: (pattern
      bound_identifier: (simple_identifier) @name)) @definition.variable)
