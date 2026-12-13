# O sistema de desenho da consola

A consola do Delonix UI segue o **sistema de desenho do Delonix 360** — o método, a estrutura e
a disciplina — com **a paleta do motor**. As duas decisões estão no
[ADR-0022](../adr/0022-the-look-is-delonix-360s-system-with-the-engines-colour.md); a
arquitectura de informação está no
[ADR-0023](../adr/0023-the-information-architecture-is-the-prototypes.md).

## O que se herda e o que não

| do Delonix 360 | desta casa |
|---|---|
| `tokens.json` como fonte única, CSS gerado | a paleta: laranja flamboyant sobre o escuro do motor |
| IBM Plex Sans e Mono, auto-alojadas, subconjunto latino | o terminal e os identificadores em Mono, e a métrica também |
| cantos quase rectos (2/3/4 px), grelha de 4 px | — |
| duas densidades, escolha do utilizador | — |
| estado sempre com ponto ou ícone e palavra | — |
| registo formal-impessoal, ortografia pré-1990 | — |
| cabeçalho de 48 px, painel de navegação de 248 px | sem rail de 56 px: isto é uma aplicação, não nove |
| painel de detalhes e command bar como padrões | o bloco de estado-da-espinha e ambiente no cabeçalho |

O **verde-petróleo** do 360 não vem. No 360 a marca é o verde e o flamboyant é o acento raro; no
motor a relação é a inversa — o flamboyant **é** a marca, medido em 15 páginas de
`delonix/docs/*.html`. Não há segundo acento: a marca já é a cor forte.

## A fonte

`design-system/tokens.json` é a única fonte de cor, espaço, forma e tipo.
`web/styles/tokens.css` é **gerado** por `scripts/gen_tokens.py` e
`scripts/design_gate.py` recusa qualquer diferença — editar o CSS à mão não passa num pull
request.

Cada cor leva o campo `from`:

- `engine:<ficheiro> <variável>` — foi **medida** na documentação do motor;
- `derived:<regra>` — este sistema teve de acrescentar um degrau que a documentação do motor
  nunca precisou, e a regra está escrita.

Uma paleta sem proveniência escrita é uma paleta que deriva. A consola já exige proveniência a
cada número que mostra (ADR-0009 D4); as suas próprias cores seguem a mesma regra.

## O contraste é calculado

A lista `contrast` do `tokens.json` diz que pares têm de aguentar e com que rácio. O portão
calcula a luminância relativa da WCAG 2.1 para **cada par, nos dois temas** — 78 medições — e
recusa abaixo do mínimo. Dizer «WCAG AA» num ADR não custa nada; esta é a aritmética que tem de
concordar.

Dois exemplos do que isto já apanhou:

- **branco sobre o flamboyant puro (`#e8590c`) dá 3,58:1** — reprovado para texto. Por isso o
  `brand-600` claro é `#b8420a` (5,49:1), o mesmo que o motor usa nos seus links, e o `#e8590c`
  ficou como `brand-500`: preenchimentos e indicadores, nunca texto.
- **`text-tertiary` em `#6b7480` dá 4,46:1 sobre a página** — o portão recusou, e o valor
  passou para `#656e7a` (4,86:1). A razão está escrita no `from` desse token.

## Executar

```sh
python3 -I scripts/gen_tokens.py     # tokens.json → web/styles/tokens.css
python3 -I scripts/design_gate.py    # gerado + contraste + nenhuma cor crua
python3 -I scripts/design_gate.py --report       # cada rácio, do pior para o melhor
python3 -I scripts/design_gate.py --self-test    # cinco avarias plantadas, cinco recusas
```

O `npm --prefix web run build` gera os tokens antes de empacotar, para que a consola nunca seja
construída contra um CSS mais velho do que o `tokens.json`.

## Os ficheiros

| ficheiro | o que é |
|---|---|
| `design-system/tokens.json` | a fonte: cor com proveniência, escalas, tipo, pares de contraste |
| `web/styles/tokens.css` | **gerado** — variáveis dos dois temas e as classes do tipo |
| `web/styles/fonts.css` | as três `@font-face` da IBM Plex, mesmo-sítio |
| `web/styles/kit.css` | o único sítio onde os `--dx-*` do @dxjs/ui apontam para os tokens |
| `web/styles/console.css` | a shell e os componentes próprios, prefixo `dui-` |
| `web/theme.js` | tema e densidade antes do primeiro desenho, como ficheiro (a política não permite inline) |

## O que ainda não existe

Os componentes documentados ecrã a ecrã, como o 360 tem em `docs/design/design-system/components/`.
Esta pasta tem o sistema; as páginas dos componentes nascem com as ondas, à medida que cada um
deixa de ser desenho e passa a ter código e prova.
