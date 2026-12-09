# EXPECTED: passes
# BAD PRACTICE: shape-only assertions on a fallible function's return.
Mix.install([])

ExUnit.start(autorun: true)

defmodule StrongAssertionsBadTest do
  use ExUnit.Case, async: true

  defmodule UserService do
    @moduledoc false

    defstruct [:id, :name, :role]

    def fetch(id) when is_integer(id) do
      %__MODULE__{id: id, name: "Default", role: :viewer}
    end
  end

  test "fetch/1 returns a user (shape-only antipattern)" do
    user = UserService.fetch(42)

    # Each of these passes even if role were :banned, name were "", or id were wrong.
    assert is_struct(user, UserService)
    assert is_integer(user.id)
    refute is_nil(user.role)
  end
end
