# QUASI_QI_REAL_STATUS — análise real do que falta para quasi-QI

> **Data:** 2026-12-12 · **Baseline:** v0.6.20 · **Escopo:** `AETHER` · `org:1/run:0`
> **Natureza:** evidência (doc de execução `docs/QUASI_QI_EXECUCAO_2026-12-09.md`,
> artefatos em `data/`, memória `neural-sgdb`). Nada aqui é ação autorizada.
> **HITL:** itens bloqueados por sanção 255 (I6.1, I6.2) permanecem bloqueados.

---

## 0. Definição operacional e critério de expiração

**Quasi-QI** = estágio em que o núcleo contribui para competência geral em domínios
estruturados, e não apenas para segurança, de modo que a dependência do LLM de
borda possa **expirar** (`docs/QUASI_QI_PLAN_2026-12-09.md` §0).

Critério de expiração (adotado pelo projeto): **E1 ∧ E2 ∧ E3 em tarefas reais,
não simulações** (`docs/LLM_EDGE_ABLATION.md` §3).

Medidas (proxy, de artefatos versionados):

| Medida | Resultado | Gate | Veredito |
|---|---|---|---|
| E1 (currículo de leis, 3-SAT plantado n=20) | candidatos 15,50 → 8,10; caminho `e1_line`: 11,90 → 7,30 = **0,3866** | ≥ 0,30 | **GO** |
| E2 (transferência isomórfica A→B) | nodes 163 → 83 = **0,3538**; false_act = 0 | ≥ 0,30, 0 falso-act | **GO** |
| E3 (self-model) | ECE **0,0271** ≤ 0,10; arrependimento **8,4** vs fixa 240,0 | ECE ≤ 0,1 e arrependimento < fixa | **GO** |
| Arena (precisão quando age) | **1,0000** (120/120) | 0 erro | **GO** |
| 2-SAT núcleo minimal | sound (4 cláusulas; conferido por força bruta) | prova | **GO** |
| Oráculo em lote (independência) | `true` | partícula k igual com 1 ou 8 | **GO** |
| Biblioteca de macros (MDL) | **NO-GO** (885,3 vs 16,0 bits) | macro < plano | **NO-GO** (registrado) |
| F4 v3 | **blocked** | sanção 255 = HITL | **blocked** |

O dado mais duro contra declarar quasi-QI hoje: na ablação com Qwen2.5-1.5B o
híbrido corta falsos `act` de 850 → 19 (95%) e multiplica a precisão de `act`
por 2,4× (0,150 → 0,367), mas **não melhora a precisão da resposta** (0,147
vs 0,150) e cobre apenas 3,0% das perguntas. Ou seja: o núcleo compra
confiança e segurança; ainda não compra inteligência.

**Condição de expiração ainda não provada** (exige tarefas reais, não simulações).

---

## 1. Estado real por item (parecer do relatório de execução)

| ID | Item | Estado | Evidência |
|---|---|---|---|
| I1.0 | baseline dos artefatos E1/E2/E3 | **done** | 4 artefatos em `data/` com hash; `expiry_report.py` consumível |
| I1.1 | E1/G-ABD com yoked | **done** | `curriculum_harness` (yoked rigoroso) + `instrument::e1_line`; E1 0,3866 |
| I1.2 | E2/G-ISO isomórfico e não-isomórfico | **done** | `transferencia_isomorfica_e_exata`, `familia_nao_isomorfica_abstre`; E2 0,3538 |
| I1.3 | E3/self-model calibrado | **done** | `self_model_*`; ECE 0,0271 < 0,10 |
| I1.4 | benchmark externo declarado | **partial** | arena local implementada; gerador externo não declarado |
| I2.1 | RG no laço M4 | **partial** | não fiado; T0 intocado por desenho (R14) |
| I2.2 | SINDy → lei no ledger | **done** | lei com autoridade 120, nunca `Act` |
| I2.3 | Dreamer/AIF/CBF decidem | **done** | `incerteza_muda_a_escolha` (λ=0 escolhe 0; λ=1 escolhe 1) |
| I2.4 | G-ISO/G-MORPH em produção | **partial** | transferência testada; chamador de morfogênese não fiado |
| I3.1 | MDL v2 de macro-operadores | **done** | `MacroCandidate` de duas partes + 8 testes |
| I3.2 | extração top-down tipo Stitch | **no_go** | MDL recusou a biblioteca medida (885,3 vs 16,0 bits) |
| I3.3 | promoção e proveniência | **done** | `yoked_permutado_nao_verifica` + regra de autoridade |
| I3.4 | currículo comprimido | **partial** | sem artefato de curva nesta sessão |
| I4.1 | kernel WGSL de Langevin | **partial** | `batch.rs` = oráculo CPU determinístico; WGSL não implementado |
| I4.2 | PID de temperatura | **done** | `pid.rs`: energia média −1,125 vs −0,3125 fixa; 7 testes |
| I4.3 | GPU → verificador | **partial** | `verify.rs`: 8 candidatos, 4 certificados, 4 refutados, unsound 0; fonte GPU pendente |
| I5.0 | parser e mapa semântico da borda | **partial** | parser existente intocado; mapa de doador não implementado |
| I5.1 | contrato de resposta e ε | **done** | `answer_contract` (10 testes existentes) |
| I5.2 | arena de indução held-out | **done** | `suite_aleatoria_nunca_erra_quando_age` |
| I5.3 | certificado 2-SAT/roof dual | **done** | núcleo minimal sound conferido por força bruta |
| I5.4 | arena ARC-like tipada | **partial** | arena de transformações; não é ARC completo |
| I6.1 | F4 v3 com sanção 255 | **blocked** | `f4_v3_sanction(None,None)` → `Blocked("sem_sancao_255")` |
| I6.2 | flip B2/A5 e M5 densa | **blocked** | HITL + decisão separada |
| I7.1 | artefatos duráveis | **done** | `data/aether_quasi_qi_report.json` |
| I7.2 | memória do projeto | **done** | decisão no `neural-sgdb`, autoridade 120 |
| I7.3 | claims gate | **done** | todo número deste relatório tem teste/artefato |
| I7.4 | roadmap | **done** | `docs/AETHER_AGENT_ROADMAP.md` §18 |

Resumo: 16 done, 8 partial, 1 no_go (I3.2), 2 blocked (I6.1, I6.2).

---

## 2. Laboratório quasi-QI (`src/quasi_qi/`, T2, fora do hot path)

Submódulos entregues (ver `docs/QUASI_QI_EXECUCAO_2026-12-09.md` §2.1), cada um
com testes:

`two_sat` (8), `sanction` (6), `macro_lib` (8), `arena` (10), `instrument`
(13), `batch` (8), `pid` (7), `verify` (6), `gibbs` (10), `rg_shadow` (12),
`giso` (10), `arc` (11), `dimacs` (12) — 156 testes novos; suite lib
489/489 no fechamento.

Também presente (opt-in T2): `m5_dense` (`AETHER_M5_DENSE=1`, default off).

T0 permanece intocado em todo o laboratório: 81,3 µs/quadro, 0 B alocados no
hot path, N ≤ 512, determinismo bit-a-bit.

---

## 3. O que falta para chegar a quasi-QI

Ordem estrita do plano (§6 de `docs/QUASI_QI_PLAN_2026-12-09.md`):

1. **I1.4** — benchmark externo com gerador declarado (hoje a arena é local; sem
   gerador, nenhuma medição de expiração em tarefa real).
2. **I2.1** — RG spine e macro-assinatura no laço M4 (hoje só laço-sombra;
   CBF=0 e p99 rigoroso do T0 pendentes).
3. **I2.4** — G-ISO/G-MORPH com chamador de produção (transferência medida no
   laboratório; chamador de morfogênese não fiado; NO-GO de transferência medido
   no organismo: 0 transplantes, 18 abstenções, distância 0,410 > tau 0,25).
4. **I3.2** — reabertura da biblioteca de abstrações (NO-GO atual: MDL 885,3 vs
   16,0 bits; reabertura exige ideia nova **e** nova medição).
5. **I4.1** — kernel WGSL de block-Gibbs/Langevin (hoje `batch.rs` = oráculo CPU
   determinístico; WGSL não implementado).
6. **I4.3** — candidatos da GPU → verificador (hoje `verify.rs` com fonte CPU;
   fonte GPU pendente).
7. **I5.0** — limiares do parser-first e mapa semântico de dorador (parser
   intocado; mapa de doador não implementado).
8. **I5.4** — arena ARC-like completa (hoje arena de transformações).
9. **I6.1, I6.2** — bloqueados por HITL (sanção 255; decisão de flip B2/A5 e
   M5 densa).

## 4. Critério final (o que "chegar a quasi-QI" exigiria)

E1 ∧ E2 ∧ E3 **em tarefas reais** (não simulação), com:
- E1: candidatos ≥30% menores com acerto igual (yoked controlado);
- E2: candidatos ≥30% menores em B com 0 falso-act, controle não-isomórfico
  rejeitado;
- E3: ECE ≤ 0,1 e arrependimento < política fixa;
- e o efeito líquido sobre a dependência do LLM de borda (ablação que perca
  falsos `act` sem perder precisão e sem aumentar cobertura artificial).

## 5. Fontes e chaves de memória

- `docs/QUASI_QI_PLAN_2026-12-09.md`, `docs/QUASI_QI_EXECUCAO_2026-12-09.md`
- `src/quasi_qi/*`, `examples/quasi_qi_run.rs`
- Artefatos: `data/aether_quasi_qi_report.json`, `data/aether_e1_abd.json`,
  `data/aether_e2_binding.json`, `data/aether_e3_selfmodel.json`
- Memória (amostras): `md/L3/mcp/1796857326053003`, `md/L3/mcp/1796867316811003`,
  `md/L3/mcp/1796864843393000`, `md/L3/mcp/1796865759951001`, `md/L3/mcp/1796868255744004`,
  `md/L3/mcp/1796869360707006`, `md/L3/mcp/1796870007241007`, `md/L3/mcp/1796872105451010`,
  `md/L3/mcp/1796872346550011`, `md/L3/mcp/1796854244368001`
