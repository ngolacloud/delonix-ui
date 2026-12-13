// The nineteen screens that are drawn but not built.
//
// ADR-0023 D5: each one says what it will show and which wave builds it. This is
// what makes it honest to ship the shell before the data — the console is not
// pretending to be finished, it is telling the truth nineteen times.

import { html, type TemplateResult } from "@dxjs/dom";
import type { Screen } from "../nav.ts";
import { card, empty } from "../parts.ts";

const WAVE_NOTE: Record<Screen["wave"], string> = {
  W1: "Onda 1 — escolher um ambiente, e ver o cluster.",
  W2: "Onda 2 — o que um operador abre quando algo está mal.",
  W3: "Onda 3 — os substantivos a que as duas primeiras se referem.",
  W4: "Onda 4 — mudar o sistema, e não só lê-lo.",
  W5: "Onda 5 — o segundo dia, e o dinheiro.",
  W6: "Onda 6 — governação, que precisa do resto construído primeiro.",
  W7: "Onda 7 — os ecrãs profundos.",
};

export function pending(screen: Screen): TemplateResult {
  return card({
    body: empty({
      title: "Este ecrã ainda não está construído",
      what: screen.lede,
      why: `${WAVE_NOTE[screen.wave]} O desenho está no protótipo de 13 de Dezembro de 2026 e a ordem em docs/BUILD-ORDER.md. Enquanto a onda não chegar, este ecrã não mostra número nenhum — nem sequer um zero.`,
    }),
  });
}

export const nothingYet = (reason: string): TemplateResult =>
  html`<p class="dui-provenance">${reason}</p>`;
