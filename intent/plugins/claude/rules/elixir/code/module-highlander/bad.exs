# EXPECTED: passes
# BAD PRACTICE: each module carries its own email-validation regex.
Mix.install([])

defmodule ModuleHighlander.BadExample do
  @moduledoc false

  defmodule Accounts do
    # Original, stricter regex
    def valid_email?(s) when is_binary(s) do
      Regex.match?(~r/^[^@\s]+@[^@\s]+\.[^@\s]+$/, s)
    end

    def valid_email?(_), do: false
  end

  defmodule Webhooks do
    # Forked copy: looser regex, nobody remembers why
    def valid_email?(s) when is_binary(s) do
      Regex.match?(~r/^\S+@\S+$/, s)
    end

    def valid_email?(_), do: false
  end
end

alias ModuleHighlander.BadExample, as: B

# The drift is observable: Accounts says "no", Webhooks says "yes"
false = B.Accounts.valid_email?("a@b")
true = B.Webhooks.valid_email?("a@b")

true = B.Accounts.valid_email?("alice@test.com")
true = B.Webhooks.valid_email?("alice@test.com")

IO.puts("module-highlander: bad example ran (antipattern: see RULE.md)")
