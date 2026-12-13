# ADR-0003: An environment is the unit of reach — one agent, three transports, and a capability set that is measured, not assumed

- **Status:** Accepted (2026-12-13)
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Relates to:** ADR-0001 (contract-only consumption), ADR-0016 (edge and disconnected),
  delonix ADR-0041 (the node-local contract), delonix ADR-0108 (node client-cert renewal
  authenticated by the current cert), delonix ADR-0114/0117 (regional topology, a node's
  declared region is true while it holds data), seiva ADR-0047 (mutual TLS).

## Context

The thing an operator selects in the sidebar, assigns a team to, and watches cost for, has to
be one concept — and the installations it has to cover are not alike:

| what is out there | reach | engine present? |
|---|---|---|
| a delonix node with a public address | direct, mTLS | yes |
| a delonix node behind NAT in a branch office | it dials us; we never dial it | yes |
| a delonix node on a boat, a mine, an airgapped rack | a courier, hours or days late | yes |
| a Kubernetes cluster this engine created | through the engine *and* through the API server | yes |
| a Kubernetes cluster someone else created (EKS, a kubeadm rack) | kubeconfig only | **no** |
| a lone Docker/Podman host a team has not migrated yet | its own socket | **no** |

Portainer's answer is an *endpoint* with a type, and a UI that lights up different menus per
type. The failure mode of that design is well known: the menu lies. A capability is shown
because the type usually has it, and fails at the click because this particular installation
does not.

## Decision

### D1. One concept: the **environment**

An environment is *a place this product can reach, with one identity, one set of capabilities
and one owner*. Everything in the product hangs off it: RBAC scope (ADR-0005), cost allocation
(ADR-0011), audit scoping (ADR-0013), the terminal's target (ADR-0007). It has a `kind`
(`delonix-node`, `delonix-cluster`, `kubernetes`, `container-host`), a reach, an identity, and
a **measured capability set**.

### D2. Three transports, one agent

There is **one agent binary**, shipped with this product, and it chooses a transport at
registration time:

- **direct** — the console dials the node's contract endpoint over mTLS. For nodes we can
  address. The agent is still installed, because metering (ADR-0010) is a local sampler.
- **tunnelled** — the agent dials *out* to the console and holds a long-lived multiplexed
  session; the console sends requests down it. For NAT, branch offices, anything behind a
  firewall. No inbound port is ever required at the site.
- **asynchronous** — the agent has no path to the console at all. Work is a signed bundle that
  travels by whatever moves (a USB stick, a nightly link, a satellite window) and results come
  back the same way. See ADR-0016.

The transport changes **latency and liveness, never semantics**: the same command, the same
authorization, the same audit record, the same job id. A stack applied at an airgapped site and
a stack applied in the next rack are the same operation with different timestamps on the
`completed` event.

### D3. Identity: mTLS, short-lived, renewed by the current certificate

An environment's identity is a client certificate issued by this product's own CA at
registration, with a lifetime measured in days. Renewal is authenticated by the certificate
being renewed — exactly the rule the engine already chose for its node certificates (delonix
ADR-0108), reused rather than re-invented. The private key never leaves the site; the
registration token is single-use, short-lived, and scoped to one environment.

Credentials this product must hold for environments it did not issue (a kubeconfig, a cloud
credential) are **envelope-encrypted** (seiva ADR-0049) with a per-organisation data key, and
are never readable by the console API — only by the adapter that uses them, in the moment it
uses them, and never served to the browser or to a model (ADR-0012 D4, delonix ADR-0128).

### D4. The capability set is **probed**, cached, and shown

On registration and on a schedule, the agent reports: the engine version, the node contract
version, which of the 69 RPCs the endpoint answers, whether a Kubernetes API server is
reachable, whether cgroup v2 pressure files are readable (metering, ADR-0010), whether the
scanner's feed is current, whether a container runtime other than the engine is present.

The console renders **only what was measured**. A capability that was not probed reads *not
probed*; one that was probed and is absent is **absent with a reason** and the action is
disabled with that reason as its tooltip. There is no third state where the button exists and
the click fails — that is the no-silent-failure guardrail (ADR-0001 D2) applied to the UI.

A console that is newer than a node degrades per environment and says so; a console that is
older than a node refuses to drive it and says so. Version skew is a visible fact of the fleet
list, not a support ticket.

### D5. An environment that cannot be reached reads *unreachable*

Never empty, never zero, never a stale number without its age. Every panel sourced from an
environment carries the timestamp of the measurement it is showing, and goes visibly stale.
A fleet of 40 sites where 3 are silent must look like 37 and 3, never like 40.

## Alternatives considered and rejected

**Type-driven menus, as Portainer does.** Rejected in D4: the menu that lies is the single most
common complaint about tools in this category, and probing is a day of work.

**A tunnel for everything, including reachable nodes.** Tempting for uniformity. Rejected: it
makes the console a mandatory hop for data-plane-adjacent traffic (logs, exec streams), it
turns a console restart into a fleet-wide blackout, and it hides the real topology from the
operator. Direct where direct works; the transport is shown in the environment header.

**Agentless everywhere** (the console dials, nothing is installed). Rejected: metering
(ADR-0010) needs a local sampler at a cadence a remote poller cannot match without flooding the
link, and the asynchronous case has no dialler by definition. One agent that is sometimes idle
beats two architectures.

**Letting an environment belong to two organisations.** Rejected flatly: it is the shape every
cross-tenant leak in this class of product has taken. One environment, one owning organisation,
for its whole life. Sharing is a *project* grant (ADR-0005), inside the organisation.

## Consequences

- The agent is a product in its own right, with its own upgrade path (ADR-0015 D5) and its own
  compatibility promise. Budget for it.
- Three transports is three test matrices. The asynchronous one is the one that will rot
  silently if it is not in CI from the start, because nobody exercises it by hand.
- A probed capability set means the console can be honest about an engine older than itself,
  which is what makes a fleet upgradable one site at a time — the thing an operator actually
  needs.
