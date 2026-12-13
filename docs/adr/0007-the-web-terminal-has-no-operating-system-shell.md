# ADR-0007: The web terminal has no operating-system shell — it is a typed front end to the node contract, and the only PTY is inside a container

- **Status:** Accepted (2026-12-13) — the owner's decision of this date.
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Relates to:** ADR-0001 D2 (no OS shell reachable from the web — a guardrail of this repo),
  ADR-0002 D2 (every mutation is a command on the bus), ADR-0005 (who may open what),
  ADR-0008 (the live spine), ADR-0013 (audit), delonix ADR-0041 (the node contract),
  `crates/interfaces/delonix-node-api/src/container_exec.rs`.

## Context

An operator needs a command line. A web console that cannot do the thing the CLI does is a
toy, and the first workaround anyone finds is an `ssh` session that this product cannot see,
cannot authorize and cannot audit — which defeats every other ADR here.

The obvious implementation is the one every competitor ships: a PTY on the host, a shell, and
a WebSocket. It is also an **arbitrary code execution service with a login page**. The usual
mitigation is an allowlist of commands, and the usual outcome is that the allowlist leaks:
a permitted command takes a file path, or a format string, or a sub-shell, or an editor, and
the box is open. An allowlist over a shell is a list of things you believed about a binary.

The engine, meanwhile, publishes its surface twice over: **379 CLI leaves**
(`scripts/cli_baseline.tsv`, measured 2026-12-13) and **69 RPCs** in
`proto/delonix/node/v1`. The command line an operator wants is the first list; the thing that
can be executed safely is the second.

## Decision

### D1. The terminal parses. It does not execute

A line typed in the console terminal is **parsed in this product's backend against a grammar
generated from the engine's own CLI definition**, resolved to a leaf, and dispatched as a
command on the bus (ADR-0002 D2) which calls the node contract. At no point does any process
get spawned on the node on behalf of a terminal line. There is no shell, so there is nothing
to escape from: no pipes, no redirection, no globbing, no `$(…)`, no `;`, no `&&`, no
environment inheritance — because there is no process to inherit anything.

A line that does not resolve to a leaf is a parse error with a suggestion, never a fallback to
anything.

### D2. The grammar is generated, never hand-written

A hand-maintained list of 379 leaves is stale the week it is written, and a stale grammar is
either a missing feature or — worse — a permissive one. The engine gains a machine-readable
dump of its own command tree (`delonix cli schema -o json`: leaves, arguments, types,
required/optional, destructive yes/no), which this product consumes at build time to generate
the parser, the completion, and the help. That dump is an engine pull request, which is
exactly how ADR-0001 D1 says a gap gets closed. Until it lands, the generator reads
`scripts/cli_baseline.tsv` plus the real `--help` text the way `docs/gen.py` already does,
and CI fails when the engine's leaf count changes and ours does not.

**The grammar is a projection, not a superset**: a leaf that does not exist in the engine
cannot be typed, and a leaf the environment's capability probe (ADR-0003 D4) says is absent is
refused with that reason.

### D3. Every line is a command: authorized, admitted, audited, rate-limited

The terminal has no privileged path. A typed line goes through the same seven pipeline steps
as a button click, which means:

- a **viewer** cannot open the terminal at all;
- a **developer** gets the leaves that act inside granted namespaces, and no others;
- a destructive leaf (ADR-0005 D5) requires the same re-authentication a button would;
- the audit record (ADR-0013) carries the **parsed, structured command** — leaf plus named
  arguments, with secret-shaped values redacted — not the raw line. Arguments are redacted by
  the same module the MCP surface uses (ADR-0012 D4), so one redaction has one test suite.

A session is bound to one environment and one project scope, is recorded end to end, and is
replayable by an auditor.

### D4. The only PTY is `exec` into a container, and it is a different permission

Attaching to a process inside a workload is a real operational need and the engine already
serves it (`container_exec`). That stream *is* a PTY, and it is the container's shell with the
container's identity, inside the container's namespaces and cgroup — not the node's.

It is governed separately and strictly:

- a distinct permission, not implied by **developer**, granted per project;
- refused outright where the workload is privileged, shares the host's PID or network
  namespace, or mounts the engine's state root — because in those cases "inside the container"
  is a word, not a boundary;
- time-boxed, with an idle timeout, a visible banner naming the recorded session, and a
  full transcript in the audit store (which is why the transcript is treated as secret-bearing
  data and encrypted at rest);
- never available on an environment in declarative mode for an object the Git source owns,
  beyond read-only commands — otherwise GitOps is a suggestion (ADR-0006 D1).

### D5. The host shell is reachable, and it is reachable the old way

This product does not pretend an operator never needs a root shell on a node. It refuses to be
the thing that provides it. Node-level break-glass stays with the organisation's existing
bastion, VPN and MFA (ADR-0004), outside this product entirely. What this product offers is
that the other 95% of the work no longer needs that door opened, so its use becomes rare and
therefore noticeable.

## Alternatives considered and rejected

**PTY on the node with an argv allowlist.** The fast path: it covers the whole CLI on day one.
Rejected by the owner on 2026-12-13. Every leaf that accepts a path, a manifest, a template or
an editor is a potential escape, and the proof obligation is per-leaf, forever, against 379
leaves that change weekly.

**PTY on the node inside a locked-down container with the engine's socket mounted.** Better,
and still rejected: mounting the control socket into a shell *is* the privilege boundary, and
a new privilege boundary requires a GO/NO-GO spike (inherited guardrail). The spike's
conclusion is already visible — the socket is the whole engine.

**A REPL by default and a restricted PTY for operators** (the third option offered). Rejected
for the first version: two mechanisms means the safe one is the one nobody hardens, and the
decision would be re-litigated at every incident. If a measured need survives six months of
D1, it comes back as its own ADR with a spike.

**Rendering the engine's `--help` as a form instead of a terminal.** Not an alternative — it
is ADR-0009's job, and the terminal exists for people who type faster than they click.

## Consequences

- A leaf whose behaviour genuinely requires a local shell on the node (rare, and mostly
  diagnostic) is simply not available in this product. It is listed, with its reason, in the
  capability matrix — visibly absent, never silently missing.
- The parser is a real piece of engineering with its own fuzz tests: it is the thing standing
  between a text field and a fleet. It is also the piece that makes completion, inline help and
  "explain this command" (ADR-0012) possible, which a PTY would never have given.
- The engine gains `cli schema -o json`, which it wants anyway for its own documentation and
  completion generation.
- Audit becomes genuinely useful: structured commands are queryable — *who ran a destructive
  leaf against production last month* is a `WHERE` clause, not a grep over terminal scrollback.
