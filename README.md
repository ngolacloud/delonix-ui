# delonix-ui

The operator control plane and web console for the **Delonix** engine: one place to govern
containers, pods, VMs, networks, storage, clusters and whole fleets — with identity, RBAC,
GitOps, policy, audit, FinOps and an AI that proposes but never acts alone.

A Portainer-class product for an engine Portainer does not speak, built on
[`seiva`](https://github.com/ngolacloud/seiva) (backend) and
[`dxjs`](https://github.com/ngolacloud/dxjs) (console).

> **Status: design.** Seventeen accepted ADRs, no code yet. Start at
> [docs/adr/README.md](docs/adr/README.md) — the ADRs are the specification.

## The shape of it

```
Users (SSO · LDAP · AD · OIDC)        Git repositories (manifests · Helm · config)
                 │                                     │
                 ▼                                     ▼
        ┌──────────────────────────────────────────────────────┐
        │          delonix-ui · one operator control plane      │
        │  cluster lifecycle · identity & SSO · RBAC & tenancy  │
        │  fleet governance · GitOps & delivery · templates     │
        │  policy & admission · registry governance · metrics   │
        │  audit & SIEM · day-2 operations · edge & FinOps      │
        │     one install · one upgrade path · one RBAC model   │
        └──────────────────────────────────────────────────────┘
                 │  one agent: tunnelled where connected, asynchronous where not
     ┌───────────┼────────────────────────┬──────────────────────────┐
     ▼           ▼                        ▼                          ▼
 delonix nodes   delonix/k8s clusters   foreign Kubernetes    edge & air-gapped sites
```

## What is different from Portainer

Parity of capability and experience, not of wire format (ADR-0001). Where this product goes
further:

| | Portainer | delonix-ui |
|---|---|---|
| **Web terminal** | a shell on the host | **no OS shell exists** — a typed front end to the node contract, parsed from the engine's own command tree, every line authorized, admitted and audited as a structured command (ADR-0007) |
| **FinOps** | not offered | metered quantities → a versioned price book → showback, budgets, allocation of fixed on-premises cost, forecast, and carbon where power is measured (ADR-0010, ADR-0011) |
| **AI** | not offered | MCP orchestration where deterministic code finds and ranks, the model explains and drafts, a person approves — and the AI's own token cost is metered against the savings it produced (ADR-0012) |
| **Capabilities per environment** | by endpoint type | **probed and measured**; an unprobed capability is never offered, and an unreachable environment reads *unreachable*, never zero (ADR-0003) |
| **Disconnected sites** | a reduced edge mode | the same product: signed intent bundles with expiry, conflict detection, two timestamps on every record, one permission model and one audit trail (ADR-0016) |
| **GitOps** | Git source alongside web writes | one author per environment; in declarative mode the forms **draft pull requests** instead of writing (ADR-0006) |
| **Audit** | an action log | append-only, hash-chained, written *before* the effect, structured enough to query, exported to the SIEM with fenced delivery (ADR-0013) |
| **Scan results** | a badge | a badge **next to its feed date** — because a frozen feed looks exactly like a clean one, and the engine has already been measured serving one (ADR-0014) |
| **VMs, networks, storage, regions** | containers and stacks | the engine's whole surface: 69 RPCs across compute, infra, storage, node and operations |
| **Security posture** | — | strict CSP with no `eval` and no inline, cookie sessions (no token in JavaScript's reach), mandatory phishing-resistant MFA for write roles, RLS under the application scope check, re-authentication on destructive acts |

## Layout

```
crates/
  contexts/<ctx>/         a Seiva module in five layers (ADR-0020):
                            facade · domain · application · infrastructure · interface
                          iam · fleet · delivery · observe · finops · governance
  surfaces/               api (browser) · agent-api (mTLS) · mcp
  adapters/               node-client · k8s-client · git · siem
  server/                 the binary — the composition root
web/                      the dxjs console
deploy/
  delonix/                Pod/Volume/Secret/HTTPRoute manifests — the normal install
  charts/delonix-ui/      Helm chart — critical production
scripts/layer_gate.py     the layer fitness function, with `--self-test`
docs/adr/                 the decisions
```

A context reaches another context only through its `facade` crate; `domain` depends
on nothing at all. Both rules are a gate, not a convention — and the gate proves
itself by planting every forbidden edge and requiring a refusal.

## Licence

Apache-2.0, as the engine.

The console ships two typefaces that are not ours: **IBM Plex Sans** and **IBM Plex Mono**,
under the SIL Open Font License 1.1. The licence texts travel with the files, in `web/fonts/`.
