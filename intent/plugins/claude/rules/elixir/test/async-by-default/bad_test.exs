# EXPECTED: passes
# BAD PRACTICE: test module without `async: true` for stateless logic.
Mix.install([])

ExUnit.start(autorun: true)

defmodule AsyncByDefaultBadTest do
  use ExUnit.Case

  defmodule Math do
    def add(a, b), do: a + b
    def mul(a, b), do: a * b
  end

  test "adds two numbers" do
    assert Math.add(1, 2) == 3
  end

  test "multiplies two numbers" do
    assert Math.mul(3, 4) == 12
  end
end
