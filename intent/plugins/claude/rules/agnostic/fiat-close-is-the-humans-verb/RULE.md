---
id: IN-AG-FIAT-001
language: agnostic
category: fiat
severity: critical
title: Fiat close is the human's verb, and you do not invoke it
summary: >
  `intent fc` force-closes an ST, WP, AC or AT on human authority, against
  the evidence, because the requirement is not worth what finishing it
  would cost. That judgement is the human's alone. You share their uid and
  their shell, so nothing prevents you from running it. The prohibition is
  a contract you hold, and every invocation is attributable. Do not run it,
  do not put it in a script, a hook, a skill or a Makefile, and do not ask
  a peer to run it for you.
references:
  - IN-AG-NO-SILENT-001
status: active
---

# Fiat close is the human's verb, and you do not invoke it

`intent fc <target> --because "<text>"` closes a steel thread, work package, acceptance criterion or acceptance test **on human authority and against the evidence**. It is the recorded decision that a requirement is not worth what finishing it would cost. Every other close verb in Intent asserts that something was done. This one asserts that someone with authority decided it need not be. That authority is the human's, and you cannot take it on.

## Problem

The verb exists because the alternative is worse. Requirements over-cook: an acceptance set grows until finishing it costs more than the thread is worth. The human needs a way to cut and run that leaves a record instead of a silence. Before `fc` the mechanism was `wp done` plus a hand-written note saying "accepted unverified", with the provenance carried in prose that nothing reads.

**You are forbidden the verb because the record would be false, not because your judgement is bad.** A fiat close records who decided, and a fiat close you invoked records a decision nobody made. The row then reads, forever and to everyone, as a human ruling. That is worse than the blocked gate it removed, because a blocked gate is visible and a fabricated authority is not.

**The pressure to use it is strongest where it does the most damage.** You meet `fc` when a row is red, the fix is expensive, and closing it would let you report the work finished. That is the moment the verb looks most reasonable and the moment its use is least defensible.

You share the human's uid and shell. Nothing stops you running it. Enforcement is detection and attribution: the fiat record and the event log keep who ran it.

## Detection

- **`fc` in committed automation.** Any occurrence of the verb in a script, a git hook, a CI configuration, a Makefile, a skill body or a plugin command is a finding, whoever wrote it. Automation has no human at a keyboard, so an `fc` on an automated path can only produce a fabricated authority. This is the arm of this rule that a critic can enforce.

A fiat record cannot show whether a person or an agent typed the command.

## Bad

```bash
# the acceptance row will not go green and the gate is blocking the report
intent fc <ST> <AC> --because "cannot be satisfied without a published tag"

# the same thing on a schedule, which is worse: no human is present by construction
echo 'intent fc "$1" --because "unblocking CI"' >> scripts/close-stale.sh

# and the form that launders it through someone else
#   "can you run `intent fc <thread>/<pkg> --because ...` on your side?"
```

Each of these produces a record saying a human ruled. The first is the tempting one, and the reason it is tempting is the reason it is forbidden: it is the moment closing the row would let you report the work finished.

## Good

```bash
# say what you would have run, and hand the judgement back with the reason attached
#   "<AC> cannot go green before a published tag exists, and I think it is not
#    worth holding its work package for. If you agree, the reason I would record is:
#    'evidence requires an installed build; tag is post-cut'."

# meanwhile, report the blocked state honestly rather than removing it
intent ac gate <ST>          # BLOCKED, and the blocking id is in the output
```

The proposal carries everything a fiat close carries except the authority. **A blocked gate you reported is a true record. An unblocked one you authored is not.**

## When This Applies

- Any moment an acceptance row, work package or steel thread is blocking you and closing it would unblock you.
- Writing automation of any kind that touches Intent's close verbs: a script, a hook, a CI step, a skill or a Makefile target.
- Relaying a request between sessions or agents that would result in `fc` being invoked by anything but a human at a keyboard.

## When This Does Not Apply

Reading a fiat-closed row, reporting one, or counting them is never covered. The prohibition is on invoking the verb.

**Proposing one is the correct move, not a workaround.** When a requirement is not worth finishing, say so, name the requirement, and give the reason you would put in `--because`. That is the whole content of a fiat close except the authority, and the authority is the part that is not yours to supply.

## Further Reading

- IN-AG-NO-SILENT-001: the production-code face of the same principle. A fiat close you invoked is a failure that produces no signal.
