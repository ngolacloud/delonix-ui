# ADR-0020: The module layout follows Seiva's five layers, and the top-level transports are called surfaces

- **Status:** Accepted (2026-12-13) — **supersedes ADR-0002 D1 only.** Every other decision of
  ADR-0002 (the bus as the only writer, PostgreSQL, the node adapter, jobs) stands unchanged.
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Relates to:** ADR-0002 (the backend is one Seiva application), seiva ADR-0003 (module
  layering and where the facade is implemented), seiva ADR-0001/0002 (foundations, core ports),
  seiva ADR-0029 (the BOLA lint fitness function), `cargo seiva lint`.

## Context

ADR-0002 D1 sketched a layout — one crate per context, with facades between them — written
before the convention it was supposed to follow had been read. Building slice 0.1 read it.

Seiva's modules have **five crates, one per layer**, and the dependency rule is enforced by
the crate graph rather than by review (seiva ADR-0003). Measured in `examples/notes` on
2026-12-13:

| layer | may depend on |
|---|---|
| `facade` | `seiva`, `seiva-http` (for `&Ctx`) — the inbound contract and its DTOs |
| `domain` | **nothing** — entities, invariants, the repository port, framework-free |
| `application` | `domain`, its own `facade`, `seiva-ports` — implements the facade trait, maps domain → DTO |
| `infrastructure` | `application`, `domain`, `seiva-ports` — repositories, adapters |
| `interface` | its own `facade`, `application`, `seiva-http`, `seiva-ports` — **never** `domain` or `infrastructure` |

There is already a tool for the rule: `cargo seiva lint`.

A second thing the reading found: ADR-0002 D1 used the word *interfaces* for the top-level
transports (the console API, the agent endpoint, the MCP server) while Seiva uses *interface*
for a layer **inside** every module. Two meanings of one word in one repository is a defect
that costs a misunderstanding a week forever.

## Decision

### D1. A context is a Seiva module: five crates, the layer rule, no exceptions

```
crates/contexts/<context>/{facade,domain,application,infrastructure,interface}/
```
for the six contexts of ADR-0002 D1 — `iam`, `fleet`, `delivery`, `observe`, `finops`,
`governance`. Crate names are prefixed: `delonix-ui-iam-facade`, `delonix-ui-iam-domain`, and
so on, because they will eventually sit beside Seiva's own crates in one lockfile.

### D2. A context reaches another context **only through its `facade` crate**

This is ADR-0002 D1's intent, now expressed in the convention that can enforce it. Written as
a rule a machine checks:

> A crate under `crates/contexts/A/**` may depend on a crate under `crates/contexts/B/**`
> **only** when B's crate is `delonix-ui-B-facade`.

Everything else across a context boundary — `domain`, `application`, `infrastructure`,
`interface` — is forbidden, and so is any dependency on a surface or on the server.

### D3. The top-level transports are **surfaces**, not interfaces

```
crates/surfaces/{api,agent-api,mcp}/
```

A surface composes module `interface` crates onto a transport; a module's `interface` layer
adapts that module to a transport. Different jobs, now different words. `crates/adapters/`
keeps its meaning from ADR-0002 D1 (`node-client`, `k8s-client`, `git`, `siem`, and the
quarantined `docker-client` of ADR-0018 D3).

### D4. The layer rule is a gate from the first commit, and it does not wait for Seiva

`scripts/layer_gate.py` reads every `Cargo.toml` in the workspace and enforces D1, D2, D3 plus
the `domain` layer's zero-dependency rule and ADR-0018 D3's quarantine, with no toolchain
beyond Python. It runs in CI and locally in well under a second.

It is **not** a replacement for `cargo seiva lint`: once the framework is wired (slice 0.3),
both run. One knows this repository's topology, the other knows Seiva's rules. A gate that is
only added after the code it constrains is a gate that will be argued with.

**A gate is proved by making it fail.** `scripts/layer_gate.py --self-test` plants each
forbidden edge in a copy of the manifests and requires a refusal for every one, so a gate that
silently stops checking is itself caught.

## Alternatives considered and rejected

**Keeping ADR-0002 D1's flatter layout** (one crate per context) and enforcing the boundary by
module visibility inside each crate. Rejected: `pub(crate)` is not a boundary between teams or
between pull requests, and it gives up the tool (`cargo seiva lint`) that already exists.

**Four layers, folding `infrastructure` into `application`.** Rejected: it is where the
repository implementations live, and merging them puts SQL in the layer that must stay
testable without a database.

**Renaming Seiva's layer instead of our transports.** Rejected: Seiva is upstream and has
fifty ADRs using the word. The downstream repository moves.

**Waiting for the framework before adding the gate.** Rejected in D4: slice 0.1's whole
purpose is that the fences exist before the code.

## Consequences

- Thirty crates for six contexts, plus surfaces, adapters and the server. The count looks
  heavy and is mostly empty files whose job is to make a forbidden dependency impossible to
  write by accident. The build cost is near zero; the review cost it removes is not.
- ADR-0002 D1 is superseded and stays in the record, which is how a reader learns that the
  first sketch was wrong and why.
- The gate's `--self-test` is the pattern for every fitness function in this repository: a
  gate that has never been seen to fail is a gate nobody should trust.
