# Building the console

The console is dxjs, compiled into one bundle, embedded in the server binary and
served by it under the policy of ADR-0009 D1. There is no second origin and no
dev server that behaves differently from production.

## The order matters

```sh
npm --prefix web ci             # once: esbuild and playwright-core
npm --prefix web run build      # pinned dxjs + generated tokens + bundle → crates/surfaces/api/assets/
cargo build -p delonix-ui-server
./target/debug/delonix-ui --serve
```

`run build` regenerates `web/styles/tokens.css` from the design system's source before it
bundles (ADR-0022 D1), so the console is never built against a stylesheet older than
`tokens.json`.

`include_dir!` reads `crates/surfaces/api/assets/` **at compile time**. Build the
binary before the bundle and it serves the previous console while reporting
success — which is exactly how an hour went missing on 2026-12-13, chasing a
`TypeError` that had already been fixed in the source. `build.rs` declares
`rerun-if-changed=assets`, so the sequence above is enough; the reverse order is
not, and no amount of cargo caching will tell you.

A clean checkout compiles without node ever having run: the asset directory is
committed with a `.gitkeep` and its contents are ignored. A binary built that way
answers `/healthz` and returns **503 with a sentence naming the cause** on every
asset route, rather than a blank page.

## Why dxjs is pinned by revision, not by version

dxjs is not published to npm, and npm cannot install one package out of a git
monorepo. `scripts/fetch-dxjs.mjs` shallow-fetches one pinned revision into
`.dxjs/` (gitignored) and verifies `HEAD` against it; `web/build.mjs` aliases
every `@dxjs/<name>` to `.dxjs/packages/<name>/src/index.ts`, so esbuild compiles
dxjs's own TypeScript and none of its dev dependencies are ever installed. This
is the same posture as the Seiva `rev` pin in `crates/platform/Cargo.toml`: one
revision, named in the repository, moved on purpose.

## What proves it

| claim | proof |
|---|---|
| no inline script/style, no `on*=`, no `eval`, no raw-HTML sink, no remote origin | `scripts/csp_gate.py` (and `--self-test`: 17 planted, 7 false positives guarded) |
| the embedded page is the page in `web/` | the same gate, once a bundle exists |
| the eight headers, exactly, on every route | `cargo test -p delonix-ui-surface-api` |
| the console runs under that policy, and typed markup stays text | `node web/e2e/console.mjs` in a real Chromium |

The gate reads our HTML and TypeScript strictly and the **bundle** only for what
a browser enforces (`eval`, `new Function`, `javascript:`, remote origins). The
bundle carries dxjs, whose template compiler assigns a *static literal* to
`innerHTML` and whose binder refuses `innerHTML`/`outerHTML`/`srcdoc` as `.prop`
targets; grepping minified output for that word accuses the defence along with
the attack. What covers the bundle at runtime is the e2e, which fails on any
violation at all — and that detector has been seen to fire: an inline
`<script>` planted in `index.html` produced *"Executing inline script violates
the following Content Security Policy directive 'script-src 'self''"* and a red
run.

## The files the server serves

The asset set is a **closed table** in `crates/surfaces/api/src/console.rs`: eleven paths, each
with the content type it is served as. A file copied into `assets/` and not declared there is
not served — deliberately, so the mistake surfaces in a test and not in someone's browser. The
page, the theme script, the bundle, five stylesheets and three fonts.

`web/theme.js` sets `data-theme` and `data-density` before the first paint, as a **file**: the
policy has no nonce and will never have one, so there is no inline script anywhere in this
product.

## Why the shell is built here and not taken from dxjs

The console builds its own shell in `web/src/shell.ts`, reusing the kit's classes
and dxjs's `@input`/`@click` bindings, rather than calling `appShell` from
`@dxjs/ui`. One of the two original reasons is gone and the other is not.

**Closed.** `appShell` used to treat `search` and `topbar` as alternatives:
`search` won and `topbar` was never rendered, so a bar could not hold both a
search field and the liveness-and-environment block that ADR-0003 keeps on screen
at all times. Fixed upstream in dxjs #20 and promoted to its `main` in #21; this
console is pinned to a revision that has it.

**Also closed.** `appShell`'s `nav` was a flat `NavItem[]`, so the six groups of
ADR-0023 D1 would have rendered as twenty-one undifferentiated buttons. It now
takes a group — `{label, items, collapsible?, open?}`, one level deep, a
`<details>` when collapsible — in dxjs #22, promoted to its `main` in #23, and
pinned here.

**Open, and the only one left.** The brand sits inside `appShell`'s sidebar
(`.dx-side > .dx-brand`), while ADR-0022 D5 puts it in a 48 px header spanning
the full width, with the navigation pane beneath it. That is not a gap in dxjs;
it is a second shape its shell does not offer, and asking for it is a design
decision about the kit, not a bug report.

So the honest state is this: **two of the three reasons are gone and the shell is
still here**, because the third is enough on its own. What would let
`web/src/shell.ts` go is a layout variant of `appShell` with a full-width header.
Until that exists and is decided, the duplication is deliberate and written down
here.

The console imports nothing from `@dxjs/ui` today — only `@dxjs/core`,
`@dxjs/dom` and `@dxjs/component` — so a dxjs release that touches the kit cannot
change what this console renders. That is worth knowing before reading a dxjs
changelog as if it applied here.
