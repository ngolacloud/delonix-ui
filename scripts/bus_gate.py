#!/usr/bin/env python3
"""The bus gate — ADR-0002 D2: every mutation is a command, and the bus is the
only writer.

The rule a reviewer cannot hold in their head across forty crates: nothing calls
a command handler directly. A direct `handler.handle(cmd)` skips identity,
authorization, validation, admission, audit and the transaction in one line that
looks entirely reasonable in a diff.

Only the pipeline composes handlers, so only the pipeline may call one:

  * `crates/platform/src/**`  — the behaviors and the composition itself;
  * any `tests/` directory    — a test drives a handler on purpose.

Everywhere else, a `.handle(` is refused.

    scripts/bus_gate.py              check the workspace
    scripts/bus_gate.py --self-test  plant the violation and require a refusal
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CALL = re.compile(r"\.handle\s*\(")
ALLOWED_PREFIXES = ("crates/platform/src/",)


def is_allowed(rel: str) -> bool:
    return rel.startswith(ALLOWED_PREFIXES) or "/tests/" in f"/{rel}"


def strip_noise(src: str) -> str:
    """Blank `//` comments and "string literals", keeping byte positions so the
    reported line stays true. Same reasoning as the rls gate: a word in a doc
    comment is not a call."""
    out = list(src)
    i, n = 0, len(src)
    while i < n:
        if src[i : i + 2] == "//":
            while i < n and src[i] != "\n":
                out[i] = " "
                i += 1
        elif src[i] == '"':
            out[i] = " "
            i += 1
            while i < n:
                if src[i] == "\\":
                    out[i] = out[min(i + 1, n - 1)] = " "
                    i += 2
                    continue
                closing = src[i] == '"'
                if src[i] != "\n":
                    out[i] = " "
                i += 1
                if closing:
                    break
        else:
            i += 1
    return "".join(out)


def check(files: list[tuple[str, str]]) -> list[str]:
    bad = []
    for rel, src in files:
        if is_allowed(rel):
            continue
        clean = strip_noise(src)
        for m in CALL.finditer(clean):
            line = clean[: m.start()].count("\n") + 1
            text = src.splitlines()[line - 1].strip()
            bad.append(
                f"{rel}:{line}: a command handler is called directly, outside the pipeline\n"
                f"      {text}\n"
                f"      Dispatch through `Bus::send` — ADR-0002 D2, ADR-0021 D1."
            )
    return bad


def load() -> list[tuple[str, str]]:
    return [
        (p.relative_to(ROOT).as_posix(), p.read_text())
        for p in sorted(ROOT.glob("crates/**/*.rs"))
    ]


def self_test(files: list[tuple[str, str]]) -> int:
    failures = 0
    plants = [
        ("a direct call in a context",
         "crates/contexts/iam/application/src/lib.rs",
         "async fn go(h: H, c: C) { h.handle(c).await; }\n", True),
        ("a direct call in a surface",
         "crates/surfaces/api/src/lib.rs",
         "let out = handler.handle(cmd).await?;\n", True),
        ("a direct call in the composition root",
         "crates/server/src/main.rs",
         "    inner.handle(cmd).await\n", True),
        ("the pipeline composing handlers (must NOT fire)",
         "crates/platform/src/pipeline.rs",
         "traced.handle(cmd).await\n", False),
        ("a behavior delegating inward (must NOT fire)",
         "crates/platform/src/behaviors.rs",
         "self.inner.handle(cmd).await\n", False),
        ("a test driving a handler (must NOT fire)",
         "crates/contexts/iam/application/tests/use_case.rs",
         "handler.handle(cmd).await.unwrap();\n", False),
        ("the word in a doc comment (must NOT fire)",
         "crates/surfaces/api/src/lib.rs",
         "// never call .handle( here\n", False),
        ("the word in a string (must NOT fire)",
         "crates/surfaces/api/src/lib.rs",
         'let msg = "use .handle( only in the pipeline";\n', False),
    ]
    for what, rel, src, should_fire in plants:
        fired = bool(check([(rel, src)]))
        if fired == should_fire:
            print(f"  {'caught' if should_fire else 'no false positive'}: {what}")
        else:
            print(f"  {'NOT CAUGHT' if should_fire else 'FALSE POSITIVE'}: {what}")
            failures += 1

    if check(files):
        print("  NOT CLEAN: the workspace as it stands already fails the gate")
        failures += 1
    else:
        print("  clean: the workspace as it stands passes")
    return failures


def main() -> int:
    files = load()
    if "--self-test" in sys.argv:
        print(f"bus gate self-test over {len(files)} source file(s):")
        failures = self_test(files)
        if failures:
            print(f"\nbus gate: SELF-TEST FAILED — {failures} case(s).")
            return 1
        print("\nbus gate: self-test passed.")
        return 0

    bad = check(files)
    if bad:
        print(f"bus gate: {len(bad)} direct handler call(s)\n")
        for b in bad:
            print("    " + b + "\n")
        return 1
    print(f"bus gate: {len(files)} source file(s), the bus is the only writer.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
