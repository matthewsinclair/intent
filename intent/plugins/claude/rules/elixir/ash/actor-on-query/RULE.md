---
id: IN-EX-ASH-002
language: elixir
category: ash
severity: warning
title: Set actor on query/changeset, not on action call
summary: >
  Pass `actor: current_user` when building the query or changeset
  (`Ash.Query.for_read(...)`, `Ash.Changeset.for_create(...)`), not on the
  terminal `Ash.read!/2` or `Ash.create!/2` call. Code interfaces handle this
  correctly; manual pipelines often do not.
applies_to:
  - "lib/**/*.ex"
references: []
related_rules:
  - IN-EX-ASH-001
status: active
---

# Set actor on query/changeset, not on action call

Set the actor where the query or changeset is built, not on the call that runs it. Ash's own usage rules say: "Always set the actor on the query/changeset/input, not when calling the action".

## Problem

Preparations, changes and validations run when `for_read`/`for_create` builds the query or changeset. If the actor is not set then, they see a nil actor. Code interfaces set it at build time.

## Detection

Signals:

- `Ash.read!(query, actor: user)` or `Ash.create!(changeset, actor: user)` at the terminal call site, where `query` or `changeset` was built without `actor:`.
- `Ash.Query.for_read(Resource, :name, %{}) |> Ash.read!(actor: user)`: the actor goes inside `for_read`.

**No greppable proxy is authoritative for this rule.** The structural signal: "was the actor present when the query or changeset was built?"

## Bad

```elixir
MyApp.Content.Post
|> Ash.Query.for_read(:read, %{})
|> Ash.read!(actor: current_user)
```

## Good

```elixir
MyApp.Content.Post
|> Ash.Query.for_read(:read, %{}, actor: current_user)
|> Ash.read!()

# A code interface sets the actor at build time.
MyApp.Content.list_posts!(actor: current_user)
```

## When This Applies

- A manual `Ash.Query.for_read` or `Ash.Changeset.for_create`/`for_update`/`for_destroy` pipeline.
- A service-layer function that builds a query and passes it on.

## When This Does Not Apply

- A domain code interface (`MyApp.Content.list_posts!(actor: current_user)`). It sets the actor at build time.
- A public action with no policy and no actor-dependent calculation.
- A system job that passes `authorize?: false`.

## Further Reading

- Ash usage rules, `deps/ash/usage-rules/authorization.md`: the source of this rule, with the same Good and Bad.
- `IN-EX-ASH-001`, code interfaces only: the related rule.
- [Ash Framework: policies and actors](https://hexdocs.pm/ash/policies.html)
