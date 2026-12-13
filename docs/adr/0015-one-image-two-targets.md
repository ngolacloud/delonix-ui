# ADR-0015: One image, two targets — a delonix Pod for the normal case, Kubernetes for critical production, and the same binary in both

- **Status:** Accepted (2026-12-13)
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Relates to:** ADR-0002 (one binary), ADR-0003 (the agent), ADR-0008 (the live spine),
  ADR-0009 D2 (the console is an asset of the binary), delonix ADR-0123 (Pod and Volume are
  the written Kinds and translate to Kubernetes), ADR-0127 F2 (healthcheck → readinessProbe,
  `env_file` → generated Secret, `Pod.dependsOn`), ADR-0110/0113 (rootfs from scratch, cached
  layers), ADR-0125 (image owners are a layer).

## Context

This product manages the engine, so it had better run on the engine — a control plane that
cannot be deployed by the thing it controls is a bad advertisement and, more practically, a
missed daily test of the engine's own deployment path. But a control plane for *critical
production* also has to survive the loss of its own host, and a single engine node cannot
promise that.

The engine already made this easy: delonix ADR-0123 decided that `Pod` and `Volume` are the
written Kinds **and that they translate to Kubernetes**. One manifest family, two runtimes —
which is exactly this ADR's shape, and it is not a coincidence, it is reuse.

## Decision

### D1. One OCI image, built from scratch, holding one binary and its assets

The server binary (ADR-0002), the compiled dxjs console (ADR-0009 D2), the migrations, and
nothing else: no shell, no package manager, no interpreter. `FROM scratch`, which is the
direction the engine's own images already took. Non-root, read-only root filesystem, no
capabilities, writable only on an explicit volume for temporary files.

The agent (ADR-0003) is a **second, separate image and a static binary**, because it installs
on bare nodes as well as in containers.

Both are signed (cosign) and published with an SBOM — this product enforces image signature
rules on its users (ADR-0014 D3) and would have no standing to do so otherwise.

### D2. The normal deployment is a delonix `Pod`, written in the engine's own Kinds

`deploy/delonix/` holds a manifest family — `Pod` for the server and PostgreSQL, `Volume` for
the data, `Secret` for credentials, `HTTPRoute` for ingress and TLS, with `readinessProbe` and
`dependsOn` as delonix ADR-0127 F2 defined them. `delonix apply -f deploy/delonix/` on one
node produces a working installation. This is the path a small operator takes, and it is the
path that is exercised in CI on every pull request, so the engine's apply path is tested by
its own console.

### D3. Critical production is Kubernetes, and the chart is ours

`deploy/charts/delonix-ui`: a Helm chart with three or more stateless server replicas, an
external PostgreSQL (operator-managed or managed service), `PodDisruptionBudget`,
`NetworkPolicy` that is default-deny, `topologySpreadConstraints`, resource requests and
limits that are real numbers from a load test, and no privileged anything. The same image as
D1, the same configuration keys, the same migrations.

Where the cluster is one the engine created (delonix ADR-0123's translation), the same
manifests lower into it. Where it is someone else's cluster, the chart is the interface.

### D4. The server is stateless, and everything stateful is named

PostgreSQL is the only store of record (ADR-0002 D3). Consequences, decided rather than
discovered:

- **The live spine across replicas.** A browser connected to replica A must receive an event
  produced by replica B. The fan-out bus is PostgreSQL `LISTEN/NOTIFY` for the single-node
  case and Redis pub/sub where it is present, behind one port so the choice is configuration.
  Losing it degrades the console to snapshot-on-reconnect; it never loses a command.
- **Jobs** (ADR-0002 D5) are claimed with fencing (seiva ADR-0050), so any replica may run
  any job and a dead replica's claim expires. No leader election, no singleton pod.
- **Tunnelled agents** (ADR-0003 D2) attach to one replica; the replica registers the
  attachment, and a request for an agent attached elsewhere is forwarded replica to replica.
  This is the one genuinely distributed piece and it gets its own tests.
- **Sessions** are tokens with server-side revocation state in the database; no sticky
  sessions are required for correctness, only for efficiency.

### D5. Upgrade is forward-only, migrations are expand-then-contract, and the agent lags

Migrations run on startup, guarded by an advisory lock so concurrent replicas do not race.
Every migration is **backward compatible with the previous release** — expand, deploy,
backfill, contract in the following version — so a rolling upgrade has two versions live and
neither breaks.

The agent is **always allowed to be older** than the console, within a stated window (two
minor versions), because upgrading forty remote sites is not atomic and a disconnected site
may be months behind. The console degrades per environment and says so (ADR-0003 D4). The
reverse — an agent newer than the console — is refused.

### D6. Backup and restore are a product feature, and the restore is tested in CI

A documented, scheduled, encrypted backup of PostgreSQL plus the organisation data keys
(seiva ADR-0049), with the key material backed up **separately** — a backup encrypted with a
key that is only inside the same backup is a decoration. CI restores last night's backup into
a scratch environment and runs a smoke test on every release. A disaster-recovery procedure
that has never been executed is a document, not a capability.

A node that is lost loses no state of this product: everything about the fleet is in the
database, and an environment re-registers.

### D7. Configuration is environment variables and a file; secrets are references

No secret in an image, in a manifest in Git, or in a log. Development runs with one command
and a local PostgreSQL; the delta between a developer's installation and production is the
replica count and the certificate issuer, nothing else.

## Alternatives considered and rejected

**Kubernetes only.** Rejected: it makes the entry price a cluster, for a product whose first
user may be one operator with one node — and it would mean the console's own deployment never
exercises the engine's apply path.

**A delonix Pod only**, with high availability postponed. Rejected: "critical production" was
in the request, and an HA story retrofitted onto a stateful assumption is a rewrite, not a
chart. D4 is what makes both targets the same code.

**SQLite for small installations.** Tempting, and rejected: two data layers means two sets of
migrations, two RLS stories (SQLite has none — which alone disqualifies it under ADR-0005 D4)
and two performance profiles. PostgreSQL in a container on the same node is a small ask.

**Shipping the console as a separate image behind a CDN.** Rejected in ADR-0009 D2.

## Consequences

- Two deployment targets is two CI matrices, and the delonix one is the interesting one
  because it is also a daily test of the engine. Expect it to find engine bugs; that is a
  benefit, recorded here so it is not read as instability.
- Replica-to-replica forwarding for tunnelled agents is the hardest piece in this ADR. It is
  isolated in `delonix-ui-agent-api` so it can be tested in isolation and, if it proves
  troublesome, be replaced by an agent that reconnects to a stable address.
- Expand-then-contract migrations are a discipline with a gate: a migration that drops or
  renames a column in the same release as the code that stops using it fails CI.
