; Intent's symbol query for shell (ST4ef9a52, WP 3397c337). tree-sitter-bash
; 0.25.1 ships a highlight query and no tags query, and hv ruled on 2026-12-08
; (design.md, decision (a), choice a1) that Intent writes this one, as it does
; for Rust and Elixir. The capture vocabulary is stated in rust.scm and read by
; `index::symbols` for every language. This file uses only these captures:
;   @definition.function  a function, in each of its three forms
;   @definition.variable  a variable that the file declares or assigns at its
;                         top level
;   @reference.call       a command's name, as a call
;   @name                 the row's name
; A bats file reaches this query with each `@test "..."` header masked to
; spaces, so the body of each test is a brace group of plain bash.
; zsh parses with this grammar too (hv's decision (b), choice b1): a definition
; in a region that the grammar cannot read is in an error node, and the
; reconcile records the file as parse-errors.

; ---- definitions

; `name() {`, `function name {` and `function name() {`.
(function_definition
  name: (word) @name) @definition.function

; `name=value` at the top level of the file.
(program
  (variable_assignment
    name: (variable_name) @name) @definition.variable)

; `a=1 b=2` at the top level: each assignment is a definition.
(program
  (variable_assignments
    (variable_assignment
      name: (variable_name) @name) @definition.variable))

; `export name=value`, `readonly name=value`, `declare -A name=(...)` and
; `typeset name=value` at the top level.
(program
  (declaration_command
    (variable_assignment
      name: (variable_name) @name) @definition.variable))

; `export name`, `readonly name` and `declare -A name` at the top level, with
; no value.
(program
  (declaration_command
    (variable_name) @name @definition.variable))

; ---- references

; Each command, by the name that runs it: a function of this file or another,
; a builtin, or a program. A name that a variable gives (`$cmd args`) is not a
; word, so it is not a row.
(command
  name: (command_name
    (word) @name)) @reference.call
