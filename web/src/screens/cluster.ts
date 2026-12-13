// Cluster ao vivo — the home page (ADR-0023 D2).
//
// The prototype's first screen is not a list: it is the architecture of the
// running system, with the traffic paths animated while requests flow and
// stopped when a path is down. The diagram arrives with the live spine
// (ADR-0008); what this slice builds is the frame around it — the six figures,
// the event stream and the legend — each saying honestly that it has measured
// nothing yet.

import { html, type TemplateResult } from "@dxjs/dom";
import { card, provenance, stat, stats } from "../parts.ts";

const LEGEND: Array<[string, string]> = [
  ["Entrada", "Tráfego de entrada. Tracejado em movimento = pedidos a passar agora; pára quando o caminho cai."],
  ["Dados", "Escritas e leituras em volumes."],
  ["Artefactos", "Pull e push de imagens."],
  ["Protecção", "Snapshots e cópias de segurança."],
];

export function cluster(): TemplateResult {
  const absent = "sem ambiente ligado";
  return html`${stats([
      stat({ label: "Pedidos", absent }),
      stat({ label: "Erros 5xx", absent }),
      stat({ label: "CPU", absent }),
      stat({ label: "Memória", absent }),
      stat({ label: "Pods", absent }),
      stat({ label: "Disco", absent }),
    ])}
    ${card({
      title: "Arquitectura ao vivo",
      body: html`<p>
          Clientes, entrada L7, cada nó com o que corre nele, volumes, registo e cópias de
          segurança — com os caminhos de tráfego a mexer enquanto há pedidos a passar.
        </p>
        ${provenance(
          "O diagrama chega com a espinha ao vivo (ADR-0008, fatia 1.6). A animação pára sozinha com prefers-reduced-motion.",
        )}`,
    })}
    ${card({
      title: "Eventos ao vivo",
      body: html`${provenance(
        "Nenhum evento recebido: não há ambiente ligado. Quando houver, esta lista mostra o que o motor publica, com a hora do nó e a hora da consola lado a lado — e diz-se «em falta» se a sequência saltar, em vez de calar o salto.",
      )}`,
    })}
    ${card({
      title: "Como ler o diagrama",
      body: html`<dl class="dui-legend">
        ${LEGEND.map(
          ([term, meaning]) => html`<div class="dui-event">
            <dt class="dui-event-kind">${term}</dt>
            <dd class="dui-legend-text">${meaning}</dd>
          </div>`,
        )}
      </dl>`,
    })}`;
}
