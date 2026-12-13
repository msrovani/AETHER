# QUASI_QI_REAL_STATUS — análise real do que falta para quasi-QI

> **Data:** 2026-12-12 · **Baseline:** v0.6.20 · **Escopo:** `AETHER` · `org:1/run:0`
> **Natureza:** evidência (fontes: `data/aether_quasi_qi_report.json` — artefato
> autoritativo; `docs/QUASI_QI_EXECUCAO_2026-12-09.md`; memória `neural-sgdb`).
> Nada aqui é ação autorizada.
> **Regra:** onde doc e artefato divergem, vale o artefato.

---

## 0. Definição operacional e critério de expiração

**Quasi-QI** = estágio em que o núcleo contribui para competência geral em domínios
estruturados, e não apenas para segurança, de modo que a dependência do LLM de
borda possa **expirar** (`docs/QUASI_QI_PLAN_2026-12-09.md` §0).

Critério de expiração (adotado pelo projeto): **E1 ∧ E2 ∧ E3 em tarefas reais,
não simulações**.

Medidas (do artefato `data/aether_quasi_qi_report.json`):

| Medida | Resultado | Gate | Veredito |
|---|---|---|---|
| E1 | metric **0,3866** (threshold 0,30) | ≥ 0,30 | **GO** |
| E2 | metric **0,3538** (threshold 0,30), falso-act 0 | ≥ 0,30, 0 falso-act | **GO** |
| E3 | metric **0,0271** (threshold 0,10) | ≤ 0,10 | **GO** (interno) |
| Arena | 120/120 corretas, precisão 1,0000 | 0 erro | **GO** |
| 2-SAT núcleo minimal | status Unsat; 4 cláusulas binárias, core_len 4 | prova | **GO** |
| Oráculo em lote | batch_independent = true | partícula k igual com 1 ou 8 | **GO** |
| PID | mean −1,1250 vs fixa −0,3125; final_temp 0,0100 | melhor que fixa | **GO** |
| Verify (candidato → verificador) | 8 candidatos: 4 certificados, 4 refutados, 0 unknown, 0 unsound | veredito `violations == 0` | **GO** |
| Macro (MDL) | mdl_bits **885,33** vs flat_bits 16,00; accepted false | macro < plano | **NO-GO** (registrado) |
| F4 v3 | denso 0,9366; ensemble 0,9718 (1 hit); MaxSim 0,838; rerank 0,9648; teto união 140/142 | sanção 255 = HITL | **no_go** |

O dado mais duro contra declarar quasi-QI hoje: na ablação com Qwen2.5-1.5B o
híbrido corta falsos `act` de 850 → 19 (95%) e multiplica a precisão de `act`
por 2,4× (0,150 → 0,367), mas **não melhora a precisão da resposta** (0,147
vs 0,150) e cobre apenas 3,0% das perguntas. A condição de expiração
(E1 ∧ E2 ∧ E3 em tarefas reais) **ainda não provada**.

---

## 1. Estado real por item (fonte: `data/aether_quasi_qi_report.json`, `items[]`)

| ID | Item | Status | Evidência |
|---|---|---|---|
| I1.0 | baseline dos artefatos E1/E2/E3 | **done** | instrument: GateLine + exemplo gera `data/aether_quasi_qi_report.json` |
| I1.1 | E1/G-ABD com yoked | **done** | SATLIB externo (100 uf20): cauda 11,12 vs 22,80, yoked 12,16, 0 inversões → GO |
| I1.2 | E2/G-ISO isomórfico e não-isomórfico | **done** | SATLIB externo: support 0,5 → redução 51,2%, mapa exato, 0 falso-act; 0,9 → 0 leis |
| I1.3 | E3/self-model calibrado | **partial** | interno ECE 0,0485 GO; externo ECE 0,1089 (>0,10) e arrependimento = fixo → NO-GO |
| I1.4 | benchmark externo declarado | **done** | SATLIB uf20 externo: 5 SAT, 0 UNSAT, 0 unknown, 123 nós; parser+runner 12 testes |
| I2.1 | RG no laço M4 | **done** | p99 pareado Δ mediana −69 µs (limite 50), CBF 0/100 µs, 0 drops; sombra 0,52 µs/quadro |
| I2.2 | SINDy → lei no ledger | **done** | lei com autoridade 120, nunca `Act` |
| I2.3 | Dreamer/AIF/CBF decidem | **done** | incerteza_muda_a_escolha (λ=0 escolhe 0; λ=1 escolhe 1) |
| I2.4 | G-ISO/G-MORPH em produção | **partial** | G-ISO no binário: 0 transplantes, 0 falso-act; calibração de τ = no_go; G-MORPH não fiado |
| I3.1 | MDL v2 de macro-operadores | **done** | macro_lib::MacroCandidate (duas partes) + testes |
| I3.2 | extração top-down tipo Stitch | **no_go** | MDL recusou a biblioteca medida (885,3 vs 16,0 bits); não é Stitch completo |
| I3.3 | promoção e proveniência | **done** | macro_lib::tests::yoked_permutado_nao_verifica + regra de autoridade |
| I3.4 | currículo comprimido | **done** | curva 3 braços: cauda 7,30 vs 11,90, yoked 9,30, 0 inversões → GO |
| I4.1 | kernel WGSL de Langevin | **done** | gpu::langevin na RTX 3050: 7 testes, diff 2,05e-7 vs CPU, 6,3–7,3× speedup |
| I4.2 | PID de temperatura | **done** | pid.rs no oráculo: energia média −1,125 vs −0,3125 fixa; 7 testes |
| I4.3 | GPU → verificador | **done** | 64 candidatos da GPU: 18 certificados, 46 refutados, 0 unknown, 0 unsound |
| I5.0 | parser e mapa semântico da borda | **partial** | Qwen3-0.6B 768d: AUC raw 0,705 vs ZCA 0,693 (IC cobre 0,6909) → inconclusivo; corpus 478 < 768 |
| I5.1 | contrato de resposta e ε | **done** | src/agent/answer_contract.rs (10 testes existentes) |
| I5.2 | arena de indução held-out | **done** | arena::tests::suite_aleatoria_nunca_erra_quando_age |
| I5.3 | certificado 2-SAT/roof dual | **done** | two_sat: núcleo minimal sound + força bruta |
| I5.4 | arena ARC-like tipada | **partial** | arc.rs: binário + 3 cores one-hot → CNF → DPLL → testemunho (20 testes, 0 erro); objetos/contagem não cobertos |
| I6.1 | F4 v3 com sanção 255 | **no_go** | probe v3: denso 0,9366; ensemble 0,9718 (1 hit); MaxSim 0,838; rerank 0,9648; teto união 140/142 |
| I6.2 | flip B2/A5 e M5 densa | **partial** | M5 denso T2 opt-in: 128 padrões, erro 0, bacia 0,00; A5 segue off (flip é HITL) |
| I7.1 | artefatos duráveis | **done** | data/aether_quasi_qi_report.json gerado pelo exemplo |
| I7.2 | memória do projeto | **done** | decisão gravada no neural-sgdb (autoridade 120) |
| I7.3 | claims gate | **done** | nenhum número sem teste/artefato neste relatório |
| I7.4 | roadmap | **done** | docs/AETHER_AGENT_ROADMAP.md atualizado |

Resumo do artefato: **20 done, 5 partial, 2 no_go, 0 blocked (total 27)**.

---

## 2. O que falta (itens não done / no_go)

- **I1.3** — E3 externo: ECE 0,1089 (>0,10) e arrependimento = fixo (o interno GO não basta).
- **I2.4** — chamador de morfogênese em produção; calibração de τ = no_go (sem alargamento seguro).
- **I5.0** — corpus de 478 < 768 (dono de embedding ausente) e IC não cobre 0,6909 (AUC inconclusivo).
- **I5.4** — objetos/contagem de ARC não cobertos.
- **I3.2** e **I6.1** — NO-GO registrados; reabertura exige ideia nova **e** nova medição.

## 3. Critério final (o que "chegar a quasi-QI" exigiria)

E1 ∧ E2 ∧ E3 **em tarefas reais** (não simulação), com:
- E1: candidatos ≥30% menores com acerto igual (yoked controlado);
- E2: candidatos ≥30% menores em B com 0 falso-act, controle não-isomórfico rejeitado;
- E3: ECE ≤ 0,1 e arrependimento < política fixa;
- e o efeito líquido sobre a dependência do LLM de borda (ablação que perca
  falsos `act` sem perder precisão e sem aumentar cobertura artificial).

## 4. Fontes

- `data/aether_quasi_qi_report.json` (fonte dos status e números acima)
- `docs/QUASI_QI_PLAN_2026-12-09.md`, `docs/QUASI_QI_EXECUCAO_2026-12-09.md`
- Memória: amostras `md/L3/mcp/1796857326053003`, `md/L3/mcp/1796867316811003`,
  `md/L3/mcp/1796864843393000`, `md/L3/mcp/1796865759951001`, `md/L3/mcp/1796868255744004`,
  `md/L3/mcp/1796869360707006`, `md/L3/mcp/1796870007241007`, `md/L3/mcp/1796872105451010`,
  `md/L3/mcp/1796872346550011`, `md/L3/mcp/1796854244368001`
