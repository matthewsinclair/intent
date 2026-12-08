; Intent's symbol query for HEEx templates (ST4ef9a52, WP 9aa3a24d).
; tree-sitter-heex ships no tags query, and hv's choice c2 (the thread's
; design, decision (c)) is that Intent writes this one. A `.heex` file and a
; `~H` sigil are elixir to the index, so each row that this query names is an
; elixir row. The capture vocabulary is stated in rust.scm and read by
; `index::symbols` for every language. This file uses only these captures:
;   @reference.call  a function component's call, as a call of the function
;   @name            the function's name
;   @qualifier       the module that the call names
; A template defines no symbol. The Elixir in a template's expressions reads
; with elixir.scm, through heex.injections.scm.

; `<.name ...>` and `<Module.name ...>`, as an opening tag or a self-closing
; tag. A local call is level 1, and a call with its module is level 2, as an
; Elixir call is. A closing tag names the same call again, so it is not a row.
; As in elixir.scm, the row's span is the function's name.
(start_component
  (component_name
    (module)? @qualifier
    (function) @name @reference.call))

(self_closing_component
  (component_name
    (module)? @qualifier
    (function) @name @reference.call))
