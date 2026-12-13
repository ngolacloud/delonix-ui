# Parity against Portainer — row by row, with the ADR that owns it

The assessment of 2026-12-13 compared the console prototype against Portainer. This file is
the audit of that table **against the ADRs**: for each row, which decision covers it, and
what was missing when the audit ran. Verified by grep over `docs/adr/` on 2026-12-13.

Four rows were genuinely uncovered. They produced [ADR-0018](adr/0018-meeting-teams-where-they-are.md)
and [ADR-0019](adr/0019-triggers-destinations-and-no-paid-edition.md).

| capability | Portainer | prototype, 2026-12-13 | owned by | was it covered? |
|---|---|---|---|---|
| Containers, logs, stats, images, volumes, networks, events | yes | yes, in code | 0003, 0008, 0009, 0017 | ✅ covered |
| Console into a container | yes | partial: line-oriented, no TTY | **0007 D4** | ✅ covered — and goes further: a real PTY, with a separate permission, refused on privileged/host-namespace workloads, transcript audited |
| Stacks | yes | partial: Delonix manifests; Compose only in the CLI | 0006, **0018 D1** | ⚠️ **was absent** — the word *Compose* appeared in no ADR. Now: import and lower, show the diff, no round trip |
| Users and roles | yes | partial: two tokens | 0004, 0005 | ✅ covered — five roles, teams, projects, RLS under the scope check |
| Application templates, Git delivery, webhooks | yes | designed only | 0014 D4, 0006, **0019 D1** | ⚠️ **webhooks were absent** — the ADRs had only outbound ones. Now: a scoped machine identity with one verb, never carrying desired state |
| Registry management with credentials | yes | designed only | 0014 D3 | ✅ covered — allowlist, mirrors, signatures, and scan results carry their feed age |
| Several environments (Docker, Swarm, Kubernetes, ACI) | yes | no | 0003 D1, **0018 D3/D4** | ⚠️ **partial and self-contradicting** — `container-host` existed in 0003 while 0001 rejected the Docker socket. Now: a quarantined adapter with a reduced, named capability set and a convert path; **Swarm and ACI refused by name** |
| Helm and Kubernetes management | yes | no | 0006 D5, **0018 D2** | ⚠️ **partial** — rendering was decided, the *release* was not. Now: list, install, upgrade, rollback, history, with values in Git in declarative mode |
| Edge agents | yes | no | 0003 D2, 0016 | ✅ covered — and goes further: signed intent bundles with expiry, conflict detection, two timestamps, one permission model |
| Team RBAC, LDAP/AD, SSO | **paid** | designed (OIDC compiles, untested) | 0004, 0005, **0019 D4** | ✅ covered — and **not a paid edition**: no licence check, no feature gate exists in the code |
| Audit | **paid** | designed only | 0013, **0019 D4** | ✅ covered — append-only, hash-chained, written before the effect; not an edition |
| Scheduled backups to S3 | **paid** | designed only | 0015 D6, 0017 D5, **0019 D2/D3** | ⚠️ **destination model was absent** — `S3` appeared once, as a crate name. Now: three typed destinations, health-checked, with *unverified* until a restore test passes |

## What this product has that the table does not ask about

FinOps from metered quantities to money ([0010](adr/0010-metering-is-a-quantity-ledger.md),
[0011](adr/0011-the-price-book-turns-quantities-into-money.md)) · MCP-orchestrated AI that
proposes and never acts ([0012](adr/0012-the-model-proposes-deterministic-code-decides.md)) ·
a terminal with no OS shell ([0007](adr/0007-the-web-terminal-has-no-operating-system-shell.md)) ·
probed capabilities and provenance on every number
([0003](adr/0003-an-environment-is-the-unit-of-reach.md) D4,
[0009](adr/0009-the-console-is-dxjs-under-a-strict-csp.md) D4) · VMs, networks, storage and
regions, because the engine's contract has them.

## Method, so this can be redone

```sh
cd docs && grep -rniE "compose|swarm|helm|webhook|s3|object storage|podman|docker" adr/*.md
```

Use `-E` with `|`, not `\|` — the first run of this audit used `\|` under `-E`, which searches
for a literal pipe and reported three false absences. The rows above were re-verified.
