# EXPECTED: passes
# BAD PRACTICE: Process.sleep used to synchronise with an async cast.
Mix.install([])

ExUnit.start(autorun: true)

defmodule NoProcessSleepBadTest do
  use ExUnit.Case, async: true

  defmodule Counter do
    use GenServer

    def start_link(initial), do: GenServer.start_link(__MODULE__, initial)
    def increment(pid), do: GenServer.cast(pid, :increment)
    def value(pid), do: GenServer.call(pid, :value)

    @impl true
    def init(initial), do: {:ok, initial}

    @impl true
    def handle_cast(:increment, n), do: {:noreply, n + 1}

    @impl true
    def handle_call(:value, _from, n), do: {:reply, n, n}
  end

  test "counter increments after async cast (sleep-to-synchronise antipattern)" do
    {:ok, pid} = Counter.start_link(0)
    Counter.increment(pid)
    Process.sleep(50)
    assert Counter.value(pid) == 1
  end
end
