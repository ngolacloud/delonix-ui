# Mapa de funcionalidades

O que DevOps, SRE e engenharia de plataforma esperam de uma mini-cloud: primeiro em casa, um
nó só; depois na rede local, vários nós.

Este documento é a transcrição do ecrã **Mapa de funcionalidades** do protótipo de 13 de
Dezembro de 2026. Saiu da consola por decisão do [ADR-0023](adr/0023-the-information-architecture-is-the-prototypes.md)
D4: um mapa de funcionalidades explica o produto a quem está a decidir se o usa, e isso é
documentação, não um ecrã com sessão iniciada.

A coluna **Estado** é a do protótipo e é sobre **por onde a capacidade se alcança hoje**, não
sobre o que já está construído nesta consola. Nenhuma das vinte e uma vistas da consola serve
dados ainda; a ordem em que passam a servir está em [BUILD-ORDER.md](BUILD-ORDER.md) e em
ADR-0023 D6.

| legenda | significa |
|---|---|
| `desenhado` | há ecrã no protótipo que cobre a capacidade |
| `só por Stacks` | alcança-se escrevendo o estado desejado, não por um ecrã próprio |
| `só na CLI` | alcança-se pela CLI do motor, e não pela consola |
| `por desenhar` | nem ecrã nem caminho — falta decidir |

## Em casa · um nó

Instalar em minutos, correr serviços próprios com TLS e DNS local, não perder dados (volumes e
cópias), ver o que se passa sem abrir um terminal.

## Na rede local · vários nós

Juntar máquinas a um cluster, sobreviver à perda de um nó, entregar por Git com reversão, medir
SLO e saber quem alterou o quê.

## Princípios cloud native

Declarativo e versionado, imutável, observável por omissão, automatizado, com serviços pouco
acoplados e isolamento por namespace.

## Computação

| Capacidade | Quem pede | Em casa | Na rede local | Estado |
|---|---|---|---|---|
| Ciclo de vida de containers, pods e microVMs | DevOps | sim | sim | desenhado |
| Logs, exec e métricas por workload | DevOps · SRE | sim | sim | desenhado |
| Agendamento entre nós, dreno e taints | Plataforma | um nó | vários nós | desenhado |
| Escala automática e réplicas | SRE | — | sim | por desenhar |

## Rede

| Capacidade | Quem pede | Em casa | Na rede local | Estado |
|---|---|---|---|---|
| Redes bridge e overlay | DevOps | bridge | overlay cifrado | desenhado |
| Ingress, HTTPRoute e TLS | DevOps | sim | sim | só por Stacks |
| DNS interno e descoberta de serviços | Plataforma | sim | sim | só por Stacks |
| Políticas de rede e firewall L4 | Plataforma · SRE | opcional | sim | só por Stacks |
| Fluxos e captura de pacotes | SRE | — | sim | só na CLI |

## Armazenamento e dados

| Capacidade | Quem pede | Em casa | Na rede local | Estado |
|---|---|---|---|---|
| Volumes com quota e partilhas NFS/SMB | DevOps | sim | sim | desenhado |
| Snapshots de microVMs | Plataforma | sim | sim | desenhado |
| Object storage S3 e pools Ceph | Plataforma | — | sim | desenhado |
| Cópias de segurança agendadas e restauro | SRE | sim | sim | só na CLI |

## Entrega e IaC

| Capacidade | Quem pede | Em casa | Na rede local | Estado |
|---|---|---|---|---|
| Manifestos com plano antes de aplicar | DevOps · Plataforma | sim | sim | desenhado |
| Registo de imagens, build e análise | DevOps | sim | sim | desenhado |
| GitOps por pull e detecção de desvio | Plataforma | opcional | sim | só na CLI |
| Entrega gradual e reversão automática | SRE | — | sim | por desenhar |

## Observabilidade

| Capacidade | Quem pede | Em casa | Na rede local | Estado |
|---|---|---|---|---|
| Eventos do motor ao vivo | Todos | sim | sim | desenhado |
| Topologia animada do cluster e do serviço | Todos | sim | sim | por desenhar |
| Métricas, logs e traços agregados | SRE | básico | sim | por desenhar |
| SLO, orçamento de erro e alertas | SRE | — | sim | por desenhar |

## Segurança e operação

| Capacidade | Quem pede | Em casa | Na rede local | Estado |
|---|---|---|---|---|
| Segredos e configuração | DevOps | sim | sim | só por Stacks |
| Utilizadores, papéis e SSO | Plataforma | tokens | OIDC | por desenhar |
| Políticas de runtime e análise de imagens | Plataforma · SRE | opcional | sim | só por Stacks |
| Vários nós com certificados (mTLS) | Plataforma | — | sim | só na CLI |
| Auditoria de quem fez o quê | SRE | — | sim | por desenhar |

---

Onde este mapa diz `por desenhar` e um ADR já decidiu o assunto, o ADR ganha: a auditoria linha
a linha contra o Portainer está em [PARITY.md](PARITY.md), e as decisões que fecharam as quatro
capacidades que não estavam em ADR nenhum estão nos ADR-0018 e ADR-0019.
