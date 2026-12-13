# ADR-0001: Delonix-UI is a fleet-level consumer of `delonix.node.v1` — never a fork, a patch or a second engine

- **Status:** Accepted (2026-12-13) — the owner's four framing decisions of this date.
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Relates to:** delonix ADR-0010 (the management API stays local; remoteness belongs to the
  layer above), delonix ADR-0040 D4 and ADR-0041 (the node contract `delonix.node.v1`),
  delonix ADR-0114 D1 (the fleet lives *above* the engine — decided 2026-12-05),
  delonix ADR-0025 (the MCP surface is local and tenancy-free), delonix ADR-0049 guardrail #2
  (no tenant/licence/billing coupling inside the engine).

## Context

The engine is finished enough to be driven, and has no face. Measured on `main` at
`367e8e28e` (2026-12-13):

| surface | where | size |
|---|---|---|
| the node contract, gRPC + REST on the local socket | `proto/delonix/node/v1/*.proto` | **69 RPCs** over 6 files (compute 29, infra 20, node 10, storage 6, operations 4) |
| the node API server | `crates/interfaces/delonix-node-api` | 20 modules, including `container_exec`, `container_logs`, `authz`, `operations`, `page` |
| the CLI | `bins/`, `cmd/` | **379 leaves** in `scripts/cli_baseline.tsv` |
| the AI control surface | `crates/interfaces/delonix-mcp` | stdio MCP, tenancy-free |
| the CRI | `crates/interfaces/delonix-cri` | kubelet-facing |

Everything an operator does today goes through a shell on the node. That is the whole problem:
a platform whose only interface is `ssh` plus a CLI is not a platform, it is a toolkit. The
twelve capabilities an operator expects from a product in this category — cluster lifecycle,
identity and SSO, RBAC and tenancy, fleet governance, GitOps and delivery, templates and
catalog, policy and admission, registry governance, metrics and alerting, audit and SIEM,
day-2 operations, edge and disconnected — exist in the engine as verbs, and nowhere as a
governed, authenticated, audited, multi-user whole.

There are three places that whole could be built, and only one of them is legal under the
decisions already taken:

1. **Inside the engine.** Blocked. Guardrail #2 forbids tenant, licence and billing coupling;
   the fleet is tenancy by another name. ADR-0010 already refused a remote management API and
   ADR-0114 D1 confirmed, on 2026-12-05, that the fleet is a layer *above*. Phases R2 (fleet
   registry and scheduler) and R3 (GeoDNS router) were explicitly declared **not work of that
   repository**.
2. **Inside an existing product** (`delonix-360`). Rejected below.
3. **A repository of its own.** The decision.

## Decision

### D1. `delonix-ui` is a new repository, and a *consumer* of published contracts only

It reaches the engine through exactly three published surfaces, and through nothing else:

- **`delonix.node.v1`** (gRPC and REST) — the whole of the operational verbs. This is the
  normal path and carries every mutation.
- **`delonix-mcp`** — the AI control surface, consumed by this product's own agent
  orchestration (ADR-0012 of this repo), never by a human path.
- **The published manifest schema** (`docs/schema/v1`, generated from the code by
  `schemars` — delonix ADR-0007) — the Kinds the console reads and writes as documents.

It never reads the engine's state root, never parses `~/.local/share/delonix/**`, never shells
out to the `delonix` binary on a node, and never links an engine crate. A gap in the contract
is a pull request to the engine, not a workaround here.

### D2. This repository inherits the engine's guardrails, minus the one that does not apply

| guardrail | here |
|---|---|
| daemonless by design | **does not apply** — this *is* the long-running thing. It is the only long-running thing; the engine stays socket-activated. |
| no tenant/licence/billing coupling | **inverted** — tenancy, licensing and billing are this repository's job, and exist nowhere else. This is why the repository has to exist. |
| no private-repo dependency | **inherited** — `dxjs` and `seiva` are public; the engine is public. |
| a GO/NO-GO spike before any new privilege boundary | **inherited, and sharper**: this product is network-exposed. |
| no silent failure | **inherited** — an unreachable environment reads *unreachable*, never *empty*. |

Two guardrails are added, because this product is exposed in a way the engine never is:

- **No operating-system shell is ever reachable from the web.** See ADR-0007.
- **The frontend is never a security boundary.** Every authorization decision is taken by the
  backend, on every request. See ADR-0005.

### D3. The repository holds the backend and the console together

One repository, one version number, one release: a Rust/Seiva backend under `crates/`, a dxjs
console under `web/`, deployment under `deploy/`. They ship as one image (ADR-0015), because an
API and a console that can be at different versions are two products that have to negotiate,
and nobody is asking for that negotiation.

### D4. The product's name for things is the engine's name for things

Where the engine has a word, this product uses that word: *node*, *container*, *pod*, *volume*,
*network*, *stack*, *cluster*, *image*, *namespace*. Where this product needs a word the engine
does not have, it coins one and defines it in an ADR: *environment* (ADR-0003), *project*
(ADR-0005), *price book* (ADR-0011). The product never renames an engine concept to match a
competitor's vocabulary — a Portainer *endpoint* is called an **environment** here, which is
the thing it is, and no mapping table has to live in anyone's head.

## Alternatives considered and rejected

**Build it inside `delonix-360`.** The stack, migrations, SSO and roles are already standing
there, which is a real saving. Rejected: 360 is a collaboration and business product whose
users are the whole company, and this is an infrastructure console whose users are operators.
Putting them together means one blast radius, one upgrade window and one permission model for
two populations with opposite risk profiles — the person who reads mail would share a process
with the person who can destroy a cluster. The ADR-0005 model here (organisation → team →
project → environment) is also not 360's model, and bending either to fit the other produces a
third model nobody designed.

**Promote `examples/delonix-dx-console` inside `dxjs`.** It is the natural next step for the
proof of concept, and it is wrong for the product: `dxjs` is a library repository whose gates
(`gate:size`, `gate:no-eval`, CSP proofs) exist to keep a *framework* honest. A product inside
it would make every product dependency a framework dependency. The POC stays where it is and
keeps doing its job — proving parity — and this repository consumes `@dxjs/*` as published
packages.

**A Portainer-compatible HTTP API** (`/api/endpoints`, `/api/stacks`, …). Rejected as a
decision of 2026-12-13: it buys existing CI scripts at the cost of freezing another project's
model of the world — Docker-shaped, with no Kind, no manifest schema, no node contract — into
our own API's shape, permanently. Parity is of **capability and experience**, not of wire
format. A configuration *importer* (read an existing Portainer installation's stacks,
templates and endpoints once, at migration time) stays an open option; it is a tool, not an
API.

**Talk to the Docker/CRI socket like Portainer does.** Rejected: the engine's contract is
richer than CRI (VMs, networks, storage providers, policy, backups — 69 RPCs against CRI's
container-and-pod world), and going through CRI would reduce this console to the subset the
kubelet needs.

## Consequences

- A gap in `delonix.node.v1` **blocks** a console feature, visibly, instead of being routed
  around with an `ssh`. That is a feature of this design: it keeps the contract honest and it
  keeps the engine the single writer of node state. Expect the first months to produce a
  steady trickle of small engine PRs; that trickle is the design working.
- Two repositories must release in a compatible order. ADR-0003 D4 fixes the rule: the console
  declares a **minimum node contract version** and degrades a capability it cannot reach,
  loudly, per environment.
- The engine stays daemonless and tenancy-free, and can keep being installed on a laptop with
  no part of this product present.
- Everything about money, users, teams and multi-node intent lives here, where the guardrail
  that forbids it does not reach.
