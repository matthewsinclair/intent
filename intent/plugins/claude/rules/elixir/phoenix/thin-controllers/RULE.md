---
id: IN-EX-PHX-001
language: elixir
category: phoenix
severity: warning
title: Thin Phoenix controllers
summary: >
  Controllers parse params, call the domain, render. No business logic, no
  data transformation beyond what the template needs, no conditional branching
  on domain state. An action that does more than parse, call, render holds
  logic that belongs in the domain.
principles:
  - thin-coordinator
  - pfic
applies_to:
  - "lib/**/controllers/**/*.ex"
references:
  - IN-AG-THIN-COORD-001
  - IN-AG-PFIC-001
related_rules:
  - IN-EX-ASH-001
  - IN-EX-LV-003
status: active
---

# Thin Phoenix controllers

A controller action is a shell: read the request, call the domain, render the response. When the shell grows conditional logic, domain rules start living in the web layer. Business logic in controllers is invisible to every non-HTTP caller (Oban jobs, mix tasks, GraphQL resolvers, other controllers), because it is encoded as an HTTP request/response shape, not as a domain contract.

## Problem

Failure modes when controllers fatten:

1. **Invisible business logic.** A controller that computes "is this post publishable?" inline means that a non-controller caller (Oban worker, CLI, GraphQL) has to re-compute it. Two copies of the rule; two places to fix when the rule changes.
2. **Policy duplication.** A controller that checks `if user.role == :admin do ...` before calling the domain either duplicates Ash policies (if the domain has them) or installs policies in the wrong place (if it doesn't). Ash policies live on the resource; if the controller is doing authorisation, the policy is wrong or missing.
3. **Untestable flow.** A long controller action mixes parameter parsing, business logic, error handling, and response shaping. A test that covers the business logic has to go through the full HTTP request/response stack. The same logic in a domain function is tested directly.

Controllers should be ugly in exactly one way: they talk to HTTP. Everything else belongs in the domain.

## Detection

Signals:

- A controller action that does more than parse, call, render.
- `if`, `case`, or `cond` on domain state (role, status, visibility) inside a controller action.
- A controller action calling more than one domain function and coordinating between the results.
- `Ash.*` calls inside a controller (see `IN-EX-ASH-001`).
- Computed values (totals, filters, derived state) being built in the controller before rendering.

**No greppable proxy is authoritative for this rule.** The structural signal: "would a non-HTTP caller (Oban, CLI, GraphQL) need this logic too?"

## Bad

Inline:

```elixir
def create(conn, %{"order" => params}) do
  # validate
  if params["amount"] > 1000 and conn.assigns.current_user.role != :admin do
    conn |> put_flash(:error, "Too high") |> redirect(to: ~p"/orders/new")
  else
    # charge, log, notify: all inline
    case Payments.charge(params) do
      {:ok, receipt} ->
        order = Repo.insert!(%Order{amount: params["amount"], receipt: receipt.id})
        MyApp.Mailer.deliver(order_confirmation(order))
        Analytics.track("order_created", order_id: order.id)
        redirect(conn, to: ~p"/orders/#{order.id}")

      {:error, reason} ->
        conn |> put_flash(:error, inspect(reason)) |> redirect(to: ~p"/orders/new")
    end
  end
end
```

Concerns in one action: validation, payment, persistence, notification, analytics. None of these is HTTP-specific.

## Good

Inline:

```elixir
def create(conn, %{"order" => params}) do
  case MyApp.Orders.place_order(params, actor: conn.assigns.current_user) do
    {:ok, order} ->
      redirect(conn, to: ~p"/orders/#{order.id}")

    {:error, {:validation, reason}} ->
      conn |> put_flash(:error, reason) |> redirect(to: ~p"/orders/new")

    {:error, {:payment, reason}} ->
      conn |> put_flash(:error, "Payment failed: #{inspect(reason)}") |> redirect(to: ~p"/orders/new")
  end
end
```

The controller parses `params`, calls the domain, and shapes the response. All business logic lives in `MyApp.Orders.place_order/2`, where Oban workers and GraphQL resolvers can reuse it.

## When This Applies

- Every controller action. No exceptions for "this one is special".
- Fallback controllers when they are taking on business-logic responsibilities instead of shape normalisation.

## When This Does Not Apply

- **Controllers that are already thin.** `def show(conn, %{"id" => id}), do: render(conn, :show, post: Content.get_post!(id, actor: conn.assigns.current_user))` is the target state; there is nothing to thin.
- **Framework-layer wrapping.** Plugs that wrap every action with authentication, content negotiation, or CORS handling are not business logic; they are framework concerns.
- **Fallback controllers that normalise errors.** A `FallbackController` mapping `{:error, :not_found}` to `put_status(404)` is an orchestration of shape, not business logic.

## Further Reading

- `IN-AG-THIN-COORD-001`: the agnostic principle this rule concretises.
- `IN-AG-PFIC-001`: the controller is the impure coordination; the domain holds the pure logic.
- `IN-EX-ASH-001`, code interfaces only: the Ash-specific rule that keeps controllers clean by construction.
- [Phoenix docs: controllers](https://hexdocs.pm/phoenix/Phoenix.Controller.html): the reference.
