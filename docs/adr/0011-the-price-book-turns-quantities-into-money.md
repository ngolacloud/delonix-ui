# ADR-0011: The price book turns quantities into money — versioned rates, explicit allocation, and an estimate that says it is an estimate

- **Status:** Accepted (2026-12-13) — the owner's decision of this date: the catalogue lives
  here, and the engine never holds a price.
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Relates to:** ADR-0010 (the ledger), ADR-0012 (the AI), ADR-0005 (projects as the unit of
  cost), delonix ADR-0129 D1 (the engine ships a meter and never a price), delonix guardrail #2.

## Context

The request is explicit: *FinOps activo para acompanhar custo computacional e converter em
custo financeiro*. Two halves. The computational half is ADR-0010. This ADR is the conversion,
and conversion is where FinOps products lose credibility — because the number is produced by
an opaque multiplication nobody can reproduce, in a currency nobody chose, against an
allocation nobody agreed to.

This is also an on-premises fleet in Angola, not a hyperscaler bill. There is no vendor invoice
to reconcile against for a rack in Luanda: the cost of a core-hour is *our* number, derived
from hardware amortisation, energy, bandwidth, licences and the people who keep it running.
The product has to be honest that this is a model, and make the model editable and auditable.

## Decision

### D1. The price book lives here, per organisation, and the engine never sees it

Owner's decision of 2026-12-13. It is the only reading compatible with guardrail #2 and with
delonix ADR-0129 D1, and it is the one that works offline: an air-gapped installation computes
cost with no cloud, no vendor API and no network.

### D2. A rate is a row: resource, unit, rate, currency, validity window, scope

```
core_hour      1 h core        Kz 48,00    2026-01-01 → ∞    environment: ao-luanda-*
gib_hour_ram   1 GiB·h         Kz  6,50    2026-01-01 → ∞    organisation-wide
gib_month_ssd  1 GiB·month     Kz 95,00    2026-01-01 → ∞    environment: ao-luanda-1
egress_gib     1 GiB out       Kz 210,00   2026-01-01 → ∞    organisation-wide
gpu_hour       1 h GPU         Kz 1 400,00 2026-06-01 → ∞    environment: gpu-rack
node_month     fixed, per node Kz 180 000  2026-01-01 → ∞    environment: ao-luanda-1
```

Three rate kinds, and no fourth: **per-quantity** (multiply a ledger row), **fixed periodic**
(a node, a licence, a rack — a cost that exists whether or not anything runs), and
**derived** (energy: kWh × tariff, where the node reports power). A cloud environment's rates
can be imported from a published price list; that is an importer feeding this same table, not
a second mechanism.

Price books are **versioned with validity windows and never edited in place**. Changing a rate
creates a new version from a date; history keeps the rate that was in force when the quantity
was measured. A recomputation of past months with a new rate is an explicit, named action
("re-price 2026-10 under book v4"), is audited, and shows both numbers side by side.

### D3. Fixed cost is allocated by a rule that is written down and shown

The hard half of on-premises FinOps is not the variable cost, it is the 180 000 Kz node that
exists regardless. The rule is explicit, per organisation, chosen from a fixed set:

- **by usage** — share the node's fixed cost across its workloads in proportion to measured
  core-seconds (the default);
- **by allocation** — in proportion to what was *requested*, which charges a team for the
  headroom it reserved and did not use;
- **by even split** across projects present on the node;
- **unallocated** — kept in a visible bucket owned by the platform team.

Whatever the rule, the **unallocated remainder is always shown**. A product that silently
spreads idle capacity across teams teaches them to distrust the number. Idle node capacity is
a platform cost until someone decides otherwise, and the decision is visible.

### D4. Cost rolls up the ADR-0005 tree, and every figure drills down to rows

organisation → project → environment → namespace → workload, plus **labels** as a free
dimension (`cost-centre`, `app`, `customer`), because the tree is how it is governed and
labels are how it is actually sliced. Every figure, anywhere, opens into the ledger rows that
produced it: quantity, unit, rate, rate version, window, source. If a number cannot be opened,
it is a bug.

### D5. Three words, never interchangeable: metered, estimated, forecast

- **metered** — ledger rows × a rate in force. A fact about the past.
- **estimated** — a quantity we did not measure, filled by a documented rule (an environment
  that was unreachable for six hours, a source that is second-class). Always labelled, always
  with the rule named, and counted: *4% of this month's cost is estimated*.
- **forecast** — the future. A stated method (run-rate of the last 7 days, or seasonal where
  there is a year of data), a stated horizon, and a range, never a single confident number.

A budget alert names which of the three tripped it.

### D6. Budgets and showback before chargeback

A budget belongs to a project, has a period, an amount, and thresholds (50/80/100% by default,
and a *forecast to exceed* threshold). Crossing one notifies, and can — only when the project
explicitly opts in — trigger a guardrail action from ADR-0012's catalogue. **No budget ever
stops a workload automatically in the first version**: a cost control that can stop production
is an availability incident with a finance label on it.

Showback (everyone sees their cost) ships first. Chargeback (the number leaves this product
and becomes an invoice) is an **export** to `delonix-360`, which owns invoicing — one direction,
a signed monthly statement, never a second billing engine here.

### D7. Carbon and energy ride the same rails, where the data exists

Where a node reports power draw, kWh is a ledger quantity like any other, and a grid intensity
factor turns it into CO₂e with the same provenance discipline. Where it does not, the panel
says *not measured* — never a modelled default presented as a reading.

## Alternatives considered and rejected

**Prices in the engine, next to the meter.** Rejected: guardrail #2, and delonix ADR-0129 D1
answers it rather than bending it.

**Prices only in `delonix-360`.** Rejected on 2026-12-13: it makes an infrastructure console
depend on a business suite being installed and reachable, which is wrong for a customer who
bought infrastructure and nothing else. 360 remains the place an *invoice* is issued (D6).

**Storing computed cost per sample.** Rejected — ADR-0010's load-bearing refusal. Cost is a
view.

**A single blended rate per environment** ("a node costs X, divide by containers"). Rejected:
it cannot answer the only question that matters — *which workload should I shrink* — and it
makes memory free, which is how a fleet runs out of RAM while the CPU graph looks fine.

## Consequences

- Somebody has to fill the price book, and the product must make that first hour possible: a
  guided setup that asks for hardware amortisation, energy tariff and bandwidth cost, and
  produces a first book with its assumptions written on it. A product that opens on an empty
  rate table has already lost the user.
- Re-pricing history is a batch job over a large table. It is designed as a job (ADR-0002 D5)
  from the start, with progress on the live spine.
- The honest labels in D5 will show that early months are 20% estimated. That is the number
  improving in public, and it is better than a false precision nobody can defend.
