# ADR-0002: The backend is one Seiva application — six contexts, the command bus as the only writer, and no primitive written twice

- **Status:** Accepted (2026-12-13)
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Relates to:** ADR-0001 (what this product is), seiva ADR-0003 (module layering and
  facade/impl), ADR-0020 (command bus and pipeline behaviors), ADR-0021 (in-process event bus),
  ADR-0030 (pluggable data layer), ADR-0004 (DORM gateway), ADR-0005 (BOLA), ADR-0019
  (fail-closed authorization), ADR-0029 (the BOLA lint fitness function).

## Context

Seiva already carries, as reviewed crates with their own ADRs, nearly every primitive this
product needs. Measured in `~/workspaces/ngolacloud/seiva` on 2026-12-13: **44 crates**, **50
accepted ADRs**. The ones this product consumes directly:

| need | seiva crate | its ADR |
|---|---|---|
| HTTP surface, per-route load control, mTLS | `seiva-http`, `seiva-server` | 0012, 0026, 0047 |
| commands, pipeline behaviors, idempotency | `seiva-cqrs` | 0011, 0020 |
| typed domain events, choreography | `seiva-events` | 0021, 0046 |
| data layer, scope, **row-level security** | `seiva-data-sqlx` / `-dorm` / `-seaorm` | 0004, 0030, 0044 |
| object-level authorization (BOLA) + its lint | `seiva-ports`, `seiva-contract` | 0005, 0019, 0029 |
| OIDC, SCIM, refresh tokens, TOTP, passkeys | `seiva-auth`, `-auth-webauthn`, `seiva-identity` | 0035–0040 |
| **append-only audit** | the audit crate per ADR-0043 | 0043 |
| **egress/SSRF guard** | `seiva-http` egress guard | 0045 |
| **envelope encryption, KMS** | `seiva-kms` | 0049 |
| realtime WS/SSE | `seiva-realtime` | 0031 |
| durable job queue, workers, outbox | `seiva-worker`, `seiva-outbox-relay` | 0028, 0034 |
| webhooks with ledger claim fencing | `seiva-webhooks`, `-webhook-delivery` | 0033, 0050 |
| object storage | `seiva-storage` | 0032 |
| rate limiting, distributed | `seiva-ratelimit-redis` | 0015 |
| observability | `seiva-observability` | 0027 |
| MCP server surface | `seiva-mcp`, `seiva-mcp-server` | — |
| AI gateway and LLM harness | `seiva-ai-gateway`, `seiva-llm` | 0048 |

Writing any of these again here would be the single most expensive mistake available to this
project, and the easiest one to make by accident.

## Decision

### D1. One binary, one process class, six bounded contexts

```
crates/
  delonix-ui-server/            # the binary: wiring, config, migrations, nothing else
  contexts/
    delonix-ui-iam/             # organisation, team, project, role, membership, api key
    delonix-ui-fleet/           # environment, agent, reach, node inventory, health
    delonix-ui-delivery/        # stack, gitops source, template, catalog, revision, drift
    delonix-ui-observe/         # log query, metric query, event stream, alert rule
    delonix-ui-finops/          # quantity ledger, price book, allocation, recommendation
    delonix-ui-governance/      # policy, admission, registry rule, audit export, SIEM sink
  interfaces/
    delonix-ui-api/             # the console's HTTP API (the only surface a browser touches)
    delonix-ui-agent-api/       # the agent's endpoint — mTLS, a different port, a different authn
    delonix-ui-mcp/             # this product's own MCP surface (ADR-0012)
  adapters/
    delonix-ui-node-client/     # delonix.node.v1 — gRPC + REST, the only engine client
    delonix-ui-k8s-client/      # kube-rs, for Kubernetes environments
    delonix-ui-git/             # git fetch for GitOps sources (through the egress guard)
    delonix-ui-siem/            # audit export sinks
```

A context owns its tables and publishes a facade (seiva ADR-0003). A context never reads
another context's tables; it calls the facade or listens to the event. The fitness function
that proves it is a gate from day one, not a later cleanup: a context crate's `Cargo.toml`
may not depend on another context crate's `-impl`.

### D2. Every mutation is a command on the bus. There is no other writer

An HTTP handler validates shape and dispatches; it never touches a repository. The pipeline
behaviors (seiva ADR-0020) carry, in this order and for every command without exception:

1. **authn** — a validated session or service identity (ADR-0004 of this repo);
2. **authz** — the scope check (ADR-0005), fail-closed (seiva ADR-0019);
3. **idempotency** — a durable key (seiva ADR-0011), because a console retries;
4. **admission** — the fleet-level policy check (ADR-0014);
5. **audit** — the append-only record (seiva ADR-0043), written **before** the effect, with
   the outcome patched in after — a command that crashed mid-effect still leaves a record;
6. **the handler**;
7. **outbox** — domain events, published transactionally (seiva ADR-0034/0050).

Anything that reaches a node is a command. This is what makes ADR-0007 (the terminal), ADR-0012
(the AI) and ADR-0006 (GitOps) the *same* code path with three different callers: a human in
the console, a model through MCP, and a reconciler reading Git all converge on the bus, and all
three are authorized, admitted and audited identically. **There is no privileged back door for
the terminal and none for the agent.**

### D3. PostgreSQL, and nothing else, for state

One database. Row-level security on (seiva ADR-0044), `FORCE ROW LEVEL SECURITY`, the
application role not the owner of the tables and without `BYPASSRLS`. Tenant context set per
transaction with `SET LOCAL`, never per connection — the pool makes a per-connection context a
cross-tenant leak waiting for load. Redis is allowed for rate limiting and ephemeral
presence only, and losing it degrades the product without losing data.

The quantity ledger (ADR-0010) is append-only and partitioned by month; it is the one table
expected to grow without bound and it has a retention policy from the first migration, not
from the first outage.

### D4. Reaching a node is an adapter, and it is the only place that knows about the engine

`delonix-ui-node-client` owns: the generated gRPC stubs from `proto/delonix/node/v1`, the REST
fallback, the mTLS identity (ADR-0003 D3), the contract-version negotiation (ADR-0003 D4),
retry and circuit-breaking (`seiva-resilience`), and the mapping of engine error codes
(`DX-CDNN`, delonix ADR-0043) to this product's errors. No other crate may import the generated
types directly; the contexts see this product's own domain types. When the engine's contract
moves, exactly one crate recompiles.

### D5. Long work is a job, and the browser never holds it

Image pulls, cluster creation (measured at ~175 s in the engine's own records), backups,
GitOps syncs and bulk fleet actions are durable jobs (seiva ADR-0034). An HTTP request starts
a job and returns its id; progress arrives on the live spine (ADR-0008). A browser that closes
loses nothing, and a server that restarts resumes — the job queue is in the database, with
claim fencing (seiva ADR-0050).

## Alternatives considered and rejected

**Several services from the start** (fleet service, finops service, auth service). Rejected: a
distributed system is the cost you pay for a scaling problem you have measured, and this
product's load is one operator team per installation. The context boundaries in D1 are drawn so
that a later split is a build-file change, not a rewrite — that is the whole reason they are
drawn now.

**An ORM-free, hand-rolled SQL layer.** Rejected: the BOLA lint (seiva ADR-0029) works because
queries go through the gateway; outside it, the lint cannot see them and the guarantee is only
a habit.

**Letting handlers write.** Rejected: it is the one shortcut that would quietly remove authz,
admission and audit from a path that looked fine in review.

## Consequences

- The first pull request of this product is the workspace skeleton plus the fitness functions,
  not a feature. The gates exist before the code they constrain.
- A seiva bug is this product's bug, and a seiva improvement is free here. The dependency is
  pinned to a released version (the lockfile discipline of seiva ADR-0014 applies), never to a
  branch.
- Every capability in this product is reachable three ways (console, MCP, GitOps) because the
  bus is the only writer — and each of the three is as safe as the other two.
