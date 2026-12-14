# Build order

The ADRs decide; this file sequences. Each slice names what it delivers, which ADRs it
implements, and **the gate that proves it** — a slice without a gate is not done.

The ordering principle: the things that are expensive to retrofit go first (tenancy, the bus,
the spine, audit), the things that are visible go early enough to steer the design, and the
things that depend on another repository are placed where their dependency is already known.

## Phase 0 — the skeleton and its fences

| # | slice | ADRs | gate |
|---|---|---|---|
| 0.1 | ✅ **done** — Cargo workspace, 38 crates (6 contexts × 5 layers, 3 surfaces, 4 adapters, the server), `scripts/layer_gate.py`, CI | 0002 D1 → **0020** | the gate runs clean over 38 crates **and** its `--self-test` plants 15 forbidden edges and requires a refusal for each |
| 0.2 | ✅ **done** — `migrations/`, `deploy/sql/bootstrap.sql` (roles, so migrations never need CREATEROLE), the `delonix-ui-postgres` adapter (`tenant_tx`/`platform_tx` via `set_config`), `scripts/rls_gate.py`, the live SQL proof and its Rust twin | 0002 D3, 0005 D4, 0015 D5 | the rls gate refuses a tenant table without ENABLE+FORCE+policy (self-test: 10 violations planted, 4 false positives guarded); the live proof runs T1–T8 as a **non-superuser owner** and as the app role, and **fails when `FORCE` is removed** |
| 0.3 | ✅ **done** — `crates/platform`: the chain of ADR-0021 D1 over Seiva's `Instrument`/`Validate`/`Transactional`, plus our `RequireIdentity`/`Authorize`/`Admit`/`Audit`, the `Described` bound, and `scripts/bus_gate.py` | 0002 D2 → **0021** | the bus gate refuses a direct `handler.handle(cmd)` outside the pipeline (self-test: 3 planted, 5 false positives guarded); 8 pipeline tests assert the order, fail-closed authz, the tenant scope, and that a refusal **and** a failed handler both leave a record. `cargo seiva lint` is the module-manifest contract check, not this — it lands at 1.1 (ADR-0021 D6) |
| 0.4 | ✅ **done** — `migrations/…_audit.sql` (chain head + records, append-only by **privilege and by trigger**), `governance/domain::audit` (the canonical encoding, dependency-free), `governance/infrastructure::PostgresAudit`, and `Completion` on the port | 0013 D1, D2, D6 | 6 encoding tests incl. *a moved boundary changes the bytes* and *every field is covered*; the pipeline tests assert the record **and which gate refused**; the live test proves the chain links, that `pending` is committed before the effect, and that **each guard is load-bearing on its own** — the CI removes the column grant and then the trigger, and the test must notice by SQLSTATE which layer went quiet |
| 0.5 | ✅ **done** — `web/` (dxjs pinned by revision, compiled from source by esbuild), the eight groups of ADR-0009 D3, `crates/surfaces/api` serving the embedded bundle with the exact policy, `scripts/csp_gate.py`, the Playwright proof | 0009 D1, D2 | the csp gate refuses inline script/style, `on*=` handlers, `eval`, the raw-HTML family and any remote origin (self-test: 17 planted, 7 false positives guarded); the Rust test asserts the eight headers **literally** on every route including the 404 and the 304; the e2e drives a real Chromium against the real binary and fails on any CSP violation, any page error or any failed request — **proved to bite**: an inline `<script>` planted in `index.html` was refused by the gate and reported by the browser as a violation |
| 0.6 | ✅ **done** — the design system: `docs/design/` and `tokens.json` as the single source, `scripts/gen_tokens.py`, `scripts/design_gate.py`, IBM Plex self-hosted, and the shell rebuilt to ADR-0023's six groups and twenty-one screens | **0022**, **0023** | the design gate regenerates the CSS and refuses a difference, computes **78 contrast pairs in both themes** (worst 4.46:1, each against the ratio it declares) and refuses a raw hex outside the generated file (self-test: 5 planted, the correct system clean); the e2e asserts six groups, twenty-one screens, IBM Plex loaded under `font-src 'self'`, both themes switching, and **no fabricated figure on screen** |

## Phase 1 — identity, tenancy, and the first real reach

| # | slice | ADRs | gate |
|---|---|---|---|
| 1.1 | ✅ **done** — `migrations/…_tenancy.sql` (users, teams, projects, memberships, the grant of a role on a project, all with ENABLE+FORCE and composite keys that refuse a cross-organisation membership; and the platform escape hatch stops being a setting the application role can flip — measured, see the corrections in `docs/adr/README.md`), `iam/domain::authz` (the five roles and the fixed permission table as pure functions over no dependency), `iam/infrastructure::PostgresRoles` implementing `ScopeCheck`, and `scripts/authz_gate.py` | 0005 D1, D3, D5, D6 | 14 table tests assert all eighty role × permission answers, that no role carries a destructive permission and that the empty union denies — **proved to bite**: giving the viewer a deploy and the owner a delete each failed the right test. The live test asks the same question inside two organisations whose subject, project slug and team slug are IDENTICAL and requires two answers; CI then opens the policy and removes FORCE in turn and requires it to fail each time. The authz gate refuses a mutating route with no cross-tenant test and a `Descriptor` whose command is in no permission table (self-test: 16 cases, fixtures in tests excluded and the same line in production refused) |
| 1.1b | ✅ **done** — the owner's answers to the three questions slice 1.1 returned ([ADR-0024](adr/0024-a-grant-flows-down-the-hierarchy-never-up.md)): the lattice decided (the technical ladder nests, the administrative roles are orthogonal, and `Role::PROJECT_FULL_CONTROL` names the two-role answer), `migrations/…_organisation_grants.sql` (organisation grants on their own table; `team_project_roles` stops accepting `organisation_owner`), the seventeenth permission `access.grant.organisation` so that an owner can delegate at all, and `held()` reading the two levels as two lists | 0024 D1–D3, 0005 D1/D4/D5 | 19 table tests, and **six mutants planted, six killed by the right test**: stopping the grant flowing down, letting it climb again, taking the owner's grant away, widening the migration's `CHECK`, padding the full-control preset, and giving the project admin a deploy. 12 live tests against PostgreSQL 17, including the schema refusing an `organisation_owner` row on a project with `23514` while the four project roles still go in. CI gained three negative controls on the new table — permissive policy, `FORCE` removed, `CHECK` widened — each seen to turn the suite red |
| 1.2 | OIDC login, sessions in cookies, refresh rotation, passkeys, break-glass | 0004 | SCIM deprovisioning tested against one real provider |
| 1.3 | API keys and service accounts, hashed, expiring | 0004 D4 | an expired key is refused; last-use recorded |
| 1.4 | `delonix-ui-node-client`: generated stubs, mTLS, error mapping, version negotiation | 0001 D1, 0003 D3/D4 | no other crate imports the generated types |
| 1.5 | Environment registration (direct transport), capability probe, fleet list | 0003 D1/D4/D5, 0017 D4 | an unreachable environment renders *unreachable*, never zero — asserted in the UI test |

## Phase 2 — the live spine and the first operational value

| # | slice | ADRs | gate |
|---|---|---|---|
| 2.1 | SSE multiplexing, cursors, snapshot-then-delta, gap reporting | 0008 D1, D2 | a forced disconnect mid-stream resumes without loss, or reports a gap |
| 2.2 | Generated event types, shared by server and console | 0008 D3 | generated client types committed and matching |
| 2.3 | Workloads: list, inspect, lifecycle actions, logs | 0008, 0009 | a revoked grant closes an open stream within one heartbeat |
| 2.4 | Jobs with phases, progress on the spine, claim fencing | 0002 D5, 0017 D1 | a killed replica's job is reclaimed and completes |
| 2.5 | **The typed terminal**: generated grammar, parser, dispatch, completion | 0007 D1–D3 | fuzz the parser; CI fails when the engine's leaf count moves and ours does not |
| 2.6 | `exec` PTY into a container, with its separate permission and transcript | 0007 D4 | refused on privileged / host-namespace workloads — asserted |

## Phase 3 — governance

| # | slice | ADRs | gate |
|---|---|---|---|
| 3.1 | Admission rules (typed set), three modes, effective-policy view | 0014 D1, D2 | dry-run counts what a rule *would* have blocked across the fleet |
| 3.2 | Registry allowlist, signatures, scan results **with feed age** | 0014 D3 | a stale feed marks the environment stale; no green badge without a feed date |
| 3.3 | Templates and catalog, published through dry-run admission | 0014 D4 | a template that admission would block cannot be published silently |
| 3.4 | Secrets as references, write-only, never rendered | 0014 D5 | no API path returns a secret value — asserted over the whole route table |
| 3.5 | SIEM export, durable and fenced, with lag metric | 0013 D5 | a SIEM down for 24 h loses no record and blocks no command |
| 3.6 | Inbound deploy webhooks: scoped identity, one verb, HMAC, rate-limited | 0019 D1 | a webhook body carrying a manifest is refused; a burst is dropped and recorded, never queued |

## Phase 4 — delivery

| # | slice | ADRs | gate |
|---|---|---|---|
| 4.1 | Git sources through the egress guard; credentials in KMS | 0006 D4 | SSRF suite: private, loopback, link-local, metadata — before and after redirects |
| 4.2 | Declarative mode, export-on-switch, forms that draft pull requests | 0006 D1, D2 | write forms disabled for Git-owned objects, with the file and line shown |
| 4.3 | Drift shown with the engine's own semantics, fleet-wide | 0006 D3 | labelled *declared vs recorded*, never *vs running* |
| 4.4 | Helm/Kustomize rendering in a sandbox with no network and no credentials | 0006 D5 | the renderer cannot resolve a hostname — asserted |
| 4.5 | Compose import: lower through the engine, show the diff, list what was dropped | 0018 D1 | no path regenerates a `compose.yaml` from Kinds — asserted |
| 4.6 | Helm releases: list, install, upgrade, rollback, history; values in Git when declarative | 0018 D2 | admission runs on rendered output, never on the chart |
| 4.7 | `container-host` adapter, quarantined, with a reduced capability set and a convert path | 0018 D3 | no context crate imports the Docker client — fitness function |
| 4.8 | Portainer configuration importer, read-only, one-shot | 0018 D5 | it reports what it could not carry |

## Phase 5 — FinOps

| # | slice | ADRs | gate | depends on |
|---|---|---|---|---|
| 5.1 | The quantity ledger: schema, partitions, retention, rollups, size panel | 0010 D1, D4 | retention and partition rotation exist in the same PR as the table |
| 5.2 | Agent sampling, source 2 (engine Prometheus) first — works today | 0010 D3 | every row carries its source; a source change is drawn as a marked step |
| 5.3 | Source 1 (the engine's own FinOps ledger) | 0010 D3 | — | delonix ADR-0129 accepted |
| 5.4 | Price book: versioned rates, validity windows, three rate kinds | 0011 D2 | re-pricing a past month shows both numbers side by side |
| 5.5 | Allocation of fixed cost, with the unallocated remainder always visible | 0011 D3 | the remainder is never silently spread |
| 5.6 | Cost rollups, drill-down to ledger rows, metered/estimated/forecast labels | 0011 D4, D5 | every figure opens into the rows that produced it |
| 5.7 | Budgets, thresholds, notifications; showback | 0011 D6 | no budget stops a workload |

## Phase 6 — the AI

| # | slice | ADRs | gate |
|---|---|---|---|
| 6.1 | The proposal object: schema, table, lifecycle, review UI | 0012 D1, D6 | no path from model output to node state without a proposal and an approval |
| 6.2 | Findings: display, group, suppress with reason and expiry; `DUI-FIN-nnn` fleet findings | 0010 D6, 0012 D2 | findings are identical on a laptop and on the thousandth node |
| 6.3 | The product's MCP surface: Read and Propose tools only, scope-filtered | 0012 D3 | no Disruptive tool exists on this surface |
| 6.4 | Redaction on the aggregation layer, with the positional parity test | 0012 D4 | parse the served `env` and compare per key — never substring over the document |
| 6.5 | AI metering, budgets, net-saving panel, local-model option | 0012 D5 | the gateway down ⇒ the console is fully usable |

## Phase 7 — production shape

| # | slice | ADRs | gate |
|---|---|---|---|
| 7.1 | The `FROM scratch` image, signed, with SBOM; the agent image | 0015 D1 | no shell in the image — asserted |
| 7.2 | `deploy/delonix/` manifests; CI installs the product with the engine on every PR | 0015 D2 | the engine's own apply path is exercised by its console |
| 7.3 | The Helm chart, three replicas, default-deny NetworkPolicy, PDB | 0015 D3 | a rolling upgrade with two versions live breaks nothing |
| 7.4 | Cross-replica fan-out and tunnelled-agent forwarding | 0015 D4, 0003 D2 | an event from replica B reaches a browser on replica A |
| 7.5 | Backup, restore-in-CI, key material backed up separately | 0015 D6 | last night's backup restores and passes a smoke test, every release |
| 7.6 | Expand-then-contract migration gate | 0015 D5 | a drop in the same release as the code that stops using it fails CI |
| 7.7 | Backup destinations (S3-compatible / path / courier), health-checked, per organisation | 0019 D2, D3 | a destination with no successful write in its period raises an alert; a schedule reads *unverified* until a restore test passes |

## Phase 8 — fleet and edge

| # | slice | ADRs | gate |
|---|---|---|---|
| 8.1 | Operations with phases, cancellation, compensation; cluster lifecycle with pinned versions | 0017 D1, D2 | a cancelled operation leaves a recorded, consistent state |
| 8.2 | Upgrade campaigns: canary, soak, halt on first failure | 0017 D2 | a failure stops everything unstarted |
| 8.3 | The default alert set, grouping, silences with expiry | 0017 D3 | no silence without an expiry |
| 8.4 | Tunnelled transport, end to end | 0003 D2 | no inbound port at the site |
| 8.5 | Signed intent bundles, expiry, conflict detection, content sets | 0016 | a simulated courier run (produce → carry → verify → apply → return) in CI |
| 8.6 | Backup destruction and site recovery as authorised operations | 0017 D5 | destruction requires grant plus re-authentication |

## What is not in any phase, deliberately

Custom role composition (ADR-0005 D5), a general policy language (ADR-0014), an autonomous
optimiser (ADR-0012), a public template marketplace (ADR-0014), a Portainer-compatible HTTP
API (ADR-0001), chargeback invoicing — which belongs to `delonix-360` (ADR-0011 D6).

Each is named in the ADR that rejected it, with the trigger that would reopen it.
