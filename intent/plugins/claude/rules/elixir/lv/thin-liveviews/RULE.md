---
id: IN-EX-LV-003
language: elixir
category: lv
severity: warning
title: "Thin LiveViews: delegate domain logic to the domain"
summary: >
  LiveViews are coordinators. They assign state, dispatch events to domain
  functions, and update assigns from the result. No business logic, no
  aggregation queries, no data transformation that does not belong to the
  view.
principles:
  - thin-coordinator
  - pfic
applies_to:
  - "lib/**/live/**/*.ex"
references:
  - IN-AG-THIN-COORD-001
  - IN-AG-PFIC-001
related_rules:
  - IN-EX-PHX-001
  - IN-EX-LV-001
status: active
---

# Thin LiveViews: delegate domain logic to the domain

LiveViews coordinate: parse the event, call the domain, update assigns. `IN-EX-PHX-001` applies, plus per-session state.

## Problem

Failure modes when LiveViews fatten:

1. **Domain logic invisible to non-LiveView callers.** A `handle_event("publish", ...)` that computes "is this publishable?" inline duplicates logic that Oban workers, controllers, and mix tasks all need. The workaround is usually copy-paste. The rule ends up in three places.
2. **Testable only through LiveViewTest.** Business logic inside `handle_event/3` can only be tested by simulating the event. The same logic as a domain function is testable by calling it directly, with real inputs and real expected outputs.
3. **Assign explosion.** LiveViews that do aggregation queries (`total_spend`, `active_users_by_role`, etc.) end up with 20 assigns because every stat lives in the view. The socket is carrying the data model instead of rendering it.

The discipline is identical to controllers: parse the event, call the domain, update assigns from the result, render. A handler that does more than parse, call, render does too much.

## Detection

Signals:

- A `handle_event/3` that does more than parse, call, render.
- `if`, `case`, or `cond` on domain state inside a `handle_event` to decide what to update.
- Aggregation queries (`Repo.aggregate/3`, `Ash.Query.aggregate(...)`) inside `mount/3` or `handle_info/2`.
- Data transformation (group-by, pivot, percentile) in the LiveView's helpers.
- `Ash.*` calls in the LiveView (`IN-EX-ASH-001`).

**No greppable proxy is authoritative for this rule.** The structural signal: "would an Oban worker or a controller need this same logic?"

## Bad

Inline:

```elixir
@impl true
def handle_event("publish", %{"id" => id}, socket) do
  post = MyApp.Content.get_post!(id, actor: socket.assigns.current_user)

  if post.status == :draft and post.word_count > 100 do
    {:ok, updated} =
      MyApp.Content.update_post(post, %{status: :published, published_at: DateTime.utc_now()})

    Notifications.notify_subscribers(updated)
    Analytics.track("post_published", id: updated.id)

    {:noreply, stream_insert(socket, :posts, updated)}
  else
    {:noreply, put_flash(socket, :error, "Cannot publish")}
  end
end
```

Concerns inline: read, validate, update, notify, track. A mix task needing to publish posts cannot reuse any of this.

## Good

Inline:

```elixir
@impl true
def handle_event("publish", %{"id" => id}, socket) do
  case MyApp.Content.publish_post(id, actor: socket.assigns.current_user) do
    {:ok, post} ->
      {:noreply, stream_insert(socket, :posts, post)}

    {:error, reason} ->
      {:noreply, put_flash(socket, :error, humanise(reason))}
  end
end
```

The handler is coordination only. `MyApp.Content.publish_post/2` does validation, update, notification, and analytics, and any Oban worker or mix task can call it.

## When This Applies

- Every LiveView event handler, `handle_info/2`, and `mount/3`.
- A LiveView that runs domain queries beyond what it needs to render.
- A LiveView that branches on domain state to decide a business outcome.

## When This Does Not Apply

- **Presentational computation.** `format_currency/1`, `status_badge_class/1`, `active_tab_class/2`: helpers that format rendered output. These live in the LiveView or a component module.
- **Navigation and flash orchestration.** `push_patch`, `push_navigate`, `put_flash` are LiveView-specific response mechanisms. Orchestrating them in handlers is coordination, not business logic.
- **Effectively-stateless components.** A tiny LiveView that is really a live component with a bit of session state may not have enough logic to move; leave it alone.

## Further Reading

- `IN-AG-THIN-COORD-001`: the agnostic principle.
- `IN-AG-PFIC-001`: the LiveView is the impure coordination; the domain holds the pure logic.
- `IN-EX-PHX-001`, thin controllers: the controller-layer equivalent.
- `IN-EX-LV-001`, two-phase mount: the related LiveView-lifecycle rule.
