#!/usr/bin/env python3
"""Hold the design system to what ADR-0022 promised.

Three claims, three checks:

  1. **The CSS is generated.** `web/styles/tokens.css` is regenerated in memory from
     `tokens.json` and compared byte for byte. An edit to the CSS alone is refused, which is
     what makes the JSON the single source (D1).

  2. **The contrast is computed, not claimed.** Every pair in the source's `contrast` list is
     evaluated with WCAG 2.1 relative luminance, in BOTH themes, against the ratio it declares.
     Saying "WCAG AA" in an ADR costs nothing; this is the arithmetic that has to agree (D6).

  3. **No colour is written twice.** A raw hex outside `tokens.css` means a value that the
     theme switch will not follow and the contrast list does not cover — the exact way a design
     system rots. The console's own stylesheets and sources must speak in `var(--token)`.

Usage:
  scripts/design_gate.py [--root DIR]
  scripts/design_gate.py --self-test
  scripts/design_gate.py --report     # print every computed ratio, worst first
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

HEX = re.compile(r"#[0-9a-fA-F]{3,8}\b")
# A line may opt out, once, with a reason that is grep-able and required.
ALLOW = re.compile(r"dx-allow-hex:\s*\S")
# Files that are allowed to carry raw colour, and why.
EXEMPT = {
    "web/styles/tokens.css": "the generated token file is where colour lives",
}


# --- WCAG 2.1 ---------------------------------------------------------------


def channel(value: int) -> float:
    c = value / 255
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def luminance(colour: str) -> float:
    h = colour.lstrip("#")
    if len(h) == 3:
        h = "".join(c * 2 for c in h)
    r, g, b = (int(h[i : i + 2], 16) for i in (0, 2, 4))
    return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)


def ratio(a: str, b: str) -> float:
    la, lb = luminance(a), luminance(b)
    hi, lo = max(la, lb), min(la, lb)
    return (hi + 0.05) / (lo + 0.05)


# --- the checks -------------------------------------------------------------


def check(root: Path, report: bool = False) -> tuple[list[str], int, list[tuple[float, str]]]:
    complaints: list[str] = []
    source = root / "docs/design/design-system/tokens.json"
    target = root / "web/styles/tokens.css"

    if not source.exists():
        return ([f"{source}: the design system's source is missing"], 0, [])
    data = json.loads(source.read_text())

    # 1. generated, not edited
    generator = root / "scripts/gen_tokens.py"
    if generator.exists():
        produced = subprocess.run(
            [sys.executable, "-I", str(generator), "--stdout"],
            capture_output=True,
            text=True,
            check=False,
        )
        if produced.returncode != 0:
            complaints.append(f"scripts/gen_tokens.py failed: {produced.stderr.strip()}")
        elif not target.exists():
            complaints.append("web/styles/tokens.css: missing — run scripts/gen_tokens.py")
        elif target.read_text() != produced.stdout:
            complaints.append(
                "web/styles/tokens.css: differs from what tokens.json generates — "
                "edit the JSON and run scripts/gen_tokens.py (ADR-0022 D1)"
            )

    # 2. contrast, both themes
    measured: list[tuple[float, str]] = []
    colours = data.get("colour", {})
    for pair in data.get("contrast", []):
        ink, on, minimum = pair["ink"], pair["on"], float(pair["min"])
        for theme in ("light", "dark"):
            if ink not in colours or on not in colours:
                complaints.append(f"contrast: `{ink}` on `{on}` names a token that does not exist")
                break
            value = ratio(colours[ink][theme], colours[on][theme])
            measured.append((value, f"{theme}: {ink} on {on} = {value:.2f}:1 (needs {minimum})"))
            if value + 1e-9 < minimum:
                complaints.append(
                    f"contrast {theme}: {ink} ({colours[ink][theme]}) on {on} "
                    f"({colours[on][theme]}) is {value:.2f}:1, below {minimum} — {pair.get('why', '')}"
                )

    # 3. one place for colour
    examined = 0
    candidates = sorted(root.glob("web/styles/*.css")) + sorted(root.glob("web/src/**/*.ts"))
    candidates += sorted(root.glob("web/*.html"))
    for path in candidates:
        relative = path.relative_to(root).as_posix()
        if relative in EXEMPT:
            continue
        examined += 1
        for number, line in enumerate(path.read_text().splitlines(), start=1):
            if ALLOW.search(line):
                continue
            found = HEX.search(line)
            if found:
                complaints.append(
                    f"{relative}:{number}: raw colour {found.group(0)} — use var(--token); "
                    "colour lives in tokens.json (ADR-0022 D1)"
                )

    if report:
        for value, line in sorted(measured):
            print(f"  {line}")
    return complaints, examined, measured


# --- self-test --------------------------------------------------------------


def self_test(root: Path) -> int:
    """Break the system on a copy and require a refusal for each break."""
    failures: list[str] = []
    source_text = (root / "docs/design/design-system/tokens.json").read_text()
    css_text = (root / "web/styles/tokens.css").read_text()

    with tempfile.TemporaryDirectory() as tmp:
        sandbox = Path(tmp)
        (sandbox / "docs/design/design-system").mkdir(parents=True)
        (sandbox / "web/styles").mkdir(parents=True)
        (sandbox / "web/src").mkdir(parents=True)
        (sandbox / "scripts").mkdir(parents=True)
        (sandbox / "scripts/gen_tokens.py").write_text(
            (root / "scripts/gen_tokens.py").read_text()
        )

        def plant(json_text: str, css: str, extra: dict[str, str] | None = None) -> list[str]:
            (sandbox / "docs/design/design-system/tokens.json").write_text(json_text)
            (sandbox / "web/styles/tokens.css").write_text(css)
            for name in list((sandbox / "web/styles").glob("*.css")):
                if name.name != "tokens.css":
                    name.unlink()
            for name in list((sandbox / "web/src").glob("*")):
                name.unlink()
            for relative, body in (extra or {}).items():
                (sandbox / relative).write_text(body)
            # The sandbox's generator must resolve its own paths, so run the check with
            # the sandbox as root.
            return check(sandbox)[0]

        def expect(what: str, needle: str, complaints: list[str]) -> None:
            if not any(needle in c for c in complaints):
                failures.append(f"not refused: {what} (looked for {needle!r}); got {complaints}")

        # a) the CSS edited by hand
        expect(
            "a hand-edited tokens.css",
            "differs from what tokens.json generates",
            plant(source_text, css_text.replace("#f7f8fa", "#ff00ff", 1)),
        )

        # b) a contrast pair that fails — white text on the flamboyant itself, which is
        #    exactly the 3.58:1 mistake this system exists to prevent.
        broken = json.loads(source_text)
        broken["colour"]["brand-600"]["light"] = broken["colour"]["brand-500"]["light"]
        broken_text = json.dumps(broken, indent=2)
        regenerated = subprocess.run(
            [sys.executable, "-I", str(sandbox / "scripts/gen_tokens.py"), "--stdout"],
            capture_output=True, text=True, check=False, cwd=sandbox,
        )
        (sandbox / "docs/design/design-system/tokens.json").write_text(broken_text)
        again = subprocess.run(
            [sys.executable, "-I", str(sandbox / "scripts/gen_tokens.py"), "--stdout"],
            capture_output=True, text=True, check=False,
        )
        expect(
            "white on the flamboyant (3.58:1)",
            "below 4.5",
            plant(broken_text, again.stdout),
        )

        # c) a raw colour in a stylesheet of ours
        expect(
            "a raw hex in a stylesheet",
            "raw colour #123456",
            plant(source_text, css_text, {"web/styles/console.css": ".a { color: #123456; }\n"}),
        )

        # d) a raw colour in the console's TypeScript
        expect(
            "a raw hex in a source file",
            "raw colour #abcdef",
            plant(source_text, css_text, {"web/src/x.ts": 'const c = "#abcdef";\n'}),
        )

        # e) a contrast entry naming a token that does not exist
        missing = json.loads(source_text)
        missing["contrast"].append({"ink": "no-such-token", "on": "surface-base", "min": 4.5})
        expect(
            "a contrast pair over a token that does not exist",
            "names a token that does not exist",
            plant(json.dumps(missing, indent=2), css_text),
        )

        # No false positives: the system as it stands, plus the two legitimate shapes.
        clean = plant(
            source_text,
            css_text,
            {
                "web/styles/console.css": ".a { color: var(--text-primary); }\n",
                "web/src/x.ts": 'const c = "var(--brand-600)"; // nothing raw here\n',
                "web/src/y.ts": 'const d = "#0d1117"; // dx-allow-hex: the engine value quoted in a doc comment\n',
            },
        )
        # The hand-edited-CSS complaint is expected to be absent here; so is everything else.
        if clean:
            failures.append(f"false positive on a correct system: {clean}")

    if failures:
        for failure in failures:
            print(f"design gate self-test: {failure}", file=sys.stderr)
        return 1
    print("design gate self-test: 5 planted refused, the correct system clean")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default=Path(__file__).resolve().parent.parent, type=Path)
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--report", action="store_true")
    args = parser.parse_args()

    if args.self_test:
        return self_test(args.root)

    complaints, examined, measured = check(args.root, report=args.report)
    if complaints:
        for complaint in complaints:
            print(complaint, file=sys.stderr)
        print(f"design gate: {len(complaints)} problem(s)", file=sys.stderr)
        return 1
    worst = min(measured)[0] if measured else 0.0
    print(
        f"design gate: tokens generated from the source, {len(measured)} contrast pairs hold "
        f"(worst {worst:.2f}:1), {examined} file(s) with no raw colour"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
