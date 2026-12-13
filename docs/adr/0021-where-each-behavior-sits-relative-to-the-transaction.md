# ADR-0021: Where each behavior sits relative to the transaction — audit outside, effect inside, and a command that describes itself

- **Status:** Accepted (2026-12-13) — **refines ADR-0002 D2**, which fixed the seven behaviors
  and their order but said nothing about the transaction boundary. One of the two things it
  changes is an ordering mistake found by writing the test.
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Relates to:** ADR-0002 D2 (the bus is the only writer), ADR-0005 (authorization),
  ADR-0013 (audit), ADR-0014 (admission), ADR-0020 (the five layers), seiva ADR-0020
  (command bus and pipeline behaviors), seiva ADR-0011 (durable idempotency), seiva ADR-0019
  (fail-closed authorization).

## Context

Slice 0.3 wired the bus, and Seiva's own ADR-0020 turned out to have already made the
decision this one extends: its behaviors are split by the transaction boundary —
`Trace → Authorize → Validate` outside, `Transactional{ Idempotent → handler → outbox }`
inside — and it says that split *is the whole point*, because some steps must reject early
and cheaply while others must commit atomically with the mutation.

ADR-0002 D2 listed this product's seven behaviors in order and placed none of them relative
to that boundary. Writing the pipeline made two consequences unavoidable.

**First, an audit record written inside the transaction does not survive a failure.**
ADR-0013 D1 promises that the record is written *before* the effect, with the outcome patched
in after, so "a command that crashed mid-effect still leaves a record". If the insert is in
the command's transaction, the rollback that follows a failed handler erases it. The promise
and the placement contradict each other, and the promise is the one worth keeping.

**Second, the order in ADR-0002 D2 loses refusals.** It put audit at step 5, after
authorization and admission. A command refused by authorization therefore produced *no audit
record at all* — and "who tried to delete production last month" is the question an audit log
exists to answer. ADR-0013 D1 even lists the authorization decision and the rule that produced
it as fields of the record, which is impossible if the record is only written once the
decision was `allow`.

Both were found by writing `the_chain_runs_in_the_order_adr_0021_fixed`, not by review.

## Decision

### D1. The order, and it is not configurable

```text
Trace → RequireIdentity → Audit{ Authorize → Validate → Admit
                                → Transactional{ Idempotent → handler → outbox } }
```

- **Trace** (Seiva's `Instrument`) and **RequireIdentity** are outside everything: a call with
  no authenticated caller has no organisation, so there is nothing to scope a transaction to
  and nobody to attribute a record to. It is refused at the edge, and the *surface* records it
  as an authentication failure (ADR-0013 D3) rather than as an entry in an organisation's log
  that no organisation owns.
- **Audit wraps everything that can refuse.** This is the correction. `begin` commits on its
  own before anything else runs; `finish` patches the outcome afterwards.
- **Authorize → Validate → Admit** are pre-transaction, in Seiva's sense: reject early, open
  nothing. Authorize before Validate is deliberate — a caller who may not touch an object
  should not learn, from the error, whether their payload was well-formed.
- **Transactional** opens the unit of work under the caller's tenant scope, and
  **Idempotent → handler → outbox** commit together or not at all (seiva ADR-0011).

The composition lives in exactly one function. A builder that let a call site reorder or omit
a step would be a way to dispatch an unauthorized command, spelled as configuration.

### D2. The audit sink must not join the caller's transaction

It is a port with two methods (`begin`, `finish`) precisely so that the record outlives the
thing it records. An implementation that enlists in the ambient transaction would silently
undo D1 while every test still passed, so the obligation is written on the trait and the
position is enforced by the pipeline.

Two consequences accepted on purpose:

- **An audit sink that is down stops the command.** An action nobody can account for does not
  happen here. The availability of the sink is therefore an operational concern with an alert
  (ADR-0017 D3), not a reason to make the write best-effort.
- **A failure to patch the outcome does not fail a successful command.** The record stays
  `pending`, which is visible and queryable, and the caller is told the truth about their
  command rather than a lie about the log.

### D3. A command describes itself, or it does not compile

Authorization, admission and audit all need the same three facts: what the command is, what
object it acts on, and whether it destroys something. Rust has no reflection, and deriving
them from a type name is how a rename silently drops a permission check.

So every command implements `Described` (`name`, `object`, `effect`, named `arguments`) and
Seiva's `Validated`. Both are bounds on `Bus::send`, which makes forgetting a compile error
rather than a gap discovered in an incident.

`Effect::Destroy` is separate from `Effect::Mutate` because ADR-0005 D5 hangs a different rule
on it — an explicit grant and a re-authentication.

### D4. A refusal and a failure are different outcomes

`Refused` is somebody who was not allowed; `Failed` is something that broke. Collapsing them
into "error" would make the audit log answer neither question well.

### D5. The frame lives in `crates/platform`, and it names no context

The bus, its behaviors and its ports (`ScopeCheck`, `Admission`, `AuditSink`) are one crate
that depends on Seiva and on nothing of ours. Contexts, surfaces and the composition root may
name it; `domain` may not — a domain that knows about dispatch is not a domain. The layer gate
(ADR-0020 D4) enforces both directions.

This is the `shared/platform` shape `delonix-360` already arrived at, reused rather than
rediscovered.

### D6. The gate for this slice is ours, because the one named was a different tool

The build order said the gate was Seiva's BOLA lint (`cargo seiva lint`). Reading it showed it
is the zero-trust **module manifest** check (`[[uses]]`/`[[allow]]`), which needs module
manifests this product does not have until contexts have code. It becomes applicable at slice
1.1 and is wired then.

What is enforceable today, and is the real content of the rule, is `scripts/bus_gate.py`:
**nothing calls a command handler directly.** Only `crates/platform/src/**` composes handlers,
and only a `tests/` directory drives one on purpose. A direct `handler.handle(cmd)` anywhere
else skips identity, authorization, validation, admission, audit and the transaction in one
line that looks perfectly reasonable in a diff.

## Alternatives considered and rejected

**Audit inside the transaction, for atomicity** — the record and the effect commit together or
not at all. It is the tidier invariant and it is the wrong one: it means the only commands
that leave a trace are the ones that worked, and an audit log of successes is a changelog.

**Best-effort audit** (log the failure, let the command through). Rejected in D2: it makes the
guarantee probabilistic exactly when the system is unhealthy, which is when the record matters
most.

**Deriving the descriptor with a macro** instead of D3's hand-written impl. Rejected for now:
a derive would have to guess the object path, which is the field most worth thinking about.
Revisit once fifty commands exist and the pattern is evident.

**Letting each surface compose its own chain**, so a read-only surface could skip audit.
Rejected: the reason to skip a step is always local and always reasonable, and the sum of them
is a product with no guarantees.

## Consequences

- Two audit writes per command instead of one. At this product's write rate that is
  affordable, and it is measured before release rather than assumed.
- `Bus::send` takes `Option<Caller>` rather than `Caller`. Making absence unrepresentable
  would push the refusal out to every surface, where it would be written four times and
  forgotten once.
- Every command costs two small impls. That is the price of having authorization, admission
  and audit work without reflection, and it is paid where a reviewer can see it.
