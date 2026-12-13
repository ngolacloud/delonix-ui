# ADR-0004: Identity comes from the directory — this product stores no password it can avoid, and every session is short

- **Status:** Accepted (2026-12-13)
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Relates to:** ADR-0005 (authorization), ADR-0013 (audit), seiva ADR-0006 (identity and
  authentication), 0017 (pluggable password hashing), 0035 (refresh tokens), 0036 (MFA TOTP),
  0037 (passkeys/WebAuthn), 0038 (OAuth authorization server), 0039 (SCIM provisioning),
  0040 (OIDC SSO flow).

## Context

The image this product is built against puts *Users — SSO · LDAP · Active Directory · OIDC* as
one of the two inputs to the control plane, and *Identity & SSO* as one of the twelve
capabilities. Seiva already implements the whole of it: OIDC (ADR-0040), SCIM (0039), OAuth
authorization server (0038), passkeys (0037), TOTP (0036), refresh-token rotation (0035).

What remains is not implementation, it is **policy**: what this product does when the
directory is unavailable, who is allowed to exist without the directory, and how long any of
it lasts. Those are the decisions that turn a correct implementation into a safe one.

## Decision

### D1. The directory is the source of truth; local accounts are a named exception

An organisation binds to one OIDC provider (or LDAP/AD through it). Users, their membership
and their deprovisioning arrive by **SCIM** where the provider speaks it, and by
**just-in-time provisioning on first login** where it does not. A user removed from the
directory loses access at the next token validation, not at the next manual review — and where
SCIM is bound, immediately.

Local accounts exist for exactly two cases, both recorded:

- **the break-glass operator** — at least one per installation, because an identity provider
  outage must not lock an operator out of the infrastructure that may be *causing* the
  outage. It is passkey-only (no password at all), its use raises an alert on every login, and
  every action it takes is marked `break_glass` in the audit record (ADR-0013).
- **the first administrator**, created by the installer, which must bind an identity provider
  or a passkey before it can do anything beyond that binding.

Where a password cannot be avoided, Argon2id (seiva ADR-0017), checked against known-breached
lists, with progressive lockout and per-identity rate limiting.

### D2. Phishing-resistant MFA is mandatory for anyone who can change infrastructure

Not offered — required. Passkeys/WebAuthn (seiva ADR-0037) for every role that holds a write
permission in ADR-0005's table, and for every platform administrator. TOTP is accepted only as
a fallback for a user whose device cannot do WebAuthn, and that fallback is an organisation
setting that is **off by default** and shows in the compliance panel while it is on.

### D3. Sessions are short, cookie-borne, and revocable

- Access token: 10 minutes. Refresh token: rotating, revocable, bound to the session family
  (seiva ADR-0035); reuse of a rotated refresh token kills the whole family and alerts.
- The browser holds the session in a cookie — `HttpOnly; Secure; SameSite=Lax` — and **never**
  in `localStorage`. There is no token in JavaScript's reach, so an XSS (which ADR-0009's CSP
  is built to prevent) cannot exfiltrate a long-lived credential even if it happens.
- Logout, password change, role change and directory removal all invalidate live sessions.
- A session carries the organisation it was established for. Switching organisation
  re-establishes the session; it is not a dropdown that rewrites a claim.

### D4. Machine identities are first-class, scoped and expiring

Three kinds, and no fourth:

- **API key** — for CI and scripts. Belongs to a project, carries a role, has a mandatory
  expiry (maximum 365 days, default 90), is stored only as a hash, and is shown once. Last-use
  and source address are recorded; an unused key is flagged at 30 days and expired at 90.
- **Agent certificate** — ADR-0003 D3. Not a user, cannot call the console API.
- **Service account** — for another of our own products (`delonix-360` reading cost data). OAuth
  client credentials (seiva ADR-0038), scoped to read-only grants unless an ADR says otherwise.

### D5. Support access to a customer's organisation is just-in-time, justified and visible

A platform administrator does not hold standing access to an organisation's data. Access is
requested with a reason, is time-boxed (default 60 minutes), is written to the organisation's
own audit log where the customer can read it, and raises a notification to the organisation's
administrators. An installation that is single-tenant on-premises can disable the mechanism;
it cannot disable the record.

## Alternatives considered and rejected

**Tokens in `localStorage` with a bearer header.** The common SPA pattern, and the one that
turns any script injection into full account takeover. Rejected; D3 is not negotiable.

**Letting an organisation turn MFA off for administrators.** Rejected: the roles in question
can destroy a fleet. The setting does not exist.

**No break-glass account.** Considered — it removes a standing high-value target. Rejected:
the failure it prevents (a stolen break-glass credential) is detectable and alerted, while the
failure it causes (nobody can reach the infrastructure during an identity-provider outage) is
exactly the moment the product is most needed.

**Long-lived API keys with no expiry**, because CI breaks when keys expire. Rejected: CI
breaking loudly on a schedule is the mechanism, not the bug. The 90-day default with a
30-day warning and a one-click rotation is the compromise.

## Consequences

- The installer has a real first-run flow to design: create administrator → bind provider or
  passkey → create break-glass → only then anything else.
- SCIM deprovisioning must be tested against at least one real provider before release; the
  promise in D1 is otherwise a claim and not a fact.
- A 10-minute access token means the console refreshes constantly; the refresh path is on the
  hot path of every panel and has to be invisible when it works and obvious when it does not.
