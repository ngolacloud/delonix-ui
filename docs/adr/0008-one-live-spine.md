# ADR-0008: One live spine — every moving thing is a resumable stream over a single mechanism, and the console never polls

- **Status:** Accepted (2026-12-13)
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Relates to:** ADR-0002 D5 (long work is a job), ADR-0003 (three transports),
  ADR-0007 (the terminal), ADR-0009 (the console), seiva ADR-0031 (native realtime WS/SSE),
  ADR-0046 (typed event contract), ADR-0021 (in-process event bus),
  `@dxjs/transport` (LiveSource: SSE reconnect/backoff/resume), `@dxjs/k8s` (watch store with
  a `resourceVersion` resume cursor), `@dxjs/logs`, `@dxjs/terminal`.

## Context

Six things move at once in this product: container and node state, logs, metrics, job
progress, terminal output, and fleet events. Built separately, that is six reconnection
strategies, six authentication paths, six ways to lose a message on a flaky link, and a
console that opens twenty sockets on a fleet page.

dxjs already decided the client half: `@dxjs/transport` gives a `LiveSource` with reconnect,
backoff and **resume**, and `@dxjs/k8s` already models the resume cursor the Kubernetes way
(`resourceVersion`, ADDED/MODIFIED/DELETED). Seiva already decided the server half:
ADR-0031 (native realtime) and ADR-0046 (a typed event contract).

## Decision

### D1. One mechanism: server-sent events, multiplexed, with a cursor

One SSE connection per browser tab carries every subscription that tab holds, each tagged with
a subscription id. WebSocket is used for exactly one thing — the container `exec` PTY of
ADR-0007 D4 — because that one is genuinely bidirectional and byte-oriented. Everything else
is a server-to-client stream of typed events, and SSE survives proxies, needs no upgrade
negotiation, and resumes by specification.

**Every stream carries a cursor**, and every reconnect resumes from it. A gap that cannot be
resumed (the cursor has aged out) is reported to the UI as a **gap**, which re-reads the
snapshot — it is never silently stitched over. A log viewer that quietly drops ninety seconds
during a reconnect is worse than one that says it dropped them.

### D2. Snapshot then delta, always in that order, from the same transaction

A subscription opens with a snapshot carrying the cursor it was taken at, followed by deltas
from exactly that cursor. No "list, then watch, and hope nothing happened in between" — that
race is how a deleted container stays on a dashboard for an hour.

### D3. Events are typed, versioned and generated for both sides

The event contract (seiva ADR-0046) is the source; the TypeScript types the console consumes
are **generated** from it, not written twice. An unknown event type is ignored by an older
console without breaking the stream; a removed event type is a breaking change with a
deprecation window. The CI gate is that the generated client types are committed and match.

### D4. Fan-out is the server's problem, and it is bounded

Forty environments with a thousand containers is not forty thousand streams. The server
subscribes **once per environment** to the node's event source and fans out in process; the
browser subscribes to a *view* (this project's workloads, this environment's nodes), and the
server computes the delta for that view. Per-connection and per-organisation limits on
subscriptions, event rate and bytes are enforced (`seiva-ratelimit-redis`, per-route load
control of seiva ADR-0026) — a single tab cannot make the server read a fleet's logs.

Backpressure is explicit: a slow consumer gets **coalesced state** (latest wins per object)
and an explicit *dropped n* marker on append-only streams like logs, never an unbounded
server-side buffer. The product degrades by telling the truth about what it skipped.

### D5. Authorization is re-checked on the stream, not only at subscribe

A grant revoked while a stream is open closes that stream within one heartbeat. Each event is
filtered against the subscriber's scope at fan-out time, by the same scope check as everything
else (ADR-0005 D3) — a stream is not a place where authorization was done once, long ago.

### D6. An asynchronous environment has the same shape, with honest timestamps

For a disconnected site (ADR-0003 D2, ADR-0016) the spine delivers the same typed events; they
simply arrive in a batch, hours late, each carrying the time it happened at the site **and**
the time it arrived here. The console renders both, and marks the environment with its data
age. One event model, three latencies.

## Alternatives considered and rejected

**Polling on a timer.** Simple, and it is why consoles in this category feel dead at 5 seconds
and melt a fleet at 1. Rejected.

**WebSocket for everything.** Rejected: no resume semantics without writing them, more proxy
trouble, and a heavier reconnect — for a benefit (bidirectionality) that exactly one feature
needs.

**GraphQL subscriptions.** Rejected: a second query language and a second authorization
surface for the same data, and the N+1 authorization problem over a stream is unpleasant.

**One connection per panel.** Rejected: browsers cap connections, and a fleet dashboard is
thirty panels.

## Consequences

- The snapshot-plus-cursor contract must exist on the engine side for every watchable thing.
  Where it does not, the adapter synthesises it by polling the node at a sane interval and
  emitting deltas — an explicitly marked, second-class mode, listed in the capability matrix
  so the limitation is visible instead of felt.
- Gap reporting makes the UI slightly busier and makes the product trustworthy. That trade is
  deliberate.
- The dxjs side is mostly already built: `LiveSource` for resume, `@dxjs/k8s`'s watch store as
  the model for the generic one, `@dxjs/logs` for the viewer, `@dxjs/terminal` for the stream.
