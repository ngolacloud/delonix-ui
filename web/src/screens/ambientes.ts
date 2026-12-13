// Ambientes — the first screen of wave 1 (ADR-0023 D6).
//
// Nothing else in the console can be read without choosing an environment
// (ADR-0003: an environment is the unit of reach), so this is where the product
// starts. With none registered, the screen is one empty state and one action.

import { html, type TemplateResult } from "@dxjs/dom";
import { card, emptyTable, empty, provenance, stat, stats, tableCard } from "../parts.ts";

/** The columns the prototype draws. They are a promise about what will be shown. */
const COLUMNS = ["Ambiente", "Estado", "Ligação", "Nós", "Workloads", "Motor", "Local"];

export function ambientes(): TemplateResult {
  return html`${stats([
      stat({ label: "Ambientes", absent: "nenhum registado nesta instalação" }),
      stat({ label: "Nós", absent: "sem ambiente, não há nó para contar" }),
      stat({ label: "Workloads", absent: "sem ambiente, não há workload para contar" }),
      stat({ label: "Com avisos", absent: "nada para avisar enquanto não houver ligação" }),
    ])}
    ${tableCard({ title: "Todos os ambientes", body: emptyTable(COLUMNS, "Ainda não há ambientes registados.") })}
    ${card({
      title: "Adicionar ambiente",
      body: empty({
        title: "Ligar o primeiro nó",
        what:
          "Um ambiente é um nó ou cluster Delonix que esta consola alcança — por socket local, por mTLS, ou por túnel de saída quando o sítio não aceita ligações de fora.",
        why:
          "A consola gera um pedido de adesão; o nó aprova-o com delonix node-enroll. A troca de certificados e a prova de capacidades do nó chegam na fatia 1.4 — até lá este botão ainda não liga nada.",
        action: { label: "Gerar pedido de adesão", onSelect: () => {} },
      }),
    })}
    ${card({
      title: "O que muda por ambiente",
      body: html`<p>
          O selector de ambiente no cabeçalho troca o cluster de todos os ecrãs. Papéis e
          namespaces são atribuídos por ambiente no ecrã <strong>Acesso e RBAC</strong>.
        </p>
        ${provenance(
          "Um ambiente que não responde lê-se «inalcançável», nunca «zero» — ADR-0003 D4.",
        )}`,
    })}`;
}
