// The pieces every screen is built from, and the rule that governs all of them:
// a panel with no measurement says so (ADR-0009 D4, ADR-0022 D7, ADR-0023 D5).
//
// There is no `stat("CPU", 0)` in this file on purpose. A zero on a console must
// mean a measured zero; absence has its own shape, and it is the shape the
// product wears until a wave lands.

import { html, type TemplateResult } from "@dxjs/dom";

export type Tone = "ok" | "warn" | "bad" | "info" | "mut";

/** A status badge: a dot, a word, and a colour — never the colour alone. */
export const badge = (label: string, tone: Tone = "mut"): TemplateResult =>
  html`<span class=${`dui-badge is-${tone}`}>${label}</span>`;

export interface StatOptions {
  label: string;
  /** The measured value, with its unit. Leave it out when nothing was measured. */
  value?: string;
  /** What the value is of: "4,9 de 12 núcleos", "p99 84 ms". */
  sub?: string;
  /** Why there is no value. Required when `value` is absent. */
  absent?: string;
}

/** One figure. With no `value` it shows why, in words, and no number at all. */
export function stat(o: StatOptions): TemplateResult {
  const body =
    o.value === undefined
      ? html`<div class="dui-stat-value is-absent">sem medição</div>
          <div class="dui-stat-sub">${o.absent ?? ""}</div>`
      : html`<div class="dui-stat-value">${o.value}</div>
          ${o.sub ? html`<div class="dui-stat-sub">${o.sub}</div>` : ""}`;
  return html`<div class="dui-stat">
    <div class="dui-stat-label">${o.label}</div>
    ${body}
  </div>`;
}

export const stats = (cards: TemplateResult[]): TemplateResult =>
  html`<div class="dui-stats">${cards}</div>`;

export function card(o: {
  title?: string;
  actions?: TemplateResult;
  body: TemplateResult;
}): TemplateResult {
  return html`<section class="dui-card">
    ${o.title
      ? html`<div class="dui-card-head"><h2>${o.title}</h2>${o.actions ?? ""}</div>`
      : ""}
    <div class="dui-card-body">${o.body}</div>
  </section>`;
}

/** A card whose body is a table that needs no padding around it. */
export function tableCard(o: { title: string; body: TemplateResult }): TemplateResult {
  return html`<section class="dui-card">
    <div class="dui-card-head"><h2>${o.title}</h2></div>
    <div class="dui-table-wrap">${o.body}</div>
  </section>`;
}

/** The line that says where a number came from, or why it is missing. */
export const provenance = (text: string): TemplateResult =>
  html`<p class="dui-provenance">${text}</p>`;

export interface EmptyOptions {
  title: string;
  /** What this area is for. */
  what: string;
  /** Why it is empty, in the operator's terms — not "no data". */
  why: string;
  /**
   * The next action, when there is one. It is a SECONDARY button by default: at
   * most one primary per view (ADR-0022 D5), and on a screen with a command bar
   * the primary already lives there. Pass `primary` only on a screen that has no
   * command-bar action of its own.
   */
  action?: { label: string; onSelect: () => void; primary?: boolean };
}

/** An empty state explains the area and offers the next step (ADR-0017 D5). */
export function empty(o: EmptyOptions): TemplateResult {
  return html`<div class="dui-empty">
    <h3>${o.title}</h3>
    <p>${o.what}</p>
    <p class="dui-provenance">${o.why}</p>
    ${o.action
      ? html`<button
          class=${o.action.primary ? "dui-btn is-primary" : "dui-btn"}
          type="button"
          @click=${o.action.onSelect}
        >
          ${o.action.label}
        </button>`
      : ""}
  </div>`;
}

/** A table head with no rows: the columns are a promise about what will be shown. */
export function emptyTable(columns: string[], reason: string): TemplateResult {
  return html`<table class="dui-table">
    <thead>
      <tr>
        ${columns.map((c) => html`<th scope="col">${c}</th>`)}
      </tr>
    </thead>
    <tbody>
      <tr>
        <td colspan=${String(columns.length)} class="dui-provenance">${reason}</td>
      </tr>
    </tbody>
  </table>`;
}
