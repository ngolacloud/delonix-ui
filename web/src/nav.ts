// The information architecture of ADR-0023 D1: seven groups, twenty-one screens.
//
// The group names are the operator's words. The six Seiva contexts of ADR-0020
// are deliberately absent: `finops` is a context, "Custos" is a screen, and a
// user who has to learn the first to find the second is paying for our
// architecture.
//
// `wave` is the order in which the screens become real (ADR-0023 D6). A screen
// outside the landed waves renders an empty state that names its own wave — it
// does not pretend, and it does not hide.

export interface Screen {
  id: string;
  label: string;
  /** The one line that says what the screen is for. From the prototype. */
  lede: string;
  wave: "W1" | "W2" | "W3" | "W4" | "W5" | "W6" | "W7";
}

export interface Group {
  id: string;
  label: string;
  screens: Screen[];
}

export const GROUPS: Group[] = [
  {
    id: "visao",
    label: "Visão",
    screens: [
      {
        id: "cluster",
        label: "Cluster ao vivo",
        lede: "O que está a acontecer agora, desenhado como a arquitectura do sistema.",
        wave: "W1",
      },
      {
        id: "servico",
        label: "Arquitectura de um serviço",
        lede: "Um serviço do pedido ao disco: réplicas, dependências e o caminho de cada chamada.",
        wave: "W7",
      },
      {
        id: "ambientes",
        label: "Ambientes",
        lede: "Vários nós e clusters Delonix numa só consola, cada um com a sua ligação e as suas permissões.",
        wave: "W1",
      },
    ],
  },
  {
    id: "computacao",
    label: "Computação",
    screens: [
      {
        id: "workloads",
        label: "Workloads",
        lede: "Containers, pods e microVMs do namespace, com o que cada um está a fazer.",
        wave: "W2",
      },
      {
        id: "terminal",
        label: "Terminal e inspecção",
        lede: "Consola com TTY, inspecção e ficheiros de um workload. Nunca uma shell do sistema.",
        wave: "W2",
      },
      {
        id: "imagens",
        label: "Imagens",
        lede: "Imagens locais, registos e o que cada análise encontrou.",
        wave: "W3",
      },
      {
        id: "kubernetes",
        label: "Kubernetes e Helm",
        lede: "Clusters, releases, namespaces e quotas.",
        wave: "W7",
      },
      {
        id: "edge",
        label: "Edge",
        lede: "Agentes em sítios com ligação intermitente, e o que lhes foi encomendado.",
        wave: "W7",
      },
    ],
  },
  {
    id: "infra",
    label: "Infra-estrutura",
    screens: [
      { id: "rede", label: "Rede", lede: "Redes, rotas HTTP, certificados, políticas e túneis.", wave: "W3" },
      {
        id: "armazenamento",
        label: "Armazenamento",
        lede: "Volumes, cópias de segurança, pools e object storage.",
        wave: "W3",
      },
      { id: "nos", label: "Nós", lede: "Nós, providers e o que acontece quando um é drenado.", wave: "W2" },
    ],
  },
  {
    id: "entrega",
    label: "Entrega",
    screens: [
      {
        id: "stacks",
        label: "Editor de stacks",
        lede: "Escrever o estado desejado com o plano a actualizar-se ao lado.",
        wave: "W4",
      },
      { id: "iac", label: "Entrega e IaC", lede: "Stacks, fontes Git, revisões e estratégia de entrega.", wave: "W4" },
      { id: "catalogo", label: "Catálogo", lede: "Modelos parametrizados, e o que cada instalação cria.", wave: "W4" },
      {
        id: "factores",
        label: "12 factores",
        lede: "Onde uma stack se afasta dos doze factores, e como corrigir.",
        wave: "W4",
      },
    ],
  },
  {
    id: "operacao",
    label: "Operação",
    screens: [
      {
        id: "observabilidade",
        label: "Observabilidade e SLO",
        lede: "Objectivos de serviço, orçamento de erro, latência, alertas, registos e traços.",
        wave: "W5",
      },
      {
        id: "custos",
        label: "Custos",
        lede: "Quantidades medidas convertidas em dinheiro, com a base de cálculo à vista.",
        wave: "W5",
      },
    ],
  },
  {
    id: "governacao",
    label: "Governação",
    screens: [
      {
        id: "acesso",
        label: "Acesso e RBAC",
        lede: "Quem pode o quê, onde e até quando.",
        wave: "W6",
      },
      { id: "seguranca", label: "Segurança", lede: "Segredos, auditoria e políticas de runtime.", wave: "W6" },
      {
        id: "mcp",
        label: "MCP e tools",
        lede: "O que o modelo pode ver e propor, e o que foi chamado.",
        wave: "W6",
      },
      { id: "definicoes", label: "Definições", lede: "Cópias agendadas, destinos, notificações e actualizações.", wave: "W6" },
    ],
  },
];

/** Every screen, flat, in navigation order. */
export const SCREENS: Screen[] = GROUPS.flatMap((g) => g.screens);

/** The waves whose screens are built. Everything else renders its empty state. */
export const LANDED: ReadonlySet<Screen["wave"]> = new Set<Screen["wave"]>(["W1"]);

export function screenById(id: string): { group: Group; screen: Screen } | undefined {
  for (const group of GROUPS) {
    const screen = group.screens.find((s) => s.id === id);
    if (screen) return { group, screen };
  }
  return undefined;
}
