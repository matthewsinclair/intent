---
id: IN-EX-LV-001
language: elixir
category: lv
severity: critical
title: "Two-phase LiveView mount: guard async work with `connected?/1`"
summary: >
  `mount/3` is called twice: once for the static HTML render (disconnected),
  once for the WebSocket (connected). Never subscribe to PubSub, start timers,
  or spawn async work during the static render. Guard every side-effecting
  mount-time operation with `if connected?(socket)`.
applies_to:
  - "lib/**/live/**/*.ex"
references: []
related_rules:
  - IN-EX-LV-003
status: active
---

# Two-phase LiveView mount: guard async work with `connected?/1`

Every LiveView mounts twice. First, Phoenix renders the static HTML on the server, with no live process: this is the disconnected mount. Then the client opens a WebSocket and LiveView mounts again: this is the connected mount. Subscriptions and timers belong in the connected mount.

## Problem

Disconnected mount runs in a short-lived process. A subscription or timer made there dies with it, and a slow call made there runs again on connected mount.

The fix is always the same: guard with `connected?(socket)`. Subscriptions, timers, and async spawns happen once, on the connected phase.

## Detection

Signals:

- `Phoenix.PubSub.subscribe/2` at the top of `mount/3` with no surrounding `if connected?(socket)`.
- `Process.send_after/3` or `:timer.send_interval/2` directly in `mount/3`.
- `Task.async/1`, `Task.start/1`, or `spawn/1` in `mount/3` without the guard.
- A slow external HTTP call in `mount/3` that should be wrapped in `assign_async/3` instead.

**No greppable proxy is authoritative for this rule.** The structural signal: "if this work runs on the disconnected render, is the effect wasted or duplicated?"

## Bad

Inline:

```elixir
@impl true
def mount(_params, _session, socket) do
  # Runs on BOTH disconnected and connected mounts.
  Phoenix.PubSub.subscribe(MyApp.PubSub, "updates:#{socket.assigns.current_user.id}")
  Process.send_after(self(), :tick, 1000)

  items = Stripe.list_charges()  # expensive, runs twice

  {:ok, assign(socket, items: items)}
end
```

## Good

Inline:

```elixir
@impl true
def mount(_params, _session, socket) do
  if connected?(socket) do
    Phoenix.PubSub.subscribe(MyApp.PubSub, "updates:#{socket.assigns.current_user.id}")
    Process.send_after(self(), :tick, 1000)
  end

  {:ok,
   socket
   |> assign_async(:items, fn -> {:ok, %{items: Stripe.list_charges()}} end)}
end
```

Subscriptions and timers are behind the guard. The slow external call runs via `assign_async/3`, which itself only fires on connected mount.

## When This Applies

- Every LiveView `mount/3` that subscribes, schedules, or spawns.
- Any LiveView touching external services during initial load.

## When This Does Not Apply

- **Pure assignment.** `mount/3` that only assigns params or session values does not need the guard.
- **Genuinely bi-phase operations.** A LiveView that intentionally mounts differently on SSR vs WebSocket (rare; almost always a smell).

## Further Reading

- `IN-EX-LV-003`, thin LiveViews: keeping `mount/3` short makes this rule easier to enforce.
- [Phoenix.LiveView: `connected?/1`](https://hexdocs.pm/phoenix_live_view/Phoenix.LiveView.html#connected?/1): the reference.
- [Phoenix.LiveView: `assign_async/3`](https://hexdocs.pm/phoenix_live_view/Phoenix.LiveView.html#assign_async/3): the non-blocking data-loading mechanism.
