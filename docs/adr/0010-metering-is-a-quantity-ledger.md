# ADR-0010: Metering is a quantity ledger — cumulative counters, differenced on read, and never a price

- **Status:** Accepted (2026-12-13)
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Relates to:** ADR-0011 (the price book), ADR-0012 (the AI), ADR-0003 (the agent),
  delonix ADR-0129 (native FinOps is the idle-side twin of the regulator — **in draft, not yet
  accepted**, `~/workspaces/ngolacloud/.handoffs/delonix/mcp-finops-20261213/`), delonix
  ADR-0124 (telemetry), delonix ADR-0040 P3 (the engine's Prometheus metrics).

## Context

FinOps that cannot be audited is a dashboard. The number an operator is asked to act on — *this
workload cost 41 000 Kz last month* — has to be reducible, click by click, to a measurement
with a timestamp, or nobody will act on it the second time.

The engine side of this is already designed, in delonix ADR-0129 (draft of 2026-12-13): the
engine publishes **quantities and never a price** (D1) — core-seconds, byte-seconds, GiB-hours,
bytes in and out — into a bounded append-only ledger under the state root, written by a
one-shot sampler with no daemon (D2), with right-sizing findings as deterministic code in a
`DLX-FIN-nnn` family (D3). D6 of that ADR names what it deliberately leaves out: **the fleet,
the market and the bill**. That is precisely this repository's half.

Measured fact that matters for scheduling: the engine already exposes 175 Prometheus series
including CPU and memory per container (delonix ADR-0124's inventory), so this product is not
blocked on ADR-0129 being accepted — it is only blocked on getting *good* data cheaply.

## Decision

### D1. The fleet ledger is this product's ledger, and it holds quantities only

One append-only, month-partitioned table. One row is *(organisation, environment, workload
identity, resource, window start, window end, quantity, unit, source)*. Units are fixed and
dimensionless of money: `core_seconds`, `byte_seconds`, `gib_hours`, `bytes_in`, `bytes_out`,
`gpu_seconds`, `request_count`. A row is never updated and never deleted before its retention
date; corrections arrive as a compensating row with a reason, so the history of what we
believed is itself auditable.

### D2. Cumulative counters, differenced on read

The agent reports cumulative values, never rates — exactly the engine's own choice (ADR-0129
D2). A missed sample then costs **resolution, not correctness**, and a restarted counter is
detected (a decrease) and recorded as a restart rather than as a negative quantity. Rates on a
dashboard are computed at read time from two ledger rows, and the chart's tooltip names those
two samples.

### D3. Three sources, in a fixed order of preference, and the source is on every row

1. **the engine's own FinOps ledger** (ADR-0129 D2) where the node runs an engine that has it;
2. **the engine's Prometheus endpoint** (175 series, per-container CPU and memory) where it
   does not — scraped by the agent locally, at the same cadence, so the link carries a summary
   and not a scrape;
3. **the Kubernetes metrics API / kube-state-metrics** for a `kubernetes` environment this
   engine did not create.

Every row carries which one it came from, and the console shows it (ADR-0009 D4). Sources are
not silently mixed inside one chart: a series whose source changes mid-window is drawn with
the change marked, because a step in a cost graph that is really a change of instrument is the
fastest way to destroy trust in the whole feature.

### D4. Sampling cadence is a decision, and the ledger is bounded from the first migration

60-second samples at the node, rolled up to 5-minute rows on arrival, to hourly after 7 days,
to daily after 90. Raw 5-minute rows: 35 days. Hourly: 400 days. Daily: kept. These are
defaults, per organisation, with a hard ceiling an administrator cannot raise without a
storage estimate shown on the same screen. The engine already learned this one the expensive
way — a metering file without a ceiling is the disk-full incident the feature was meant to
prevent (delonix PR #1320).

The p95 over a 60-second series is what makes right-sizing meaningful: a nightly batch's
footprint at 03:00 is invisible to a memoryless regulator and obvious to a ledger. That is the
single thing the history buys, and it is why the ledger exists at all.

### D5. Idle, allocated and used are three different numbers and are never conflated

- **allocated** — what the declaration asked for (`cpus`, `memory_max`, volume size);
- **used** — what the ledger measured;
- **idle** — allocated minus used, over a window, for a workload that met the idleness test.

A savings claim always names which of the three it is about. "You are wasting 60%" means
*allocated minus p95-used*, stated that way, with the window — never a round number without
its definition.

### D6. The right-sizing findings come from the engine, with stable ids, and we do not invent a second set

Where the engine emits `DLX-FIN-nnn` findings (ADR-0129 D3), this product **displays, groups,
suppresses and tracks** them across the fleet; it does not recompute them with slightly
different thresholds. A finding suppressed here is suppressed with a reason, an owner and an
expiry. Where an environment's engine is too old to emit them, this product computes the same
finding from its own ledger **using the same published thresholds**, labels it as
locally-derived, and stops doing so as soon as the engine can speak for itself.

A fleet-level finding the engine cannot produce by definition — *these three nodes are each
30% used and the workloads fit on two* — is this product's own, in its own `DUI-FIN-nnn`
family, because ADR-0129 D6 placed bin-packing here by name.

## Alternatives considered and rejected

**Scraping Prometheus from the console, centrally.** Rejected: it makes the link carry raw
cardinality, it fails for every NAT'd and disconnected site, and it dies with the console.
The sampler is local and the link carries rollups.

**Storing cost in the ledger.** Rejected, and this is the load-bearing refusal: a price
changes, and a ledger of money is wrong the day the rate card is edited. Quantities are facts;
money is a view over facts and a rate card (ADR-0011).

**A time-series database (Prometheus, Victoria) as the store of record.** Rejected for the
ledger: downsampling policies are lossy by design and this table is a billing input that must
be reproducible months later. TSDB stays for operational metrics (ADR-0017); the ledger is
PostgreSQL, partitioned, boring, and dumpable to CSV.

**Metering per container only.** Rejected: VMs, volumes and egress are where the money is on
an on-premises fleet. The row's *resource* dimension is open from the start.

## Consequences

- This product depends on delonix ADR-0129 being accepted for its best data source, and works
  without it on the second. That dependency is stated in the roadmap rather than discovered.
- The ledger is the biggest table in the product and the only one with an unbounded growth
  shape. It gets its retention, its partition rotation job and its size panel in the same pull
  request that creates it, not later.
- Because quantities are stored and money is derived, re-pricing history after a rate change
  is a recomputation, not a migration — which is what makes ADR-0011 D3 (price-book versions
  with validity windows) implementable at all.
