; The HEEx in an Elixir file (ST4ef9a52, WP 9aa3a24d, hv's extension of choice
; c2). Each `~H` sigil is a HEEx template, which parses with the HEEx grammar
; through tree-sitter's included ranges, so each span stays true. The
; vocabulary is tree-sitter's own for injections: @injection.content, and the
; injection.language and injection.combined properties.
;
; Intent writes this query rather than run the grammar's own, which also names
; regex, SQL and other languages that are not elixir to the index, and sigils
; other than `~H`. Each sigil is a whole template, so each parses alone, and a
; fault in one does not reach the next.
((sigil
  (sigil_name) @_sigil
  (quoted_content) @injection.content)
  (#eq? @_sigil "H")
  (#set! injection.language "heex"))
