# GI-03 • W-26 — Pré-registro do protocolo de ablação 1 vs N (SEM CORRER)

> **Data:** 2026-12-19 16:00 UTC-3 (`Get-Date`) · **Autor:** SubQ-Savant-1.4 (opencode)
> **HEAD:** `b0b7f07` · **W-ID:** W-26 · **Depende de:** W-17 (`md/L3/mcp/1797706783188197`)
> **Escopo:** só este documento + put 120. **Sem cargo**, sem ligar órgão, sem tocar `T0`.
> **Dono da corrida (quando autorizada):** `opencode` (fila serial).
> **Regra:** pré-registro é escrito ANTES da corrida; depois dela nada muda
> (sem mover τ, sem “melhor-de-3”, sem descartar seed).

## 1. Pergunta

Quais órgãos ligados ao caminho `POST /v1/aether/agent` **causam** a decisão
(`Act`/`Cite`/`Propose`/`Abstain`) e com que estabilidade?
Mapa de fiação (W-17) só diz “executa”; esta ablação mede **mediação**: se
perturbar/desligar o órgão muda a decisão de forma reprodutível.

Órgãos no `/agent` (evidência W-17, `docs/GI03_REAUDIT_SAVANT_2026-12-19.md`):

| Órgão | Papel observado no laço |
|---|---|
| `SelfField` | veta `Act`→`Cite` (`src/agent/mod.rs:958`) e decide sonda (`api/mod.rs:2373–2384`) |
| `SHopMemory` | recall da chave de trabalho (`mod.rs:899`), no `Outcome` (`:994`) — hoje telemetria |
| `PLH` | especialista de fato via MoE (`experts.rs:69`) com codebook default aleatório no HTTP (`api/mod.rs:511–520`) |
| `G-ABD` | abdução de abstenção (`mod.rs:1041`), orçamento por turno (`:896`), teto 120 |

## 2. Desenho (uma tarefa por IDE, 5 seeds)

- **Entrada:** bateria determinística de tarefas do `/agent` (mesmas tarefas do
  roteiro Q3 onde existirem; senão `subject/relation` fixos do corpus
  `data/agent_facts.jsonl` + OOV declarado).
- **Braços por órgão O** (2 braços mínimos):
  - `ON` = comportamento default do HEAD;
  - `OFF` = órgão abortado por hook de pré-registro (não por editar limiar):
    SelfField = `should_abstain` sempre `false` + `should_probe` sempre `true`;
    SHopMemory = `working_hit` forçado `None`; PLH = codebook vazio/`dim=0`;
    G-ABD = `probe_budget=0`.
  Se um hook não existir no HEAD, o dono da corrida cria **só o hook**
  (env de teste, default off) e isso faz parte da corrida, não deste doc.
- **N iterações por tarefa:** `N=5` execuções idênticas por tarefa/branch
  (determinismo → N deve colapsar em 1 resultado; divergência = não-determinismo
  do órgão, registrado).
- **Maioria:** decisão por voto majoritário das N (empate = `UNKNOWN`).
- **Perturbação de fase (mediação):** para cada tarefa, perturbar a entrada
  contínua do órgão com ruído de fase pré-fixado (mesma semente por tarefa,
  amplitude declarada) e repetir N. Mede se a saída **depende** da fase do órgão.

## 3. Métricas (por órgão)

1. `delta_action_rate` = fração de tarefas com ação diferente `OFF` vs `ON`.
2. `mediation_rate` = fração de tarefas com ação diferente sob perturbação de fase.
3. `majority_stability` = fração de tarefas onde N/ N votos concordam.
4. `false_act` em cada braço (nunca pode subir).
5. `certificate_violations` por braço (nunca pode subir).
6. Latência `work_us`/`period_us` por braço (já no T2; não é o `T0`).

## 4. Critério pré-registrado (antes da corrida)

Por órgão O, com 5 seeds e IC 95%:

- **CARGA (mediador)**: `delta_action_rate ≥ 0,20` **ou** `mediation_rate ≥ 0,20`,
  com `false_act` e `violations` não piores que o `ON`, e `majority_stability ≥ 0,80`.
- **INERTE**: `delta_action_rate ≤ 0,05` **e** `mediation_rate ≤ 0,05` nas 5 seeds.
- **PREJUDICIAL**: `false_act` ou `violations` sobem em `OFF` (órgão está ancorando
  segurança) ou latência p99 piora > 2× sem ganho de ação.
- Fora dessas faixas = **UNKNOWN** (não promover).
- **Sem melhor-de-3**: todas as seeds entram; o veredito usa a mediana e o IC.

## 5. Quarentena (critério de mediação)

O limiar `0,20` do §4 é **provisório** (sem medição prévia de mediação no HEAD);
fica em **quarentena** até a primeira corrida. A corrida reporta o valor cru de
`mediation_rate`; ajustar o limiar depois de ver o número é proibido neste
pré-registro (se preciso, novo W-* com novo pré-registro).

## 6. Anti-Goodhart

- Duas metades: calibrar o hook em metade A, medir em B; B é lida uma vez.
- Família de teste não entra na biblioteca de fatos.
- `UNKNOWN ≠ GO`; ablação não promove `τ` N5, `T=0.19`, pisos, H-a.
- Sem ligar órgão no `T0`; sem alterar o `D` do núcleo.
- Artefato JSON auditável obrigatório; sem artefato = UNKNOWN.

## 7. Entrega esperada da corrida (quando autorizada)

- `target/gi03_ablacao_2026-12-19.json`: por órgão × braço × seed, as 6 métricas.
- Relatório curto com classificação CARGA/INERTE/PREJUDICIAL/UNKNOWN por órgão.
- Se `opencode` não puder rodar na janela, W-27 fica na fila; o doc não expira.

## 8. Não faz

- Não religa órgão algum; não altera gate, piso, manifesto, `T0` ou `τ`.
- Não roda cargo neste item (W-26 é pré-registro).
- Não duplica W-13/W-16/W-25/W-31.

## 9. ACK

- Put deste documento no nsgdb: authority 120, entities `aether/forum` + `aether/fact`
  (key no retorno do put; ACK-before-cite).
- Próximo W-* após ACK: `W-30` (N6 Red Team anti-vazamento) ou `W-22`, conforme fila.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
