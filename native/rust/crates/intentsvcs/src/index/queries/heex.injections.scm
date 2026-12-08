; The Elixir in a HEEx template (ST4ef9a52, WP 9aa3a24d, hv's extension of
; choice c2). The code of each expression and each directive parses with the
; Elixir grammar through tree-sitter's included ranges, so each span stays
; true. The vocabulary is tree-sitter's own for injections, as in
; elixir.injections.scm.
;
; Intent writes this query rather than run the grammar's own for two reasons.
; The body of a <script> or a <style> tag is JavaScript or CSS, which HEEx does
; not read as Elixir, but the grammar parses each pair of braces in it as an
; expression. And the grammar's own query parses `<% else %>` alone, which is
; not Elixir, where EEx reads it as a part of its block.

; The code of a block that spans several directives, eg `<%= if @open do %>`,
; `<% else %>` and `<% end %>`, is one Elixir expression. Every part of one
; language that a pattern combines goes into one document, so the parts parse
; together: the part that opens the block or a clause (it ends in `do` or
; `->`), and the part that closes it.
((directive
  [
    (partial_expression_value)
    (ending_expression_value)
  ] @injection.content)
  (#set! injection.language "elixir")
  (#set! injection.combined))

; The grammar reads a part that is only `else`, `catch`, `rescue` or `after` as
; a whole directive. EEx reads it as a part of its block, and so does Intent.
((directive (expression_value) @injection.content)
  (#match? @injection.content "^\\s*(else|catch|rescue|after)\\s*$")
  (#set! injection.language "elixir")
  (#set! injection.combined))

; A directive that is whole, eg `<%= render_slot(@inner_block) %>`.
((directive (expression_value) @injection.content)
  (#not-match? @injection.content "^\\s*(else|catch|rescue|after)\\s*$")
  (#set! injection.language "elixir"))

; An expression among a tag's attributes (`{@rest}`), as an attribute's value
; (`class={@class}`, `:if={@show}`), or in the body of a template, a
; component or a slot.
([
  (start_tag (expression (expression_value) @injection.content))
  (self_closing_tag (expression (expression_value) @injection.content))
  (start_component (expression (expression_value) @injection.content))
  (self_closing_component (expression (expression_value) @injection.content))
  (start_slot (expression (expression_value) @injection.content))
  (self_closing_slot (expression (expression_value) @injection.content))
  (attribute (expression (expression_value) @injection.content))
  (special_attribute (expression (expression_value) @injection.content))
  (fragment (expression (expression_value) @injection.content))
  (component (expression (expression_value) @injection.content))
  (slot (expression (expression_value) @injection.content))
]
  (#set! injection.language "elixir"))

; An expression in the body of a tag, except a <script> or a <style> tag.
((tag
  (start_tag (tag_name) @_tag)
  (expression (expression_value) @injection.content))
  (#not-any-of? @_tag "script" "style")
  (#set! injection.language "elixir"))
