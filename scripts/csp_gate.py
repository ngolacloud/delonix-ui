#!/usr/bin/env python3
"""Refuse console code that the production CSP would break — before a browser does.

ADR-0009 D1 fixes one policy: `default-src 'none'`, `script-src 'self'`,
`style-src 'self'`, no `unsafe-inline`, no `unsafe-eval`, no remote origin. A
page written against that policy fails *silently* in development the moment
someone adds an inline handler or an `eval`: the element simply does not react.
This gate reads the sources and the built bundle and says so with a line number.

Three scopes, because the honest claim is different in each:

  * our HTML      — no inline script, no inline style, no `on*=` handler, no
                    remote origin, and no `<meta http-equiv>` policy competing
                    with the header the server sends.
  * our TypeScript — the whole raw-HTML family is refused, not only what the CSP
                    blocks. `innerHTML` of data is an XSS that a CSP mitigates
                    and does not prevent, and this is the file where the console
                    renders a user's own search text (ADR-0009 D4).
  * the bundle     — only what the browser itself enforces: `eval`, `new
                    Function`, `javascript:` URLs and remote origins. The bundle
                    carries a pinned dxjs, whose template compiler assigns a
                    *static literal* to `innerHTML` and whose binder refuses
                    `innerHTML`/`outerHTML`/`srcdoc` as `.prop` targets; grepping
                    the minified output for that word accuses the defence along
                    with the attack. What proves the bundle at runtime is the
                    Playwright e2e, which fails on any CSP violation at all.

Usage:
  scripts/csp_gate.py [--root DIR]
  scripts/csp_gate.py --self-test
"""

from __future__ import annotations

import argparse
import re
import sys
import tempfile
from pathlib import Path

# --- what each scope refuses -------------------------------------------------

# (pattern, what to say). Patterns are searched per line so the report can point
# at one.
HTML_RULES: list[tuple[re.Pattern[str], str]] = [
    (re.compile(r"<script(?![^>]*\bsrc=)[^>]*>", re.I), "inline <script>: script-src 'self' will not run it"),
    (re.compile(r"<style\b", re.I), "inline <style>: style-src 'self' will not apply it"),
    (re.compile(r"\sstyle\s*=\s*[\"']", re.I), "style= attribute: style-src 'self' will not apply it"),
    (re.compile(r"\son[a-z]+\s*=\s*[\"']", re.I), "inline event handler: script-src 'self' will not run it"),
    (re.compile(r"javascript:", re.I), "javascript: URL: script-src 'self' will not run it"),
    (re.compile(r"(?:src|href)\s*=\s*[\"'](?:https?:)?//", re.I), "remote origin: default-src 'none' will block it"),
    (
        re.compile(r"<meta[^>]+http-equiv\s*=\s*[\"']content-security-policy", re.I),
        "<meta> CSP: the policy is a response header (ADR-0009 D1); a second one here can only disagree with it",
    ),
]

TS_RULES: list[tuple[re.Pattern[str], str]] = [
    (re.compile(r"\beval\s*\("), "eval(): refused by script-src without 'unsafe-eval'"),
    (re.compile(r"new\s+Function\s*\("), "new Function(): refused by script-src without 'unsafe-eval'"),
    (re.compile(r"\bset(?:Timeout|Interval)\s*\(\s*[\"'`]"), "string-bodied timer: evaluated as code"),
    (re.compile(r"\b(?:inner|outer)HTML\b"), "raw-HTML assignment: render text nodes, not markup"),
    (re.compile(r"\binsertAdjacentHTML\b"), "raw-HTML assignment: render text nodes, not markup"),
    (re.compile(r"\bsrcdoc\b"), "srcdoc: frame-ancestors/default-src aside, this is raw HTML"),
    (re.compile(r"\bdocument\s*\.\s*write\b"), "document.write: raw HTML, and it is also a parser hazard"),
    (re.compile(r"\.setAttribute\s*\(\s*[\"']on[a-z]+[\"']"), "event handler set as an attribute: it will not run"),
]

BUNDLE_RULES: list[tuple[re.Pattern[str], str]] = [
    (re.compile(r"(?<![\w.$])eval\s*\("), "eval(): refused by script-src without 'unsafe-eval'"),
    (re.compile(r"new\s+Function\s*\("), "new Function(): refused by script-src without 'unsafe-eval'"),
    (re.compile(r"javascript:", re.I), "javascript: URL"),
    (re.compile(r"https?://"), "remote origin: default-src 'none' blocks every one of them"),
]

# A line may opt out, once, with a reason. Grep-able, and the reason is required:
# a bare marker would be a silent exemption, which is the thing being refused.
ALLOW = re.compile(r"dx-allow-csp:\s*\S")


def scan(path: Path, text: str, rules: list[tuple[re.Pattern[str], str]]) -> list[str]:
    found = []
    for number, line in enumerate(text.splitlines(), start=1):
        if ALLOW.search(line):
            continue
        for pattern, why in rules:
            if pattern.search(line):
                found.append(f"{path}:{number}: {why}")
    return found


def check(root: Path) -> tuple[list[str], int]:
    """Return (complaints, files examined)."""
    complaints: list[str] = []
    examined = 0

    html = sorted(root.glob("web/*.html")) + sorted(root.glob("crates/surfaces/api/assets/*.html"))
    for path in html:
        examined += 1
        complaints += scan(path.relative_to(root), path.read_text(), HTML_RULES)

    # Our own script: everything under web/src, plus the loose files in web/ that
    # the page loads directly (theme.js runs before paint, so it is ours too).
    ours = (
        sorted(root.glob("web/src/**/*.ts"))
        + sorted(root.glob("web/src/**/*.js"))
        + [p for p in sorted(root.glob("web/*.js")) if p.name != "build.mjs"]
    )
    for path in ours:
        examined += 1
        complaints += scan(path.relative_to(root), path.read_text(), TS_RULES)

    for path in sorted(root.glob("crates/surfaces/api/assets/*.js")):
        examined += 1
        complaints += scan(path.relative_to(root), path.read_text(), BUNDLE_RULES)

    # The page the server actually serves must exist and must be the one in
    # `web/`: a gate that reads only the source would pass while the embedded
    # copy was stale.
    built = root / "crates/surfaces/api/assets/index.html"
    source = root / "web/index.html"
    if built.exists() and source.exists() and built.read_bytes() != source.read_bytes():
        complaints.append(
            "crates/surfaces/api/assets/index.html: differs from web/index.html — "
            "run `npm --prefix web run build`"
        )

    return complaints, examined


# --- self-test ---------------------------------------------------------------

PLANTED: list[tuple[str, str, str]] = [
    ("web/bad.html", "<script>alert(1)</script>", "inline <script>"),
    ("web/bad.html", "<style>.a{}</style>", "inline <style>"),
    ("web/bad.html", '<div style="color:red"></div>', "style= attribute"),
    ("web/bad.html", '<button onclick="go()">x</button>', "inline event handler"),
    ("web/bad.html", '<a href="javascript:void(0)">x</a>', "javascript: URL"),
    ("web/bad.html", '<script src="https://cdn.example/x.js"></script>', "remote origin"),
    ("web/bad.html", '<meta http-equiv="Content-Security-Policy" content="default-src *">', "<meta> CSP"),
    ("web/src/bad.ts", "const f = eval(input);", "eval()"),
    ("web/src/bad.ts", "const f = new Function(src);", "new Function("),
    ("web/src/bad.ts", 'setTimeout("tick()", 10);', "string-bodied timer"),
    ("web/src/bad.ts", "node.innerHTML = value;", "raw-HTML assignment"),
    ("web/src/bad.ts", "node.insertAdjacentHTML('beforeend', v);", "raw-HTML assignment"),
    ("web/src/bad.ts", "frame.srcdoc = page;", "srcdoc"),
    ("web/src/bad.ts", "document.write(v);", "document.write"),
    ("web/src/bad.ts", "el.setAttribute('onclick', 'go()');", "event handler set as an attribute"),
    ("crates/surfaces/api/assets/bundle.js", "var x=eval(s);", "eval()"),
    ("crates/surfaces/api/assets/bundle.js", 'var u="https://cdn.example/a";', "remote origin"),
]

# Things that must NOT be reported: every one of them was a real false positive,
# or would be one against the pinned dxjs bundle.
REGRESSIONS: list[tuple[str, str]] = [
    ("web/index.html", '<script type="module" src="/console.js"></script>'),
    ("web/index.html", '<link rel="stylesheet" href="/ui.css">'),
    # dxjs's own template compiler: a static literal, never data. The bundle
    # scope must not read the word at all.
    ("crates/surfaces/api/assets/bundle.js", "a.innerHTML=t?`<svg>${s}</svg>`:s"),
    # dxjs's binder refusing raw-HTML props — the defence, not the attack.
    ("crates/surfaces/api/assets/bundle.js", 'var Ae=new Set(["innerhtml","outerhtml","srcdoc"]);'),
    # `.eval(` as a method on something is not the global eval.
    ("crates/surfaces/api/assets/bundle.js", "ctx.eval(node);"),
    # An opt-out with a reason is honoured.
    ("web/src/ok.ts", "tpl.innerHTML = STATIC; // dx-allow-csp: literal template, never data"),
    # An SVG namespace is not a fetch, and it lives in TypeScript, where the
    # remote-origin rule deliberately does not apply.
    ("web/src/ok.ts", 'const NS = "http://www.w3.org/2000/svg";'),
]


def self_test() -> int:
    failures: list[str] = []
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        for relative, line, expected in PLANTED:
            for path in (root / relative,):
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(f"<!-- filler -->\n{line}\n")
            complaints, _ = check(root)
            if not any(expected in c for c in complaints):
                failures.append(f"not refused: {line!r} (expected {expected!r}); got {complaints}")
            (root / relative).unlink()

        for relative, line in REGRESSIONS:
            path = root / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(f"{line}\n")
            complaints, _ = check(root)
            if complaints:
                failures.append(f"false positive on {line!r}: {complaints}")
            path.unlink()

    if failures:
        for failure in failures:
            print(f"csp gate self-test: {failure}", file=sys.stderr)
        print(
            f"csp gate self-test: {len(failures)} of {len(PLANTED) + len(REGRESSIONS)} cases wrong",
            file=sys.stderr,
        )
        return 1
    print(f"csp gate self-test: {len(PLANTED)} planted refused, {len(REGRESSIONS)} regressions clean")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default=Path(__file__).resolve().parent.parent, type=Path)
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()

    if args.self_test:
        return self_test()

    complaints, examined = check(args.root)
    if complaints:
        for complaint in complaints:
            print(complaint, file=sys.stderr)
        print(f"csp gate: {len(complaints)} problem(s) in {examined} file(s)", file=sys.stderr)
        return 1
    print(f"csp gate: {examined} file(s), nothing the policy would break")
    return 0


if __name__ == "__main__":
    sys.exit(main())
