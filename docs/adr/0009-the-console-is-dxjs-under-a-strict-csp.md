# ADR-0009: The console is dxjs under a strict CSP — one bundle, no eval, no inline, and every panel honest about where its number came from

- **Status:** Accepted (2026-12-13)
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Relates to:** ADR-0005 D6 (the frontend is not a boundary), ADR-0008 (the live spine),
  ADR-0011 (cost), seiva ADR-0016 (dxjs admin console), dxjs
  `examples/delonix-dx-console` (the proof of concept), `packages/{ui,charts,query,forms,logs,
  terminal,shell,k8s,canvas,i18n,transport,seiva}`.

## Context

The console is to be built in dxjs — the owner's standing decision, and the reason dxjs exists.
The relevant question is not *whether*, it is *what already exists*, because the answer is
"most of it". Measured in `~/workspaces/ngolacloud/dxjs` on 2026-12-13, as published packages
with tests and CSP proofs:

| package | what it gives this product |
|---|---|
| `@dxjs/ui` | app shell (sidebar + top bar), `dataTable` (sortable/searchable/paginated), `statGrid`, `virtualList`, forms controls, command palette, calendar, gantt, icons — translatable since dxjs #17 |
| `@dxjs/charts` | CSP-safe Chart.js wrapper (bar/line/pie/doughnut) — the FinOps panels |
| `@dxjs/query` | cached, deduped reads with invalidation after a mutation |
| `@dxjs/forms` | validated forms, submit disabled until valid |
| `@dxjs/logs` | virtualised multi-source log viewer, merge by time, filter by level/source/text |
| `@dxjs/terminal` | CSP-safe line-oriented terminal over a `LiveSource` — ADR-0007's front end |
| `@dxjs/k8s` | watch store + live resource explorer |
| `@dxjs/shell` | command palette, deduped toasts, topology graph over `@dxjs/canvas` |
| `@dxjs/transport` + `@dxjs/seiva` | the port, and the Seiva error envelope → typed errors, command-bus events → query invalidation |
| `@dxjs/i18n` | pt-AO and en |

`examples/delonix-dx-console` already proved the stack end to end against a mock of the tenant
API, under `default-src 'none'; script-src 'self'; style-src 'self'`.

## Decision

### D1. The strict CSP of the dxjs proofs is the production CSP

`default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:;
connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'`.
No `unsafe-inline`, no `unsafe-eval`, no CDN, no third-party script, no analytics beacon. The
`gate:no-eval` and CSP end-to-end gates dxjs already runs are release gates here too. Plus
HSTS, `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, and
`Cross-Origin-Opener-Policy: same-origin`.

Everything the console renders from the engine — container names, image tags, log lines,
error strings, Git commit messages, environment names — is **untrusted text**. It goes through
text nodes, never through `innerHTML`. `@dxjs/logs` and `@dxjs/terminal` already escape by
construction; the lint that forbids raw HTML sinks is a build gate.

### D2. One bundle, served by the backend, versioned with it

No separate frontend deployment, no CORS between the console and its API (`connect-src 'self'`
means there is nothing to configure). The console is an asset of the binary (ADR-0015 D1), so
a version of the product has exactly one console, and a rollback rolls back both.

### D3. The information architecture is the twelve capabilities, not the twelve menus

The sidebar is organised by what an operator is doing, not by what the backend is made of:

```
Fleet         environments, nodes, health, topology, regions
Workloads     containers, pods, VMs, services, volumes, networks   (per environment)
Delivery      stacks, Git sources, templates & catalog, revisions, drift
Observe       logs, metrics, events, alerts
FinOps        cost, allocation, budgets, recommendations, forecast
Governance    policy & admission, registry rules, images & scans, audit
Access        organisations, teams, projects, roles, API keys, sessions
Terminal      the typed REPL (ADR-0007), per environment
```

An environment is a **context selector in the top bar**, not a navigation level — an operator
compares the same panel across sites far more often than they explore one site's tree.

### D4. Every number carries its provenance, and no panel invents data

A figure on screen shows **what it is, when it was measured, and from where**. A cost figure
states whether it is metered, estimated or forecast (ADR-0011 D5). A metric states its sample
age. An unreachable environment reads *unreachable*, with the age of the last good reading —
it never renders as zero, and a zero on a dashboard always means a measured zero. This is the
no-silent-failure guardrail reaching the pixel.

Loading is a skeleton of the shape that is coming, not a spinner over an empty page, and
`dataTable`/`statGrid` render unconditionally with bindings that fill in — the idiom the POC
already found.

### D5. Dark by default, one accent, and legible to everyone

The visual language of the owner's design: near-black surfaces, one blue accent for flow and
emphasis, bordered cards, generous spacing, and type that stays readable in a noisy
operations room. Light theme ships at the same time, from the same tokens — an operator on a
projector in a bright room is a real user. Colour never carries meaning alone (status is an
icon plus a label plus a colour); contrast meets WCAG AA; every action is reachable by
keyboard; the command palette (`@dxjs/shell`) is the fast path for everything in D3.

Charts follow one system: no gradients that fake precision, no pie chart with eleven slices,
axes that start at zero when the eye will compare heights, and units on the axis rather than
in a tooltip.

### D6. Portuguese and English, from the first screen

`@dxjs/i18n`, with pt-AO as the first-class locale — this is an Angolan product and its
operators work in Portuguese. Every string externalised, with a coverage gate in CI of the
kind the engine already runs for its own catalogue. Currency, dates and number grouping follow
the locale; cost is shown in the organisation's currency, with Kz as the default.

### D7. What the console must never do

Hold a token in `localStorage` (ADR-0004 D3), decide a permission (ADR-0005 D6), hold a
secret in the bundle, render a value the server marked redacted, or display a capability the
environment did not probe (ADR-0003 D4).

## Alternatives considered and rejected

**React plus an existing component library.** The whole reason dxjs exists is to not do this,
and the POC already measured parity across every package this console needs.

**A separately deployed SPA on a CDN.** Rejected: CORS, version skew between console and API,
a third-party origin in the CSP, and a second deployment to roll back.

**Micro-frontends per capability.** Rejected for a product of this size: twelve bundles for
one operator team is organisational structure leaking into a user interface.

## Consequences

- The POC in `dxjs/examples/delonix-dx-console` is the starting skeleton, and the notes it
  already fed upstream (reactive child bindings after `mount()`, keyed rows with mutable
  fields) are known traps rather than surprises.
- Gaps found here flow back into `@dxjs/*` as library work, which is how dxjs gets hardened by
  a real product. Budget for that two-way traffic; it is the point.
- A strict CSP forbids the quick fix that pastes a widget in. Good.
