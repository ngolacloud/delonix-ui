#!/usr/bin/env python3
"""The layer gate — ADR-0020 D4.

Reads every `Cargo.toml` in the workspace and refuses a dependency the layering
forbids. No toolchain beyond the standard library, so it runs before the
framework is wired (slice 0.3) and in well under a second.

It does not replace `cargo seiva lint`: that one knows Seiva's rules, this one
knows this repository's topology. Once the framework lands, both run.

    scripts/layer_gate.py              check the workspace
    scripts/layer_gate.py --self-test  plant every forbidden edge and require a refusal

A gate that has never been seen to fail is a gate nobody should trust.
"""

from __future__ import annotations

import sys
import tomllib
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LAYERS = ("facade", "domain", "application", "infrastructure", "interface")

# Framework crates any layer except `domain` may name. `domain` stays
# framework-free (ADR-0020 D1), which is what keeps it testable with no runtime.
SEIVA = {"seiva", "seiva-http", "seiva-ports", "seiva-contract", "seiva-cqrs",
         "seiva-events", "seiva-messaging", "seiva-testing", "seiva-macros"}

# ADR-0018 D3: the Docker socket adapter is quarantined. When slice 4.7 lands,
# the single crate allowed to import it is named here, in the open, and nowhere
# else. Empty means: nothing may import it yet.
DOCKER_CLIENT = "delonix-ui-docker-client"
DOCKER_IMPORTERS: set[str] = set()


@dataclass(frozen=True)
class Crate:
    name: str
    rel: str            # path relative to the repo root
    kind: str           # "context" | "surface" | "adapter" | "server"
    context: str | None  # for kind == "context"
    layer: str | None    # for kind == "context"
    deps: tuple[str, ...]


def classify(rel: str) -> tuple[str, str | None, str | None]:
    parts = rel.split("/")
    if parts[:2] == ["crates", "contexts"]:
        return "context", parts[2], parts[3]
    if parts[:2] == ["crates", "surfaces"]:
        return "surface", None, None
    if parts[:2] == ["crates", "adapters"]:
        return "adapter", None, None
    if parts[:2] == ["crates", "platform"]:
        return "platform", None, None
    if parts[:2] == ["crates", "server"]:
        return "server", None, None
    raise SystemExit(f"layer gate: crate outside the known tree: {rel}")


def load() -> list[Crate]:
    crates = []
    for man in sorted(ROOT.glob("crates/**/Cargo.toml")):
        data = tomllib.loads(man.read_text())
        if "package" not in data:
            continue
        rel = man.parent.relative_to(ROOT).as_posix()
        kind, ctx, layer = classify(rel)
        deps = tuple(sorted(set(data.get("dependencies", {}))
                            | set(data.get("build-dependencies", {}))))
        crates.append(Crate(data["package"]["name"], rel, kind, ctx, layer, deps))
    return crates


def is_ours(dep: str) -> bool:
    return dep.startswith("delonix-ui-")


def ctx_of(dep: str) -> tuple[str, str] | None:
    """`delonix-ui-fleet-domain` -> ("fleet", "domain"); None if not a context crate."""
    if not dep.startswith("delonix-ui-"):
        return None
    tail = dep[len("delonix-ui-"):]
    for layer in LAYERS:
        if tail.endswith("-" + layer):
            return tail[: -len(layer) - 1], layer
    return None


def check(crates: list[Crate]) -> list[str]:
    bad: list[str] = []
    names = {c.name for c in crates}

    def refuse(c: Crate, dep: str, why: str) -> None:
        bad.append(f"{c.rel} ({c.name})\n    depends on {dep}\n    {why}")

    for c in crates:
        for dep in c.deps:
            if dep == DOCKER_CLIENT and c.name not in DOCKER_IMPORTERS:
                refuse(c, dep, "ADR-0018 D3: the Docker adapter is quarantined; "
                               "add the single permitted importer to DOCKER_IMPORTERS, in the open.")
                continue
            if dep == "delonix-ui-server":
                refuse(c, dep, "nothing may depend on the composition root.")
                continue
            if not is_ours(dep):
                # Third-party is the crate's own business, except in `domain`.
                if c.kind == "context" and c.layer == "domain":
                    refuse(c, dep, "ADR-0020 D1: `domain` depends on NOTHING — "
                                   "not the framework, not a third-party crate.")
                continue

            target = ctx_of(dep)

            if c.kind == "context":
                if c.layer == "domain":
                    refuse(c, dep, "ADR-0020 D1: `domain` depends on NOTHING.")
                    continue
                if target is None:
                    # the platform crate, an adapter, or a surface
                    if dep == "delonix-ui-platform":
                        if c.layer == "domain":
                            refuse(c, dep, "ADR-0020 D1: `domain` depends on NOTHING, and that "
                                           "includes the bus — a domain that knows about "
                                           "dispatch is not a domain.")
                        continue
                    if dep.startswith("delonix-ui-surface-"):
                        refuse(c, dep, "a context may not depend on a surface (ADR-0020 D3).")
                    elif c.layer != "infrastructure":
                        refuse(c, dep, "only `infrastructure` may reach an adapter; "
                                       f"`{c.layer}` may not.")
                    continue
                t_ctx, t_layer = target
                if t_ctx != c.context:
                    if t_layer != "facade":
                        refuse(c, dep, f"ADR-0020 D2: across contexts, only "
                                       f"`delonix-ui-{t_ctx}-facade` is reachable — never `{t_layer}`.")
                    continue
                allowed = {
                    "facade": set(),
                    "application": {"domain", "facade"},
                    "infrastructure": {"application", "domain"},
                    "interface": {"facade", "application"},
                }[c.layer]
                if t_layer not in allowed:
                    refuse(c, dep, f"ADR-0020 D1: `{c.layer}` may depend on "
                                   f"{sorted(allowed) or 'nothing in its own module'}, not on `{t_layer}`.")

            elif c.kind == "surface":
                if target is None:
                    continue  # an adapter: allowed
                t_ctx, t_layer = target
                if t_layer not in {"interface", "facade"}:
                    refuse(c, dep, "a surface composes module `interface` crates "
                                   f"(and their facades), never `{t_layer}`.")

            elif c.kind == "platform":
                refuse(c, dep, "the platform crate is the frame: it holds the bus and its "
                               "ports, and depends on no crate of this workspace. A context "
                               "it names would be a context every context inherits.")

            elif c.kind == "adapter":
                refuse(c, dep, "an adapter depends on no crate of this workspace: "
                               "it is reached, it does not reach.")

            elif c.kind == "server":
                if target is None:
                    continue  # surfaces and adapters: allowed
                t_ctx, t_layer = target
                if t_layer not in {"interface", "infrastructure", "facade"}:
                    refuse(c, dep, "the composition root wires `interface` + "
                                   f"`infrastructure` (and facades), never `{t_layer}`.")

        for dep in c.deps:
            if is_ours(dep) and dep not in names and dep != DOCKER_CLIENT:
                bad.append(f"{c.rel} ({c.name})\n    depends on {dep}\n"
                           f"    no such crate in this workspace.")
    return bad


def self_test(crates: list[Crate]) -> int:
    """Plant each forbidden edge and require a refusal for every one."""
    by_rel = {c.rel: c for c in crates}

    def with_dep(rel: str, dep: str) -> list[Crate]:
        out = []
        for c in crates:
            out.append(Crate(c.name, c.rel, c.kind, c.context, c.layer,
                             tuple(sorted(set(c.deps) | {dep}))) if c.rel == rel else c)
        return out

    plants = [
        ("crates/contexts/iam/domain", "delonix-ui-iam-facade", "domain reaching its own facade"),
        ("crates/contexts/iam/domain", "serde", "domain reaching a third-party crate"),
        ("crates/contexts/iam/application", "delonix-ui-fleet-domain", "a context reaching another's domain"),
        ("crates/contexts/iam/application", "delonix-ui-fleet-application", "a context reaching another's application"),
        ("crates/contexts/iam/interface", "delonix-ui-iam-domain", "interface reaching domain"),
        ("crates/contexts/iam/interface", "delonix-ui-iam-infrastructure", "interface reaching infrastructure"),
        ("crates/contexts/iam/facade", "delonix-ui-iam-application", "facade reaching its application"),
        ("crates/contexts/iam/application", "delonix-ui-node-client", "a non-infrastructure layer reaching an adapter"),
        ("crates/contexts/iam/interface", "delonix-ui-surface-api", "a context reaching a surface"),
        ("crates/contexts/fleet/infrastructure", DOCKER_CLIENT, "the quarantined Docker adapter"),
        ("crates/surfaces/api", "delonix-ui-iam-domain", "a surface reaching a domain"),
        ("crates/adapters/git", "delonix-ui-iam-facade", "an adapter reaching into the workspace"),
        ("crates/platform", "delonix-ui-iam-facade", "the platform crate reaching into a context"),
        ("crates/contexts/iam/domain", "delonix-ui-platform", "a domain reaching the bus"),
        ("crates/server", "delonix-ui-iam-domain", "the composition root reaching a domain"),
        ("crates/contexts/iam/application", "delonix-ui-server", "anything reaching the composition root"),
        ("crates/contexts/iam/application", "delonix-ui-ghost-facade", "a dependency on a crate that does not exist"),
    ]

    failures = 0
    for rel, dep, what in plants:
        if rel not in by_rel:
            print(f"  SELF-TEST BROKEN: {rel} is not a crate of this workspace")
            failures += 1
            continue
        if check(with_dep(rel, dep)):
            print(f"  caught: {what}")
        else:
            print(f"  NOT CAUGHT: {what}  ({rel} -> {dep})")
            failures += 1

    if check(crates):
        print("  NOT CLEAN: the workspace as it stands already fails the gate")
        failures += 1
    else:
        print("  clean: the workspace as it stands passes")
    return failures


def main() -> int:
    crates = load()
    if "--self-test" in sys.argv:
        print(f"layer gate self-test over {len(crates)} crates:")
        failures = self_test(crates)
        if failures:
            print(f"\nlayer gate: SELF-TEST FAILED — {failures} case(s). "
                  f"The gate cannot be trusted until this is green.")
            return 1
        print("\nlayer gate: self-test passed — every forbidden edge is refused.")
        return 0

    bad = check(crates)
    if bad:
        print(f"layer gate: {len(bad)} forbidden dependency(ies)\n")
        for b in bad:
            print("  " + b.replace("\n", "\n  ") + "\n")
        print("See docs/adr/0020-the-module-layout-follows-seivas-five-layers.md")
        return 1
    print(f"layer gate: {len(crates)} crates, no forbidden dependency.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
