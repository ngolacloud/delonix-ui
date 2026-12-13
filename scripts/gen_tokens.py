#!/usr/bin/env python3
"""Generate `web/styles/tokens.css` from `docs/design/design-system/tokens.json`.

ADR-0022 D1: the JSON is the source, the CSS is an artefact. `scripts/design_gate.py`
regenerates in memory and refuses a difference, so this script is not a convenience — it is the
only legitimate way that file changes.

Usage:
  scripts/gen_tokens.py            # write the file
  scripts/gen_tokens.py --stdout   # print it (what the gate compares against)
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "docs/design/design-system/tokens.json"
TARGET = ROOT / "web/styles/tokens.css"

BANNER = """\
/* Delonix UI — generated from docs/design/design-system/tokens.json by
   scripts/gen_tokens.py. DO NOT EDIT: scripts/design_gate.py regenerates this
   file in memory and refuses any difference (ADR-0022 D1).

   The palette is the engine's own, measured in delonix/docs/*.html; every value's
   provenance is the `from` field of the source. The contrast of every pair that
   matters is computed by the gate, in both themes — not claimed here. */
"""


def render(data: dict) -> str:
    out = [BANNER]

    def block(selector: str, theme: str) -> None:
        out.append(f"{selector} {{")
        for name, token in data["colour"].items():
            out.append(f"  --{name}: {token[theme]};")
        for name, token in data["shadow"].items():
            out.append(f"  --{name}: {token[theme]};")
        out.append("}")

    # Light is the fallback so that a document with no data-theme is still legible;
    # dark is the product's default and theme.js sets it before the first paint.
    block(':root, [data-theme="light"]', "light")
    block('[data-theme="dark"]', "dark")

    out.append(":root {")
    for name, value in data["scalar"].items():
        out.append(f"  --{name}: {value};")
    out.append("}")

    out.append("")
    out.append("/* The typographic scale. One class per role: a size that is not in this list is")
    out.append("   not in the design system (ADR-0022 D4). */")
    for name, spec in data["type"].items():
        face = "var(--font-mono)" if spec["face"] == "mono" else "var(--font-sans)"
        parts = [
            f"font-family: {face}",
            f"font-size: {spec['size']}",
            f"line-height: {spec['line']}",
            f"font-weight: {spec['weight']}",
        ]
        if "tracking" in spec:
            parts.append(f"letter-spacing: {spec['tracking']}")
        out.append(f".{name} {{ " + "; ".join(parts) + "; }")

    return "\n".join(out) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--stdout", action="store_true")
    args = parser.parse_args()

    css = render(json.loads(SOURCE.read_text()))
    if args.stdout:
        sys.stdout.write(css)
        return 0
    TARGET.parent.mkdir(parents=True, exist_ok=True)
    TARGET.write_text(css)
    print(f"tokens: {TARGET.relative_to(ROOT)} written from {SOURCE.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
