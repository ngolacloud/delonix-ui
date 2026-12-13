#!/usr/bin/env python3
"""Hold authorization to what ADR-0005 promised. The gate of slice 1.1.

Two claims, two checks, and both are about things the code cannot say about
itself:

  1. **A new endpoint without a cross-tenant test does not exist** (D6). Every
     mutating route in a surface — `post`, `put`, `patch`, `delete` — must be
     named in the cross-tenant test. The test is the "tenant A against tenant B"
     release gate: the same endpoint driven with a viewer token, with a token
     from another organisation, and with one scoped to another project, each
     requiring 403 or 404. A route that is not in that list is a route nobody
     proved, and this refuses the build rather than the pull request.

  2. **A permission that is not in the table does not exist** (D3). Every
     command name a `Descriptor` carries must be registered in
     `iam/domain::authz::COMMANDS`. Unregistered, it is already denied at
     runtime — fail-closed is the easy half — but a command that can never be
     authorised is a bug shipped quietly, and the place to find it is here.

Both lists are read from the source, never maintained by hand in this file: a
gate with its own copy of the thing it checks is a gate that goes stale.

Usage:
  scripts/authz_gate.py [--root DIR]
  scripts/authz_gate.py --report     # print the route table and the registry
  scripts/authz_gate.py --self-test  # plant every violation, require a refusal
"""

from __future__ import annotations

import argparse
import re
import shutil
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

SURFACES = "crates/surfaces"
REGISTRY = "crates/contexts/iam/domain/src/authz.rs"
CROSS_TENANT_TEST = "crates/surfaces/api/tests/cross_tenant_routes.rs"

MUTATING = ("post", "put", "patch", "delete")

# `.route("/path", post(handler))` — the path is a literal, because a route
# assembled from a variable is a route this gate cannot name, and an endpoint it
# cannot name is one it cannot require a test for.
ROUTE = re.compile(
    r"""\.route\(\s*"(?P<path>[^"]*)"\s*,\s*(?P<methods>[^;]*?)\)\s*(?:[;.]|$)""",
    re.DOTALL,
)
METHOD_CALL = re.compile(r"\b(get|head|options|post|put|patch|delete)\s*\(")

# `Descriptor::new("name.here", …)`.
DESCRIPTOR = re.compile(r"Descriptor::new\(\s*(?P<arg>[^,]+),")
NAME_LITERAL = re.compile(r'^\s*"([^"]*)"\s*$')

# A command name registered in COMMANDS: `("name", Permission::X)`.
REGISTERED = re.compile(r'\(\s*"([^"]+)"\s*,\s*Permission::\w+\s*\)')

# The one opt-out, and it needs a reason, like every other gate here.
ALLOW_DYNAMIC = re.compile(r"dx-allow-dynamic-descriptor:\s*\S")


def strip_comments(text: str) -> str:
    """Blank out `//` comments, keeping line numbers and string literals.

    Line numbers survive because the complaints carry them; string literals
    survive because the names this gate reads ARE string literals. A `//` inside
    a string is left alone for the same reason — `"https://x"` is not a comment,
    and a gate that thinks it is will quietly stop reading half a file.
    """
    out: list[str] = []
    for line in text.splitlines():
        result: list[str] = []
        in_string = False
        i = 0
        while i < len(line):
            ch = line[i]
            if in_string:
                if ch == "\\":
                    result.append(line[i : i + 2])
                    i += 2
                    continue
                if ch == '"':
                    in_string = False
                result.append(ch)
            elif ch == '"':
                in_string = True
                result.append(ch)
            elif ch == "/" and i + 1 < len(line) and line[i + 1] == "/":
                break
            else:
                result.append(ch)
            i += 1
        out.append("".join(result))
    return "\n".join(out)


def rust_files(root: Path, under: str) -> list[Path]:
    base = root / under
    if not base.is_dir():
        return []
    return sorted(p for p in base.rglob("*.rs") if "/target/" not in str(p))


def mutating_routes(root: Path) -> list[tuple[str, str, str]]:
    """Every (path, method, where) a surface registers with a mutating verb."""
    found: list[tuple[str, str, str]] = []
    for path in rust_files(root, SURFACES):
        if "/tests/" in str(path):
            continue
        text = strip_comments(path.read_text(encoding="utf-8"))
        for match in ROUTE.finditer(text):
            route = match.group("path")
            line = text[: match.start()].count("\n") + 1
            for method in METHOD_CALL.findall(match.group("methods")):
                if method in MUTATING:
                    found.append(
                        (route, method, f"{path.relative_to(root)}:{line}")
                    )
    return found


def registered_commands(root: Path) -> set[str]:
    registry = root / REGISTRY
    if not registry.is_file():
        return set()
    body = registry.read_text(encoding="utf-8")
    start = body.find("pub const COMMANDS")
    if start < 0:
        return set()
    end = body.find("];", start)
    return set(REGISTERED.findall(body[start:end]))


def described_commands(root: Path) -> tuple[list[tuple[str, str]], list[str]]:
    """Every name a `Descriptor::new` carries in PRODUCTION code, and the ones
    that are not literal.

    Tests are excluded, deliberately and with a self-test either way. A
    descriptor in a test is a double: `pipeline.rs` dispatches a pretend
    `container.restart` to prove the chain refuses it, and a gate that demanded a
    real permission for a fixture would be telling the truth about nothing. The
    line between the two is the file: anything under a `tests/` directory, and
    anything after a `#[cfg(test)]` in a source file, is a fixture. Move that
    same line into production code and the gate takes it seriously again.
    """
    names: list[tuple[str, str]] = []
    dynamic: list[str] = []
    for path in sorted(
        p
        for p in (root / "crates").rglob("*.rs")
        if "/target/" not in str(p) and "/tests/" not in str(p)
    ):
        raw = path.read_text(encoding="utf-8")
        cut = raw.find("#[cfg(test)]")
        if cut >= 0:
            raw = raw[:cut]
        text = strip_comments(raw)
        raw_lines = raw.splitlines()
        for match in DESCRIPTOR.finditer(text):
            line = text[: match.start()].count("\n") + 1
            where = f"{path.relative_to(root)}:{line}"
            literal = NAME_LITERAL.match(match.group("arg"))
            if literal:
                names.append((literal.group(1), where))
            else:
                context = "\n".join(raw_lines[max(0, line - 4) : line])
                if not ALLOW_DYNAMIC.search(context):
                    dynamic.append(where)
    return names, dynamic


def check(root: Path, report: bool = False) -> tuple[list[str], int]:
    complaints: list[str] = []

    routes = mutating_routes(root)
    test_file = root / CROSS_TENANT_TEST
    test_text = test_file.read_text(encoding="utf-8") if test_file.is_file() else ""
    for route, method, where in routes:
        needle = f'"{method.upper()} {route}"'
        if needle not in test_text:
            complaints.append(
                f"{where}: {method.upper()} {route} has no cross-tenant test — "
                f"add {needle} to {CROSS_TENANT_TEST} (ADR-0005 D6)"
            )

    registry = registered_commands(root)
    names, dynamic = described_commands(root)
    for name, where in names:
        if name not in registry:
            complaints.append(
                f"{where}: the command {name!r} is in no permission table — "
                f"add it to COMMANDS in {REGISTRY} (ADR-0005 D3)"
            )
    for where in dynamic:
        complaints.append(
            f"{where}: Descriptor::new with a name this gate cannot read. "
            "A command name must be a literal, or the permission table cannot be "
            "checked against it. Opt out with `dx-allow-dynamic-descriptor: <reason>`."
        )

    if report:
        print(f"mutating routes ({len(routes)}):" if routes else "mutating routes: none")
        for route, method, where in routes:
            print(f"  {method.upper():<6} {route:<40} {where}")
        print(f"registered commands ({len(registry)}):" if registry else "registered commands: none")
        for name in sorted(registry):
            print(f"  {name}")
        print(f"described commands ({len(names)}):" if names else "described commands: none")
        for name, where in names:
            print(f"  {name:<30} {where}")

    return complaints, len(routes) + len(names)


# ---------------------------------------------------------------------------


def self_test(root: Path) -> int:
    """Plant each violation and require a refusal; then the false positives."""
    failures = 0

    def expect(what: str, needle: str, complaints: list[str]) -> None:
        nonlocal failures
        if any(needle in c for c in complaints):
            print(f"  ok      {what}")
        else:
            print(f"  MISSED  {what}: {complaints}")
            failures += 1

    def expect_clean(what: str, complaints: list[str]) -> None:
        nonlocal failures
        if complaints:
            print(f"  FALSE+  {what}: {complaints}")
            failures += 1
        else:
            print(f"  ok      {what} (clean)")

    with tempfile.TemporaryDirectory() as tmp:
        sandbox = Path(tmp) / "repo"
        (sandbox / SURFACES / "api" / "src").mkdir(parents=True)
        (sandbox / "crates" / "contexts" / "iam" / "domain" / "src").mkdir(parents=True)

        def write_registry(entries: str) -> None:
            (sandbox / REGISTRY).write_text(
                "pub const COMMANDS: &[(&str, Permission)] = &[\n" + entries + "\n];\n",
                encoding="utf-8",
            )

        def write_surface(body: str) -> None:
            (sandbox / SURFACES / "api" / "src" / "lib.rs").write_text(
                body, encoding="utf-8"
            )

        def write_test(body: str) -> None:
            target = sandbox / CROSS_TENANT_TEST
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(body, encoding="utf-8")

        # 1. A mutating route with no cross-tenant test.
        write_registry("")
        write_surface('let r = Router::new().route("/api/workloads", post(create));')
        write_test("// nothing here yet\n")
        expect(
            "a POST with no cross-tenant test",
            "POST /api/workloads has no cross-tenant test",
            check(sandbox)[0],
        )

        # 2. The same route, now named in the test: clean.
        write_test('const ROUTES: &[&str] = &["POST /api/workloads"];\n')
        expect_clean("a POST that is named in the test", check(sandbox)[0])

        # 3. Every mutating verb is covered, not just POST.
        for verb in MUTATING:
            write_surface(
                f'let r = Router::new().route("/api/thing", {verb}(handler));'
            )
            write_test("// nothing\n")
            expect(
                f"a {verb.upper()} with no cross-tenant test",
                f"{verb.upper()} /api/thing has no cross-tenant test",
                check(sandbox)[0],
            )

        # 4. A read-only route needs no test — that is the whole point of the
        #    verb list, and a gate that demanded one for `get` would be ignored.
        write_surface('let r = Router::new().route("/healthz", get(healthz));')
        write_test("")
        expect_clean("a GET needs no cross-tenant test", check(sandbox)[0])

        # 5. A route in a comment is not a route.
        write_surface('// .route("/api/ghost", post(create))\nlet r = Router::new();')
        expect_clean("a commented-out route", check(sandbox)[0])

        # 6. A described command that is in no table.
        write_surface(
            'let d = Descriptor::new("container.restart", path, Effect::Mutate);'
        )
        write_registry("")
        expect(
            "a command in no permission table",
            "the command 'container.restart' is in no permission table",
            check(sandbox)[0],
        )

        # 7. The same command, registered: clean.
        write_registry('    ("container.restart", Permission::WorkloadDeploy),')
        expect_clean("a registered command", check(sandbox)[0])

        # 8. A name the gate cannot read.
        write_surface("let d = Descriptor::new(name_from_somewhere, path, Effect::Mutate);")
        expect(
            "a Descriptor with a computed name",
            "a name this gate cannot read",
            check(sandbox)[0],
        )

        # 9. ... unless it says why, above it.
        write_surface(
            "// dx-allow-dynamic-descriptor: the REPL names its own leaf (ADR-0007)\n"
            "let d = Descriptor::new(name_from_somewhere, path, Effect::Mutate);"
        )
        expect_clean("a computed name with a stated reason", check(sandbox)[0])

        # 10. A `//` inside a string literal does not blind the rest of the file.
        write_surface(
            'let url = "https://example.test";\n'
            'let d = Descriptor::new("container.restart", path, Effect::Mutate);'
        )
        write_registry("")
        expect(
            "a URL does not hide what follows it",
            "the command 'container.restart' is in no permission table",
            check(sandbox)[0],
        )

        # 11. A fixture in a test file is not a command.
        write_surface("// nothing in production\n")
        write_registry("")
        write_test(
            'let d = Descriptor::new("made.up.for.the.test", path, Effect::Mutate);\n'
        )
        expect_clean("a Descriptor inside a test", check(sandbox)[0])

        # 12. ... and the same line in production code is.
        write_surface('let d = Descriptor::new("made.up.for.the.test", p, Effect::Mutate);')
        expect(
            "the same name in production code",
            "the command 'made.up.for.the.test' is in no permission table",
            check(sandbox)[0],
        )

        # 13. A `#[cfg(test)]` module inside a source file is a test too.
        write_surface(
            "fn real() {}\n"
            "#[cfg(test)]\n"
            "mod tests {\n"
            '    let d = Descriptor::new("only.in.unit.test", p, Effect::Mutate);\n'
            "}\n"
        )
        expect_clean("a Descriptor in a #[cfg(test)] module", check(sandbox)[0])

        # 14. And the real repository is clean.
        shutil.rmtree(sandbox)
        expect_clean("the repository as it stands", check(root)[0])

    return failures


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--report", action="store_true")
    args = parser.parse_args()

    if args.self_test:
        print("authz gate self-test:")
        failures = self_test(args.root)
        print("self-test: every planted violation was refused" if not failures
              else f"self-test: {failures} case(s) went unnoticed")
        return 1 if failures else 0

    complaints, counted = check(args.root, report=args.report)
    for complaint in complaints:
        print(complaint)
    if complaints:
        n = len(complaints)
        print(f"authz gate: {n} problem" if n == 1 else f"authz gate: {n} problems")
        return 1
    if counted == 0:
        # No mutating endpoint and no command exist yet. Saying "0 routes" would
        # be a number pretending to be a measurement; what is true is that the
        # two lists this gate reads are in place and empty.
        print(
            "authz gate: no mutating endpoint and no command yet — "
            "the first of either arrives with its test and its permission"
        )
    else:
        print(
            f"authz gate: {counted} endpoint and command"
            if counted == 1
            else f"authz gate: {counted} endpoints and commands"
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
