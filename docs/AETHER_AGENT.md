# AETHER Agent — organismo agêntico

> `src/agent/` + `aether-agent`. A camada que costura os especialistas do motor
> em um agente com **inferência, MoE, coerência e autoaprendizado** — sem LLM,
> sem tokenização, sem backpropagation.

**Posicionamento:** isto **não** é um chatbot nem um concorrente de LLM. É um
**coprocessador cognitivo**: memória auditável, solver com certificado e
abstenção calibrada. A suíte própria (ACQ 100) mede metas internas, não
inteligência geral. O produto é híbrido — `LanguagePort` (parser/template por
default; small LM/concept/remote LLM opcionais) na borda, AETHER no meio para
memória/verificação/decisão. Fiação core×tomadas (prosa/MoE/coder/agêntica/
visão/speech): **`docs/CORE_TOMADAS.md`**. Escadas:
`docs/PROSA_FLUENTE.md`, `docs/ACOES_AGENTICAS.md`, `docs/CODER_AETHER.md`,
`docs/MOE_ETL_PACK.md`, `docs/VISAO_AETHER.md`, `docs/SPEECH_AETHER.md`,
`docs/TOMADAS_FUTURO.md`, `docs/LANGUAGE_PORT.md`, `docs/AETHER_AGENT_ROADMAP.md`.
Claims de produto / limitações: **`docs/EVIDENCE_TABLE.md`** (probe ≠ gate).

## Premissas → implementação

| Premissa | Onde vive | O que é medido |
|---|---|---|
| **Inferência** | `TransplantExpert` (FHRR), `LogicExpert` (SAT), `SolverExpert` (QUBO), `PhaseExpert` | acerto/ação com certificado; abstenção no desconhecido |
| **Agêntica** | `AetherAgent::run`: percebe → roteia → infere → coere → age → observa | orçamento de passos, parada por evidência |
| **MoE** | `MoERouter` (EXP3), top-k especialistas | pesos convergem para o especialista certo |
| **Coerência** | `CoherenceEngine`: claims, contradição, matriz 2D | contradição ⇒ `abstain`; autoridade dominante ⇒ `cite` |
| **Autoaprendizado** | EXP3 por feedback + FHRR `add_fact` + imprint de fase + política JSON | fato novo vira resposta; pesos persistem |
| **Transplante** | `data/facts.jsonl` → FHRR | recall dos fatos transplantados |

## Arquitetura

```text
                    ┌──────────── TaskFeatures (contínuo) ────────────┐
Task (Fact/SAT/QUBO/Recall/Memory)
   │                                                            │
   ▼                                                            ▼
┌──────────────┐   top-k por probe × peso EXP3   ┌──────────────────────┐
│   Router     │ ──────────────────────────────► │      Experts         │
│  (MoE gate)  │                                 │ transplant/phase/    │
└──────────────┘                                 │ logic/solver/memory  │
   ▲                                             └──────────┬───────────┘
   │                                                        │ claims +
   │                                                        │ Certificate
   │                                             ┌──────────▼───────────┐
   │                                             │   CoherenceEngine    │
   │                                             │ autoridade × suporte │
   │                                             └──────────┬───────────┘
   │                                                        │
   │              Feedback (correct? expected?)             ▼
   └────────── learn ◄────────────────────────────── Action (act/cite/
                                                       propose/abstain)
```

Cada especialista devolve `ExpertOutput { claims, confidence, certificate,
detail }`. A coerência não vê "texto gerado": vê **afirmações tipadas** com
autoridade e proveniência.

## Borda de linguagem e MCP (F1/F2)

O trio `run_trio_turn` (`bus.rs`) é o fio único de todo turno de chat. As duas
peças novas ficam **na borda**, com opt-in declarado e rollback de 1 env:

| Peça | Como liga | O que muda | Rollback |
|---|---|---|---|
| **T-LLM** (`llm.rs`) | `AETHER_LLM=1` + `AETHER_LLM_CMD` (sidecar, JSON em stdin, texto puro em stdout) | `trio_goal`/`trio_oov` tentam prosa ancorada nas claims: escriba → **LLM** → template, sempre com o juíz P2 na frente (`fonte=` + slots). Autoridade travada em quarentena. | remover `AETHER_LLM` |
| **T-MCP real** (`mcp_client.rs`, feature `mcp`) | `--features mcp` + `AETHER_MCP=1` + `AETHER_MCP_SERVERS="nome=cmd;…"` | `mcp.call` resolve `servidor.tool` e executa JSON-RPC 2.0 sobre stdio (`initialize`/`tools/list`/`tools/call`), timeout+kill, args derivados do `inputSchema`, auditoria `scope=`/`trace=`; `mcp.list` descobre tools. | não passar `--features mcp` ou remover `AETHER_MCP` |

Allowlist dupla: `policy.mcp_allow` ∪ `AETHER_MCP_ALLOW`. Servidor não
declarado ou tool fora da lista **não abrem transporte** — cai no proxy
tipado do P1. O `system`/histórico do chat alimentam só o T-LLM; o parser e a
autoridade continuam vendo apenas o texto do usuário.

## Especialistas

| Especialista | Base no motor | Tarefa | Aprendizado |
|---|---|---|---|
| `transplant` | `core::fhrr::FhrrStore` | `subject ⊗ relation → value` | novo fato verificado (`add_fact`) |
| `phase` | `ComplexPhaseMemory` | completar padrão de fase | `imprint` do padrão correto |
| `logic` | `LogicPipeline` | 3-SAT | — (determinístico) |
| `solver` | `ThermodynamicIsingSolver` | QUBO/Ising | — (determinístico) |
| `memory` | `neural-sgdb` | fatos textuais duráveis | — (fonte externa) |

### Transplante

`data/facts.jsonl` já contém `subject/relation/object`. O agente cria **fases
determinísticas** por símbolo (`symbol_phases`: FNV-1a 64 → xorshift → `[0,2π)`)
e grava `e ⊗ r ⊗ v` no FHRR com `traces` redundantes. Isso é um transplante
*lossy* e explícito: não é embedding semântico; é endereçamento por conteúdo.
`query_selective` devolve `None` quando a evidência do papel é fraca — é a
primeira linha de abstenção.

O corpus curado do próprio projeto vive em **`data/agent_facts.jsonl`**
(`AETHER|proibe|backpropagation`, `aether-agent|usa|EXP3`, …). Use
`aether-agent ask --facts data/agent_facts.jsonl --subject … --relation …`; o
gate `gate_memoriza_fatos_do_projeto` garante que doc e memória não divergem.

## MoE sem gradiente

Skill packs via ETL Python (doação → `facts.jsonl` → transplant → EXP3):
ver **`docs/MOE_ETL_PACK.md`**.

Para cada tarefa, o probe de cada especialista é uma competência declarada
(`0..1`). O gate amostra até `top_k` especialistas:

```
score_i = w_i · (probe_i + 0.05)
p_i     = score_i / Σ score
```

Depois do feedback verificado:

```
w_i ← w_i · exp(γ · r / (K · p_i))      (EXP3, γ = 0.15)
```

Não há camada densa treinada, não há `requires_grad`, não há atenção. O que
aprende é **o roteamento**; os especialistas continuam determinísticos. A
política é persistida em JSON (`--policy`) e recarregada no boot.

## Coerência (matriz 2D)

1. Claims são agrupadas por `(sujeito, relação)`.
2. Se os valores divergem:
   - autoridade dominante (`≥ segunda + 64`) vence, mas a ação vira `cite`;
   - empate de autoridade → **contradição** → `abstain`.
3. O certificado usa `gap = suporte` como **proxy** para tarefas de
   conhecimento (não é energia de Ising; está documentado no código).
4. `decide(authority, gap_min=0.5)`:
   - `act` — autoridade ≥ 128 e suporte ≥ 0.5;
   - `cite` — autoridade alta, suporte baixo ou evidência contestada;
   - `propose` — coerente sem fonte forte;
   - `abstain` — sem suporte/contradição.

Para SAT/QUBO o certificado é o **real** (`energy`, `gap`, `violations`); para
FHRR/fase o `gap` é confiança, não mínimo local.

## Autoaprendizado

O agente só aprende com `Feedback`:

```rust
Feedback { correct: Some(true), expected: Some(Claim { .. }) }
```

* `correct = Some(true)` → reward 1.0; `Some(false)` → 0.0;
* sem rótulo → reward máximo 0.5 (coerência não é verdade);
* `TransplantExpert` grava o fato esperado no FHRR;
* `PhaseExpert` imprime o padrão correto;
* o router atualiza os pesos e persiste a política;
* não há “auto-elogio”: a própria saída nunca é rótulo.

## CLI

```bash
# inferência relacional
aether-agent ask --subject Brasil --relation capital
aether-agent ask --subject Atlântida --relation capital --json   # abstém (exit 1)

# registry + autoescolha de ferramenta (P1)
aether-agent tools
aether-agent plan --facts data/agent_facts.jsonl --subject AETHER --relation proibe
aether-agent goal --facts data/agent_facts.jsonl \
  --subject AETHER --relation proibe --json

# workflow multi-passo (P2)
aether-agent pipeline target/workflow.json --facts data/agent_facts.jsonl --json

# lógica / otimização
aether-agent sat target/instancia.dimacs
aether-agent solve target/qubo.json

# memória durável (SGDB)
aether-agent memory "gate F4" --sgdb mock

# aprendizado com feedback
aether-agent teach --subject Itália --relation capital --value Roma

# demonstração completa (inferência + SAT + QUBO + 5 fatos aprendidos)
aether-agent demo
```

Saída textual de `ask`:

```
ação: act | suporte 1.000 | consenso 1.00 | autoridade 200
resposta: Brasília (fonte transplant, confiança 1.000)
motivo: autoridade e suporte suficientes | passos 1 | especialistas transplant
certificado: E=0.0000 ΔE=1.0000 viol=0 consenso=1.00
```

## API HTTP

```bash
curl -s localhost:8787/v1/aether/agent -d '{"subject":"Brasil","relation":"capital"}'
curl -s localhost:8787/v1/aether/agent -d '{"n":3,"clauses":[[1,2,0],[-1,3,0]]}'
curl -s localhost:8787/v1/aether/agent -d '{"n":4,"j":[0,...],"h":[1,1,1,1]}'
```

### Workflow multi-passo (P2)

`Goal::pipeline(vec![...])` executa subgoals em sequência com blackboard de
claims (`ToolContext.claims`) e rollback de workflow se um passo falhar:

```rust
let workflow = Goal::pipeline(vec![fetch_goal, transform_goal, verify_goal]);
let outcome = agent.solve(&workflow);
// outcome.steps: fetch → transform → verify
// falha no passo 2: claims/effects desfeitos, action=Abstain
```

Gates: `tests/agent_plan_gate.rs` (encadeia/verifica, falha desfaz, OOD abstém).

Exemplo de `target/workflow.json`:

```json
{"steps":[
  {"kind":"fact","subject":"AETHER","relation":"proibe"},
  {"kind":"sat","n":3,"clauses":[[1,2,0],[-1,3,0]]}
]}
```

`aether-agent plan` mostra o ranking de tools **sem executar** (score, custo,
risco, motivo), para auditar a autoescolha.

Resposta: `action`, `answer`, `support`, `consensus`, `authority`,
`contradictions`, `steps`, `experts`, `rationale`, `certificate`.

## Medições (demo)

| Gate | Resultado |
|---|---|
| recall de fatos transplantados | 5/5 |
| abstenção no desconhecido | sim |
| SAT com certificado | `act`, `violations=0` |
| QUBO | `act`, `+++…` |
| fatos novos aprendidos | 5/5 |
| pesos MoE após feedback | transplant sobe acima dos demais |
| CLI em processo real | `tests/agent_cli.rs` |
| biblioteca | `tests/agent_gate.rs` (6 gates) |
| workflow P2/P3 | `tests/agent_plan_gate.rs` (15 gates: pipeline, undo LIFO, stage, HITL, irreversível pré-call) |
| undo durável | `tests/agent_undo_sgdb_gate.rs` (6) + 11 unit tests em `src/agent/undo_sgdb.rs` |
| autoridade por evidência | `tests/agent_certificate_authority.rs` (3: 96/128/200) |
| stress transacional | `tests/agent_undo_stress.rs` (240 escritas/rewinds aleatórios vs modelo) |
| calibração P4 | `tests/agent_self_model_gate.rs` (4: ECE, Brier, temperatura, persistência) |
| HTTP | `tests/api_agent.rs` (14: pipeline, caps, HITL, undo) |

```bash
cargo test --lib agent::
cargo test --test agent_gate
cargo test --test agent_plan_gate
cargo test --test agent_undo_sgdb_gate
cargo test --test agent_self_model_gate
cargo test --test agent_cli
cargo test --features api --test api_agent
```

## O que **não** está pronto (honesto)

| Lacuna | Próximo passo |
|---|---|
| Entender linguagem natural | adaptador de borda (texto → `Task`), fora do núcleo; o motor não tokeniza — ver Trilha C |
| Transdutor semântico real (E3) | hoje a borda é hash; “gato/gata”/paráfrase → abstenção — Trilha B0 |
| Escala de memória | 10k (B1) e 100k (B2 local) medidos; o monolito de 100k excede a capacidade E1B e 1M segue exigindo SGDB — Trilha B |
| Benchmark externo (MMLU/GSM8K) | N/A enquanto não houver gerador; só Tier 3 |
| Ferramentas externas | `Tool` trait com efeitos (HTTP, arquivo, SGDB) e sandbox |
| Planejamento multi-passo | busca em árvore sobre `Task` + custo do certificado — ver `docs/AETHER_AGENT_ROADMAP.md` |
| Mundo/modelo preditivo | usar `reservoir`/`koopman_sindy` como especialista |
| MoE com milhares de especialistas | LSH no gate; hoje 5 especialistas |
| Segurança de aprendizado | quarentena de fatos novos, autoridade mínima, revisão HITL |
| Escala do transplante | HvBank binário + JL em vez de fases sintéticas |

O agente é **completo no ciclo** (percebe–infere–coere–age–aprende) e
**incompleto em ambição**: não é uma AGI, é um organismo determinístico com
memória, roteamento e abstenção. O que ele promete, ele mede.

Documentos irmãos: `docs/AETHER_AGENT_ROADMAP.md` (plano), `docs/ADR_AGENT.md`
(decisões), `docs/LESSONS_AETHER_AGENT.md` (lições/receitas) e
`docs/ABSTRACAO_CERTIFICADA.md` (escalada vertical do G-ABD; desenho com gates).
