# ADR-0014: What may run here — fleet admission, registry governance and the template catalog are one decision taken in three places

- **Status:** Accepted (2026-12-13)
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Relates to:** ADR-0002 D2 step 4 (admission in the pipeline), ADR-0005 (who may act),
  ADR-0006 (GitOps), delonix ADR-0119 D3 (a keyed ceiling inside the single `policy.json`; a
  namespace may only tighten, never loosen), delonix ADR-0123 (Pod and Volume are the written
  Kinds), delonix's image scanner and its feed trap, seiva ADR-0045 (egress guard).

## Context

Three of the twelve capabilities — *policy & admission*, *registry governance*, *templates &
catalog* — are the same question asked at three moments: **what is allowed to run here?**
Asked before a deploy (admission), asked about where an image came from (registry), and asked
by offering a short list of good answers (catalog). Built as three subsystems they drift apart
and the catalog starts offering what admission refuses.

The engine already owns the node-local half. `SecurityPolicy` is a single `policy.json`
singleton with keyed namespace ceilings, and the engine's rule is sharp: **a namespace may
only tighten, never loosen** (delonix ADR-0119 D3). That ADR also recorded the cost that must
not be forgotten here: `deny_unknown_fields` is on, so a policy that exists and does not parse
is an **error, never an absent policy** — which means binaries roll out before fields do.

## Decision

### D1. Fleet policy tightens; it never loosens, and it never silently diverges from the node

A policy written here (organisation- or project-wide) is evaluated in this product's admission
step and, where it maps onto the engine's own `SecurityPolicy` keys, is **pushed to the node
as a tightening**. The engine remains the enforcer of record: this product refusing something
the node would allow is defence in depth; this product allowing something the node refuses is
a visible error, never a surprise at apply time.

The console shows, per environment, the **effective policy** — fleet rules, node policy, and
namespace ceilings composed — with each rule's origin. "Why was this refused" is a panel, not
an investigation.

Rollout follows the engine's ordering rule: a new policy field reaches every node's binary
before any policy document names it, and the console refuses to write a field an environment's
probed version cannot parse (ADR-0003 D4).

### D2. Admission is a typed rule set, not a scripting language

A fixed, versioned catalogue of rule kinds: privileged containers, host namespaces, host path
mounts, capability sets, read-only root, allowed registries, image signature required,
maximum severity of unresolved vulnerabilities, required labels (`cost-centre`, `owner`),
resource ceilings, allowed node selectors, allowed storage classes, egress destinations.

Each rule has three modes — **warn**, **block**, and **dry-run** — per environment. Dry-run is
not a nicety: the only safe way to introduce a rule into a fleet that is already running is to
measure what it *would* have blocked for a week, and the console shows that count before
anyone arms it.

### D3. Registry governance: where images may come from, and what we know about them

Per organisation: an allowlist of registries, mirrors, and per-registry credentials
(envelope-encrypted, seiva ADR-0049). Pull-through and local mirroring for disconnected sites
(ADR-0016). Signature verification (cosign) as a rule in D2 — the engine already signs its VM
images that way (delonix ADR-0017), so the fleet uses one verification story.

Vulnerability data comes from the engine's scanner, and this product inherits one hard-won
lesson from it: **a feed that is frozen looks exactly like a feed that is clean.** The engine
was measured serving a `Debian:12/all.zip` feed frozen since 2024-10. Therefore every scan
result in this product carries its **feed identity and feed age**, an environment whose feed
is stale is marked stale in the fleet list, and a *zero findings* badge is only ever drawn
next to a feed date. A green badge over a dead feed is worse than no badge.

### D4. The catalog offers only what admission permits

A template is a parameterised manifest, owned by a project or the organisation, versioned,
with its parameters typed and validated. Publishing a template **runs it through admission in
dry-run** against the environments it targets, and a template that would be blocked cannot be
published without the refusal being shown and acknowledged. This is the coupling that keeps
the three capabilities one decision.

Templates are the paved road: the fastest path to a correct deployment should be the catalog,
not a hand-written manifest. Where the engine already has `init` templates, the catalog
surfaces them rather than forking them.

### D5. Secrets are references, everywhere, and are never rendered

A manifest in this product names a secret; it never contains one. The engine's own direction
is the same — delonix ADR-0127 F2 turned `env_file` into a generated Secret. The console shows
a secret's name, its version, where it is used and who last changed it, and **never** its
value: not in a form, not in a diff, not in an export, not in a log, not to a model
(ADR-0012 D4). Writing a secret is a write-only field; there is no read path in the API, for
anyone, including an organisation owner.

## Alternatives considered and rejected

**A general policy language (Rego/CEL) from the start.** Rejected for the first version: it
makes every policy a program to review, it moves the real rule set out of the type system, and
it makes "why was this refused" require an interpreter trace. The typed set in D2 covers what
is actually written, and a policy whose shape is not in the catalogue is an ADR-sized decision
by construction — which is correct, because it is one. An escape hatch comes back when a
measured need names it.

**Enforcing only in the engine.** Rejected: a fleet-wide rule has to be visible, uniform and
dry-runnable across environments at different engine versions, and GitOps drafts must be
checked before they reach a node (ADR-0006 D2).

**Enforcing only here.** Rejected outright: this product is not in the path of a kubelet or of
a node-local apply. The engine is the enforcer of record; D1 says so.

**A marketplace of community templates.** Rejected for now: a template is executable intent,
and a catalog of unreviewed intent in an infrastructure console is a supply-chain surface. The
organisation's own catalog first.

## Consequences

- Dry-run requires admission to run over existing workloads, not only over new ones — a
  periodic job that evaluates the fleet as it stands. It is also what powers a compliance
  panel, so it pays for itself twice.
- Feed age on every scan result makes the product look worse than competitors that show a
  green badge unconditionally. That is the honest trade, and ADR-0001 D2's no-silent-failure
  guardrail requires it.
- The engine may need new policy keys to make a fleet rule enforceable at the node. Each is an
  engine pull request, with the binaries-before-fields ordering of D1.
