# ADR-0023: The information architecture is the prototype's — six groups and twenty-one screens in the product, because the seventh group is documentation

- **Status:** Accepted (2026-12-13)
- **Date:** 2026-12-13
- **Deciders:** Walter Angolar
- **Supersedes:** ADR-0009 D3 (the eight flat sidebar groups)
- **Relates to:** ADR-0022 (the design system), ADR-0003 (an environment is the unit of reach),
  ADR-0007 (the terminal), ADR-0017 (day two is the product), `docs/PARITY.md`.

## Context

ADR-0009 D3 fixed eight flat groups — Frota, Cargas, Entrega, Observar, FinOps, Governação,
Acesso, Terminal — from reasoning about what an operator does. The owner's prototype of
2026-12-13 answers the same question with twenty-three drawn screens and a navigation of
**seven groups**. The prototype wins: it was drawn against real tasks,
it names each screen, and it already decides what each one shows.

Two of its twenty-three are not product. "Mapa de funcionalidades" and "Delonix UI e Portainer"
are a feature map and a comparison — they explain the product to a reader deciding whether to
use it. A console that ships a page comparing itself to a competitor is a brochure with a login.

## Decision

### D1. Six groups in the product, twenty-one screens

The prototype draws seven groups. The seventh, **Referência**, holds the feature map and the
Portainer comparison, and it leaves the console by D4 — so the shipped navigation is six:

| group | screens |
|---|---|
| **Visão** | Cluster ao vivo · Arquitectura de um serviço · Ambientes |
| **Computação** | Workloads · Terminal e inspecção · Imagens · Kubernetes e Helm · Edge |
| **Infra-estrutura** | Rede · Armazenamento · Nós |
| **Entrega** | Editor de stacks · Entrega e IaC · Catálogo · 12 factores |
| **Operação** | Observabilidade e SLO · Custos |
| **Governação** | Acesso e RBAC · Segurança · MCP e tools · Definições |

The group names are the operator's words, not the backend's. The six Seiva contexts of
ADR-0020 do **not** appear in the navigation and must not: `finops` is a context, "Custos" is a
screen, and a user who has to learn the first in order to find the second is paying for our
architecture.

### D2. "Cluster ao vivo" is the home page, and it is a diagram

The prototype's first screen is not a list: it is the architecture of the running system —
clients, ingress, the three nodes with what runs on each, volumes, registry, backups — with the
traffic paths animated while requests are flowing and **stopped when a path is down**. Around it
sit six stat tiles and the live event stream.

This replaces "the fleet list is the home page" (ADR-0017 D4) for a single environment; the
fleet list is what **Ambientes** shows, and it is the home page when more than one environment is
registered. An operator with one cluster should land on their cluster.

The animation stops under `prefers-reduced-motion`, as the prototype's own stylesheet already
does.

### D3. The terminal is two different things, and only one of them is a shell

The prototype's "Terminal e inspecção" is the **container console**: a full TTY inside a
workload, with resizing, colour and full-screen programs (`vim`, `top`), over the contract's
`Exec` RPC — exactly ADR-0007 D4, the one PTY the product has, with its own permission and its
transcript.

The engine REPL of ADR-0007 D1–D2 — the line parsed against a grammar generated from the
engine's command tree, which is *not* a shell — is **not** a screen of its own. It is the
command bar of every screen: `Ctrl+K` anywhere, pre-scoped to the environment and the object in
view. A REPL hidden in a tab is a REPL nobody uses, and a second "Terminal" entry beside the
container console would teach users that both are shells. Neither is reachable as an OS shell,
which is the whole of ADR-0007 D1 and D5.

### D4. The feature map and the Portainer comparison leave the console

They become `docs/MAPA.md` and `docs/PARITY.md` — the second already exists and is more honest
than the drawn screen, because it is a row-by-row audit with the method written down. Neither
ships inside the product.

### D5. Every screen states its next action, and an empty one names its slice

From ADR-0017 D5, now with a shape: each screen has a command bar with at most one primary
action; each panel with no measurement says *why* it has none and which slice fills it; no
panel shows a zero it has not measured (ADR-0009 D4, ADR-0022 D7).

This is what makes it honest to ship the shell before the data: the console is not pretending
to be finished, it is telling the truth twenty-one times.

### D6. The screens land in waves, and the order is the operator's, not the architecture's

| wave | screens | why first |
|---|---|---|
| W1 | Ambientes · Cluster ao vivo | nothing else can be read without choosing an environment |
| W2 | Workloads · Terminal e inspecção · Nós | what an operator opens when something is wrong |
| W3 | Imagens · Rede · Armazenamento | the nouns the first two refer to |
| W4 | Editor de stacks · Entrega e IaC · Catálogo · 12 factores | changing the system, not only reading it |
| W5 | Observabilidade e SLO · Custos | day two, and the money |
| W6 | Acesso e RBAC · Segurança · MCP e tools · Definições | governance, which needs the rest to exist first |
| W7 | Arquitectura de um serviço · Kubernetes e Helm · Edge | the deep screens |

A wave is not a slice: a slice is what a pull request proves. The waves say in which order the
screens become real, and `docs/BUILD-ORDER.md` keeps the slices.

## Consequences

**Good.** The navigation stops being a guess, and it is one group shorter than the prototype
because the documentation came out of it. Every screen has a drawn reference, so "done"
has a meaning for each one. The command bar absorbs the engine REPL, which removes a tab nobody
would have opened and puts the grammar where the work is.

**Bad.** ADR-0009 D3 is superseded four days after being accepted, and anything written against
its eight groups — including the console shell built in slice 0.5 — is rebuilt. Six groups with
twenty-one leaves is a taller navigation than eight flat items, so the pane collapses by group
and remembers what was open.

**Honest limit.** The prototype draws the screens; it does not specify the RPCs behind them.
Each wave still has to map its screen onto `delonix.node.v1`, and some of what is drawn —
object storage pools, the SLO error budget, the twelve-factor audit — has no RPC today and will
be an empty state naming its slice for longer than the rest.
