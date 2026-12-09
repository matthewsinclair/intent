# EXPECTED: passes
# BAD PRACTICE: nested if/else on struct fields that could be a multi-clause match.
Mix.install([])

defmodule PatternMatchOverConditionals.BadExample do
  @moduledoc false

  def process(user) do
    if user.status == :active do
      if user.role == :admin do
        :allowed
      else
        :denied
      end
    else
      :inactive
    end
  end

  def format(value) do
    cond do
      is_binary(value) -> String.trim(value)
      is_integer(value) -> Integer.to_string(value)
      true -> inspect(value)
    end
  end
end

alias PatternMatchOverConditionals.BadExample, as: B

:allowed = B.process(%{status: :active, role: :admin})
:denied = B.process(%{status: :active, role: :editor})
:inactive = B.process(%{status: :suspended, role: :admin})

"abc" = B.format("  abc  ")
"42" = B.format(42)
":atom" = B.format(:atom)

IO.puts("pattern-match-over-conditionals: bad example ran (antipattern: see RULE.md)")
