// The console shell (slice 0.5): the eight groups of ADR-0009 D3, the
// environment selector in the top bar, and nothing that pretends to have data.
//
// There is no API yet. Every panel therefore says so, names the slice that will
// fill it, and renders no number at all — because a zero on a dashboard must
// always mean a measured zero (ADR-0009 D4).

import { signal } from "@dxjs/core";
import { html } from "@dxjs/dom";
import { appShell, card, setUiLabels } from "@dxjs/ui";
import { mount } from "@dxjs/component";

// pt-AO first: this is an Angolan product and its operators work in Portuguese
// (ADR-0009 D6). dxjs ships no Portuguese dictionary, so the console supplies one.
setUiLabels({
  shellNavLabel: "Navegação principal",
  shellNavToggle: "Abrir ou fechar a navegação",
  searchPlaceholder: "Procurar…",
  searchLabel: "Procurar",
});

interface Group {
  id: string;
  label: string;
  /** What this group will show, and which slice builds it. */
  blurb: string;
  slice: string;
}

// The information architecture is what an operator is doing, not what the
// backend is made of (ADR-0009 D3).
const GROUPS: Group[] = [
  { id: "fleet", label: "Frota", slice: "1.5", blurb: "Ambientes, nós, saúde, topologia e regiões." },
  { id: "workloads", label: "Cargas", slice: "2.3", blurb: "Contentores, pods, VMs, serviços, volumes e redes." },
  { id: "delivery", label: "Entrega", slice: "4.2", blurb: "Stacks, fontes Git, modelos, revisões e desvio." },
  { id: "observe", label: "Observar", slice: "2.1", blurb: "Registos, métricas, eventos e alertas." },
  { id: "finops", label: "FinOps", slice: "5.6", blurb: "Custo, alocação, orçamentos, recomendações e previsão." },
  { id: "governance", label: "Governação", slice: "3.1", blurb: "Política e admissão, registries, imagens e auditoria." },
  { id: "access", label: "Acesso", slice: "1.1", blurb: "Organizações, equipas, projectos, papéis e chaves." },
  { id: "terminal", label: "Terminal", slice: "2.5", blurb: "O REPL com gramática do motor. Nunca uma shell do sistema." },
];

const active = signal(GROUPS[0]!.id);
// Bound to the top-bar search. It exists in this slice for one reason: it is the
// shortest path from a text field to the DOM, so the end-to-end proof can type
// an injection into it and assert it stays text.
const filter = signal("");

const unavailable = (g: Group) =>
  html`<div class="console-unavailable">
    <h2>Sem ligação a um ambiente</h2>
    <p>${g.blurb}</p>
    <p class="console-provenance">
      Este painel não tem dados porque ainda não há API. Fatia ${g.slice} do plano de
      construção. Um painel sem medição diz que não tem medição — nunca mostra zero.
    </p>
  </div>`;

const page = () => {
  const g = GROUPS.find((x) => x.id === active())!;
  return html`<h1 class="dx-h1">${g.label}</h1>
    ${card({ body: unavailable(g) })}
    ${card({
      title: "Estado desta instalação",
      body: html`<p>
          A consola está servida pelo próprio binário, sob a CSP de produção:
          sem <code>eval</code>, sem inline, sem terceiros.
        </p>
        <p class="console-echo" id="echo">filtro: ${() => filter()}</p>
        <p class="console-provenance">
          Fatia 0.5. As superfícies ainda não servem dados — ver docs/BUILD-ORDER.md.
        </p>`,
    })}`;
};

// The top bar, built here rather than passed as `search`.
//
// @dxjs/ui's `appShell` treats `search` and `topbar` as alternatives — the first
// wins and the second is never rendered — so a shell cannot have both a search
// field and a status element in the same bar. The console needs both (ADR-0009
// D3: the environment is always visible), so it supplies the bar itself, reusing
// the kit's classes and its `@input` binding. No inline handler, no inline
// style: `@input` is a listener attached by dxjs, which is what keeps this legal
// under `script-src 'self'`.
const topbar = () =>
  html`<div class="dx-search">
      <input
        type="search"
        placeholder="Procurar…"
        aria-label="Procurar"
        @input=${(e: Event) => filter.set((e.target as HTMLInputElement).value)}
      />
    </div>
    <div class="console-env">
      <span class="dx-pill is-mut" id="env">nenhum ambiente registado</span>
    </div>`;

const view = () =>
  appShell({
    brand: "Delonix UI",
    nav: () =>
      GROUPS.map((g) => ({
        label: g.label,
        active: g.id === active(),
        onSelect: () => active.set(g.id),
      })),
    topbar: topbar(),
    content: () => page(),
  });

// `mount(component, host, props)` — the component first. The console is a
// component of no props, so the props argument is an empty object.
mount(() => view(), document.getElementById("app")!, {});

// The end-to-end proof waits on this rather than on a timer: a flaky wait makes
// a CSP test that passes because it gave up.
(window as unknown as { __consoleReady?: boolean }).__consoleReady = true;
