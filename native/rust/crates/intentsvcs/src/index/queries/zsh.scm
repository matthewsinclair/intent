; Intent's symbol query for zsh (issue I8b20ee7, hv decision 222). A zsh script
; is shell to the index, and it parses with tree-sitter-zsh 0.64.3, which ships
; a highlight query and no tags query. This query names what shell.scm names,
; in the zsh grammar's own nodes, so a zsh script gives the rows that a bash
; script gives. The capture vocabulary is stated in rust.scm and read by
; `index::symbols` for every language. This file uses only these captures:
;   @definition.function  a function, in each of its forms
;   @definition.variable  a variable that the file declares or assigns at its
;                         top level
;   @reference.call       a command's name, as a call
;   @name                 the row's name

; ---- definitions

; `name() {`, `function name {`, `function name() {`, and the one-line
; `name() { cmd }` with no `;` before its brace.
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

; `export name=value`, `readonly name=value` and `typeset -A name=(...)` at the
; top level.
(program
  (declaration_command
    (variable_assignment
      name: (variable_name) @name) @definition.variable))

; `export name`, `readonly name` and `typeset -A name` at the top level, with
; no value. The zsh grammar gives each name as a word, as it gives each option,
; so a word that starts with `-` or `+` is an option and not a name.
(program
  (declaration_command
    argument: (word) @name @definition.variable
    (#not-match? @name "^[-+]")))

; ---- references

; Each command, by the name that runs it: a function of this file or another,
; a builtin, or a program. A name that a variable gives (`$cmd args`) is not a
; word, so it is not a row.
(command
  name: (command_name
    (word) @name)) @reference.call
