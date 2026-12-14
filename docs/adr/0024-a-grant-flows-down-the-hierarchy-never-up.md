# ADR-0024: A grant flows down the hierarchy, never up — and the organisation's grants live on the organisation

- **Status:** Accepted (2026-12-14) — **refines ADR-0005 D1 and D5**, which stand in everything else.
  The owner's answers of this date to the three questions slice 1.1 returned.
- **Date:** 2026-12-14
- **Deciders:** Walter Angolar
- **Relates to:** ADR-0003 (the environment), ADR-0004 D5 (the platform identity),
  ADR-0005 (authorization), ADR-0013 (audit), ADR-0022 D5 and ADR-0023 D1 (the shell
  and the navigation), seiva ADR-0019 (fail-closed authorization).

## Context

Slice 1.1 built ADR-0005's permission table and, in building it, found three things the ADR
had not decided. They were written down as open questions rather than settled quietly in code,
and this is the answer to all three. One of them turned out to be a defect and not a question.

**What was measured, before anything was decided.** The permission table has no dependencies,
so it compiles and answers on its own:

```
carregam access.grant:                 ["project_admin"]
permissões de escopo organização:      ["environment.register", "identity.bind",
                                        "pricebook.manage", "billing.manage",
                                        "organisation.delete", "datakey.rotate"]

viewer ⊂ developer ⊂ operator
project_admin      ∩ operator           = { read }
organisation_owner ∩ operator           = { read }
project_admin      ∩ organisation_owner = { read }

só com organisation_owner, recusadas:  workload.deploy, container.terminal,
                                        environment.operate, engine.repl,
                                        access.grant, cost.allocate, template.manage
cobertura total de um projecto:        operator + project_admin
```

Three facts fall out of that, and the decisions below are each an answer to one:

1. **Nobody could appoint anybody.** The organisation owner carries no `access.grant`, and no
   permission at all is decided at the organisation level that grants anything. D5 is literal
   here — the owner does "environments, identity binding, price book, billing, deletion" and
   not grants — so after the bootstrap there was no way to make a project administrator, and
   an owner could not delegate.
2. **A grant could climb.** D1 says grants live on projects; D5 gives the owner powers about
   no project at all. With no organisation-level grant in the model, slice 1.1 read "holding
   the role anywhere in the organisation" as holding it, and `team_project_roles`' `CHECK`
   accepted `organisation_owner`. Together those are a privilege escalation **inside** one
   tenant: whoever holds `access.grant` on one project writes an `organisation_owner` row on
   that project and reaches billing, the identity binding and the price book. It never crossed
   an organisation — the line that matters most held, and the cross-tenant tests were right
   about it — but it was reachable by a project administrator.
3. **The table already nests, on one axis.** `viewer ⊂ developer ⊂ operator` is a ladder; the
   two administrative roles meet everything else only at `read`.

## Decision

### D1. The technical ladder nests; the administrative roles are orthogonal

This is the answer to "do roles nest?", and it is what the table already said. Reading is the
floor of the whole table, not an alternative to the rest — a literal D5 would leave an owner
unable to see their own fleet. Above that floor:

- `viewer ⊂ developer ⊂ operator`, because an operator who could not deploy would be an
  operator who cannot restart anything, and D5's "everything in an environment … restarts"
  cannot mean less.
- `project_admin` and `organisation_owner` are **not** on that ladder and not on each other's.
  A project administrator's job is grants and cost allocation; making that job carry
  `environment.operate` over nodes, networks and storage widens the blast radius of the person
  who does the paperwork, and buys nothing D5 asked for.

Somebody who needs two sets holds two roles, and that answer is **named rather than left to be
rediscovered**: `Role::PROJECT_FULL_CONTROL` is `[operator, project_admin]`, which a test shows
covers every non-destructive project-level permission and is minimal — drop either and
something is lost. The console writes two rows for "full control of this project". Two grants
in the audit log is a more honest record than one grant that whoever reads it has to expand.

Rejected: a linear order over all five roles. It reads tidily and is a lie about the product.

### D2. Organisation grants live on the organisation, and a grant flows down

`team_organisation_roles (organisation_id, team_id, role)`, with the same two policies, the
same `ENABLE` + `FORCE`, and the same no-`UPDATE` rule as the project grants. It accepts every
one of the five role names, because at that level each is meaningful: "viewer of everything we
run" is a real grant, and so is "project administrator of every project".

`team_project_roles` stops accepting `organisation_owner`. That half closes the escalation
**in the schema**, so it holds even when the check of ADR-0005 D3 is wrong — which is the whole
reason D4 asks for two layers that fail for different reasons.

And the direction is fixed, in one sentence that ADR-0005 D1 already implied with "four levels,
each a strict subset of the one above":

> A role granted on the organisation answers for every project in it. A role granted on a
> project answers for nothing above it.

The upward direction is the one that was wrong, and it was wrong in the repository rather than
in the decision: `held()` filled the organisation list from the project grants. Both halves are
now asserted — the downward flow and the refusal to climb — because asserting only the fixed
one would pass equally well against a model that denies everybody.

Rejected: a nullable `project_id` on the existing table, with `NULL` meaning the organisation.
It saves about twenty lines and costs a schema nobody reads correctly — a primary key cannot
hold `NULL`, so it would need a partial unique index or a sentinel row, and the composite
foreign key would start accepting `NULL` silently.

### D3. `access.grant.organisation`, carried only by the organisation owner

The sixteenth permission becomes seventeen. It is decided at the organisation level and no
other role carries it, which is what makes D2's narrowing hold under its own weight: a project
administrator cannot appoint an organisation owner, because granting at that level needs a
permission they do not have and cannot obtain.

The first organisation owner of an organisation is written by the **platform identity**
(ADR-0004 D5), in the same transaction that creates the organisation — creating a tenant and
naming who owns it are one act, and both are already outside what the application role can do.
From there, owners appoint owners and project administrators.

### D4. The console adopts `appShell` once it has a full-width header

The third question was whether the console keeps its own shell. It does not, once the kit can
hold ADR-0022 D5's shape: a 48 px header across the full width with the brand in it, over a
248 px navigation pane. That is a layout variant of `appShell` in dxjs, not a defect in it, and
it is tracked there.

Measured, so the trade is explicit: the variant lets the console hand back **99 lines of CSS**
(77 of shell shape, 22 of the drawer media query) and **about 49 of `web/src/shell.ts`'s 164**.
It does **not** close the command bar or the details panel, which D5 also asks for and which
stay the console's until the kit grows them.

The reason to do it at all is drift, and the drift already happened twice: both the
`search`/`topbar` defect (dxjs #20) and the flat navigation (#22) were found because this
console had already solved them by hand. Two shells is two places the same fix has to reach.

## Consequences

- One more tenant-scoped table, so one more RLS policy and one more negative control in CI.
  Both are in: opening the new table's policy, taking `FORCE` off it, and widening the role
  `CHECK` back each have to make the cross-tenant suite fail, and each was seen to.
- A deployment that already holds an `organisation_owner` grant on a project fails the
  migration, loudly. That is deliberate — the narrowed `CHECK` is validated against existing
  rows, so such a grant cannot be carried silently into the new model.
- "Full control" is two rows, and somebody will ask for it to be one role. The answer is the
  audit log: one role that means two is a role whose meaning has to be looked up.
- ADR-0005 D1's "grants live here" now has an exception, and the exception is written into the
  level diagram rather than kept in anyone's head.
