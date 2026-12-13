# ADR-0017: Day two is the product — lifecycle as a tracked operation, alerting on symptoms, and no dashboard without a next action

- **Status:** Accepted (2026-12-13)
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Relates to:** ADR-0002 D5 (long work is a job), ADR-0003 (capability probing),
  ADR-0008 (the live spine), ADR-0010 (metering), ADR-0012 (the AI explains),
  delonix ADR-0119 (day two for a fleet), ADR-0118 (site recovery), ADR-0120 (what authorises
  destroying a backup), ADR-0124 (telemetry from a source to a destination).

## Context

Creating a cluster is the demo. Running it for two years is the product. The capabilities in
the owner's design that cover the second — *cluster lifecycle*, *metrics & alerting*, *day-2
operations*, *fleet governance* — are where a console either earns its place or becomes a
thing people open once a month to look at.

Measured facts that shape this: a cluster creation on this hardware takes about **175 s**, and
version pinning on `cluster create` has a known gap (it pulls the Kubernetes version from the
network; the recorded workaround is `cluster apply` of a `KubernetesCluster` with `k8sVersion`).
Long, failable, resumable operations are the normal case, not the exception.

## Decision

### D1. Every lifecycle act is a tracked **operation** with phases, not a request that returns

Create a cluster, add a node, upgrade, drain, replace, back up, restore, recover a site:
each is a durable job (ADR-0002 D5) with named phases, a progress stream on the live spine
(ADR-0008), a log, a cancellation point where cancellation is safe, and a terminal state that
is recorded. An operation that fails says which phase failed, what it had already done, and
what it will do if retried. The browser may close; the operation does not care.

An operation is **resumable or compensating, never half-done and silent.** Where the engine
cannot offer either, the console says so before starting — a refusal before a 175-second wait
is worth more than a spinner.

### D2. The console pins versions, always, and never relies on a default from the network

Every create and upgrade writes the version explicitly — the recorded `cluster create` gap is
avoided by construction, not by documentation, by going through `apply` of a declared
`KubernetesCluster` with `k8sVersion` set. A fleet where two clusters created a month apart
run different Kubernetes versions because a default moved is the kind of drift this product
exists to prevent.

Upgrades across a fleet are a **campaign**: a planned order, a canary environment first, a
soak time, and an automatic halt on the first failure with everything after it unstarted. Not
a loop over a list.

### D3. Alert on symptoms, by default, and ship the defaults

The product ships a default alert set an operator did not have to invent — node unreachable,
node under sustained pressure, workload crash-looping, volume above threshold, certificate
expiring, backup missed, audit export lagging, GitOps sync failing, scanner feed stale,
budget forecast to exceed, agent version out of window. Each one names a symptom a human
cares about, with a runbook link, and each is tunable per environment and per project.

Alerts are **deduplicated, grouped by cause, and silenceable with a reason and an expiry**. A
silence without an expiry is how an alert is lost; this product does not offer one. Delivery
goes to e-mail, webhook, and chat, through the same durable, fenced delivery as audit export
(seiva ADR-0050).

Where the organisation already runs Prometheus, Loki or Graylog, this product **points at
them** rather than replacing them — delonix ADR-0124 already made *where data comes from and
where it goes* a declared document, and the console writes that document instead of becoming
a second destination.

### D4. Health is composed, and the fleet list is the home page

One row per environment: reachability and data age (ADR-0003 D5), node and workload counts
with how many are unhealthy, drift count, policy violations, open alerts by severity, cost
this month against budget, agent and engine version against the supported window. Sortable by
any of them, because the operator's real question is *which of my forty sites needs me today*
and that question has no single metric.

Green is only green when it was measured recently; anything else is grey with an age.

### D5. Backups and recovery are operations with explicit authorisation

Scheduling, running, verifying and restoring a backup are operations under D1. Destroying one
follows the engine's own rule about what authorises destruction (delonix ADR-0120) and is a
destructive act under ADR-0005 D5 — explicit grant plus re-authentication. Site recovery
(delonix ADR-0118) is modelled as a first-class operation with its own plan preview, not as a
sequence of commands an operator remembers in an emergency.

A backup that has never been restored is reported as **unverified** until a restore test
succeeds, and the product can run that test on a schedule into a scratch environment.

### D6. Every panel answers "and then what?"

A number without an action is a decoration. A crash-looping workload offers logs, the last
deploy, a rollback and an explanation (ADR-0012). A drifted environment offers the diff and
reconcile. An over-allocated workload offers the right-sizing proposal with the money
attached. A node under pressure offers the causing workload, which the engine's regulator
already identifies by consumption quota rather than by guesswork. The design rule is that
every panel in the console has at least one next action, or it does not ship.

## Alternatives considered and rejected

**Becoming the metrics backend** — storing all operational time series here. Rejected: the
ledger (ADR-0010) is a billing input with billing retention, and operational metrics are a
different shape with a different lifetime. Point at the organisation's Prometheus; keep the
ledger small and reproducible.

**Threshold alerts on raw resources only** (CPU above 80%). Rejected as the default: it is the
alert set that trains people to ignore alerts. Symptoms first; resource thresholds available
for those who want them.

**A fleet dashboard of aggregate graphs** as the home page. Rejected in D4: an operator does
not need the fleet's total CPU, they need to know which site to open.

**Running upgrades across the fleet in parallel for speed.** Rejected in D2: the halt-on-first-
failure campaign is slower and is the difference between one broken site and forty.

## Consequences

- Operations with phases is real engineering in the job layer — phase state, resumption,
  compensation, cancellation. It is the backbone of cluster lifecycle, campaigns, backups,
  restores and courier runs (ADR-0016), so it is built once and used everywhere.
- Shipping a default alert set means owning its false-positive rate. Each default has a
  measured rationale before release, and a per-environment opt-out.
- D6 is a review rule, not a slogan: a pull request adding a panel without a next action is
  sent back.
