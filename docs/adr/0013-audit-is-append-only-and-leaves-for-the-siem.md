# ADR-0013: Audit is append-only, hash-chained, and leaves for the SIEM — the record is written before the effect

- **Status:** Accepted (2026-12-13)
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Relates to:** ADR-0002 D2 (the pipeline), ADR-0005 (scope), ADR-0007 D3 (structured
  commands), ADR-0012 D6 (proposals), seiva ADR-0043 (append-only audit), ADR-0013
  (admin mutation audit), delonix ADR-0025 (the engine's own audit log).

## Context

This product is the place where a person acquires the ability to change infrastructure they
could not otherwise reach. The audit log is therefore not a compliance checkbox, it is the
thing that makes granting that ability defensible. It has one reader who matters: a person
reconstructing an incident, months later, who was not there.

## Decision

### D1. One record per intent, written before the effect, completed after

The pipeline (ADR-0002 D2, step 5) writes the record **before** the handler runs, with
`outcome: pending`, and patches the outcome in afterwards. A command that panicked halfway
through leaves `pending` forever, which is a fact worth having and is exactly the state a
post-write log loses.

A record carries: time, actor (user or service identity, and the session), source address and
user agent, organisation, project, environment, the **structured command** (leaf plus named
arguments, secret-shaped values redacted by the ADR-0012 D4 module, with a `redacted: n`
count), the object path, the authorization decision and the rule that produced it, the
admission decision, the outcome, the duration, and the correlation id that ties it to the job,
the event stream and the engine's own audit entry on the node.

### D2. Append-only, hash-chained, and separable

No `UPDATE` beyond the outcome patch, no `DELETE` before the retention date, enforced by table
privileges and not only by intent (seiva ADR-0043). Each record carries the hash of the
previous one for its organisation, so a gap or an alteration is detectable rather than merely
forbidden. The chain head is published to the SIEM periodically, which is what makes tampering
detectable even by someone who owns the database.

Audit retention is independent of ledger retention and defaults to 400 days.

### D3. Reads are audited where reads are the sensitive act

Not every `GET` — that is how an audit log becomes unreadable. Specifically: opening a
terminal session, reading a log stream, exporting data, listing secrets' *names*, a platform
administrator entering an organisation (ADR-0004 D5), and every model-facing Read call
(ADR-0012 D3). The rule is that an access which would appear in an incident report is
recorded.

### D4. The customer reads their own audit log, in the product

Filterable by actor, environment, project, outcome, and by *destructive only*. Because
commands are structured (ADR-0007 D1), the questions are queries rather than greps: *who ran a
destructive leaf against `ao-luanda-1` last month*, *every action by this API key*, *every
terminal session into production*. The terminal transcript of an `exec` session (ADR-0007 D4)
is linked from its record and is treated as secret-bearing data: encrypted at rest, and its
own retrieval is itself audited.

### D5. Export to the SIEM is a first-class, backpressure-aware sink

Syslog/CEF, OpenTelemetry logs, and a webhook with the ledger-fencing delivery guarantees of
seiva ADR-0050. The queue is durable: a SIEM that is down for a day must not lose records and
must not block commands. Lag is a visible health metric with an alert, because an audit export
that quietly fell behind is an audit you do not have.

Export is at-least-once with a monotonic sequence per organisation, so the receiver can
deduplicate and detect gaps.

### D6. Audit is scoped, like everything else

An organisation reads its own records and no one else's, through the same scope check
(ADR-0005 D3) and the same RLS (D4). A platform administrator's access to an organisation's
audit is itself a record in **that organisation's** log.

## Alternatives considered and rejected

**Logging to stdout and letting the log pipeline handle it.** Rejected: an audit record that
shares a path with debug output inherits that path's sampling, truncation and retention. It is
a table.

**Writing the record after the effect** (the usual shape, since the outcome is known).
Rejected in D1: it loses exactly the cases that matter.

**Immutable external storage only** (object store with object lock). Attractive for
tamper-evidence, rejected as the primary store because the in-product query of D4 is what
makes the log used day to day. The hash chain plus SIEM export gives the tamper-evidence
without giving up the query; object-lock archival is an additional sink, not the store.

## Consequences

- The audit table is written on the hot path of every command; it is designed for write
  throughput with a monthly partition and a covering index for the four queries in D4.
- Hash chaining serialises writes per organisation. That is acceptable at this product's write
  rate and is measured before release rather than assumed.
- Because the record predates the effect, the log contains attempts that never happened. That
  is a feature, and the UI labels them as such.
