# ADR-0006: Desired state lives in Git — the console is an editor and a window, never a second source of truth

- **Status:** Accepted (2026-12-13)
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Relates to:** ADR-0002 D2 (the bus is the only writer), ADR-0014 (admission),
  delonix ADR-0021 (`kind: GitOpsSource`, the pull reconciler), ADR-0019 (a stack keeps a
  revision history — a record, never a source of truth), ADR-0045 (a Stack has no state of its
  own), ADR-0007 (the manifest schema is generated from the code), seiva ADR-0045 (egress/SSRF
  guard).

## Context

The image puts *Git repositories — manifests · Helm · config* as the second input to the
control plane, next to identity. That is the correct shape and it is also the trap: most
products in this category offer both a Git source **and** a web form that writes the same
object, and then spend their lifetime explaining which one won.

The engine already took the matching decision for itself. ADR-0019: a stack's revision history
is *a record, never a source of truth*. ADR-0045: a stack has no state of its own. ADR-0021:
the pull reconciler is a `kind: GitOpsSource`, opt-in and still daemonless. This product has
to be consistent with that, not invent a parallel answer.

## Decision

### D1. Every environment is in one of two modes, and it says which, always

- **imperative** — the console is the author. Changes are applied directly; the product keeps
  the revision history and the audit record. This is where a team starts, and where a lab
  stays.
- **declarative** — a Git source is the author. The console's write forms are **disabled**
  for objects the source owns, with a link to the file and the line that owns them. Changing
  such an object means opening a pull request, which the console can draft.

The mode is per environment, shown in its header, and switching is a deliberate, audited act
with a migration step: entering declarative mode **exports current state to a branch** and
requires the operator to merge it before the reconciler is armed, so declarative mode never
begins by deleting what nobody wrote down.

### D2. The console drafts, the repository decides

The web forms do not disappear in declarative mode — they become **generators**. "Deploy a
container" fills the same form, validates against the generated manifest schema
(`delonix manifest schema`, delonix ADR-0007), and produces a commit on a branch with a pull
request, not an apply. The operator gets the convenience of a form and the organisation gets
review, history and revert for free.

### D3. Drift is the engine's word, and we show it unchanged

The engine already computes drift by comparing the registry (`delonix … plan` / `drift`), and
it does so **without probing the live node** — a deliberate engine decision. This product does
not add a second drift computation with different semantics. It renders the engine's answer,
labels it with exactly what it means — *declared versus recorded*, not *declared versus
running* — and offers reconcile, ignore-with-reason, or adopt.

The one thing this product adds is fleet shape: forty environments, one table, drift count per
environment, and a diff that is readable without a terminal.

### D4. A repository is an object with an owner, and its credential never leaves the server

A `GitSource` belongs to a project. Its credential (deploy key, token, or a GitHub App
installation) is envelope-encrypted (seiva ADR-0049) and used only by the fetcher. Every URL
this product resolves on a user's behalf — Git remote, Helm repository, template index,
webhook target, registry — goes through the **egress guard** (seiva ADR-0045): private ranges,
loopback, link-local and cloud metadata addresses are refused, after DNS resolution and after
every redirect. A user-supplied URL is the shortest path from a web console to the internal
network, and it is closed by default here, not by a reviewer remembering.

### D5. Helm and Kustomize are rendered, then admitted, then applied

Rendering happens **server-side, in a sandbox with no network and no credentials**, and
produces plain manifests. Those manifests then go through admission (ADR-0014) like anything
else. A chart is untrusted input: it is a program, and it runs where it can do nothing.

### D6. Reconciliation is a job, with a visible last-sync and a visible failure

Interval per source, with manual sync. A failed sync is a state the environment carries in the
fleet list, with the error and the commit that failed — not a line in a log somebody has to
go and find. Three consecutive failures raise an alert (ADR-0017 — metrics and alerting).

## Alternatives considered and rejected

**Only GitOps, no imperative mode.** Ideologically clean and commercially wrong: the first
hour with a new tool is imperative, and a product that forbids the first hour is not adopted.

**Both modes at once on the same objects**, with "last write wins". Rejected: that is the
ambiguity the whole ADR exists to remove.

**Rendering Helm on the node.** Rejected: it puts an arbitrary program next to the engine's
privileges. Render where it is harmless.

**Writing our own reconciler for Kubernetes environments.** Rejected: where the environment is
Kubernetes and the team already runs Argo CD or Flux, this product **shows** that reconciler's
state rather than competing with it. A second reconciler against one cluster is a fight.

## Consequences

- Two modes means every write path has two shapes (apply / draft a commit). It is paid once,
  in the command layer, because the bus is the only writer (ADR-0002 D2).
- The export-on-switch in D1 is the difference between adopting GitOps and losing a weekend.
- The egress guard will block something a user wanted — an internal Git server on a private
  address. That is handled by an explicit, per-organisation allowlist of destinations, which
  is an audited setting, not a flag someone flips in a config file.
