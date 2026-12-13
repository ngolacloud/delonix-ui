# ADR-0022: The look is Delonix 360's design system, the colour is the engine's — tokens generated from one file, and contrast proved rather than claimed

- **Status:** Accepted (2026-12-13)
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Amends:** ADR-0009 D1 (the policy gains `font-src 'self'` — measured, see D3) and
  ADR-0009 D5 (which said "dark by default, one accent, WCAG AA" and nothing else).
- **Relates to:** `delonix-360/docs/design/design-system/` (the system this one follows),
  `delonix/docs/*.html` (the colour, measured in 15 pages), the owner's prototype
  `Delonix UI — protótipo` of 2026-12-13 (23 screens), ADR-0023 (the information architecture).

## Context

Two inputs arrived on 2026-12-13, and they do not conflict:

1. **A prototype of 23 screens**, hand-drawn, that fixes what the console *shows* — the
   architecture diagram as the home page, the stat tiles, the event stream, the tables and
   their columns, the step-by-step panels, the explanatory "how to read this" blocks.
2. **The instruction to follow Delonix 360's design system and keep the engine's colour.**

Delonix 360 has a real design system: `tokens.json` → generated `tokens.css`, a documented app
shell, a typographic scale, near-square corners, a 4 px grid, a voice, and a screen-by-screen
audit. Its *method* is what transfers. Its *brand colour* does not: 360 is a productivity suite
whose brand is the petroleum green and whose accent — the flamboyant, the flower of the
*Delonix regia* — is deliberately rare. In the engine the relationship is inverted. The
flamboyant **is** the brand: `--accent: #e8590c`, `--link: #b8420a` in light and `#f4733b` in
dark, over `#0d1117` / `#161b22` / `#10151c`, measured in 15 pages of `delonix/docs/*.html`
and used by the prototype without a change.

So the console is a third thing: 360's structure and discipline, the engine's palette.

## Decision

### D1. The tokens are generated from one file, and a gate proves the CSS matches it

`docs/design/design-system/tokens.json` is the source. `scripts/gen_tokens.py` writes
`web/styles/tokens.css`. `scripts/design_gate.py` regenerates in memory and refuses a
difference, so an edit to the CSS alone cannot survive a pull request — the same posture as
`docs/gen.py` in the engine, and as 360's own generated `tokens.css`.

Every value in `tokens.json` carries a `from` field: either `engine` with the file and variable
it was measured in, or `derived` with the rule. A palette whose provenance is not written down
is a palette that drifts, and ADR-0009 D4 already requires provenance of every number the
console shows; the console's own colours are held to the same rule.

### D2. The brand is the flamboyant, and there is one accent

| role | light | dark | from |
|---|---|---|---|
| `brand-600` (primary action, active item) | `#e8590c` | `#f4733b` | engine `--accent` / dark `--link` |
| `brand-700` (hover) | `#b8420a` | `#ff9a5a` | engine `--accent-strong` / `--accent` family |
| `brand-100` (tint) | `#fff0e6` | `#2a1810` | engine `--accent-soft` |
| `surface-page` | `#f7f8fa` | `#0d1117` | engine `--side` / `--bg` |
| `surface-base` | `#ffffff` | `#161b22` | engine `--bg` / `--code-bg` |
| `surface-sunken` | derived | `#10151c` | engine `--side` (dark) |
| `text-primary` | `#1a1a2e` | `#e6e8ee` | engine `--ink` |
| `text-secondary` | `#5a6472` | `#9aa4b2` | engine `--muted` |
| `border-subtle` | `#e6e8ec` | `#252a33` | engine `--line` |

The petroleum green of 360 does not come. There is **no second accent**: 360 can afford a rare
accent because its brand is quiet; here the brand is already the loud colour, and a second one
would compete with it. State colours (success, warning, danger, info) are not accents — see D6.

Dark is the default, as ADR-0009 D5 said. Light is a supported theme, not an afterthought: the
gate proves both.

### D3. IBM Plex Sans and Mono, self-hosted — and the policy gains `font-src 'self'`

Interface in **IBM Plex Sans**, identifiers, addresses, digests, quantities and the terminal in
**IBM Plex Mono** (SIL OFL 1.1; the licences travel in `web/fonts/`). Latin subset only. Same
faces as 360, so the two products are recognisably one family, and the engine's docs keep their
system stack — docs are documents, the console is a tool.

**The policy of ADR-0009 D1 gains one directive: `font-src 'self'`.** This was measured, not
assumed, on 2026-12-13 under the exact production policy:

| how the font was loaded | result |
|---|---|
| `@font-face { src: url("/f.woff2") }` in a same-origin stylesheet | **blocked** — *"Loading the font … violates … `default-src 'none'`. Note that `font-src` was not explicitly set, so `default-src` is used as a fallback."* |
| `new FontFace("X", 'url("/f.woff2")')` | **blocked** — `NetworkError` |
| `fetch("/f.woff2")` → `ArrayBuffer` → `new FontFace("X", buffer)` | **loaded**, 45 712 bytes, under `connect-src 'self'` |

The third path works today and needs no amendment, which is how Delonix 360 does it. It was
rejected anyway: it makes the typeface depend on JavaScript having run, it moves a font into the
code path that fetches data, and it hides a same-origin asset behind a technique whose only
purpose is to get past a directive we are entitled to write. `font-src 'self'` says what is
true — the fonts come from this binary, like the script and the stylesheet — and keeps the
stylesheet declarative. Nothing third-party is permitted by it.

### D4. Shape, density and the grid

The 4 px grid (`space-1` … `space-12`) and 360's near-square corners: 2 px on controls, fields
and badges, 3 px on menus, 4 px on cards, panels and dialogs. Only avatars and status dots are
round. **Two densities**, as in 360: comfortable (44 px rows, 14 px text) and compact (32 px
rows, 13 px text). An operator watching 70 workloads needs 25 rows, not 9; an operator reading
one failure needs air. The choice is the user's and it persists.

Elevation in light comes from `shadow-1`/`shadow-2`; in dark it comes from the surface step and
a hairline, never from a black blur on a black page.

### D5. One shell, from 360, with the environment where the organisation is in 360

```
┌──────────────────────────────────────────────────────────────────────────┐
│ Delonix UI │ ● ao vivo │ casa-lab › default │  [ Procurar ]    ? ⚙ (WA)  │  48 px
├──────────────────┬───────────────────────────────────────┬───────────────┤
│ Visão            │ Command bar (acção primária · acções) │ Detalhes      │
│   Cluster        ├───────────────────────────────────────┤ (opcional)    │
│   Ambientes      │ Conteúdo                              │               │
│ Computação       │                                       │               │
│   …              │                                       │               │
└──────────────────┴───────────────────────────────────────┴───────────────┘
   248 px
```

The header is 48 px and carries, left to right: the product, **the liveness of the spine**
(ADR-0008 — a dot that says whether events are arriving, because a console that silently stops
updating is worse than one that is plainly down), **the environment and namespace selector**
(ADR-0003 — it changes the subject of every screen), global search, help, settings, account.

The navigation pane is grouped, not flat — six groups, twenty-one screens (ADR-0023 D1).
There is no 56 px icon rail: 360 needs one
because it is nine applications; this is one.

Every screen has a **command bar** with at most one primary action, and a **details panel** that
is the same component everywhere. Both come from 360's patterns, and the prototype already draws
them.

### D6. State is never colour alone, and the contrast is computed

`success`, `warning`, `danger` and `info` always appear as a badge with **a dot or an icon and a
word** — "falhou", "a drenar", "lento" — never as a coloured row a reader must decode. This is
not only accessibility: an operator screenshots a console into a ticket, and a screenshot of
colour alone says nothing.

`scripts/design_gate.py` computes WCAG 2.1 contrast for every text-on-surface pair of both
themes and refuses anything under **4.5:1**, and under **3:1** for borders, focus rings and
large text. Claiming AA is easy; this is the file that has to agree. Where a value measured from
the engine fails against a surface it was never used on, the derived step — not the engine
value — is what moves, and `tokens.json` records why.

### D7. The voice is 360's voice

pt-AO, the pre-1990 orthography in force in Angola ("Actualizar", "acções", "electrónico"),
impersonal or courteous register ("Seleccione um ambiente", never "Escolhe"), commands as
infinitives, and no technical jargon aimed at a reader who cannot act on it. English is the
second language of the interface (ADR-0009 D6), not of this document.

Numbers follow Angolan format in running text (84 ms, 27,8 GiB, 0,12 %), and a quantity never
loses its unit. ADR-0009 D4 stands unchanged and gets sharper: **a panel with no measurement
says so and names the slice that will fill it; it never shows a zero.**

## Consequences

**Good.** One source for the palette, with provenance per value and contrast computed rather
than asserted. The two products look like one family without sharing a brand colour they do not
share. The prototype can be built screen by screen without re-deciding type, spacing or state
colour each time.

**Bad.** The policy string changes, so three proofs change with it (the gate, the Rust header
test, the e2e), and ADR-0009 D1 can no longer be quoted from memory. The token generator is one
more generated file that can drift, which is why D1 makes the gate regenerate rather than
compare by eye. Two densities double the row-height surface that CSS has to cover.

**Honest limit.** This fixes the system, not the screens. Twenty-one screens come in waves
(ADR-0023), and until a wave lands the screen it covers is an empty state that names its slice.
