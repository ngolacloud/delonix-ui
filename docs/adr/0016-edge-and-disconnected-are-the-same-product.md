# ADR-0016: An air-gapped site is governed like a cloud cluster — the same commands, signed and queued, with time told honestly

- **Status:** Accepted (2026-12-13)
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Relates to:** ADR-0003 (three transports, one agent), ADR-0006 (GitOps), ADR-0008 D6
  (the spine with honest timestamps), ADR-0013 (audit), ADR-0014 D3 (registry mirroring),
  delonix ADR-0118 (site recovery), ADR-0117 (a node's declared region is true while it holds
  data).

## Context

The design the owner drew says it plainly: *tunneled where there is connectivity, fully
asynchronous where there is not, so an air-gapped edge site is governed the same way as a
cloud cluster*. In Angola this is not an edge case — a site may be a mine with a satellite
window, a boat, a branch with a link that works in the morning, or a rack that is airgapped by
policy and will never have a link at all.

Every product in this category that bolted disconnected operation on afterwards ended with a
second, weaker product for the edge: fewer features, a different permission model, a different
audit trail. The decision here is to pay the cost once, in the core, so there is one product.

## Decision

### D1. An intent is a signed, self-contained bundle; connectivity only changes how it travels

Every command (ADR-0002 D2) already carries everything needed to execute it: the identity that
issued it, the authorization decision, the admission decision, the target, the arguments, an
idempotency key and an expiry. For a disconnected environment it is serialised, signed by the
console's key, and queued. The bundle travels by tunnel, by a nightly window, or on a USB
stick carried by a person — the agent verifies the signature, checks the expiry, checks the
idempotency key against what it has already applied, and executes.

Results travel the same way back: a results bundle, signed by the agent, carrying the outcome,
the events, the audit entries and the metering rollups (ADR-0010) from the period.

### D2. Every intent expires, and an expired intent is refused at the site

A command that has been in a bag for three weeks may no longer be a good idea. Every bundle
carries an expiry — short by default, extendable per environment to match its courier cadence
— and an expired bundle is refused at the site, with the refusal returned in the next results
bundle. The alternative, executing stale intent, is how a disconnected site gets a change
somebody cancelled a fortnight ago.

### D3. Conflicts are detected, never merged automatically

A site that was changed locally while a bundle was in transit is a conflict. The agent detects
it by comparing the state hash the bundle was built against with the state it finds, and
**refuses, reporting both**. The operator decides: re-plan against current state, force, or
abandon. Automatic merge of infrastructure intent is not offered, at any latency.

### D4. Time is told twice, everywhere

Every event, every metric sample, every audit record from a disconnected site carries
`occurred_at` (site clock, with the site's clock offset recorded when known) and `received_at`
(ours). The console shows the second and lets you sort by the first, and never silently
presents one as the other. An environment's **data age** is a first-class field in the fleet
list: *last contact 4 days ago* is as important as any health indicator, and a panel with
four-day-old data says so on its face.

### D5. The site is autonomous while it is alone

Nothing about the engine depends on this product being reachable — it is daemonless and
node-local by construction, and that property is preserved deliberately. A disconnected site
keeps running, keeps restarting what fails, keeps enforcing its node policy, and keeps
metering into its local ledger. Losing the console loses governance and visibility, never
availability. This is the property that makes it acceptable to govern a mine from Luanda.

### D6. Content travels too, not just intent

An image, a chart, a template or a vulnerability feed also has to reach a site with no
registry access. The same bundle mechanism carries a content set — signed, deduplicated
against what the site already holds, resumable across courier runs — into the site's local
mirror (ADR-0014 D3). A deploy whose image never arrived fails at the bundle check, before it
is attempted, with a clear reason.

Feed age (ADR-0014 D3) matters most here: a disconnected site's scanner feed is stale by
construction, and the console shows exactly how stale rather than a green badge.

### D7. One permission model, one audit trail

A disconnected environment is an environment (ADR-0003 D1). The same roles, the same scope
check, the same audit records — merged on arrival with their original timestamps, with the
gap itself recorded as an auditable period. There is no edge-mode with weaker rules.

## Alternatives considered and rejected

**A separate lightweight edge product.** Rejected: it is two products, two permission models,
two audit trails, and the edge one is always the one that misses the security fix.

**Store-and-forward of raw API calls** instead of signed intent bundles. Rejected: an API call
is not self-contained — it assumes a live session, a live authorization decision and a current
state. The bundle carries its own justification, which is what makes it safe to execute hours
later, and what makes the audit trail reconstructible.

**Last-write-wins on reconnect.** Rejected in D3.

**Normalising all timestamps to server time on arrival.** Rejected in D4: it destroys the only
record of when something actually happened at the site, which is the thing an incident review
needs.

## Consequences

- The bundle format is a versioned, signed contract with its own compatibility rules, and it
  must be testable without a disconnected site: CI runs a simulated courier (produce, carry,
  verify, apply, return) on every release. Without that, this capability rots and nobody
  notices until a customer needs it.
- Expiry (D2) will occasionally refuse something an operator wanted. That is the correct
  failure, and the message says how to re-issue.
- Because intent is signed by the console, the console's signing key is a serious asset: it
  lives in the KMS (seiva ADR-0049), rotates, and the agent accepts a key only through an
  attested rotation. Key compromise is the threat model for this feature and is addressed
  explicitly rather than assumed away.
