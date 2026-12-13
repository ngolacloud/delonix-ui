# ADR-0019: Triggers and destinations — an inbound deploy webhook is a scoped identity, backups name where they go, and nothing in this table is a paid edition

- **Status:** Accepted (2026-12-13)
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Relates to:** ADR-0002 D2 (the bus), ADR-0004 D4 (machine identities), ADR-0005
  (authorization), ADR-0006 (GitOps), ADR-0013 (audit), ADR-0015 D6 (backup of this product),
  ADR-0017 D5 (backups as operations), seiva ADR-0045 (egress guard), ADR-0050 (fenced
  delivery), ADR-0032 (object storage).

## Context

The same parity assessment of 2026-12-13 named three more rows, verified absent from the
ADRs by grep on that date:

- **webhooks** — the ADRs had only *outbound* ones (audit export in 0013 D5, alert delivery in
  0017 D3). Portainer's webhook is **inbound**: a URL a CI pipeline POSTs to in order to
  redeploy. Nothing in this product owned that.
- **scheduled backups to S3** — a paid feature there; here, `s3` and `object storage` appeared
  in exactly one line of one ADR, as a Seiva crate, with no destination model at all.
- **the paid/free split itself** — four of the twelve rows (team RBAC, LDAP/AD/SSO, audit,
  scheduled backups) are reserved to the paid edition there. This product had no position on
  editions, which is itself a decision waiting to be made badly later.

## Decision

### D1. An inbound deploy webhook is a **scoped machine identity with one verb**

Not an unauthenticated URL that does a thing. It is a fourth kind of machine identity
alongside ADR-0004 D4's three, and it obeys the same rules:

- it belongs to a project and targets **exactly one** object — a stack, a workload, or a Helm
  release — chosen when it is created, and it cannot be re-pointed;
- its only verb is *redeploy the current desired state*, optionally with an image tag. It
  **never carries a manifest, a chart or a value in its body**: a webhook that can send
  desired state is an unauthenticated writer, and ADR-0006 already said where desired state
  comes from;
- the URL contains a high-entropy token, shown once, stored hashed, revocable, with a
  mandatory expiry (default 90 days, like an API key);
- HMAC signature verification where the sender supports it (GitHub, GitLab), and the sender's
  source range may be pinned per webhook;
- it is **rate-limited per webhook** and per project, and a burst is dropped and recorded, not
  queued — a loop in somebody's CI must not become a deploy storm;
- it produces a command on the bus like everything else: authorized (against the webhook's
  own scope), admitted (ADR-0014), audited (ADR-0013) with the webhook as the actor, and
  visible as a job (ADR-0002 D5).

In **declarative mode** a webhook does not apply — it triggers a *sync* of the Git source,
which is the only thing that can change state there (ADR-0006 D1). The semantics change with
the mode, and the console says which it will do before the webhook is created.

### D2. A backup has a **destination**, and the destination is a typed object

Three kinds, and the list is closed until something is measured:

- **S3-compatible object storage** — including `dxstorage`, which is the house default where
  it is present. Endpoint, bucket, prefix, credentials envelope-encrypted (seiva ADR-0049);
- **a filesystem path or volume** — a NAS mount, a local disk, the thing a small installation
  actually has;
- **a courier bundle** (ADR-0016) — for a site with no network path at all.

Every destination is reached through the egress guard (seiva ADR-0045), is health-checked on
a schedule, and reports its last successful write with a timestamp. A destination that has
not accepted a write in its configured period is an alert (ADR-0017 D3), because a backup
destination is the one place where silence is routinely mistaken for success.

### D3. What is backed up is named, and the schedule is an operation

Two separate things, often confused:

- **this product's own state** — the database and the organisation data keys, per ADR-0015 D6,
  with the keys stored in a *different* destination from the data. This is what Portainer's
  "backup your configuration" means, and it is scheduled here, encrypted, and verified.
- **a workload's data** — volumes, through the engine's own backup machinery, under the
  engine's rule about what authorises destroying one (delonix ADR-0120). Scheduled per
  project, with retention, and destruction is a destructive act under ADR-0005 D5.

Both are operations with phases (ADR-0017 D1): schedulable, resumable, cancellable, visible.
A backup that has never been restored is reported **unverified** (ADR-0017 D5), and that
status is shown next to every schedule — a green "last backup: 2 h ago" beside an unverified
restore is the most expensive reassurance in this industry.

### D4. There is no paid edition, and no edition machinery to build later

Team RBAC, namespace scoping, LDAP/AD and SSO, audit, and scheduled backups are **in the
product**. They are not features; they are what makes it safe to give an operator a web page
that can stop a cluster, and a version of this product without them is a version nobody
should run.

Concretely this means **no edition flag, no licence check, no feature gate in the code**. Not
"free for now": the mechanism is not built, so it cannot quietly appear. If commercial
differentiation becomes necessary it will be in support, hosting, or capabilities that do not
exist yet — and it will be its own ADR, superseding this decision in the open, rather than a
flag somebody adds on a Friday.

This is also the only honest position available given ADR-0001: the engine is Apache-2.0, and
a console that paywalls the audit log of an open engine is a worse product and a worse
argument.

## Alternatives considered and rejected

**A webhook that carries the manifest** (the convenient shape: CI posts the new compose or
chart). Rejected in D1: it makes a token the authority for arbitrary desired state, and it
bypasses review in exactly the environments that most need it.

**A generic "run this command" webhook.** Rejected: it is ADR-0007's refusal in a different
costume — a remote-execution endpoint with a shared secret.

**Queueing webhook bursts instead of dropping them.** Rejected: a queue of redeploys of the
same object is a queue of one useful deploy and N wasted ones, and it hides the loop. Drop,
coalesce to the latest, and record the drop.

**Backups to a destination configured globally** (one bucket for the installation). Rejected:
an organisation's data belongs in its own destination, and a shared bucket is a cross-tenant
boundary made of prefixes.

**Shipping an open core with a paid edition**, the model Portainer uses. Rejected in D4 — not
on ideology, but because the four features behind their paywall are the four this product
cannot be safe without.

## Consequences

- The webhook is the first unauthenticated-by-session entry point in the product. It gets its
  own threat model, its own rate-limit tests and its own audit actor type, and it is reviewed
  as a boundary rather than as a convenience.
- D2 means `dxstorage` becomes a first-class integration. Where it is absent, any S3-compatible
  endpoint works, and the test suite runs against MinIO.
- D4 removes a future revenue lever and removes, permanently, the temptation to answer a
  security question with a pricing page. It is written here so the choice has to be argued
  against in public if it is ever reversed.
