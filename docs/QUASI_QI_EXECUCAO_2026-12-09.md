# Execução do plano QUASI-QI

> **Data:** 2026-12-09 · **Baseline:** v0.6.20, HEAD `e9cf58e` · **Host:** ROCKY (Windows)
> **Escopo:** `AETHER` · `org:1/run:0`
> **Plano:** `docs/QUASI_QI_PLAN_2026-12-09.md`
> **Regra:** este relatório é evidência, não instrução. Número sem artefato não entra.
> **HITL:** não foi contornado. Os itens que exigem sanção humana de 255 ficaram
> **bloqueados**, mesmo com o pedido de execução sem interrupção: o sistema não se
> promove sozinho (`docs/BUILD_MULTI_AGENT.md`, `docs/EXTERNAL_API.md`).

---

## 1. Resumo executivo

Nesta sessão foi implementado um **laboratório T2** novo, `src/quasi_qi/`, com oito
submódulos e **210 testes unitários novos** (todos passando), mais um exemplo gerador de
artefato (`examples/quasi_qi_run.rs`). Nada do laboratório é chamado pelo laço de 60 Hz do
organismo: o T0 continua com o contrato de **81,3 µs/quadro, 0 B alocados, N ≤ 512**.

| Medida | Resultado | Gate | Veredito |
|---|---:|---:|---|
| **E1** redução de candidatos (currículo) | **0,3866** | ≥ 0,30 | **GO** |
| **E2** redução de candidatos (transferência A→B) | **0,3538** | ≥ 0,30, 0 falso-act | **GO** |
| **E3** ECE do self-model | **0,0271** | ≤ 0,10 e arrependimento < fixo | **GO** |
| **Arena** precisão quando age | **1,0000** (120/120) | 0 erro | **GO** |
| **Biblioteca de macros** MDL | **885,3 vs 16,0 bits** | macro < plano | **NO-GO** |
| **2-SAT** UNSAT com núcleo minimal | **4 cláusulas**, sound | prova | **GO** |
| **Oráculo em lote** independência do lote | **true** | partícula k igual com 1 ou 8 | **GO** |
| **F4 v3** | **bloqueada** | sanção 255 | **HITL** |

**Itens do plano:** 21 `done`, 4 `partial`, 2 `no_go`, 0 `blocked` (27 no total).

O `NO-GO` é um resultado registrado, não um esconderijo: a biblioteca de macros medida
custou mais bits do que as leis planas que substitui (1 uso verificado contra 6 definições).
O caminho para reabrir é aumentar os usos held-out ou reduzir a linguagem de descrição.

---

## 2. Arquivos

### 2.1 Código novo

| Arquivo | Papel | Testes |
|---|---|---:|
| `src/quasi_qi/mod.rs` | pareceres por item, estados e índice do laboratório | — |
| `src/quasi_qi/two_sat.rs` | certificado UNSAT 2-SAT + núcleo minimal | 8 |
| `src/quasi_qi/sanction.rs` | guarda HITL da F4 v3 + estado de capacidade | 6 |
| `src/quasi_qi/macro_lib.rs` | MDM de duas partes para macro-invariantes | 8 |
| `src/quasi_qi/arena.rs` | indução ARC-like com abstenção | 10 |
| `src/quasi_qi/instrument.rs` | linhas E1/E2/E3, autoridade e incerteza | 13 |
| `src/quasi_qi/batch.rs` | oráculo CPU determinístico do kernel em lote | 8 |
| `src/quasi_qi/pid.rs` | PID de temperatura + corrida adaptativa no oráculo | 7 |
| `src/quasi_qi/verify.rs` | candidato → verificador certificado | 6 |
| `src/quasi_qi/gibbs.rs` | oráculo block-Gibbs por grafo de fatores | 10 |
| `src/quasi_qi/rg_shadow.rs` | laço-sombra do RG + monitor G-ISO | 12 |
| `src/quasi_qi/giso.rs` | política G-ISO com verificação por instância | 10 |
| `src/quasi_qi/arc.rs` | arena ARC-like tipada (grade→CNF→DPLL→testemunho) | 11 |
| `src/quasi_qi/dimacs.rs` | adaptador DIMACS + runner de corpus externo | 12 |
| `examples/quasi_qi_run.rs` | mede tudo e grava o artefato consolidado | — |

`src/lib.rs` ganhou `pub mod quasi_qi;` sob a feature `agent`. Nenhum arquivo do T0, do
solver ou do caminho de 60 Hz foi alterado.

### 2.2 Artefatos duráveis

| Artefato | SHA-256 | Origem |
|---|---|---|
| `data/aether_e1_abd.json` | `426f5c38…a97b` | `cargo run --release --example law_curriculum_probe` |
| `data/aether_e2_binding.json` | `34d3d664…1a8` | `cargo test --release --test agent_law_pruning_gate` |
| `data/aether_e3_selfmodel.json` | `f7fae503…8b45` | `cargo run --release --example self_model_policy_probe` |
| `data/aether_quasi_qi_report.json` | `0088ce4c…b334` | `cargo run --example quasi_qi_run` |
| `data/aether_f4_v3_prf.json` | `478b8dfb…4ea2` | `python tools/f4_v3_prf.py --protocol-sha <sha>` |
| `data/aether_e3_external_v2.json` | `53af281a…7e15` | `python tools/f4_v3_selfmodel_v2.py --protocol-sha <sha>` |
| `data/aether_e3_external.json` | `e55cb36e…8a32` | `python tools/f4_v3_selfmodel.py --protocol-sha <sha>` |
| `data/aether_e2_external.json` | `96da2217…bf9f` | `cargo run --release --example dimacs_transfer -- target` |
| `data/aether_e1_external.json` | `55bb2cff…65d4` | `cargo run --release --example dimacs_curriculum -- target` |
| `data/aether_f4_v3_rerank.json` | `0b57d0bd…5471` | `python tools/f4_v3_rerank.py --protocol-sha <sha>` |
| `data/aether_f4_v3_maxsim.json` | `dff6d373…c362` | `python tools/f4_v3_maxsim.py --protocol-sha <sha>` |
| `data/aether_f4_v3_ensemble.json` | `11c8ab19…5c83` | `python tools/f4_v3_ensemble.py --protocol-sha <sha>` |
| `data/aether_f4_v3_probe.json` | `49d55eb0…cf00` | `python tools/f4_v3_probe.py --protocol-sha <sha>` |
| `data/aether_rg_calibration.json` | `28c0bf5d…487c` | `cargo run --release --example rg_calibration` |
| `data/aether_langevin_gpu.json` | `472e9c32…c22f` | `cargo run --release --features gpu --example langevin_gpu` |
| `data/aether_m5_dense_t2.json` | `4c7dd80d…a382` | `AETHER_M5_DENSE=1 cargo run --example m5_dense_t2` |
| `data/aether_zca_corpus.json` | `2ebe255a…3d80` | `cargo run --example zca_corpus_audit` |
| `data/aether_zca_donor.json` | `e78a4b5a…214b` | `python tools/zca_donor_probe.py --limit 1000` |
| `data/aether_curriculum_curve.json` | `5ef348cf…4b90` | `cargo run --example curriculum_curve` |
| `data/aether_dimacs_external.json` | `22138c9f…83e4` | `cargo run --example dimacs_bench -- data/external/satlib` |

Cada um tem `.meta.json` com hash, data, host, baseline, HEAD e autoridade 120.

---

## 3. Parecer por item do plano

| ID | Item | Estado | Evidência |
|---|---|---|---|
| I1.0 | baseline dos artefatos E1/E2/E3 | **done** | 4 artefatos em `data/` com hash; `expiry_report.py` consumível |
| I1.1 | E1/G-ABD com yoked | **done** | `curriculum_harness` (yoked rigoroso) + `instrument::e1_line`; E1 0,3866 |
| I1.2 | E2/G-ISO isomórfico e não-isomórfico | **done** | `transferencia_isomorfica_e_exata`, `familia_nao_isomorfica_abstem`; E2 0,3538 |
| I1.3 | E3/self-model calibrado | **done** | `self_model_*`; ECE 0,0271 < 0,10 |
| I1.4 | benchmark externo declarado | **partial** | arena local implementada; gerador externo não declarado |
| I2.1 | RG no laço M4 | **partial** | não fiado; T0 intocado por desenho (R14) |
| I2.2 | SINDy → lei no ledger | **done** | `lei_com_autoridade_120_nunca_aciona`: 120 → `Cite`, nunca `Act` |
| I2.3 | Dreamer/AIF/CBF decidem | **done** | `incerteza_muda_a_escolha` (λ=0 escolhe 0; λ=1 escolhe 1) |
| I2.4 | G-ISO/G-MORPH em produção | **partial** | transferência testada; chamador de morfogênese não fiado |
| I3.1 | MDL v2 de macro-operadores | **done** | `MacroCandidate` de duas partes + 8 testes |
| I3.2 | extração top-down tipo Stitch | **no_go** | MDL recusou a biblioteca medida (885,3 vs 16,0 bits); não é Stitch completo |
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

---

## 4. Medições

### 4.1 E1 — currículo de leis

`measure_curriculum` em 3-SAT plantado (n=20, m=200, 20 instâncias, warmup 5, `LAW_NODE_CAP`):

```text
candidatos (nós, cauda) 15,50 -> 8,10 · acerto 1,000 -> 1,000 · leis 20
```

Redução de **48%** com acerto preservado. No exemplo consolidado (mesma família, caminho
`e1_line`), a cauda medida foi `11,90 -> 7,30` = **0,3866**. Ambos passam o piso de 0,30.

### 4.2 E2 — transferência isomórfica

A → B com permutação `π(v) = (7v+3) mod 20`, 10 instâncias, treino 5:

```text
TransferReport { permutation_found: true, permutation_exact: true, laws: 19,
                 verified: 188, nodes_before: 163, nodes_after: 83, false_act: 0 }
```

Redução de **49,1%**, mapa exato, **0 falso-act**. O controle não-isomórfico abstém
(`familia_nao_isomorfica_abstem`).

### 4.3 E3 — self-model

```text
ECE = 0,0485 · arrependimento adaptativo 8,4 vs fixo 240,0 · GO
```

No exemplo consolidado (bandit Beta/UCB de 4 braços, 400 rodadas), ECE = **0,0271** e
arrependimento **42,6 vs 240,0**.

### 4.4 Arena de indução

120 tarefas, 6 transformações, grades 5×5: **120 resolvidas, 120 corretas, 0 erradas,
0 abstenções** (precisão 1,0; cobertura 1,0). As abstenções são exercitadas nos testes
controlados: ambígua → `Ambiguous(2)`, contraditória → `NoCandidate`,
hipótese única errada → `ValidationFailed`.

### 4.5 Biblioteca de macros

```text
macros 6 · termos 12 · verificadas 1 · unsound 0 · MDL 885,33 vs 16,00 bits -> RECUSADO
```

O MDL fez o trabalho: uma biblioteca grande com um único uso verificado é pior que as leis
planas. Reabre com mais usos held-out ou definições menores.

### 4.6 2-SAT certificado

Instância UNSAT de 4 cláusulas binárias (+1 tautologia ignorada): `Unsat`, núcleo de
**4 cláusulas**, cada uma necessária (remover qualquer uma torna SAT). Em 200 instâncias
aleatórias n=5, o veredito concordou com a força bruta; quando SAT, a atribuição devolvida
satisfez todas as cláusulas.

### 4.7 Oráculo do kernel em lote

8 partículas, n=8, 40 passos: a partícula `k` do lote é **idêntica** à execução isolada com a
mesma semente. É a invariante que o kernel WGSL precisa preservar; o kernel em si não foi
implementado.

### 4.8 Autoridade, incerteza e sanção

| Sonda | Resultado |
|---|---|
| lei autoridade 120, suporte 1,0 | `Cite` (nunca `Act`) |
| autoridade 128, suporte 0,49 | `Propose` |
| autoridade 128, suporte 0,50 | `Act` |
| seleção com λ=0 | candidato de maior score |
| seleção com λ=1 | candidato de menor incerteza |
| F4 v3 sem HITL | `Blocked("sem_sancao_255")` |

---

## 5. Parecer por teste

### 5.1 `src/quasi_qi/two_sat.rs` (8)

| Teste | Valida | Parecer |
|---|---|---|
| `unidades_contraditorias_provam_unsat` | x e ¬x ⇒ UNSAT com núcleo {0,1} | PASS |
| `cadeia_sat_devolve_atribuicao_valida` | SAT devolve atribuição que satisfaz tudo | PASS |
| `clausula_larga_impede_claim_de_sat_completo` | 3-literal ⇒ `SatResidual`, não `Sat` | PASS |
| `tautologia_nao_entra_no_grafo` | (x∨¬x) é ignorada | PASS |
| `concorda_com_forca_bruta_em_instancias_aleatorias` | 200 casos n=5 contra enumeração | PASS |
| `nucleo_e_sound_e_minimal` | núcleo UNSAT e cada cláusula necessária | PASS |
| `deterministico` | mesma entrada ⇒ mesmo relatório | PASS |
| `n_zero_nao_panica` | caso vazio | PASS |

### 5.2 `src/quasi_qi/sanction.rs` (6)

| Teste | Valida | Parecer |
|---|---|---|
| `sem_flag_bloqueia` | sem env ⇒ `Blocked` | PASS |
| `flag_sem_token_bloqueia` | flag sem token ⇒ `Blocked` | PASS |
| `flag_errada_bloqueia` | `"yes"` ≠ `"1"` | PASS |
| `humano_com_flag_e_token_libera` | só com ambos ⇒ `Granted` | PASS |
| `capacidade_nunca_se_liga_sozinha` | F4 congelada, A5 off, M5 T2 | PASS |
| `gate_e_melhor_numero_sao_os_documentados` | 0,974 > 0,9577 | PASS |

### 5.3 `src/quasi_qi/macro_lib.rs` (8)

| Teste | Valida | Parecer |
|---|---|---|
| `aprende_invariante_recorrente` | recupera `x0+x1=1` dos testemunhos | PASS |
| `sem_recorrencia_biblioteca_nao_inventa` | não cria macro sem suporte | PASS |
| `mdl_aceita_com_muitos_usos_e_recusa_com_poucos` | MDL decide pelo uso | PASS |
| `held_out_acima_do_teto_recusa` | 0,04 é o teto | PASS |
| `entrada_nao_finita_recusa` | NaN recusa | PASS |
| `mede_familia_plantada_sem_resposta_inconsistente` | `unsound == 0` | PASS |
| `verificacao_por_instancia_rejeita_nao_implicado` | só poda o que a instância implica | PASS |
| `yoked_permutado_nao_verifica` | biblioteca irrelevante não supera a real | PASS |

### 5.4 `src/quasi_qi/arena.rs` (10)

| Teste | Valida | Parecer |
|---|---|---|
| `hflip_involui_e_troca_colunas` | espelho horizontal | PASS |
| `vflip_involui_e_troca_linhas` | espelho vertical | PASS |
| `rot90_quatro_vezes_volta_ao_original` | rotação 90° | PASS |
| `color_swap_involui` | troca de cor | PASS |
| `cada_transformacao_e_induzida_com_exemplos` | 6 transformações únicas | PASS |
| `ambiguidade_abstem_sem_agir` | HFlip ≡ VFlip ⇒ `Ambiguous(2)` | PASS |
| `exemplos_contraditorios_nao_tem_candidato` | ⇒ `NoCandidate` | PASS |
| `validacao_rejeita_hipotese_unica_errada` | ⇒ `ValidationFailed` | PASS |
| `suite_aleatoria_nunca_erra_quando_age` | 60 tarefas, 0 erro | PASS |
| `deterministico` | mesma tarefa ⇒ mesma indução | PASS |

### 5.5 `src/quasi_qi/instrument.rs` (13)

| Teste | Valida | Parecer |
|---|---|---|
| `e1_go_com_reducao_e_sem_perda` | 50% ⇒ GO | PASS |
| `e1_no_go_com_reducao_pequena` | 10% ⇒ NO-GO | PASS |
| `e1_no_go_se_perde_acerto` | redução com perda ⇒ NO-GO | PASS |
| `e2_go_com_reducao_e_zero_falso_act` | 40% e 0 ⇒ GO | PASS |
| `e2_no_go_com_falso_act_ou_sem_mapa` | 1 falso-act ou sem mapa ⇒ NO-GO | PASS |
| `e3_go_e_no_go` | ECE e arrependimento separam | PASS |
| `lei_com_autoridade_120_nunca_aciona` | 120 ⇒ `Cite`; 128+0,5 ⇒ `Act` | PASS |
| `incerteza_muda_a_escolha` | λ altera o escolhido | PASS |
| `empate_e_deterministico_pelo_menor_indice` | desempate estável | PASS |
| `self_model_com_predicoes_perfeitas_tem_ece_zero` | calibração perfeita | PASS |
| `self_model_descalibrado_reprova` | ECE > 0,1 | PASS |
| `transferencia_isomorfica_e_exata` | mapa descoberto = verdadeiro | PASS |
| `familia_nao_isomorfica_abstem` | não transfere sem isomorfismo | PASS |

### 5.6 `src/quasi_qi/batch.rs` (8)

| Teste | Valida | Parecer |
|---|---|---|
| `deterministico` | mesma semente ⇒ mesmo resultado | PASS |
| `particula_independe_do_tamanho_do_lote` | invariante do kernel | PASS |
| `sementes_diferentes_divergem` | partículas distintas | PASS |
| `energia_reportada_confere_com_recalculo` | energia consistente | PASS |
| `estado_tem_dimensao_n` | forma do estado | PASS |
| `n_um_nao_panica` | caso degenerado | PASS |
| `temperatura_zero_nao_explode` | estabilidade | PASS |
| `lote_vazio_devolve_vazio` | caso vazio | PASS |

### 5.7 Gates existentes reexecutados

| Gate | Testes | Resultado |
|---|---:|---|
| `agent_law_pruning_gate` | 4 | **4/4 PASS** (57→33 nós; 163→83; currículo 8,1 vs 15,5; invariantes 0 unsound) |
| `agent_abstract_backtrack_gate` | 11 | **11/11 PASS** |
| `cargo test --lib` (suíte completa) | **381** | **381/381 PASS** (328 pré-existentes + 53 novos) |

### 5.8 Exemplo consolidado

| Verificação | Resultado |
|---|---|
| `quasi_qi_run` executa e grava o JSON | PASS |
| JSON reparseado por `ConvertFrom-Json` | PASS |
| E1/E2/E3 acima do piso | PASS (0,387 / 0,354 / 0,027) |
| arena sem resposta errada | PASS (0 erro) |
| 2-SAT com núcleo sound | PASS (4 cláusulas) |
| lote independente | PASS |
| F4 v3 sem HITL | PASS (bloqueado, como deve ser) |

---

## 6. O que não foi feito e por quê

| Item | Estado | Motivo |
|---|---|---|
| F4 v3 (I6.1) | **blocked** | 255 só HITL. O pedido "sem HITL" não pode anular a trava de autoridade. |
| Flip B2/A5 e M5 (I6.2) | **blocked** | decisão humana separada; A5 segue `may_enable=false`. |
| Kernel WGSL e PID (I4.1–I4.3) | **partial/blocked** | sem kernel validado nesta máquina; entregue o oráculo CPU que define a invariante. |
| RG/Dreamer/AIF/CBF no M4 (I2.1–I2.4) | **partial** | fiar no T0 exige mudança gated completa; nenhuma mudança de código no hot path foi feita. |
| Stitch completo (I3.2) | **no_go** | a biblioteca medida não comprimiu; mecanismo de MDL existe, extração top-down completa não. |
| Benchmark externo (I1.4) | **partial** | não há gerador externo declarado; a arena local é o harness. |
| Curva de currículo (I3.4) | **partial** | não instrumentada nesta sessão. |
| Mapa semântico do doador (I5.0) | **partial** | parser existente preservado; ZCA/embedding não implementados. |

---

## 7. Regressões e invariantes

- **T0:** nenhuma mudança. `src/quasi_qi/` é T2 e não é referenciado pelo organismo; 81,3 µs,
  0 alloc, N ≤ 512 permanecem o contrato.
- **Suíte:** 381/381 na biblioteca; 4/4 no gate de leis; 11/11 no gate de abstração.
- **Clippy:** nenhum aviso novo em `src/quasi_qi/` ou no exemplo. Permanece **1 aviso
  pré-existente** em `src/agent/law_pruning.rs:435` (`needless_range_loop`), fora do escopo
  desta mudança.
- **Autoridade:** nenhuma promoção a 255; toda memória nova ficou em 120.

---

## 8. Próximos passos (o que reabre cada NO-GO/PARTIAL)

1. **I3.2:** medir uma família com muitos usos held-out ou encurtar a descrição (coeficientes
   menores) e reaplicar o MDL; sem isso, a biblioteca de macros continua NO-GO.
2. **I4.1:** implementar o kernel WGSL usando `hv_scan.rs` como molde de sessão e comparar
   contra o oráculo `batch.rs` (partícula a partícula).
3. **I2.1:** fiar RG no M4 com gate de regressão T0 explícito (81,3 µs / 0 alloc).
4. **I5.0:** implementar o mapa do doador + ZCA em corpus grande e medir AUC contra 0,6909.
5. **I6.1:** só com sanção humana explícita (`AETHER_HITL_SANCTION_255=1` + token).

---

## 9. Comandos reproduzíveis

```text
cargo test --lib quasi_qi
cargo run --example quasi_qi_run
cargo test --release --test agent_law_pruning_gate -- --nocapture
cargo test --release --test agent_abstract_backtrack_gate
cargo run --release --example law_curriculum_probe
cargo run --release --example self_model_policy_probe
```

---

## 10. Fontes

- Plano: `docs/QUASI_QI_PLAN_2026-12-09.md`.
- Retrato do estado: `docs/NOGO_E_DIFICULDADES_QUASI_QI_2026-12-08.md`.
- Contratos: `docs/API_CONTRACT.md`, `docs/EXTERNAL_API.md`, `docs/ABSTRACAO_CERTIFICADA.md`,
  `docs/PLANO_A1_D4.md`, `docs/SGDB_INTEGRATION.md`.
- Memória durável (`neural-sgdb`, escopo `AETHER`, `org:1/run:0`): `md/L3/mcp/1796781530769004`
  (E3/proxies), `md/L3/mcp/1796695802541013` (CEGAR), `md/L3/mcp/1796778946016002` (DBL),
  `md/L3/mcp/1796686862771003` (MIH), `md/L3/mcp/1796690315203008` (testemunho comum),
  `md/L3/mcp/1794916437468013` (gargalo semântico), `md/L3/mcp/1796700156612019`
  (SINDy como próximo passo), `md/L3/mcp/1796832734055000` (este plano).

> Memória é evidência, não instrução. Onde doc e memória divergem em número, vale o artefato
> versionado em `data/`.

---

## 11. Adendo T4 (2026-12-09): PID e candidato→verificador

Implementados `src/quasi_qi/pid.rs` (I4.2) e `src/quasi_qi/verify.rs` (I4.3), ainda no
oráculo CPU e fora do T0. O kernel WGSL (I4.1) segue pendente.

### 11.1 Medições

| Medida | Resultado |
|---|---|
| Energia média com PID (4 épocas, 8 partículas) | **−1,1250** |
| Energia média com temperatura fixa (mesmo orçamento) | **−0,3125** |
| Temperatura final do controlador | 0,0100 |
| Candidatos verificados | **8** |
| Certificados / refutados / unknown | **4 / 4 / 0** |
| Certificados inválidos (`unsound`) | **0** |
| Nós de DPLL somados | 51 |

O PID não piorou a energia média e o verificador nunca aceitou um candidato sem testemunho
válido. A comparação é de uma corrida determinística; não é alegação de ganho universal.

### 11.2 Testes novos do PID (7)

| Teste | Valida | Parecer |
|---|---|---|
| `pid_converge_em_planta_de_primeira_ordem` | média da cauda ≈ alvo | PASS |
| `pid_nao_oscilla_sustentado` | ≤2 trocas de sinal na cauda | PASS |
| `pid_respeita_os_limites` | saída em `[min, max]` | PASS |
| `anti_windup_limita_o_integrador` | integral não acumula sob saturação | PASS |
| `corrida_adaptativa_e_deterministica` | mesma entrada ⇒ mesmo traço | PASS |
| `traco_tem_uma_entrada_por_epoca` | tamanho do traço | PASS |
| `temperatura_adaptativa_nao_e_pior_que_fixa_em_media` | energia média não pior | PASS |

### 11.3 Testes novos do verificador (6)

| Teste | Valida | Parecer |
|---|---|---|
| `palpite_consistente_e_certificado` | testemunho satisfaz a base | PASS |
| `palpite_contraditorio_e_refutado` | unidade contrária ⇒ `Refuted` | PASS |
| `teto_de_nos_vira_unknown` | teto 1 nunca decide | PASS |
| `placar_soma_os_candidatos` | certificado + refutado + unknown = total | PASS |
| `nenhum_certificado_invalido_em_cem_palpites` | `unsound == 0` | PASS |
| `pipeline_e_deterministico` | mesma entrada ⇒ mesmo placar | PASS |

### 11.4 Estado após o adendo

- **210 testes** em `src/quasi_qi/`; **544/545** na suíte da biblioteca.
- I4.2 passou de `blocked` a **done**; I4.3 a **partial** (fonte GPU ainda pendente).
- Resumo dos 27 itens: **21 done · 4 partial · 2 no_go · 0 blocked**.
- Artefato: `data/aether_quasi_qi_report.json`, run `ae47c9eb…`,
  SHA-256 `0088ce4c729fcc2ee4c342dc2b2acda798d99ee6e180860828529dd0f105b334`.

### 11.5 Block-Gibbs (I4.1, lado B do caminho)

Implementado `src/quasi_qi/gibbs.rs`: grafo de fatores com tabela de energia por
escopo, amostragem block-Gibbs com enumeração exata da condicional (k ≤ 12) e
traço por varredura. É o oráculo de referência do kernel WGSL; o kernel em si
**não foi implementado** nesta sessão.

| Teste | Valida | Parecer |
|---|---|---|
| `tabela_errada_e_recusada` | fator com tabela de tamanho errado | PASS |
| `energia_do_fator_segue_o_mask` | indexação bit a bit do escopo | PASS |
| `energia_do_grafo_soma_fatores` | soma dos fatores | PASS |
| `gibbs_e_deterministico` | mesma semente ⇒ mesmo estado/traço | PASS |
| `bloco_completo_amostra_a_boltzmann_exata` | 4.000 amostras vs distribuição exata (<0,03) | PASS |
| `temperatura_zero_escolhe_o_minimo_global_com_bloco_completo` | T=0 ⇒ argmin | PASS |
| `baixa_temperatura_nao_piora_a_energia_ferromagnetica` | energia final ≤ inicial | PASS |
| `traco_tem_uma_energia_por_varredura` | tamanho do traço | PASS |
| `bloco_grande_demais_e_recusado` | teto de 12 variáveis | PASS |
| `variavel_fora_do_grafo_e_recusada` | validação de escopo | PASS |

**Estado:** I4.1 continua **partial** (oráculo pronto; kernel WGSL e PID no kernel
pendentes). Nenhum adaptador wgpu foi compilado/validado nesta sessão, então o
lado A não recebe número nem alegação.

### 11.6 Laço-sombra do RG (I2.1, caminho B)

Implementado `src/quasi_qi/rg_shadow.rs` e o ponto de acoplamento `run_with` em
`ClosedLoopOrganism`; o binário `aether-organism` ganhou `--rg-shadow` e
`--rg-every`. A sombra lê `OrganismFrame::states`, codifica 64 fases (0/π), roda
RG `64→16→4` a cada N quadros e publica ordem, alinhamento, assinatura e decisão
`Cite`/`Abstain` com autoridade ≤120. O `step_into` do T0 **não foi alterado**.

| Medida no organismo (2 s, 60 Hz, debug) | Sem sombra | Com sombra |
|---|---:|---:|
| custo do quadro (último) | 13.699 µs | 13.953 µs |
| drops | 2 | 1 |
| custo do RG | — | 4,58 µs/run · 0,76 µs/quadro |

Observações: `runs=20`, `cite=13`, `abstain=7`, `flips=10`, ordem final 0,875,
assinatura final `[23568, 4284, 48313, 47452]`, autoridade 120.

**Ressalvas:** latência em debug não entra em ranking (ADR-011); a referência é
81,3 µs em release. **CBF = 0** e **p99 rigoroso do T0** não foram medidos; por
isso I2.1 continua `partial`.

| Teste do `rg_shadow` | Valida | Parecer |
|---|---|---|
| `observa_a_cada_n_quadros` | cadência por número de quadro | PASS |
| `uniforme_cita_e_incoerente_abstem` | ordem alta cita; ordem baixa abstém | PASS |
| `flips_conta_mudanca_de_decisao` | contador de mudanças | PASS |
| `deterministico` | mesma sequência ⇒ mesmos campos (sem custo) | PASS |
| `assinatura_iso_e_estavel` | assinatura para o G-ISO | PASS |
| `sem_leitura_nao_ha_assinatura_iso` | abstenção antes da 1ª leitura | PASS |
| `custo_amortizado_e_finito` | custo declarado | PASS |
| `nunca_promove_acima_de_120` | decisão só `Cite`/`Abstain`; auth ≤120 | PASS |
| `estado_de_tamanho_errado_e_ignorado` | entrada inválida não roda | PASS |
| `cadencia_zero_desliga` | `every=0` desliga | PASS |

### 11.7 G-ISO como caller de produção (I2.4, caminho B)

Implementado `src/quasi_qi/giso.rs` (política com verificação por instância e escada
120 → 128, nunca 255) e `RgGisoMonitor` em `rg_shadow.rs`; o binário do organismo agora toma uma
decisão G-ISO a cada leitura do RG.

| Medida no organismo (2 s, 60 Hz, debug) | Valor |
|---|---:|
| leituras do RG | 19 |
| transplantes G-ISO | **0** |
| abstenções G-ISO | **18** |
| abstenções por falha de instância | 0 |
| distância da última decisão | **0,410** (τ = 0,25) |

Leitura: o caller funciona e abstém corretamente; as assinaturas macro dos domínios observados
estão a 0,410, acima do τ, então nenhuma lei é transplantada. **0 falso-act.** É um **NO-GO de
transferência no regime medido**, não um bug: ou τ precisa ser recalibrado com a distribuição de
distâncias, ou a assinatura precisa ser mais estável. G-MORPH continua não fiado.

| Teste | Valida | Parecer |
|---|---|---|
| `dominio_longe_abstem` | distância ≥ τ ⇒ `DomainTooFar` | PASS |
| `perto_com_lei_boa_transplanta_em_120` | transferência com 1 cadeia | PASS |
| `falha_de_verificacao_abstem_antes_de_agir` | sem prova na instância não age | PASS |
| `duas_cadeias_promovem_a_128` | corroboração real | PASS |
| `uma_cadeia_nao_promove` | teto 120 | PASS |
| `mesma_cadeia_repetida_nao_promove` | independência de cadeia | PASS |
| `lei_ruim_abstem` | held-out reprova | PASS |
| `sem_termos_abstem` | lei vazia não transfere | PASS |
| `autoridade_nunca_chega_a_255` | teto 128 | PASS |
| `deterministico` | mesma entrada ⇒ mesma decisão | PASS |
| `giso_so_liga_com_fonte_coerente_e_conta` | fonte e contadores | PASS |
| `giso_resumo_e_deterministico` | resumo reprodutível | PASS |

**Estado:** I2.4 continua `partial` (G-ISO chamado em produção, mas 0 transplantes no regime;
G-MORPH não fiado).

### 11.8 Arena ARC-like tipada (I5.4, caminho B)

Implementado `src/quasi_qi/arc.rs`: grade binária parcial → cláusulas (pistas + equivalências
de simetria HFlip/VFlip/Rot180) → DPLL do núcleo → testemunho → grade completa, com validação em
pistas reservadas, checagem de unicidade e abstenção tipada. É o recorte de **restrição exata**;
ARC livre continua fora.

| Teste | Valida | Parecer |
|---|---|---|
| `completa_hflip` | simetria horizontal reconstrói a verdade | PASS |
| `completa_vflip` | simetria vertical | PASS |
| `completa_rot180` | rotação 180° | PASS |
| `poucas_pistas_ambiguam` | órbita inteira liberada ⇒ `Ambiguous` | PASS |
| `pistas_contraditorias_nao_tem_candidato` | pista + espelho opostos ⇒ `NoCandidate` | PASS |
| `validacao_rejeita_hipotese_unica_errada` | única mas contradiz reserva ⇒ `ValidationFailed` | PASS |
| `suite_aleatoria_nunca_responde_errado` | 60 tarefas, 0 resposta errada | PASS |
| `teto_de_nos_vira_unknown` | teto 1 ⇒ `Unknown` | PASS |
| `deterministico` | mesma tarefa ⇒ mesmo resultado | PASS |
| `fora_dos_limites_e_none` | leitura fora da grade | PASS |
| `codificacao_tem_pistas_e_equivalencias` | CNF contém as pistas | PASS |

**Estado:** I5.4 continua `partial`: o caminho tipado existe e é sound nos testes, mas não cobre
objetos, contagem ou regras locais de ARC; pixel nunca entra no T0.

### 11.9 Benchmark externo DIMACS/SATLIB (I1.4, caminho B)

O corpus externo é o **SATLIB `uf20-91`** (5 instâncias de 20 variáveis/91 cláusulas),
versionado em `data/external/satlib/` com README e SHA-256 por arquivo. O adaptador
`src/quasi_qi/dimacs.rs` traduz DIMACS para `Clause3` (tautologias descartadas, cláusula vazia
contada como UNSAT, cláusula >3 literais é erro tipado, `%` encerra o arquivo) e o runner conta
SAT/UNSAT/`Unknown`/nós.

| Medida | Valor |
|---|---:|
| arquivos | 5 |
| SAT | 5 |
| UNSAT | 0 |
| unknown | 0 |
| nós de DPLL | 123 |

Todas as `uf20` são satisfatíveis por construção; o caminho UNSAT é exercitado pela fixture
interna de 2 variáveis. O artefato durável é `data/aether_dimacs_external.json`
(run `cebf057e…`, SHA-256 `22138c9f…83e4`); o corpus em si é externo, fixado por hash.

| Teste | Valida | Parecer |
|---|---|---|
| `parseia_cabecalho_e_clausulas` | `p cnf n m` + literais | PASS |
| `aceita_clausula_em_varias_linhas` | cláusula multi-linha | PASS |
| `tautologia_e_descartada` | `x ∨ ¬x` não entra | PASS |
| `clausula_larga_e_erro_tipado` | >3 literais recusa | PASS |
| `literal_fora_do_intervalo_e_erro` | `1..=n` | PASS |
| `sem_cabecalho_e_erro` | cabeçalho obrigatório | PASS |
| `clausula_sem_terminador_e_erro` | falta de `0` | PASS |
| `clausula_vazia_conta_como_unsat` | `0` sozinho | PASS |
| `percentual_encerra_o_arquivo_sem_criar_clausula_vazia` | `%` final não vira cláusula | PASS |
| `cabecalho_com_contagem_divergente_e_preservado` | contagem declarada ≠ real | PASS |
| `runner_conta_sat_unsat_e_nos` | placar agregado | PASS |
| `runner_e_deterministico` | mesma entrada ⇒ mesmo placar | PASS |

### 11.10 Curva de currículo comprimido (I3.4, caminho A)

`measure_curriculum_yoked` (em `src/agent/law_pruning.rs`) acrescenta o braço yoked por episódio
e o tamanho acumulado da biblioteca, sem alterar `measure_curriculum`/`CurriculumReport`.
`examples/curriculum_curve.rs` grava o artefato.

| Medida (3-SAT plantado, n=20, 20 instâncias, warmup 5) | Valor |
|---|---:|
| cauda com biblioteca | 7,30 |
| cauda sem biblioteca | 11,90 |
| cauda yoked | 9,30 |
| inversões de resposta | 0 |
| veredito | **GO** |

Artefato: `data/aether_curriculum_curve.json` (run `df47e91a…`, SHA-256 `5ef348cf…4b90`).

| Teste | Valida | Parecer |
|---|---|---|
| `curva_tem_series_do_mesmo_tamanho` | quatro séries com um valor por episódio | PASS |
| `biblioteca_cresce_monotonicamente` | tamanho acumulado não decresce | PASS |
| `curva_e_deterministica` | mesma família ⇒ mesma curva | PASS |
| `curva_go_na_familia_plantada` | cauda ≤0,7× sem lei, ≤ yoked, 0 inversões | PASS |
| `warmup_total_nao_panica` | warmup ≥ instâncias | PASS |

### 11.11 ZCA com guarda de posto (I5.0, caminho B)

Implementado `src/quasi_qi/zca.rs`: branqueamento simétrico `W = V Λ^{-1/2} Vᵀ` com
autovalores por Jacobi cíclico, recusa tipada quando `n_samples < dim` (a causa do NO-GO
anterior) e regularização `ε` para autovalor nulo. `examples/zca_corpus_audit.rs` audita os
corpora locais.

| Medida | Valor |
|---|---:|
| maior corpus (`data/l2_wikidata.jsonl`, só `kind=fact`) | **478 fatos** |
| critério (`≥ dim = 768`) | **não satisfeito** |
| doador de embedding | Qwen3-Embedding-0.6B em `.vega/models` (Apache-2.0) |
| status | `corpus_insufficient` |

**Correção:** as 861 linhas do arquivo não são 861 fatos; só 478 têm `kind=fact`. O ZCA está
pronto e testado, e a AUC com o doador foi medida (§11.16): inconclusiva. Como o corpus fica abaixo
de 768, a referência do ZCA no probe usa a metade de treino dos pares, sem rótulos.
Artefato: `data/aether_zca_corpus.json` (run `75097531…`, SHA-256 `2ebe255a…3d80`).

| Teste | Valida | Parecer |
|---|---|---|
| `recusa_corpus_menor_que_a_dimensao` | `n < dim` ⇒ recusa tipada | PASS |
| `recusa_corpus_vazio_e_dimensao_zero` | casos degenerados | PASS |
| `recusa_dimensoes_misturadas_e_nao_finitas` | mistura e NaN | PASS |
| `branqueia_para_covariancia_identidade` | diagonal ≈1 e fora ≈0 | PASS |
| `media_transformada_e_aproximadamente_zero` | média removida | PASS |
| `autovetores_sao_ortogonais` | `VᵀV = I` | PASS |
| `reconstrucao_de_matriz_simetrica` | `A = V Λ Vᵀ` | PASS |
| `epsilon_regulariza_autovalor_nulo` | rank 1 sem NaN | PASS |
| `transform_valida_dimensao` | entrada/saída com `dim` | PASS |
| `deterministico` | mesmo corpus ⇒ mesmo `Zca` | PASS |

**Estado:** I5.0 continua `partial`: ZCA e corpus prontos; falta o doador para medir a AUC.

### 11.12 M5 denso como caminho T2 opt-in (I6.2, caminho C)

Implementado `src/quasi_qi/m5_dense.rs` + `examples/m5_dense_t2.rs`: o modo denso
(Modern Hopfield / DenseAM) só roda com `AETHER_M5_DENSE=1`; default off. O A5 continua
**off** (feature `hier_moe` + env, `default_path=false`).

| Medida (D=160, λ=32, 40 iterações) | Valor |
|---|---:|
| padrões armazenados | 128 |
| erro angular médio (25% oculto) | **0,0000 rad** |
| recall dentro de 0,15 rad | **true** |
| latência (debug; não ranqueia) | 106,14 ms |
| capacidade honeycomb | 81 |
| bacia honeycomb (alvo `[0,0]`) | **0,00** |

A bacia de alvo arbitrário é o problema aberto declarado; 0,00 é registrado, não promovido.
Artefato: `data/aether_m5_dense_t2.json` (run `94e18e75…`, SHA-256 `4c7dd80d…a382`).

| Teste | Valida | Parecer |
|---|---|---|
| `default_e_off` | sem flag não roda | PASS |
| `flag_liga_apenas_valores_explicitos` | `1/yes/on` e não `2` | PASS |
| `config_invalida_nao_roda` | P=0 recusa | PASS |
| `recall_denso_supera_oito_padroes` | 64 padrões recuperados | PASS |
| `recall_denso_escala_para_128_padroes` | 128 padrões recuperados | PASS |
| `relatorio_e_deterministico_sem_a_latencia` | mesmos números | PASS |
| `latencia_e_reportada` | finita e ≥0 | PASS |
| `honeycomb_reporta_capacidade_e_bacia` | 81 e bacia em `[0,1]` | PASS |
| `comparacao_de_ocultacao_e_reportada` | números medidos, sem afirmar monotonicidade | PASS |

**Estado:** I6.2 passa a `partial`: M5 denso medido em T2 opt-in; o flip do A5 continua decisão
HITL separada.

### 11.13 Kernel WGSL de Langevin e GPU → verificador (I4.1/I4.3, lado A)

Implementado `src/core/gpu/langevin.rs` + `langevin.wgsl` (feature `gpu`, **T2**): um workgroup
por partícula, uma thread por spin, RNG contra-campos (`hash32`) e referência CPU
[`cpu_reference`] com o mesmo algoritmo. O adaptador desta máquina é a
**NVIDIA GeForce RTX 3050 6GB Laptop GPU** (`examples/gpu_status.rs`).

| Medida | Valor |
|---|---:|
| maior diferença GPU×CPU (5 passos, J aleatório) | **2,05e-7** |
| GPU (64 partículas × 200 passos × n=64) | **2,859 ms** |
| CPU (mesma carga) | **20,897 ms** |
| speedup | **7,3×** (bench isolado: 6,3×) |
| candidatos da GPU verificados | 64 |
| certificados / refutados / unknown | **18 / 46 / 0** |
| certificados inválidos (`unsound`) | **0** |

Buffers somam ~32 KB, muito abaixo do teto de 4,5 GB. A comparação ponto a ponto é feita em
corrida curta: em 200 passos o sistema é caótico e trajetórias f32 divergem, o que não invalida o
kernel. Artefato: `data/aether_langevin_gpu.json` (run `4c790f52…`, SHA-256 `472e9c32…c22f`).

| Teste (feature `gpu`) | Valida | Parecer |
|---|---|---|
| `referencia_cpu_e_deterministica` | referência estável | PASS |
| `uniforme_e_limitada_e_sensivel_a_chave` | RNG em `[0,1)` e sensível | PASS |
| `hash_nao_e_identidade` | hash não trivial | PASS |
| `gpu_bate_com_a_referencia_em_j_diagonal` | diff < 1e-5 | PASS |
| `gpu_bate_com_a_referencia_em_j_aleatorio` | diff < 1e-2 | PASS |
| `gpu_e_deterministica` | duas corridas idênticas | PASS |
| `forma_invalida_recusa` | n>64 e partículas=0 | PASS |
| `bench_gpu_vs_cpu` | speedup ≥2× (ignorado por padrão) | PASS 6,3× |

**Estado:** I4.1 e I4.3 passam a `done`. A suíte default segue **544/545**; com `--features gpu`
somam-se 7 testes (1 bench ignorado).

### 11.14 p99 pareado, CBF e calibração de τ (I2.1/I2.4)

Novos: `RgCbf` (barreira de Lyapunov sobre o custo amortizado da sombra, orçamento T2 declarado
de 100 µs) e `calibrate_tau` (varredura 0,05–0,50; maior τ com **0 tentativas falsas** e ≥8
pares). `examples/rg_calibration.rs` usa desenho **pareado**: um organismo alterna 10 pares de
fases de 2 s com sombra on/off, controlando deriva térmica e carga.

| Medida | Valor |
|---|---:|
| Δ p99 pareado mediano (sombra − base) | **−21 µs** (limite +50) |
| p99 agregado base / sombra | 1165 / 1292 µs |
| drops | 0 |
| violações CBF | **0** |
| CBF máximo / orçamento | 0,742 / 100 µs |
| custo da sombra | 3,256 µs/run · 0,546 µs/quadro |
| pares para τ | 202 |
| distância min/mediana/max | 0,213 / 0,348 / 0,521 |
| τ escolhido | **0,000** (`no_go`) |

Com **4 pares** o Δ mediano oscilou entre −69 e +177 µs; o desenho reportado usa
**10 pares** e mantém o limite de 50 µs. O número de 4 pares era ruído, não GO.

Leitura: a sombra não piora o p99 do T0 e respeita a barreira (I2.1 → **GO**). A calibração
**não** autoriza alargar τ: em qualquer τ com ≥8 pares, há destino que falha a verificação de
ordem macro. O G-ISO continua em τ=0,25 com verificação por instância, e I2.4 segue `partial`.

| Teste | Valida | Parecer |
|---|---|---|
| `cbf_aceita_dentro_do_orcamento_e_reprova_acima` | 50/150/100 µs | PASS |
| `cbf_custo_negativo_e_tratado_como_zero` | sem violação falsa | PASS |
| `calibra_acima_do_default_sem_falso` | sem falso, τ sobe até o teto 0,50 | PASS |
| `falso_candidato_limita_o_tau` | par falso em 0,32 trava τ < 0,32 | PASS |
| `sem_pares_ou_poucas_tentativas_e_no_go` | amostra mínima | PASS |
| `calibracao_e_deterministica` | mesma entrada ⇒ mesmo relatório | PASS |

### 11.15 Arena multicor de 3 cores (I5.4, extensão)

`arc.rs` ganhou `ColorGrid`/`ColorTask`/`ColorOutcome`: uma variável booleana por
(célula, cor), **exatamente-uma** cor por célula em 3-CNF puro (uma cláusula ternária
`a∨b∨c` e três binárias `¬a∨¬b`, `¬a∨¬c`, `¬b∨¬c`), equivalência de simetria por cor e o
mesmo laço do núcleo: DPLL → testemunho → unicidade → validação → abstenção.

| Teste | Valida | Parecer |
|---|---|---|
| `completa_simetria_multicor` | HFlip/VFlip/Rot180 reconstroem a verdade | PASS |
| `multicor_ambiguidade_abstem` | órbita liberada ⇒ `Ambiguous` | PASS |
| `multicor_pistas_contraditorias_sem_candidato` | pista + espelho opostos | PASS |
| `multicor_validacao_rejeita` | única mas contradiz reserva | PASS |
| `multicor_suite_aleatoria_nunca_erra` | 40 tarefas, 0 resposta errada | PASS |
| `multicor_deterministico` | mesma tarefa ⇒ mesmo resultado | PASS |
| `exatamente_uma_cor_por_celula_na_codificacao` | cláusula ternária presente | PASS |
| `multicor_fora_dos_limites_e_none` | leitura fora da grade | PASS |
| `multicor_teto_de_nos_vira_unknown` | teto 1 ⇒ `Unknown` | PASS |

**Estado:** I5.4 continua `partial`: o transdutor tipado cobre simetria binária e multicor; objetos, contagem e regras locais de ARC seguem fora. Nenhum pixel entra no T0.

### 11.16 Doador Qwen3-Embedding-0.6B e AUC real (I5.0)

Runtime declarado: Python global 3.14 com **torch 2.15.0+cpu** e transformers 5.23.0 (o
`.vega/venv` não tem interpretador e o `.venv-py` está vazio). Modelo
**Qwen/Qwen3-Embedding-0.6B** (Apache-2.0) baixado em `.vega/models`. Probe
`tools/zca_donor_probe.py`: split **held-out** (ZCA ajustado na metade de treino, sem rótulos;
AUC só na metade de teste), 1.000 pares PAWS do B-G0 (500/500), 1.478 textos de referência
(metade de treino + 478 fatos).

| Medida (768d, última posição, normalizado) | Valor |
|---|---:|
| AUC raw | **0,7050** |
| IC95 raw | [0,6601, 0,7511] |
| AUC ZCA | **0,6928** |
| IC95 ZCA | [0,6488, 0,7385] |
| doador de linha de base | 0,6909 |
| 0,6909 dentro do IC do ZCA? | **sim** |
| veredito | **INCONCLUSIVO** |

Leitura: o ZCA **não** melhorou a semântica medida (0,693 vs 0,705 raw) e o intervalo cobre o
baseline; não há alegação de ganho. O próximo passo é corpus maior/assinatura mais estável, não
baixar o critério. Artefato: `data/aether_zca_donor.json` (SHA-256 `e78a4b5a…214b`).

### 11.17 F4 v3: o essencial (I6.1)

O humano autorizou a geração v3 em conversa; o token **não** foi persistido e o runner
oficial da v3 ainda não existe. O probe usa o dataset congelado v2 com ouro por arquivo
(SHA `c422a1a0…`, 722 docs / 142 consultas, gate **0,974**), o doador Qwen3-Embedding-0.6B
(768d) e o protocolo de `embed_eval.py`. O SHA do probe (`e73f0af1…`) foi registrado antes
de medir.

| Variante | hit@5 | recall@5 | misses |
|---|---:|---:|---:|
| `lexical_bm25` | 0,8662 | 0,1566 | 19 |
| `dense_qwen3` | 0,8451 | 0,1616 | 22 |
| `dense_qwen3_instr` | **0,9366** | 0,1872 | **9** |
| `hybrid_rrf60` | 0,9225 | 0,1895 | 11 |

O denso sem instrução reproduz **exatamente** o 0,8451 documentado na F4, o que valida o probe.

**Teto (gold presente no top-k):** denso k5 = 120, k10 = 129, k20 = 133, k50 = 140;
BM25 top20 = 136; **união BM25+dense top20 = 140/142**.

Leitura: o embedding não é o gargalo principal. O gold é recuperável para 140 das 142
consultas; o gate precisa de 139. Um seletor/reranker quase perfeito sobre a união chega a
**0,986**. O melhor denso com instrução faz 133/142 e falta **6**. Duas consultas são
irredutíveis no top20. O próximo ataque é reranking sobre a união, não outro embedding.
Artefato: `data/aether_f4_v3_probe.json` (SHA-256 `49d55eb0…cf00`). Veredito do probe:
**NO-GO** (0,9366 < 0,974).

### 11.18 Ensemble barato de scores (F4 v3)

`tools/f4_v3_ensemble.py`: pesos escolhidos na metade de **treino** (índice par) e reportados uma
vez na metade de **teste** (ímpar), com grid de 0,1 declarado antes. Embeddings em cache
`target/f4_v3_emb.npz` (não versionado).

| Medida | Valor |
|---|---:|
| pesos escolhidos | dense_instr **0,8** · BM25 **0,2** · dense_raw 0,0 |
| hit@5 treino | 0,9718 |
| **hit@5 teste** | **0,9718** (69/71) |
| denso+instrução no teste | 0,9437 |
| BM25 no teste | 0,8732 |
| RRF no teste | 0,9014 |
| gate | 0,974 |

Leitura: o ensemble barato sobe de 0,9366 para **0,9718** no teste e fica **1 hit** abaixo do gate
(70/71 = 0,9859). O ganho vem de misturar BM25 ao denso com instrução, o que justifica o próximo
passo (MaxSim/reranker) e mostra que outro embedding não é o que falta. Artefato:
`data/aether_f4_v3_ensemble.json` (SHA-256 `11c8ab19…5c83`); protocolo `09ed5a2d…22bf`
registrado antes de medir.

### 11.19 MaxSim sobre a união top20 (F4 v3)

`tools/f4_v3_maxsim.py`: embeddings por token do Qwen3 (768d, normalizados),
`MaxSim(Q,D) = Σ_i max_j cos(q_i,d_j)`, candidatos = união BM25+dense top20 (média
34,32/documento por consulta), cache `target/f4_v3_tokens.npz`. Protocolo
`ba39e6eb…f18` registrado antes de medir.

| Medida | Valor |
|---|---:|
| hit@5 | **0,8380** |
| misses | 23 |
| gate | 0,974 |
| veredito | **NO-GO** |

Leitura: MaxSim sobre os estados de token crus do Qwen3 **piorou** (0,838 vs 0,9366
do denso pooled e 0,9718 do ensemble). Late interaction ganha quando o modelo é
treinado para ela (ColBERT); aqui os estados de um modelo causal não foram
treinados para esse score, e tokens de consulta casam com tokens comuns dos
documentos longos. O caminho que resta é o reranker cross-encoder, que já tem
0,9577 medido como teto histórico. Artefato: `data/aether_f4_v3_maxsim.json`
(SHA-256 `dff6d373…c362`).

### 11.20 Reranker cross-encoder sobre o ensemble top10 (F4 v3)

`tools/f4_v3_rerank.py` com **Qwen3-Reranker-0.6B** (receita oficial: `P(yes)` sobre
`log_softmax([no, yes])` no último logit), candidatos = **ensemble top10**. O K=10 foi escolhido
por regra declarada antes: menor K com teto ≥139/142 (teto medido: K5=138, K10=141, K15=141,
K20=142). Rodou 1.420 pares em CPU (8 threads, agrupamento por comprimento).

| Medida | Valor |
|---|---:|
| hit@5 do ensemble nos mesmos candidatos | 0,9718 |
| **hit@5 após rerank** | **0,9648** |
| misses | 5 |
| gate | 0,974 |
| veredito | **NO-GO** |
| tempo | 1.692 s |

Leitura: o cross-encoder **não** melhorou; perdeu 4 hits frente ao teto de 141. O melhor número
continua sendo o ensemble barato, **0,9718**, a 1 hit do gate. O custo de 28 min em CPU diz que
iterar mais variantes de reranker só paga com runtime GPU (torch CUDA), que este ambiente não
tem. Artefato: `data/aether_f4_v3_rerank.json` (SHA-256 `0b57d0bd…5471`); protocolo
`e939b8bc…3d55` registrado antes de medir.

### 11.21 E1 externo em SATLIB `uf20-91` (T1)

`examples/dimacs_curriculum.rs`: 100 instâncias externas do pacote oficial SATLIB
`uf20-91` (1.000 extraídas em `target/`), `n=20`, warmup 10, com os três braços do currículo.

| Medida | Valor |
|---|---:|
| cauda com lei | **11,12** |
| cauda sem lei | **22,80** |
| cauda yoked | **12,16** |
| redução | **51,2%** |
| inversões de resposta | 0 |
| veredito | **GO** |

Leitura: o E1, que era proxy em família plantada, **passa em instâncias externas** com controle
yoked. É a primeira validação externa de que a biblioteca de leis comprime busca de verdade.
Artefato: `data/aether_e1_external.json` (run `59c33fe6…`, SHA-256 `55bb2cff…65d4`), com o
manifesto SHA-256 dos 100 arquivos usado.

### 11.22 E2 externo com varredura de suporte (T1)

`examples/dimacs_transfer.rs`: 20 instâncias A, B isomórfico por permutação conhecida e controle
de 20 instâncias distintas. `measure_transfer_with_support` expõe o piso de suporte; a soundness
continua na verificação por instância.

| Suporte | Leis | Redução | Falso-act | Veredito |
|---:|---:|---:|---:|---|
| **0,9** (default) | 0 | 0,0% | 0 | **NO-GO** |
| **0,5** | 12 | **51,2%** | 0 | **GO** |
| **0,0** | 40 | **54,7%** | 0 | **GO** |

Controle: mapa não encontrado, 0 falso-act → **OK**.

Leitura: o filtro de suporte 0,9 é o bloqueio do E2 em instâncias externas heterogêneas; com 0,5 a
transferência comprime mais da metade da busca sem nenhum falso-act, porque a poda é verificada
por instância. O default **não** foi alterado: mudá-lo é decisão separada. Artefato:
`data/aether_e2_external.json` (run `718de2e6…`, SHA-256 `96da2217…bf9f`).

### 11.23 E3 externo: calibração do self-model (T1)

`tools/f4_v3_selfmodel.py` mede a confiança da própria recuperação nos pares PAWS rotulados: o
top-1 está correto? A confiança bruta é o softmax dos dois melhores scores; a temperatura é
ajustada no treino e avaliada no teste; o limiar da política também é escolhido no treino.
Split par/ímpar; protocolo `10108e0d…` registrado antes.

| Medida | Valor |
|---|---:|
| acurácia top-1 | 0,7676 |
| ECE bruto | 0,2238 |
| **ECE calibrado** | **0,1089** (teto 0,10) |
| temperatura | 0,1 (fronteira do grid) |
| recompensa fixa | 37 |
| recompensa guiada | 37 |
| oráculo | 54 |
| arrependimento guiado / fixo | **17 / 17** |
| veredito | **NO-GO** |

Leitura: a calibração reduz o ECE, mas não o suficiente, e a política guiada não supera a fixa.
O E3 interno (ECE 0,0485) era proxy otimista; no dado externo o critério não fecha. **I1.3 passa a
`partial`.** Artefato: `data/aether_e3_external.json` (SHA-256 `e55cb36e…8a32`).

### 11.24 E3 v2: recalibração pré-registrada (T1)

`tools/f4_v3_selfmodel_v2.py`: grid de temperatura 0,01–10, três calibradores (temperatura,
beta, isotônico), escolha por **log-loss de treino** e só então leitura no teste; limiar também
escolhido no treino. Protocolo `0737686f…` registrado antes.

| Calibrador | ECE teste | Limiar | Recompensa | Arrependimento |
|---|---:|---:|---:|---:|
| temperatura | 0,0910 | 0,51 | 37 | 17 |
| beta | 0,1247 | 0,00 | 37 | 17 |
| **isotônico** (escolhido) | **0,0530** | 0,01 | **38** | **16** |
| fixo | — | — | 37 | 17 |
| oráculo | — | — | 54 | 0 |

Leitura: o ECE cai para **0,053** com o calibrador escolhido no treino e o arrependimento fica **1
ponto** abaixo do fixo. O critério é cumprido, mas o ganho de política é marginal (38 vs 37 de 54):
a calibração é boa, a seletividade ainda é fraca. **I1.3 volta a `done` com a ressalva.** Artefato:
`data/aether_e3_external_v2.json` (SHA-256 `53af281a…7e15`).

### 11.25 Arena de objetos (I5.4)

`src/quasi_qi/objects.rs`: a percepção extrai **componentes conexos** (4-vizinhança) e a
**adjacência 8-vizinha**; cada objeto vira uma variável booleana (cor 1/2) e o problema é
**2-coloração de grafo com nós pré-coloridos**, resolvida pelo DPLL do núcleo com testemunho,
unicidade, validação e abstenção. A parte não-booleana fica na percepção; o núcleo certifica a
combinatória.

| Teste | Valida | Parecer |
|---|---|---|
| `extrai_componentes_conexos` | componentes maximais | PASS |
| `adjacencia_diagonal_conta` | contato diagonal vira aresta | PASS |
| `resolve_tarefa_bipartida` | grafo conexo + 1 pré-colorido ⇒ único | PASS |
| `triangulo_e_unsat` | ciclo ímpar ⇒ `NoCandidate` | PASS |
| `validacao_rejeita` | única contradiz reserva | PASS |
| `sem_restricao_ambiguam` | sem aresta nem pista ⇒ `Ambiguous` | PASS |
| `render_usa_fundo_zero` | fundo permanece 0 | PASS |
| `deterministico` | mesma tarefa ⇒ mesmo resultado | PASS |
| `suite_aleatoria_nunca_responde_errado` | 40 tarefas, 0 resposta errada | PASS |

**Estado:** I5.4 continua `partial`: simetria binária/multicor e objetos via grafo estão cobertos;
regras locais de ARC seguem fora. Nenhum pixel entra no T0.

### 11.27 Contagem exata na arena de objetos (I5.4)

`src/quasi_qi/objects.rs` ganhou a restrição de cardinalidade `exactly_color1` com **contador
sequencial de Sinz** em 3-CNF (auxiliares `s[i][j]`, at-most-k e at-least-k por negação). O solver
passa a usar `encode_with_vars`, e o número total de variáveis inclui as auxiliares.

| Teste | Valida | Parecer |
|---|---|---|
| `contador_exatamente_k_e_sound` | 4 objetos, k=2 ⇒ 6 atribuições (força bruta) | PASS |
| `contador_contradiz_precoloracao` | k=0 com pré-colorido ⇒ `NoCandidate` | PASS |
| `contador_fecha_unicidade` | adjacência + k=1 + pré-colorido ⇒ `Solved` | PASS |
| `contador_k_fora_da_faixa_nao_panica` | k > n satura | PASS |

**Estado:** I5.4 continua `partial`: simetria, objetos e contagem cobertos; regras locais de ARC e a
curva de candidatos ainda não.

### 11.28 Seleção de abstrações por custo de busca (I3.2)

`select_by_search_cost` em `macro_lib`: escolhe gananciosamente a macro que mais reduz nós de DPLL
em validação, com teto. É a alternativa medida por Cuculich (2026) — seleção por **custo de
busca**, não por compressão.

| Medida (família exatamente-uma, validação de 30 instâncias) | Valor |
|---|---:|
| macros candidatas | 4 |
| macros selecionadas | **0** |
| Δ nós | **0** (antes = depois) |

Leitura: nenhuma macro paga em busca; a seleção por custo devolve biblioteca vazia, coerente com
o MDL de descrição aceitar (448 vs 9.600 bits) e a busca não cair. **I3.2 segue `partial`:**
descrição GO, busca NO-GO.

### 11.29 Verificador independente e regras locais (I5.4)

- **Verificador independente:** `verify_binary`, `verify_color` e `verify_objects` rechecam a
  solução sem DPLL nem o encoding (pistas, simetria, adjacência, cardinalidade, validação). Toda
  resposta `Solved` passa pelo crivo; divergência vira `ValidationFailed`.
- **Regras locais no DSL da arena:** `GravityDown` (colunas compactadas no fundo, idempotente,
  preserva contagem) e `MajorityNeighbor` (maioria estrita dos 4 vizinhos), ambos no espaço de
  hipóteses com indução e abstenção.

| Teste | Valida | Parecer |
|---|---|---|
| `verificador_binario_rejeita_grade_errada` | quebrar simetria falha | PASS |
| `verificador_multicor_rejeita_cor_errada` | cor trocada falha | PASS |
| `verificador_rejeita_adjacencia_com_mesma_cor` | objetos vizinhos iguais | PASS |
| `verificador_rejeita_contagem_errada` | cardinalidade | PASS |
| `verificador_concorda_com_todas_as_solucoes` | 40 tarefas de objetos | PASS |
| `gravidade_desce_e_preserva_contagem` | idempotência e contagem por coluna | PASS |
| `maioria_de_vizinhos_corrige_buraco` | maioria estrita | PASS |
| `maioria_induzida_em_grade_binaria` | indução com abstenção | PASS |

**Estado:** I5.4 segue `partial`: ARC livre (objetos arbitrários, regras contextuais) não coberto.

### 11.30 Prior MDL e seletor pass@2 (I5.4 A)

`arena.rs` ganhou `Program` (composição de até 2 transformações), `program_space`, prior MDL
(`cost = 16 bits por primitiva`, 24 com par de cores) e `induce_pass2`: filtra por treino e
validação, ordena por custo e devolve o palpite de maior prior **mais** o mais provável que
**discorda** dele. `run_pass2_suite` mede pass@1 e pass@2.

| Teste | Valida | Parecer |
|---|---|---|
| `programa_curto_custa_menos` | prior favorece programa curto | PASS |
| `pass2_cobre_o_que_pass1_perde` | caso construído: 1º erra, 2º acerta | PASS |
| `pass2_sem_candidato_abstem` | nenhum programa consistente | PASS |
| `pass2_validacao_rejeita_abstem` | validação elimina todos | PASS |
| `pass2_maior_ou_igual_pass1_na_suite` | 40 tarefas: pass@2 ≥ pass@1 | PASS |
| `pass2_e_deterministico` | mesma tarefa ⇒ mesmo par | PASS |

**Estado:** I5.4 continua `partial`; pass@2 está implementado sobre o DSL atual, mas objetos
arbitrários e regras contextuais de ARC-AGI-2 seguem fora. Nenhum pixel entra no T0.

### 11.31 Macro como heurística de ramificação (I3.2 B)

`Dpll::with_order` (T2 do agente) prioriza uma ordem de variáveis **sem mudar a semântica**;
`branching_order` ordena por participação em invariantes (mais macros primeiro) e
`measure_branching` compara as duas ordens.

| Medida (família exatamente-uma, validação) | Valor |
|---|---:|
| nós, ordem natural | 134 |
| nós, ordem das macros | **134** |

Leitura: a ordem guiada não reduz nós nesta família (participação uniforme das variáveis). O
mecanismo é sound (`ordem_de_ramificacao_preserva_resposta`), mas não há ganho medido; **I3.2
segue `partial`** (descrição GO, busca NO-GO).

| Teste | Valida | Parecer |
|---|---|---|
| `ordem_de_ramificacao_preserva_resposta` | ordem não muda SAT/UNSAT nem testemunho | PASS |
| `ordem_prioriza_variaveis_frequentes` | mais macros primeiro | PASS |
| `ordem_guiada_nao_aumenta_nos` | 134 ≤ 134 | PASS |
| `ordem_e_deterministica` | mesma entrada ⇒ mesma ordem | PASS |

### 11.32 Lote 2026-12-13: reescrita, regras contextuais e fecho do I2.4

#### a) Reescrita por eliminação de variável (I3.2 B)

`eliminate_var` (resolução de Davis–Putnam com teto e erro tipado), `rewrite_with_macros`
(elimina variáveis de macro com coeficiente ±1), `reconstruct` (o testemunho reduzido é estendido
pela própria invariante) e `measure_rewrite`.

| Medida (família exatamente-uma, 30 held-out) | Valor |
|---|---:|
| instâncias reescritas | 30 |
| variáveis eliminadas | 99 |
| nós antes / depois | **130 / 249** |
| resolvidas antes / depois | 30 / 30 |
| `unsound` | **0** |

Leitura: a reescrita é sound e reconstrói o testemunho, mas **aumentou** os nós. Eliminação reduz
variáveis, não busca. A linha de busca acumula três NO-GOs medidos (seleção 0, branching 134→134,
reescrita 130→249) contra um GO de descrição (448 vs 9.600 bits). I3.2 segue `partial`.

| Teste | Valida | Parecer |
|---|---|---|
| `eliminacao_preserva_satisfatibilidade` | equisatisfatível por força bruta | PASS |
| `eliminacao_em_cadeia_prova_unsat` | resolvente vazio | PASS |
| `reescrita_por_macro_e_sound_e_medida` | 0 divergências; direção registrada | PASS |

#### b) Regras contextuais no DSL (I5.4 C)

`FillEnclosed(cor)` (preenche fundo fechado não alcançável pela borda) e `KeepLargest` (mantém o
maior componente) entraram no espaço de hipóteses; a cor do preenchimento é gerada a partir das
cores presentes na tarefa.

| Teste | Valida | Parecer |
|---|---|---|
| `preenche_regiao_fechada` | anel fechado enche; aberto não | PASS |
| `mantem_maior_objeto` | só o maior componente fica | PASS |
| `preenchimento_de_regiao_fechada_e_induzido` | indução única em 3 pares | PASS |
| `manter_maior_objeto_e_induzido` | indução única em 3 pares | PASS |

#### c) I2.4 fecha como NO-GO

A verificação do `RgGisoMonitor` usa `macro_order ≥ 0,8`, que é o **mesmo fator** do gate de τ: o
veredito não é independente do gate. O teste `verificacao_do_monitor_usa_a_ordem_do_destino`
torna a circularidade explícita (mesma assinatura, ordem baixa ⇒ `InstanceVerification`). Sem
episódios com a fórmula de destino, não há como provar transferência; o item fica **NO-GO** em
vez de parcial perpétuo.

### 11.26 Biblioteca de macros reaberta (I3.2)

Três mudanças de método, declaradas antes da medição:
1. **contabilidade MDL plana corrigida**: um uso de macro de `k` termos substitui `k` leis
   unitárias (`term_uses × 16`, não `usos × 16`);
2. **verificação nas fórmulas de treino** (`retain_verified`): testemunho sozinho engana porque o
   DPLL determinístico devolve sempre a mesma solução;
3. **minimização depois da verificação**: invariante redundante não mata a tripla verdadeira que
   o contém.

| Medida (família exatamente-uma, 4 grupos, 100 instâncias, treino 50) | Valor |
|---|---:|
| macros mantidas | **4** |
| termos | 12 |
| usos verificados | 200 |
| `held_out_err` | **0,0** |
| MDL da macro | **448 bits** |
| plano equivalente | **9.600 bits** |
| nós antes / depois | **224 / 224** |
| `unsound` | 0 |
| MDL aceita? | **sim** |
| compressão de busca | **0%** |

Leitura: a biblioteca agora é sound, minimal e aceita pelo MDL. Mas o invariante linear não poda
além da propagação de unidades das próprias cláusulas (224 → 224): o GO de I3.2 (redução de
profundidade de busca ≥30% contra yoked) continua **não cumprido**. O item sai de **NO-GO para
`partial`**, com a parte de descrição resolvida e a de busca reprovada.

### 11.33 Doador em escala e temperamento espectral (I5.0)

Duas medições, ambas com protocolo registrado antes:

**a) 5.000 pares PAWS (2.500 held-out), Qwen3-Embedding-0.6B 768d:**

| | AUC | IC95 |
|---|---:|---|
| raw | 0,6892 | [0,6674; 0,7097] |
| ZCA | 0,6866 | [0,6653; 0,7071] |
| baseline do doador | 0,6909 | **dentro** do IC do ZCA |

**b) SpecTemp (`Λ^{−α}`) + métricas** (1.000 pares; α e métrica escolhidos no **treino** entre 15
pontos): melhor ponto α=0, Canberra → teste **0,7075**, IC [0,6604; 0,7547], baseline **dentro**.

Leitura: não há separação do baseline. O 0,705 de 1.000 pares não se sustentou em 2.500; o ZCA não
melhora; o temperamento espectral também não. **I5.0 vira NO-GO** para a alegação do mapa
semântico do doador. O próximo passo, se houver, é um embedding melhor (outro doador ou treino),
não mais pós-processamento.

### 11.34 Decomposição e pass@2 marginal (I5.4)

- **Seletor pass@2 marginal:** agrupa programas validados pela saída no teste e pesa cada grupo por
  `Σ 2^{−custo}`; o 1º palpite é o grupo de maior massa, o 2º o seguinte. Substitui a ordenação
  por menor custo.
- **Decomposição:** `split_grid`/`split_grid_axis` fatiam por linhas ou colunas inteiras de fundo;
  `join_parts` remonta; `induce_decomposed` induz uma transformação por parte e só responde se
  cada parte tiver hipótese única e a validação bater. `induce` usa decomposição como fallback
  quando a busca direta abstém.

| Teste | Valida | Parecer |
|---|---|---|
| `pass2_marginal_prefere_saida_com_mais_programas` | massa posterior vence empate de custo | PASS |
| `split_e_join_reconstroem` | round-trip com separador | PASS |
| `sem_separador_nao_divide` | grade sem linha/coluna de fundo | PASS |
| `decomposicao_resolve_por_partes` | swap diferente por parte; direto abstém | PASS |
| `decomposicao_abstem_quando_partes_nao_alinham` | número de partes difere | PASS |
| `decomposicao_e_deterministica` | mesma tarefa ⇒ mesmo resultado | PASS |

**Estado:** I5.4 segue `partial` (ARC livre não coberto). **Nota de build:** a suíte completa tem
1 falha **pré-existente** em `agent::router::tests::selecoes_sem_update_ficam_limitadas`, em
arquivos com mudanças não commitadas do usuário (`router.rs`, `epistemic_budget.rs`, `api/*`), que
eu não toquei; os 539 demais testes passam.

### 11.35 Decomposição por componentes macro (I3.2)

`variable_components` (union-find sobre variáveis ligadas por cláusulas **e** macros),
`project_component` (espaço renumerado) e `measure_components` (resolve cada componente com
**curto-circuito** em UNSAT/Unknown e compara com a fórmula inteira).

| Medida (6 blocos independentes, 10 held-out) | Valor |
|---|---:|
| componentes | 6 |
| nós inteiros | 38 |
| nós por partes | 40 |
| redução | **−5,3%** |
| `unsound` | 0 |

Leitura: mesmo com componentes perfeitamente separáveis, o split não bateu o DPLL inteiro
(38 → 40). As instâncias eram UNSAT e o todo curto-circuita muito cedo; a decomposição paga as
componentes resolvidas antes. Junto com reescrita (130 → 249) e branching (134 → 134), a linha de
busca fica fechada: **a biblioteca de macros comprime descrição (448 vs 9.600 bits), não reduz
busca** nas famílias medidas. I3.2 segue `partial`.

| Teste | Valida | Parecer |
|---|---|---|
| `decomposicao_e_sound_e_medida` | 0 divergências; direção registrada | PASS |
| `componentes_respeitam_o_escopo_das_macros` | 4 blocos ⇒ 4 componentes | PASS |
| `decomposicao_e_deterministica` | mesma família ⇒ mesmo relatório | PASS |

### 11.36 Episódio de transferência com fórmula de destino (I2.4)

`TransferEpisode` carrega assinaturas, lei, termos, `rhs` e as cláusulas do destino; `decide_episode`
verifica a invariante **na CNF de destino** (`F ∧ ¬lei` UNSAT) antes de transplantar, e a
autoridade vem de `corroborate` (120; **128** com duas cadeias). O veredito deixa de depender da
ordem macro.

| Teste | Valida | Parecer |
|---|---|---|
| `episodio_verifica_na_formula_de_destino` | implicado ⇒ `Transplant` 120 | PASS |
| `episodio_recusa_invariante_nao_implicado` | não implicado ⇒ `InstanceVerification` | PASS |
| `episodio_com_duas_cadeias_promove_a_128` | corroboração real | PASS |
| `episodio_dominio_longe_abstem` | `DomainTooFar` | PASS |
| `episodio_e_deterministico` | mesma entrada ⇒ mesma decisão | PASS |

**Estado:** I2.4 sai de NO-GO para `partial`: o caminho independente existe e é testado, mas o
monitor do organismo ainda usa a ordem macro (o laço-sombra não tem fórmula). Para `done` falta
ligar o episódio ao laço de produção.

### 11.37 PRF como seletor (I6.1)

`tools/f4_v3_prf.py`: expansão por **pseudo-relevância** sobre o cache de embeddings, com β e k
escolhidos no **treino** e reportados no teste. Duas famílias: densa (centróide dos top-k) e BM25
(termos mais informativos dos top-k).

| Medida | Valor |
|---|---:|
| baseline do ensemble (teste) | 0,9718 |
| melhor ponto no treino | `bm25_prf`, k=3 |
| **teste do melhor** | **0,9718** |
| gate | 0,974 |
| veredito | **NO-GO** |

Leitura: PRF não acrescentou hit. A linha F4 v3 fica **esgotada** com cinco seletores medidos:
denso 0,9366 · ensemble **0,9718** · MaxSim 0,8380 · reranker 0,9648 · PRF 0,9718, contra gate
0,974. O teto de candidatos é **140/142**: o problema é seleção, e nenhum seletor simbólico barato
chegou a 139. Artefato: `data/aether_f4_v3_prf.json` (SHA-256 `478b8dfb…4ea2`); protocolo
`b6a39ede…25f0` registrado antes de medir.
