# Architecture Decision Records — delonix-ui

Structural decisions for the Delonix control plane and console — one file per decision,
`NNNN-title.md`, English source, like the engine's and Seiva's.

An ADR states the context, the decision, the alternatives considered **and rejected**, and the
consequences. An accepted ADR is never rewritten: a changed mind gets a new, superseding ADR.
The status line in the document and the status in the table below must say the same thing.

## Guardrails — a decision that breaks one of these is wrong

Inherited from the engine, with one inversion and two additions (see
[ADR-0001](0001-delonix-ui-is-a-fleet-consumer-of-the-node-contract.md) D2):

1. **Contract only.** The engine is reached through `delonix.node.v1`, its MCP surface and its
   published manifest schema. Never its state root, never its crates, never a shell on a node.
2. **Tenancy, licensing and billing live here** — the inversion of the engine's guardrail #2.
   They exist nowhere else, which is why this repository exists.
3. **No operating-system shell is reachable from the web.** ADR-0007.
4. **The frontend is never a security boundary.** Every authorization decision is taken by the
   backend, on every request. ADR-0005.
5. **No silent failure.** Unreachable reads *unreachable*; a number carries its age and its
   source; a capability that was not probed is not offered.
6. **No private-repo dependency.** `delonix`, `seiva` and `dxjs` are public.
7. **A GO/NO-GO spike before any new privilege boundary.** This product is network-exposed.
8. **No primitive written twice.** If Seiva has it, it is used, not re-implemented. ADR-0002.

## Index

| ADR | Title | Status |
|---|---|---|
| [0001](0001-delonix-ui-is-a-fleet-consumer-of-the-node-contract.md) | Delonix-UI is a fleet-level consumer of `delonix.node.v1` — never a fork, a patch or a second engine | **Accepted** (2026-12-13) |
| [0002](0002-the-backend-is-one-seiva-application.md) | The backend is one Seiva application — six contexts, the command bus as the only writer | **Accepted** (2026-12-13) — **D1 superseded by [0020](0020-the-module-layout-follows-seivas-five-layers.md)**, **D2 refined by [0021](0021-where-each-behavior-sits-relative-to-the-transaction.md)**; D3–D5 stand |
| [0003](0003-an-environment-is-the-unit-of-reach.md) | An environment is the unit of reach — one agent, three transports, a measured capability set | **Accepted** (2026-12-13) |
| [0004](0004-identity-comes-from-the-directory.md) | Identity comes from the directory — no password we can avoid, and every session is short | **Accepted** (2026-12-13) |
| [0005](0005-authorization-is-one-check-with-the-database-underneath.md) | Authorization is one check in the application and row-level security underneath | **Accepted** (2026-12-13) — **D1 and D5 refined by [0024](0024-a-grant-flows-down-the-hierarchy-never-up.md)**: organisation grants live on the organisation and a grant flows downward; D2–D4, D6 and D7 stand |
| [0006](0006-desired-state-lives-in-git.md) | Desired state lives in Git — the console is an editor and a window, never a second source of truth | **Accepted** (2026-12-13) |
| [0007](0007-the-web-terminal-has-no-operating-system-shell.md) | The web terminal has no operating-system shell — a typed front end to the node contract | **Accepted** (2026-12-13) |
| [0008](0008-one-live-spine.md) | One live spine — every moving thing is a resumable stream, and the console never polls | **Accepted** (2026-12-13) |
| [0009](0009-the-console-is-dxjs-under-a-strict-csp.md) | The console is dxjs under a strict CSP — one bundle, no eval, every number with its provenance | **Accepted** (2026-12-13) |
| [0010](0010-metering-is-a-quantity-ledger.md) | Metering is a quantity ledger — cumulative counters, differenced on read, never a price | **Accepted** (2026-12-13) |
| [0011](0011-the-price-book-turns-quantities-into-money.md) | The price book turns quantities into money — versioned rates, explicit allocation, honest estimates | **Accepted** (2026-12-13) |
| [0012](0012-the-model-proposes-deterministic-code-decides.md) | The model proposes, deterministic code decides, a person approves | **Accepted** (2026-12-13) |
| [0013](0013-audit-is-append-only-and-leaves-for-the-siem.md) | Audit is append-only, hash-chained, and leaves for the SIEM | **Accepted** (2026-12-13) |
| [0014](0014-admission-registry-governance-and-the-catalog.md) | What may run here — admission, registry governance and the catalog are one decision in three places | **Accepted** (2026-12-13) |
| [0015](0015-one-image-two-targets.md) | One image, two targets — a delonix Pod for the normal case, Kubernetes for critical production | **Accepted** (2026-12-13) |
| [0016](0016-edge-and-disconnected-are-the-same-product.md) | An air-gapped site is governed like a cloud cluster — signed intent bundles, time told honestly | **Accepted** (2026-12-13) |
| [0017](0017-day-two-is-the-product.md) | Day two is the product — lifecycle as a tracked operation, alerting on symptoms | **Accepted** (2026-12-13) |
| [0018](0018-meeting-teams-where-they-are.md) | Meeting teams where they are — Compose imported, Helm releases first-class, Swarm and ACI refused by name | **Accepted** (2026-12-13) |
| [0019](0019-triggers-destinations-and-no-paid-edition.md) | Triggers and destinations — inbound deploy webhooks, backup destinations, and no paid edition | **Accepted** (2026-12-13) |
| [0020](0020-the-module-layout-follows-seivas-five-layers.md) | The module layout follows Seiva's five layers, and the top-level transports are called surfaces | **Accepted** (2026-12-13) — supersedes 0002 D1 |
| [0021](0021-where-each-behavior-sits-relative-to-the-transaction.md) | Where each behavior sits relative to the transaction — audit outside, effect inside, a command that describes itself | **Accepted** (2026-12-13) — refines 0002 D2 |
| [0022](0022-the-look-is-delonix-360s-system-with-the-engines-colour.md) | The look is Delonix 360's design system, the colour is the engine's — tokens generated, contrast computed | **Accepted** (2026-12-13) — amends 0009 D1 and D5 |
| [0023](0023-the-information-architecture-is-the-prototypes.md) | The information architecture is the prototype's — six groups and twenty-one screens, because the seventh group is documentation | **Accepted** (2026-12-13) — supersedes 0009 D3 |
| [0024](0024-a-grant-flows-down-the-hierarchy-never-up.md) | A grant flows down the hierarchy, never up — and the organisation's grants live on the organisation | **Accepted** (2026-12-14) — refines 0005 D1 and D5 |

## Dependencies on decisions in other repositories

| this repo needs | there | state on 2026-12-13 |
|---|---|---|
| quantities published by the engine (core-seconds, byte-seconds), bounded ledger, `DLX-FIN-nnn` findings | delonix ADR-0129 | **draft, not yet decided** — ADR-0010 D3 ships a fallback over the engine's Prometheus series |
| redaction boundary on everything served to a model | delonix ADR-0128 | **accepted 2026-12-13**; D1/D2/D6 built in PR #1406, D4/D5 pending |
| `delonix cli schema -o json` — the machine-readable command tree | delonix, new | **not started**; ADR-0007 D2 generates from `cli_baseline.tsv` + real `--help` until it lands |
| `Pod`/`Volume` translate to Kubernetes | delonix ADR-0123 | **accepted and built** |
| node client-cert renewal authenticated by the current cert | delonix ADR-0108 | accepted — reused as-is by ADR-0003 D3 |
| namespace ceilings in the single `policy.json`, tighten-only | delonix ADR-0119 D3 | decided 2026-12-05 |

## Questions returned to the owner, and answered

A decision an ADR did not make, and that building a slice forced, is written here rather than
settled quietly in code. All three questions slice 1.1 returned were answered on 2026-12-14 by
[ADR-0024](0024-a-grant-flows-down-the-hierarchy-never-up.md); the table is kept so that the
record shows what was asked, not only what was decided.

| # | the question | the answer | where |
|---|---|---|---|
| Q1 | **Do roles nest?** ADR-0005 D5 lists what each role *can*, and never says whether an operator also has a developer's deploy or an owner an operator's powers. | **The technical ladder nests; the administrative roles are orthogonal.** `viewer ⊂ developer ⊂ operator`, measured; `project_admin` and `organisation_owner` meet everything else only at `read`. Somebody who needs two sets holds two roles, and that answer is named: `Role::PROJECT_FULL_CONTROL`, proved to cover every project power and to be minimal. | 0024 D1 |
| Q2 | **Where does an organisation-level grant live?** D1 says grants live on projects. D5 gives the organisation owner powers that are about no project at all. The model had no organisation-level grant to hold them. | **On the organisation, in `team_organisation_roles`, and a grant flows downward only.** The question was also a defect: the old reading let a role granted on one project answer an organisation question, which a project administrator could reach. `team_project_roles` no longer accepts `organisation_owner`, so the schema refuses the row even if the application check is wrong. | 0024 D2 |
| Q3 | **Does the console adopt `appShell`?** Two of the three reasons it builds its own shell closed upstream (dxjs #20 and #22). The third is the shape: `appShell` puts the brand in the sidebar, ADR-0022 D5 puts it in a 48 px header across the full width. | **Yes, once the kit has a full-width header variant**, which is tracked in dxjs. Measured: the variant returns 99 lines of CSS and about 49 of `web/src/shell.ts`, and does not close the command bar or the details panel. | 0024 D4 |

### And one the answers raised

ADR-0005 D5 gave nobody a grant at the organisation level, so after the bootstrap there was no
way to appoint a project administrator and an owner could not delegate. That is closed by the
seventeenth permission, `access.grant.organisation`, carried only by the organisation owner
(0024 D3) — with the first owner written by the platform identity in the same transaction that
creates the organisation.

## Corrections made while building

Not an open question — a thing that was wrong, measured, and fixed in the slice that found it.
Listed here because it changes how an accepted ADR's promise is kept, and the owner may want an
amendment to say so in the ADR itself.

**The platform escape hatch was a switch the application could flip** (found in slice 1.1, fixed
there). ADR-0004 D5 gives a platform administrator a way to act inside somebody else's
organisation, and slice 0.2 implemented it as the session setting `delonix_ui.platform`. A
session setting is something the application role sets for itself. Measured on 2026-12-14
against a real PostgreSQL, as `delonix_ui_app`: a scoped transaction saw **one** organisation,
and the same role with `set_config('delonix_ui.platform','on',true)` saw **every** organisation.

That defeats what ADR-0005 D4 is for. The second layer is supposed to catch what the
application gets wrong; a switch the application can turn off is derived from the application
being right, so one SQL injection — or one careless `set_config` in a query written a year from
now — takes the whole layer away.

`delonix_ui_is_platform()` now requires the setting **and** membership of a new role,
`delonix_ui_platform`, which `bootstrap.sql` creates, grants to the owner, and refuses to grant
to the application. Four corners are asserted in
`iam/infrastructure/tests/cross_tenant.rs::the_application_role_cannot_turn_the_platform_switch_on`,
and CI puts the old definition back and requires the test to fail.

**An existing database must have `deploy/sql/bootstrap.sql` re-run (as a superuser) before this
migration.** It fails with that sentence rather than with a missing-role error.

**A grant on one project could answer for the organisation** (found in slice 1.1 as the open
question Q2, fixed in slice 1.1b). With no organisation-level grant in the model, "holding the
role anywhere in the organisation" was the only consistent reading, and `team_project_roles`
accepted `organisation_owner`. Together that is a privilege escalation inside a single tenant:
`access.grant` on one project is enough to write an owner row on that project and reach
billing, the identity binding and the price book. Measured in the domain crate, which needs no
database:

```
decide(billing.manage, "organisation", held{ organisation_wide: [organisation_owner] }) -> Ok
```

It never crossed an organisation, and the cross-tenant suite was right about that the whole
time — which is the point of the suite, and also its limit: it asks whether A can see B, and
this was A reaching above itself. Closed by [ADR-0024](0024-a-grant-flows-down-the-hierarchy-never-up.md)
D2 in two independent places — the model stopped reading project grants upward, and the schema
stopped accepting the row. CI widens the `CHECK` back and requires the suite to fail.

**An existing database that already holds such a grant fails the migration**, loudly, because
a narrowed `CHECK` is validated against the rows already there. Move the grant to
`team_organisation_roles` first.
