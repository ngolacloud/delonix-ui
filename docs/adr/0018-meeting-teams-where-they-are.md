# ADR-0018: Meeting teams where they are — Compose is imported, Helm releases are first-class, a foreign container host is a migration surface, and Swarm and ACI are refused by name

- **Status:** Accepted (2026-12-13)
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Relates to:** ADR-0001 (contract-only; the Portainer-compatible API refused, the importer
  left open), ADR-0003 (environment kinds), ADR-0006 (desired state in Git), ADR-0014 D4
  (the catalog), delonix `compose {up,down,config,logs,ps}` and `compatibility compose`
  (measured in `scripts/cli_baseline.tsv`, 2026-12-13).

## Context

A parity assessment of the console prototype against Portainer, dated 2026-12-13, named four
rows this product's ADRs did not account for. Verified by grep over `docs/adr/` on the same
day:

| row of the assessment | in the ADRs before this one |
|---|---|
| Stacks — *Compose only in the CLI* | **absent.** Not one ADR said the word. |
| Helm and Kubernetes management | **partial.** ADR-0006 D5 renders a chart; nothing owns a *release*. |
| Several environment types (Docker, Swarm, Kubernetes, ACI) | **partial and self-contradicting.** ADR-0003 D1 lists a `container-host` kind; ADR-0001 rejects talking to a Docker/CRI socket. Swarm and ACI appear nowhere. |
| Templates, Git delivery and webhooks | templates ✔ (0014 D4), Git ✔ (0006); **webhooks absent** — see ADR-0019. |

A gap that is merely unmentioned is worse than one that is refused: nobody can tell whether it
was considered. This ADR decides each, including the refusals.

## Decision

### D1. Compose is an **import and a lowering**, never a second runtime

The engine already speaks it: `compose up`, `down`, `config`, `logs`, `ps`, plus
`compatibility compose`. This product does **not** wrap those verbs as a parallel stack
system. It does this instead:

1. the console accepts a `compose.yaml` — pasted, uploaded, or found in a Git source;
2. it lowers it to Delonix Kinds through the engine's own compatibility path, server-side;
3. it shows **the lowering as a diff**: what each service became, and every key that was
   dropped or approximated, by name;
4. the operator accepts, and from that moment the stack is Delonix Kinds, in Git if the
   environment is declarative (ADR-0006).

**No round trip is promised.** The product never regenerates a `compose.yaml` from Kinds, and
never claims a Compose file is the stack's source of truth after import. One author per
object (ADR-0006 D1) applies here with full force: a stack that is still edited as Compose
elsewhere is a stack with two authors.

A key the lowering cannot honour is listed before the import, not discovered after. The
engine's `compatibility compose` output is what populates that list, so the console's honesty
is the engine's own measurement, not a hand-maintained table.

### D2. A Helm **release** is a first-class object for Kubernetes environments

Rendering (ADR-0006 D5, sandboxed, no network, no credentials) was only half. The other half
is the lifecycle: list releases with their chart, version, values and revision; install;
upgrade; **rollback to a revision**; diff a pending upgrade against what is deployed; read
release history.

Two rules keep it consistent with the rest:

- **In declarative mode the values file lives in Git**, and the console drafts a pull request
  instead of upgrading (ADR-0006 D2). A release changed outside Git shows as drift.
- **Admission runs on the rendered output** (ADR-0014), never on the chart's promises.

Where a cluster already runs Argo CD or Flux, the console shows their state rather than
competing (ADR-0006, unchanged).

### D3. A foreign container host is a **migration surface**, and its limits are written down

ADR-0001 rejected the Docker/CRI socket *as the way to reach the engine* — that rejection
stands and is about the engine. A host that has no engine is a different question, and the
answer is yes, with a boundary:

- environment kind `container-host`, reached through its own quarantined adapter crate
  (`delonix-ui-docker-client`), which no context may import directly;
- its capability set (ADR-0003 D4) is **explicitly reduced**: inventory, logs, stats, events,
  lifecycle actions, exec. No stacks, no policy enforcement, no metering beyond what the
  socket reports, no GitOps;
- the console states its purpose on the environment page: *this host is here so you can see
  it and move it*. A one-click **"convert to Delonix"** path produces the Kinds for what is
  running, as D1 does for Compose.

A `container-host` that is never converted keeps working, reduced and honest, forever.

### D4. Swarm and ACI are refused, by name

- **Docker Swarm** — a declining orchestrator with its own object model (services, tasks,
  configs, overlay networks) that lowers to nothing in this engine. Supporting it means a
  third model in every screen, for users who are, by the time this ships, migrating away from
  it. Refused. A Swarm host is reachable as a `container-host` (D3) for its plain containers,
  and the conversion path is the answer.
- **Azure Container Instances** — a single cloud vendor's serverless container product, with
  no node, no fleet, no cgroup and therefore no metering (ADR-0010), no policy enforcement
  point (ADR-0014) and no agent (ADR-0003). It would be a special case in every one of the
  twelve capabilities. Refused. If a cloud target becomes necessary it will be a cloud
  *Kubernetes* cluster, which is already `kubernetes`.

Both are recorded here so that their absence reads as a decision and not an oversight — and
the trigger to reopen either is a paying customer who names it, not a feature table.

### D5. A Portainer **configuration importer** is in scope, read-only and one-shot

The option ADR-0001 left open is now decided: a tool that reads an existing Portainer
installation — environments, stacks (Compose, through D1), templates, registries and team
names — and produces this product's objects, as a draft for review. It reads; it never
writes back; it runs once per installation and says what it could not carry.

This is the opposite of the API compatibility ADR-0001 refused: a door in, not a permanent
shape to maintain.

## Alternatives considered and rejected

**Compose as a first-class, round-trippable stack format.** The thing Portainer does, and the
reason its stacks are Docker-shaped forever. Rejected: two authors per object, and a lowest
common denominator that cannot express a Kind the engine already has.

**Wrapping the engine's `compose` verbs in the API.** Rejected: it would make Compose a
runtime in this product, with its own lifecycle, logs and status, sitting beside the Kind
model. One model on screen.

**Helm as *the* delivery mechanism for Kubernetes environments.** Rejected: charts are
programs, and ADR-0006 already chose rendered manifests under admission as the thing that
reaches a cluster. Releases are managed; charts are not trusted.

**A generic "any OCI runtime" adapter** instead of D3's named `container-host`. Rejected: a
generic adapter promises a uniformity that does not exist, and its capability set could not
be probed honestly.

## Consequences

- D1 means the import path depends on the engine's `compatibility compose` being accurate
  about what it drops. Where it is silent and the console is therefore silent, that is an
  engine pull request — the ADR-0001 D1 mechanism again.
- D2 adds a stateful external system (Helm's release storage in the cluster) that this
  product reads and does not own. Drift between a Helm release and Git is a real state and
  has a panel, not an exception.
- D3 creates one adapter deliberately outside the contract discipline of ADR-0001. It is
  quarantined by a fitness function so the exception cannot spread.
- D4's refusals will cost a line in a competitive comparison. The honest line is better than
  a checkbox over a feature nobody finished.
