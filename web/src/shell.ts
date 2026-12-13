// The app shell of ADR-0022 D5: header 48 px, grouped navigation pane 248 px,
// command bar, content.
//
// It is built here rather than taken from @dxjs/ui's `appShell`, and the reason
// changed on 2026-12-13. It used to be that `appShell` treated `search` and
// `topbar` as alternatives, so the bar could not carry both the search field and
// the liveness-and-environment block that ADR-0003 never allows off screen; that
// is fixed upstream (dxjs #20, on its `main` since #21, and this console is
// pinned to it). What remains is structural, and measured against the source:
//
//   - `appShell`'s `nav` was a flat `NavItem[]`, so the six groups of ADR-0023
//     D1 would have come out as twenty-one undifferentiated buttons. Also fixed
//     upstream (dxjs #22, on its `main` since #23, and pinned here).
//   - its brand sits inside the sidebar (`.dx-side > .dx-brand`), while
//     ADR-0022 D5 puts it in a 48 px header spanning the full width, with the
//     navigation pane beneath it. This one is still open, and it is not a gap
//     in dxjs: it is a second shell shape, which is a design decision about the
//     kit rather than a bug.
//
// Two of the three reasons are gone and this file is still here, because the
// third is enough on its own. A layout variant of `appShell` with a full-width
// header is what would let it go. Recorded in docs/CONSOLE.md.
//
// Every listener is attached by dxjs (`@click`, `@input`): no inline handler, no
// `eval`, nothing the policy of ADR-0009 D1 would refuse.

import { signal } from "@dxjs/core";
import { html, type TemplateResult } from "@dxjs/dom";
import { GROUPS, LANDED, screenById, type Screen } from "./nav.ts";
import { ambientes } from "./screens/ambientes.ts";
import { cluster } from "./screens/cluster.ts";
import { pending } from "./screens/pending.ts";

/** The screen in view. Wave 1 starts at Ambientes: nothing reads without one. */
export const active = signal("ambientes");
/** The top-bar filter. Also the end-to-end proof's injection surface. */
export const filter = signal("");
const navOpen = signal(false);

/** Liveness of the spine (ADR-0008). `off` until a transport exists. */
export const liveness = signal<"off" | "live" | "stale" | "down">("off");

const LIVENESS_WORD: Record<ReturnType<typeof liveness>, string> = {
  off: "sem ligação",
  live: "ao vivo",
  stale: "atrasado",
  down: "em baixo",
};

/** The views that exist. Anything else renders its wave's empty state. */
const VIEWS: Record<string, () => TemplateResult> = {
  ambientes,
  cluster,
};

function header(): TemplateResult {
  return html`<header class="dui-header">
    <button
      class="dui-btn dui-burger"
      type="button"
      aria-label="Abrir ou fechar a navegação"
      aria-expanded=${() => (navOpen() ? "true" : "false")}
      @click=${() => navOpen.set(!navOpen())}
    >
      ☰
    </button>
    <span class="dui-brand">Delonix UI</span>
    <span class="dui-live" data-state=${() => liveness()} title="Estado da espinha de eventos">
      ${() => LIVENESS_WORD[liveness()]}
    </span>
    <span class="dui-env">
      <span>nenhum ambiente</span>
      <span class="dui-env-sep" aria-hidden="true">›</span>
      <span id="env">sem namespace</span>
    </span>
    <div class="dui-header-search">
      <input
        type="search"
        placeholder="Procurar em todos os ambientes"
        aria-label="Procurar em todos os ambientes"
        @input=${(e: Event) => filter.set((e.target as HTMLInputElement).value)}
      />
    </div>
    <div class="dui-header-actions">
      <span class="dui-avatar" title="Conta">WA</span>
    </div>
  </header>`;
}

function navItem(screen: Screen): TemplateResult {
  return html`<button
    class="dui-nav-item"
    type="button"
    aria-current=${() => (screen.id === active() ? "page" : false)}
    @click=${() => {
      active.set(screen.id);
      navOpen.set(false);
    }}
  >
    ${screen.label}
  </button>`;
}

function nav(): TemplateResult {
  return html`<nav class="dui-nav" aria-label="Navegação principal">
    ${GROUPS.map(
      (group) => html`<details class="dui-nav-group" open>
        <summary>${group.label}</summary>
        ${group.screens.map(navItem)}
      </details>`,
    )}
  </nav>`;
}

/**
 * The primary action of each screen, where one exists today. A screen that has
 * no action yet shows no button: "Acção principal" as a label would be a
 * placeholder pretending to be a product (ADR-0023 D5).
 */
const PRIMARY: Record<string, string> = {
  ambientes: "Adicionar ambiente",
};

/** The command bar: at most one primary action per view (ADR-0022 D5). */
function commandBar(screen: Screen): TemplateResult {
  const label = PRIMARY[screen.id];
  return html`<div class="dui-commandbar">
    ${label ? html`<button class="dui-btn is-primary" type="button">${label}</button>` : ""}
    <button class="dui-btn" type="button" disabled title="Chega com a espinha ao vivo (ADR-0008)">
      Actualizar
    </button>
    <span class="dui-provenance" id="echo">
      ${() => (filter() === "" ? "" : `filtro: ${filter()}`)}
    </span>
  </div>`;
}

function page(): TemplateResult {
  const found = screenById(active());
  if (!found) return html`<div class="dui-page"><p>Ecrã desconhecido.</p></div>`;
  const { screen } = found;
  const view = LANDED.has(screen.wave) ? VIEWS[screen.id] : undefined;
  return html`<div class="dui-page">
    <div class="dui-page-head">
      <h1>${screen.label}</h1>
      <p class="dui-lede">${screen.lede}</p>
    </div>
    ${view ? view() : pending(screen)}
  </div>`;
}

export function shell(): TemplateResult {
  const screen = () => screenById(active())?.screen;
  return html`<div class=${() => (navOpen() ? "dui-shell is-nav-open" : "dui-shell")}>
    ${header()} ${nav()}
    <div class="dui-main">
      ${() => {
        const s = screen();
        return s ? commandBar(s) : html``;
      }}
      ${() => page()}
    </div>
  </div>`;
}
