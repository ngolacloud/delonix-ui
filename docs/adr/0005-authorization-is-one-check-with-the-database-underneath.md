# ADR-0005: Authorization is one check in the application and row-level security underneath — two independent layers, deny by default

- **Status:** Accepted (2026-12-13)
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Relates to:** ADR-0002 D2 (the pipeline), ADR-0003 (the environment), ADR-0004 (identity),
  ADR-0013 (audit), seiva ADR-0005 (object-level authorization), 0019 (fail-closed
  authorization), 0029 (the BOLA lint fitness function), 0044 (native RLS).

## Context

This is the decision that, if it is wrong, loses a customer's infrastructure to another
customer. Every other ADR here can be revised; this one has to be right the first time.

Two facts shape it. First, the engine has no idea what a tenant is and never will (its
guardrail #2) — so isolation is *entirely* this product's responsibility, with no help from
below. Second, the thing being isolated is not rows in a table, it is **the right to execute
on a machine**: a leak here is not a disclosure, it is somebody else's workload stopped.

## Decision

### D1. Four levels, each a strict subset of the one above

```
organisation            the tenant boundary. Billing, identity provider, price book.
  └── project           a unit of work and of cost. Grants live here.
        └── environment ADR-0003. Belongs to exactly one organisation; granted to projects.
              └── namespace / stack / workload   the engine's own objects.
```

An **environment belongs to one organisation for its whole life** (ADR-0003). A project is
granted *reach* into an environment, optionally narrowed to a set of engine namespaces. A user
is a member of teams; a team holds roles on projects. A user's effective permission on an
object is the union of their teams' roles on the project that owns the path to that object —
and the empty union is denial.

### D2. The tenant comes from the session, never from the request

The organisation id is read from the validated session or service identity and nowhere else.
No handler accepts an organisation, a tenant or an owner from a path, a query parameter, a
body or a header. Where a request names a project or an environment, that name is **resolved
within the session's organisation** and a miss is a miss — the same `404` whether the object
does not exist or belongs to someone else. Existence is not disclosed by a status code or by
a timing difference on the resolution path.

### D3. One scope check, in the pipeline, fail-closed

The authz behavior (ADR-0002 D2, step 2) is the only place a permission decision is made. It
takes the identity, the command, and the object path, and answers allow/deny. A command whose
object path it cannot resolve is **denied** (seiva ADR-0019); a permission that is not in the
table does not exist. The BOLA lint (seiva ADR-0029) is a CI gate here, not an advisory: a
query that reaches the data layer without a scope **fails the build**.

### D4. Row-level security is the second layer, and it is independent

PostgreSQL RLS (seiva ADR-0044) with `FORCE ROW LEVEL SECURITY` on every tenant-scoped table.
The application role is not the table owner, is not superuser, and does not hold `BYPASSRLS`.
The organisation context is set with `SET LOCAL` inside the transaction, so a pooled connection
cannot carry one request's tenant into the next.

The point of the second layer is that it is **not derived from the first**: a forgotten scope
in a new query is caught by the database, and a mistake in an RLS policy is caught by the
application check. They fail for different reasons, which is the only reason two layers are
worth their cost. A migration that adds a tenant-scoped table without an RLS policy fails CI.

### D5. Roles: five, named for what the person does

| role | can |
|---|---|
| **viewer** | read everything in scope, including logs and cost. No mutation. No terminal. No secret, in any form. |
| **developer** | deploy and manage workloads in granted namespaces; read logs; open a terminal *into a container* in scope; no environment-level change. |
| **operator** | everything in an environment: nodes, networks, storage, images, the delonix REPL (ADR-0007), restarts, backups. Cannot change who has access, and cannot delete an environment. |
| **project admin** | grants inside the project, price-book allocation for the project, templates. |
| **organisation owner** | environments, identity binding, price book, billing, deletion. |

Permissions are a fixed table in code, not rows an administrator composes. Custom roles are
not offered in the first version — a permission matrix a customer can edit is a permission
matrix nobody can reason about, and it is the place privilege escalation hides.

**Destructive actions are a separate permission, never implied by a role.** Deleting an
environment, deleting a volume with data, forcing `--replace all` (delonix ADR-0120), and
rotating an organisation's data key each require an explicit grant *and* a re-authentication
with the user's passkey at the moment of the act.

### D6. The frontend is not a boundary, and we prove it

The console hides what the user cannot do, for usability. The test suite asserts that hiding
is cosmetic: for every mutating endpoint, a CI test drives it with a **viewer** token, with a
token from another organisation, and with a token scoped to a different project, and requires
`403` or `404`. This is generated from the route table, so a new endpoint without the test
does not exist. It is the "tenant A against tenant B" test, and it is a release gate.

### D7. The tenant travels with everything, not just with rows

Organisation id is part of: cache keys, job payloads, event envelopes, object-storage paths,
log records, metric labels, export filenames, and the search index. A background job carries
the identity that scheduled it and re-checks authorization when it runs — a grant revoked
between scheduling and execution revokes the job.

## Alternatives considered and rejected

**A database per tenant.** The strongest isolation available, and rejected for this product:
the fleet view is cross-environment by nature (one operator, forty sites), and the operational
cost of N databases with N migration states is paid every single day against a risk that D3+D4
already covers twice. Revisit if a regulated customer requires physical separation; the
contexts in ADR-0002 D1 make it a deployment choice rather than a rewrite.

**Attribute-based policy (OPA/Rego) from day one.** Rejected for the first version: a policy
language is a second place where authorization lives, and two places means one of them is
stale. The fixed table in D5 is auditable by reading it. ADR-0014 uses a policy engine for
*admission* — what a workload may be — which is a different question from *who may act*.

**Letting an environment be shared across organisations** for a managed-service provider that
runs infrastructure for several clients. Rejected: that provider models each client as an
organisation and holds a platform-administrator identity (ADR-0004 D5) to reach them, which is
auditable and time-boxed. A shared environment is not.

## Consequences

- Every new table costs an RLS policy and every new endpoint costs a cross-tenant test. Both
  are generated or gated so the cost is paid by the generator, not by discipline.
- Custom roles will be asked for. The answer is "name the role you need and we will add it to
  the table in a release", which keeps the matrix finite and reviewable.
- Re-authentication on destructive actions will annoy operators. It is the cheapest available
  defence against a stolen session doing the one thing that cannot be undone.
