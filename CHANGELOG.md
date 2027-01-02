# Changelog

Formato baseado em [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/).
Versionamento: semântico; linha ativa `0.9.x` (ver `Cargo.toml`). `1.0.0` só com sanção HITL explícita.

## [Unreleased]

## [0.9.20] - 2027-01-02

### Adicionado

- **Pré-registro e promoção do estimador E1 (Platt2 + temperature scaling):**
  `docs/PREREG_E1_PROMOCAO_2027-01-01.md` (congelado antes da corrida;
  SGDB `md/L3/mcp/1798843814110000`). Sonda `sonda_e1_ood_2feat_ece_cal`
  executada com **GO** (ece_test_T=0.0491 ≤ 0.05, manifesto OOD; artefato
  `target/e1_ood_2feat_ece_probe.json`). Alternativa conformal rejeitada pelos
  dados (false_act=56/60 em `e1_threshold_probe.json`).
- **Scorecard de expiração v2 (`aether.expiry_scorecard/2`):** visibilidade
  aditiva, nenhum limiar alterado. `E1_external` (SATLIB uf20-91, custo
  22,80→11,12 nós, 100/100, 0 flips) entra na linha externa; nova seção
  `real` mede `E1_real` em tarefa L2 Wikidata + gerador Qwen 2.5 1.5B
  (protocolo congelado `tools/expiry_e1_real.py`) e marca `E2_real`/`E3_real`
  PENDENTES (instrumento ausente); `expired` agora exige `real_ok` além de
  core/externas e da flag `--real-tasks` — a linha real fica visível na mesa
  (buraco de disciplina da v1 fechado). Nota datada em
  `docs/QUASI_QI_EXECUCAO_2026-12-16.md` §4. Re-corrida E1 real no head
  `2eabf38` (2027-01-02, meta sha256 `3c2e5c87…`, authority 120): gain 0,032,
  acerto 0,21→0,02, 9/200 resolvidas, 5 falso-act, precisão resolvida 0,444 →
  `e1_go=false` (NO-GO decisivo, consistente com a corrida anterior).
- **Verificação E2E das modalidades T-OCR/T-STT/T-VIS (Pedra 5):** check e
  build com `--features "agent ocr speech vision"` OK; smoke real com sidecars
  Python mock (texto via stdout, conf honesta — 0.0 sem `AETHER_*_CONF`,
  valor declarado respeitado), PII deny no texto extraído, `sanitize_ref`
  bloqueia metacaractere em ref (W1), erro honesto "enabled sem backend"
  quando falta `AETHER_*_CMD`, caminhos off-honestos 3/3. Encanamento T11
  (`ModalConfig`: env+feature, binário concreto sem shell, timeout, stdout
  limitado) validado ponta a ponta.
- **Gate de capacidades `caps` (lições do marrow, sem migração):**
  `data/caps_manifest.json` + `tools/caps_gate.py` (`docs/CAPS.md`): scanner
  de tokens por módulo com partição por prefixo mais longo, strip de
  comentários (ciente de char literals e raw strings), cobertura fail-closed
  de todo `.rs` sob `src/` (arquivo sem dono = erro), exceções justificadas
  por módulo e allowlist de DLLs (PE); selftest 9/9, modo `enforce` limpo
  (0 violações) e já ligado no CI
  (`caps-gate` no Linux + check PE em `aether-organism.exe` no Windows).
- **Planner de arena por liveness (`core::arena`, feature `arena` off por
  default):** scratches `u`/`raw`/`h` do `ClosedLoopOrganism` em slabs
  planejadas por interval coloring (gate congelado em
  `docs/ARENA_PLANNER_GATE.md`: PASS nos critérios 1–4, 5º por ruling
  pré-existente). T0 sob arena: 227.460 B, 0 alocações no caminho quente;
  golden bit-idêntico ao caminho owned. Economia de aliasing zero nesta
  configuração (esperado) e bench +2,9% medido — valor v1 é o mecanismo
  provado (10 unitários + propriedade 200 decls), não ganho imediato.

### Alterado

- **Gate E1 (`tests/e1_e3_curriculum_gate.rs` + `src/agent/edge_gate.rs`,
  port 1:1):** estimador Platt 1-feature → Platt2 2-feature (score+margin) +
  temperature scaling (grade T∈[0.05;5.00] passo 0.01, NLL só na calibração);
  tau = max p_T OOD cal + 1e-6 **sem piso 0.5** (variante pré-registrada).
  Limiares inalterados. Artefato `aether.edge_gate_expiration/3` com campo
  `temperature`. **Resultado consolidado (NO-GO honesto, corrida única):**
  ECE 0.2045 → **0.0247** (≤0.05 ✓), OOD_rej 0.983 (≥0.95 ✓), support 0.983 ✓,
  **false_act 2 → 1 (≠0 ✗)** e `ood_reject ≥ raw_reject−ε` falha (0.983 < 1.000);
  E2/E3 intactos (50/50, unsound=0, redução 86.4%). Expiração LLM segue não
  provada; pendência false_act exige novo pré-registro (nenhum limiar afrouxado).
- **Estado Onda 0 / N6 atualizado (documentação):** `docs/EVIDENCE_TABLE.md`
  (Q3 destravado: redução 0,75 ≥ 0,50; corrida G1-G7 2027-01-01T23:35Z com
  21/21 checks, floors 18/19, único FAIL honesto `t2_multihop_p50_ms`
  78,57/84,04 > 50 ms — latência debug ruidosa, ambas as corridas registradas)
  e nota de estado 2027-01-01 na ESTRADA M2
  (`docs/ESTRADA_MESTRE_AGI_2026-12-19.md`): W-13 alinhado pela emenda do
  prereg; probe OOF NO-GO acumulado (r4: a1_solved 48-50/50, compressão abaixo
  do piso 0,50).

## [0.9.19] - 2027-01-01

### Adicionado

- **Fronteira `LanguagePort` (ataque à fronteira LP):** decisões D1–D5
  implementadas com gate de expiração E1∧E2∧E3 congelado antes da corrida.
  - D1: `src/agent/task_parser.rs` como parser principal (PEG, 5 regras +
    delimitadores " de "/" do "/" da "/" dos "/" das ", `strip_article`,
    inversão subject/relation para `qual `) com `ParserPort` (C1) como fallback.
  - D2: comando `gate` na CLI `aether-agent` e flag `--gate` em `aether-edge`:
    4 seeds fixas (42/123/456/789), baseline LLM-only vs híbrido
    `ParserPort→LlmPort`, artefato JSON.
  - D3: calibração de confiança em `src/agent/language.rs::analyze` —
    `cover_factor` com OOV → `confidence=0.0` (abstenção honesta) e
    `ABSTAIN_CEILING=0.49` mantido.
  - D4: mapeamento `Fact → Goal` via `Goal::fact` (contrato inalterado).
  - D5: geração `LanguagePort::generate` ancorada em `Claim`s
    (`fonte/auth/conf`), novos intents `explain`/`summarize` sem LLM no default.
- Design: `docs/superpowers/specs/2027-01-01-languageport-frontier-design.md`
  e plano de implementação `...-implementation-plan.md`.
- **Gate de expiração E1∧E2∧E3 — artefato NO-GO honesto (motor = harness
  congelado):** por decisão do dono, `aether-agent gate` foi alinhado ao
  protocolo congelado de `tests/e1_e3_curriculum_gate.rs`, portado 1:1 em
  `src/agent/edge_gate.rs` (E1: borda semântica sintética Platt+τ+ZCA-cache;
  E2/E3: currículo 10 famílias × 5 rounds com leis; critério imutável,
  probe ≠ gate). Medição real (run_id `18f6c4036560bcb0`, seed `0xE12026`,
  sem_dim 1024): **E1 falha** — ECE=0.2045 (> 0.05) e `false_act=2`
  (OOD_rej=96,7% ≥ 95% passa; comparador cru rej=100%); **E2/E3 passam** —
  candidatos Q1 42,5 → Q5 5,8 (controle 42,5 → 42,5), redução 86,4% (≥ 30%),
  `unsound=0`, `law_updates=50`, contradições 0. Veredito consolidado:
  **NO-GO** — a expiração da dependência do LLM de borda **permanece não
  provada** (`docs/QUASI_QI_PLANO_2026-12-16.md:32`); nenhum limiar afrouxado.
  Artefato versionado: `target/edge_gate_expiration.json`
  (schema `aether.edge_gate_expiration/2`,
  `engine="e1_e3_curriculum_gate/1 (harness congelado, protocolo 1:1)"`).

### Verificado

- `check --lib --features "agent"` e `check --bin aether-edge --features "m1,m2,m3,m5,multi_agent"` → exit 0 (toolchain GNU).
- Suíte completa: 710 lib + todos os gates de integração OK, exceto
  `e8_mackey_glass` em **debug** (13650 pps ≤ piso 20000; passa em release com
  220643 pps — limitação de hardware, invariante físico intacto).
- Testes de IA (gates de integração): 16/16 verdes
  (`cic_abstain_gate` 1, `e2_logic_gate` 5, `language_port_gate` 9,
  `multihop_i52_gate` 1).
- As 8 constraints permanecem intactas.

## [0.9.18] - 2027-01-01

### Adicionado

- **Fase 5+ (sensores reais + dashboard tempo real + integração edge):** módulo
  `src/core/multi_agent.rs` (P2P UDP com `PhasePacket` de 40 B, `SensorPhaseSample`,
  `KuramotoAgentNode`, `MultiAgentP2P`, slots fixos de peers, `drain_rx` até
  `WouldBlock`), `src/platform/edge_bridge.rs` (`EdgeFrame` de 48 B com magic
  `AEDE` + CRC-32 IEEE, `EdgeBridge` com `HostTransducer` calibrado e publicação
  atômica de `target/aether_edge.bin`/`.json` a cada 250 ms),
  `src/dashboard/edge_view.rs` + aba `Edge 5+`, CLI `src/bin/aether_edge.rs`,
  feature `multi_agent` e bin `aether-edge`.
- Documentação de release: `docs/RELEASE_v0.9.18.md`.

### Corrigido

- **~30 erros de compilação pré-existentes** revelados pela toolchain
  `stable-x86_64-pc-windows-gnu` (antes mascarados pela ausência de `link.exe`
  MSVC): `core_topology.rs`, `gpu/mod.rs`, `spsc_ring.rs`,
  `wave_interference.rs`, `silicon_entropy.rs`, `sindy_jit.rs`,
  `task_parser.rs`, `agent/mod.rs`, `working.rs`, `transport.rs`,
  `job_object.rs`, `seq_lock.rs`, `platform/mod.rs`, `core/mod.rs`,
  `dashboard/mod.rs`, `bin/aether_dashboard.rs`.
- `MultiAgentP2P::drain_rx` trata `ConnectionReset`/`ConnectionRefused`
  (ICMP UDP `WSAECONNRESET`) como não-fatal; `seq_lock.rs` evita estrelamento
  do leitor no teste concorrente.

### Verificado

- `check --lib --bins --tests` e `check --all-targets --features "jepa_donor dashboard multi_agent"` → exit 0.
- `test --lib` → 710 passed; `test --lib --features ...` → 756 passed.
- P2P real (2 nós, 3 s, 60 Hz): `order_parameter ≈ 0,99915`, `sync_achieved=true`, 177 ticks.
- `e8_reservoir_gate` em release: 1.000.000 amostras, NRMSE 0,00002429, pps=220643 → PASS.
- As 8 constraints permanecem intactas; versão permanece `0.9.x` (1.0.0 só com sanção HITL).

## [0.9.17] — 2026-12-30

### Adicionado

- **Adequação Symthaea→AETHER (F0–F2 lab):** Evidence Table canônica
  (`docs/EVIDENCE_TABLE.md`), plano
  (`docs/ADAPTATION_SYMTHAEA_AETHER_2026-12-30.md`), gate
  `t0_no_sgdb_io_gate`, `scripts/evidence_table_check.ps1`, harness lab
  HDC↔FHRR e commitment F2 (`lab/sim/zkp_transition_attest.py`; ZK real =
  F2b + allowlist HITL). Cascata: CI `symthaea-adapt`, Onda 0 G6+check soft,
  hub `lab_fork_view`, `scripts/symthaea_adapt_smoke.ps1`,
  `docs/OPERATOR_SHORTHAND.md` (`a/mm/d/v/c/p`).

## [0.9.16] — 2026-12-25

### Corrigido

- **SleepCycle:** semeadura só quando o episódio `accepted > 0` (1 ep/`run_once`);
  lote misto não aliasa `origin_key` ruidosa em `sleep/law/{family}`;
  `working_seeded > 0` reporta `max_authority = 120`. Gate C4/C4b GO
  (`docs/SLEEP_HIER_MOE_CLOSE_2026-12-25.md`).

### Adicionado

- **Leitor de produção `HierMoeStatus` (default-off):** `from_env_with` /
  `as_tomada_lite`; trio `t_moe_hier`; `/props` + telemetria `T-MOE-HIER`.
  `may_enable` / roteamento MoE intactos até artefato A5; sem chave
  `PolicyMemory` (só `AETHER_HIER_MOE` + feature + medida).

## [Unreleased — acervo pré-0.9.16]

### Adicionado

- **Custo de lei instrumentado e E1 endurecido (`law_pruning`):**
  `observe_counted`/`verified_on_counted` (sondas, checagens e nós),
  `measure_curriculum_arms` (plano/lei/yoked/fresh por episódio) e critério
  estrito (empate com controle = NO-GO). `curriculum_harness` schema
  `aether.curriculum/4` mede mediana/média/p90, pareado e custo separado:
  3-SAT plantado n=24 com 45 SAT + 12 UNSAT held-out, lei mediana 9 vs plano 18
  e yoked 15; fresh empata em busca (9) mas custa 70.398 vs 24.665 nós;
  break-even do treino 16,6 instâncias; 0 falso-act/unsound. Coloração 3 cores
  (12 nós) NO-GO, pareado total lei×yoked 5/0/7. Detalhe em
  `docs/LLM_EDGE_ABLATION.md` §5.1.1.
- **Invariantes lineares com controles (`measure_invariant_arms` +
  `examples/invariant_arms_probe.rs`):** biblioteca durável, yoked, fresh e
  plano na família exatamente-um (8 grupos, n=24, held-out 6). A busca empata em
  `10,0` nos quatro braços, mas a biblioteca confirma 48 aplicações contra 0 do
  yoked; o CNF já propaga a cardinalidade. Custo de verificação 33.588 (lei) vs
  11.615 (yoked) vs 260.527 (fresh, 13.800 checagens). `0 unsound`,
  determinístico → NO-GO de busca, documentado em §5.1.2.
- **Transferência G-ISO com controles (`examples/transfer_arms_probe.rs`):**
  20 leis aprendidas em A, projetadas em 10 instâncias held-out de A. Busca
  mediana 7 (transferida) vs 13 (plano) vs 11 (yoked) vs 7 (fresh); pareado
  transferida×yoked 10/0/0 e ×fresh 0/10/0; 195/200 leis confirmadas, 0 unsound.
  Custo total 2.980 vs 3.057 (yoked) vs 8.806 (fresh). Busca estrita NO-GO,
  custo total GO → §5.1.3.
- **P5 com subgoal contínuo (`LatentWorld::plan_hierarchical_subgoal`):** o
  nível grosseiro escolhe um ponto na reta `z + t·(goal − z)` em vez de
  macro-ações repetidas. No harness P5, sucesso 36,5→100% (descompasso 0),
  20→99% (1,0) e 9,5→44,5% (2,0). Abstenção calibrada pelo resíduo online do
  prefixo (isotônica treino/teste): ECE 0,1621→0,0338, cobertura 79,6% com 3,3%
  de falhas no teste. `data/aether_p5_planner.json` schema 3.
- **Sonda P5 no host incorporado (`examples/jepa_planner_probe.rs`):** mundo
  latente 2D identificado por mínimos quadrados do `HostTransducer` real, ação =
  threads ocupadas, plano de 3 passos executado no hardware. Planejador 7/9 alvos
  vs 9/9 do baseline estático em três execuções; sem vantagem de planejamento.
  Artefatos `data/aether_jepa_planner.json` e `..._samples.csv` (T2-probe).

### Corrigido

- **Reconciliação documental (`NOGO_E_DIFICULDADES_QUASI_QI_2026-12-08.md`):**
  escada de autoridade real (96/120/128/200/255, sem nível 60); CEGAR remedido
  em 784 vs 248 nós (n=16) e 3.838 vs 692 (n=32), superseding 712/716/3.312;
  `data/l2_wikidata.jsonl` = 478 fatos/382 perguntas (os 399/398 eram a coleta
  original).
- **Probe Tema 4 (GPU):** seletor opt-in `AETHER_GPU_ADAPTER` para medir iGPU e
  dGPU na mesma máquina (helper único entre `device_with` e `caps_with`).
  Causas raiz medidas: o custo por blocos é afim com overhead fixo de submit
  (prever `4·t(1)` superestima ~40–45%), e o item 4.2 comparava o p99 de uma
  única rodada. O relatório passa a trazer legado, mediana e **afim held-out**
  (4,4% · 6,9% · 10,1%, limite 15%) e o p99 por mediana de 5 rodadas
  (híbrido 3,06 < streaming 3,91 ms; speedup 1,98×). Nenhum limiar mudou.

## [0.9.14] - 2026-12-18

### Adicionado e Fechado (Onda 0 — Pós-Token, M0–M4)

- **Estrela Norte e congelamento HITL (`M0`):** `docs/ESTRELA_NORTE_NOTOKEN.md`,
  `docs/ADR_POST_TOKEN.md` e `docs/ONDA0_FECHAMENTO_2026-12-18.md` congelam
  identidade `Q1=c` (assistente pessoal estruturado), trilho `Q3=todas`
  (`T1+T2+T3` sem LLM) e pisos **Opção B — Equilibrada**. `1.0.0` permanece
  bloqueada sem sanção HITL explícita (`x-aether-hitl`).
- **Suíte congelada G1–G7 (`StrictFloors`):** `scripts/onda0_g1_g7.ps1 -StrictFloors`
  fechada com **20/20 checks PASS**, **19/19 pisos B PASS**, **0 FAIL**,
  **0 MISSING** e **`onda0_ready = true`** (todos os gates `G1–G7` em `DONE`).
- **Roteiro Q3 notoken (`M2`) e aprendizado verificado (`G4`):** `tests/onda0_q3_roteiro.rs`
  e feedback verificado no `aether-agent` (`q3_candidate_reduction_g4 = 0.75`,
  `q3_workflow_success_rate_t3 = 1.00`, `false_act = 0`, `llm_used = false`).
- **Demo hub `aether-dashboard` (`M3`/`M4`):** painel `Demo Onda 0 — Roteiro Q3 notoken`
  na aba `Testes IA` validado em smoke interativo real (`job · Done`, fila `T-HITL`
  atualizada ao vivo).

## [0.9.13] - 2026-12-18

### Corrigido e Endurecido (auditoria adversarial Ondas 1–3 + pacote pré-commit 1–7)

- **Decisões HITL registradas** em `docs/AUDITORIA_ADVERSARIAL_2026-12-18.md`:
  `255` HITL em ambos os canais (API + MCP, `put` default `120`), CVE via `cfg`
  serial (sem upgrade `dalek`), cap `remember <= 120` sem HITL, multicast LAN e
  Searx `search.lumy.live` mantidos.
- **Pacote pré-commit 1–7:** `deps_gate.py` + `dependency_allowlist.json` + CI
  serial, Job Object no Windows (`src/platform/job_object.rs`), hardening de
  `fs.rs`/`http.rs`/`api`/`sgdb` e migração de `tests/agent_learn_gate.rs` para
  `AETHER_SGDB_SERVER_BIN` (`#[ignore]`).

### Corrigido (auditoria 2026-12-16 - Ondas 1-3)

- **Autoridade server-side** em `verdict`/`decision`: o corpo só declara; `Act`,
  `effective_authority >= 128` e recibos só com autoridade derivada no servidor
  (HITL → 255; token/edge → 120; anônimo → 0).
- **HITL fail-closed** em `remember`/`forget`: `>= 200` exige o segredo do
  servidor; `local_trust` (default `false`) só nas rotas de ledger em loopback.
- **`SharedFrame`** com seqlock atômico e escritor único (sem data race nem
  reset de sequência); fora do Windows, `Unsupported` explícito.
- **Outbox** troca `.tmp`/`.bak` sem janela de perda; **sandbox** abre sem
  seguir symlink e lê com cap de 1 MiB; **backend** escreve stdin em thread com
  timeout; parser JSON único rejeita chave duplicada.
- **`tests/properties_gate.rs`**: 16 testes determinísticos; achou e corrigiu
  um escape de sandbox no Windows por prefixo de unidade (`a\C:\con/b` →
  `C:con\b`).

### Adicionado

- **Laboratório QUASI-QI** (`src/quasi_qi/`, `T2`): 2-SAT certificado com núcleo minimal,
  guarda HITL da F4 v3, MDL de duas partes para macro-invariantes, arena de indução com
  abstenção, linhas de gate E1/E2/E3 e oráculo CPU determinístico do kernel de Langevin em
  lote. **53 testes novos**; `examples/quasi_qi_run.rs` grava
  `data/aether_quasi_qi_report.json`.
- **`docs/QUASI_QI_PLAN_2026-12-09.md`** (plano em fichas Tema/Item/Subitem) e
  **`docs/QUASI_QI_EXECUCAO_2026-12-09.md`** (parecer por item e por teste).
- **`docs/QUASI_QI_DECISOES_2026-12-09.md`**: os 11 caminhos aprovados para os itens
  parciais/bloqueados, com GO/NO-GO por item. Nenhuma decisão autoriza 255 automático;
  F4 v3 segue dependente de sanção HITL e A5 segue off.
- **PID de temperatura** (`src/quasi_qi/pid.rs`) e **candidato→verificador**
  (`src/quasi_qi/verify.rs`): 13 testes novos, ainda no oráculo CPU e fora do T0.
- **Oráculo block-Gibbs** (`src/quasi_qi/gibbs.rs`): grafo de fatores, enumeração
  exata da condicional (k ≤ 12) e traço por varredura; 10 testes, incluindo a
  conferência da distribuição de Boltzmann exata em bloco completo. O kernel
  WGSL segue pendente.
- **Laço-sombra do RG** (`src/quasi_qi/rg_shadow.rs` + `ClosedLoopOrganism::run_with`):
  RG `64→16→4` a cada N quadros no binário do organismo, publicando ordem,
  assinatura e decisão `Cite`/`Abstain` com autoridade ≤120; 10 testes. O
  `step_into` do T0 não mudou.
- **G-ISO como caller auditado** (`src/quasi_qi/giso.rs` + `RgGisoMonitor`):
  verificação por instância antes de transplantar, autoridade 120 e 128 só com
  duas cadeias independentes (nunca 255); 12 testes. No organismo mediu
  0 transplantes / 18 abstenções com distância 0,410 > τ = 0,25 e 0 falso-act.
- **Arena ARC-like tipada** (`src/quasi_qi/arc.rs`): grade binária parcial → CNF
  (pistas + equivalências de simetria) → DPLL do núcleo → testemunho → grade,
  com validação em pistas reservadas, unicidade e abstenção tipada; 11 testes,
  0 resposta errada em 60 tarefas. É o recorte de restrição exata, não ARC livre.
- **Benchmark externo DIMACS/SATLIB** (`src/quasi_qi/dimacs.rs` +
  `examples/dimacs_bench.rs`): adaptador DIMACS com erros tipados e runner
  SAT/UNSAT/`Unknown`/nós; 12 testes. Corpus `uf20-91` versionado em
  `data/external/satlib/` (5 instâncias, README + SHA-256). Medido: 5 SAT,
  0 UNSAT, 0 unknown, 123 nós; artefato `data/aether_dimacs_external.json`.
- **Curva de currículo com yoked** (`measure_curriculum_yoked` em
  `law_pruning` + `examples/curriculum_curve.rs`): séries por episódio dos três
  braços e tamanho da biblioteca; 5 testes. Medido: cauda **7,30** (lei) vs
  **11,90** (sem) vs **9,30** (yoked), 0 inversões → **GO**; artefato
  `data/aether_curriculum_curve.json`.
- **ZCA com guarda de posto** (`src/quasi_qi/zca.rs`): branqueamento simétrico
  por Jacobi, recusa tipada de corpus rank-deficiente e regularização `ε`;
  10 testes. **Correção:** `data/l2_wikidata.jsonl` tem 861 linhas mas só
  **478 fatos** (`kind=fact`) — abaixo de 768. Com o doador
  Qwen3-Embedding-0.6B (768d, Apache) e split held-out de 1.000 pares PAWS:
  AUC **raw 0,7050** vs **ZCA 0,6928** (IC do ZCA cobre 0,6909) →
  **INCONCLUSIVO**. Artefatos `data/aether_zca_corpus.json` e
  `data/aether_zca_donor.json`; probe `tools/zca_donor_probe.py`.
- **Probe F4 v3 (essência)** (`tools/f4_v3_probe.py`): Qwen3-Embedding-0.6B no
  conjunto congelado v2 com ouro por arquivo; melhor variante **0,9366** (denso
  com instrução) contra gate **0,974** → **NO-GO**. O teto mostra que a união
  BM25+dense top20 contém o gold em **140/142**: o gargalo é reranking, não
  embedding. Artefato `data/aether_f4_v3_probe.json`.
- **Ensemble barato (F4 v3)** (`tools/f4_v3_ensemble.py`): pesos escolhidos no
  treino e reportados no teste; melhor **0,9718** (dense_instr 0,8 + BM25 0,2),
  **1 hit** abaixo do gate 0,974; baselines no teste: denso 0,9437, BM25 0,8732,
  RRF 0,9014. Artefato `data/aether_f4_v3_ensemble.json`.
- **MaxSim (F4 v3)** (`tools/f4_v3_maxsim.py`): late interaction sobre os
  estados de token do Qwen3 na união top20; **0,8380** de hit@5 (23 misses) →
  **NO-GO**, abaixo do denso pooled (0,9366) e do ensemble (0,9718). Artefato
  `data/aether_f4_v3_maxsim.json`.
- **Reranker cross-encoder (F4 v3)** (`tools/f4_v3_rerank.py`): Qwen3-Reranker-0.6B
  sobre o ensemble top10 (teto 141/142); hit@5 **0,9648** vs 0,9718 do ensemble →
  **NO-GO**. 28 min em CPU; iterar mais variantes exige runtime GPU.
- **E1 externo (SATLIB uf20-91)** (`examples/dimacs_curriculum.rs`): 100
  instâncias externas, três braços; cauda **11,12** (lei) vs **22,80** (sem) vs
  **12,16** (yoked), 0 inversões → **GO** (−51,2%). Primeira validação externa do
  instrumento E1; artefato `data/aether_e1_external.json`.
- **E2 externo com varredura de suporte** (`examples/dimacs_transfer.rs` +
  `measure_transfer_with_support`): 20 A, B isomórfico e controle de 20
  distintas. Suporte 0,9 (default) = 0 leis/0%; 0,5 = 12 leis/**51,2%**;
  0,0 = 40 leis/**54,7%**; **0 falso-act** em todos. O filtro 0,9 é o bloqueio
  externo; o default não foi alterado (decisão separada). Artefato
  `data/aether_e2_external.json`.
- **E3 externo (calibração)** (`tools/f4_v3_selfmodel.py`): confiança da
  recuperação nos pares PAWS; ECE bruto 0,2238 → calibrado **0,1089** (>0,10) e
  arrependimento guiado = fixo (**17 vs 17**) → **NO-GO**. O E3 interno era
  proxy otimista; I1.3 passa a `partial`.
- **E3 v2 (recalibração pré-registrada)** (`tools/f4_v3_selfmodel_v2.py`):
  temperatura/beta/isotônico, escolha por log-loss de treino; isotônico escolhido
  com ECE **0,053** e arrependimento **16 < 17** → **GO**, mas ganho de política
  marginal (38 vs 37; oráculo 54). I1.3 volta a `done` com a ressalva.
- **Arena de objetos (I5.4)** (`src/quasi_qi/objects.rs`): componentes conexos +
  adjacência 8-vizinha viram grafo; 2-coloração com pré-coloridos resolvida pelo
  DPLL do núcleo, com unicidade, validação e abstenção; 9 testes. Contagem de
  objetos segue fora.
- **Biblioteca de macros reaberta (I3.2)**: MDL plano corrigido
  (`term_uses × 16`), verificação nas fórmulas de treino e minimização
  pós-verificação; na família exatamente-uma (100 instâncias) manteve **4
  macros** com `held_out_err` 0 e MDL **448 vs 9.600 bits** → aceita. Mas nós
  **224→224**: sem compressão de busca. Sai de NO-GO para `partial`.
- **Contagem exata na arena de objetos (I5.4)**: contador sequencial de Sinz em
  3-CNF para `exatamente k`, com auxiliares e at-most/at-least; 4 testes
  (incluindo C(4,2)=6 conferido por força bruta). Regras locais de ARC seguem
  fora.
- **Seleção de abstrações por custo de busca (I3.2)**: `select_by_search_cost`
  escolhe macros por Δnós em validação; na família estrutural escolheu **0**
  (nenhuma paga a busca), coerente com o MDL aceitar e os nós não caírem.
- **Verificador independente e regras locais (I5.4)**: `verify_{binary,color,objects}`
  rechecam sem DPLL; `GravityDown` e `MajorityNeighbor` entram no DSL da arena;
  8 testes.
- **Prior MDL e seletor pass@2 (I5.4 A)**: `Program` composicional (≤2), custo
  MDL e seletor que devolve a moda + o mais provável discordante; 6 testes. Na
  suíte, pass@2 ≥ pass@1; caso construído mostra pass@1 perdendo e pass@2
  cobrindo.
- **Macro como heurística de ramificação (I3.2 B)**: `Dpll::with_order` e
  `branching_order` por participação em invariantes; na família estrutural
  **134→134 nós** (sem ganho). 4 testes; I3.2 segue `partial`.
- **Reescrita por macro (I3.2 B)**: `eliminate_var` (Davis–Putnam com teto) +
  `rewrite_with_macros` + reconstrução pela invariante; sound (0 divergências),
  mas nós **130→249** na família estrutural. Eliminação reduz variáveis, não
  busca.
- **Regras contextuais (I5.4 C)**: `FillEnclosed(cor)` e `KeepLargest` no DSL
  da arena; 4 testes de aplicação e indução.
- **I2.4 fechado como NO-GO**: a verificação do monitor usa a mesma ordem macro
  do gate de τ; sem fórmula de destino não há prova de transferência.
- **Doador em escala e SpecTemp (I5.0)**: 5.000 pares PAWS → raw **0,6892**,
  ZCA **0,6866** (IC cobre 0,6909); SpecTemp/Canberra no melhor ponto de treino
  → teste 0,7075 (IC cobre). Sem separação do baseline: I5.0 vira **NO-GO**.
- **Decomposição e pass@2 marginal (I5.4)**: `split_grid`/`join_parts` por
  linhas/colunas de fundo e `induce_decomposed` (resolve cada parte e remonta);
  o seletor pass@2 passou a usar a massa posterior por saída (`Σ2^{−custo}`),
  não só o menor custo. 6 testes; a decomposição resolve tarefas com
  transformação diferente por parte.
- **Decomposição por componentes macro (I3.2)**: `variable_components`,
  `project_component` e `measure_components` com curto-circuito em
  UNSAT/Unknown; 6 blocos independentes → **38 nós inteiros vs 40 por partes**
  (−5,3%), 0 `unsound`. Sem ganho de busca: a linha de busca fica fechada.
- **Episódio de transferência com fórmula de destino (I2.4)**: `TransferEpisode`
  + `decide_episode` verificam a lei na CNF de destino antes de transplantar;
  autoridade 120/128 por corroboração; 5 testes. I2.4 sai de NO-GO para
  `partial`.
- **PRF como seletor (I6.1)**: expansão por pseudo-relevância (densa e BM25)
  com β/k escolhidos no treino; teste **0,9718**, igual ao ensemble → **NO-GO**.
  Linha F4 v3 esgotada com cinco seletores medidos.
- **M5 denso como caminho T2 opt-in** (`src/quasi_qi/m5_dense.rs` +
  `examples/m5_dense_t2.rs`): `AETHER_M5_DENSE=1` liga o recall denso; default
  off; 9 testes. Medido: **128 padrões** em D=160, erro **0,0000 rad**, recall
  true; honeycomb 81 com bacia **0,00** (problema aberto, registrado). O A5
  permanece **off**; o flip do default é decisão HITL separada.
- **Kernel WGSL de Langevin** (`src/core/gpu/langevin.rs` + `langevin.wgsl`,
  feature `gpu`): um workgroup por partícula, RNG contra-campos e referência CPU
  do mesmo algoritmo; **7 testes** na RTX 3050 (diff 2,05e-7). Medido: GPU
  **2,859 ms** vs CPU **20,897 ms** = **7,3×**; candidatos da GPU → verificador:
  64 = 18 certificados + 46 refutados, **0 unsound**. T2, nunca T0; artefato
  `data/aether_langevin_gpu.json`.
- **CBF do laço-sombra, banco de fontes G-ISO e calibração de τ** (`RgCbf` e
  `RgGisoMonitor` em `rg_shadow`, `calibrate_tau` em `giso`,
  `examples/rg_calibration.rs`): 7 testes. Medido com desenho **pareado** de
  **10 pares** no organismo: Δ p99 mediano **−21 µs** (limite +50), CBF **0**
  violações (máx 0,742/100 µs), sombra **0,546 µs/quadro**; τ calibrado =
  **no_go** (0,000) com 202 pares (distância 0,213/0,348/0,521) porque em todo τ
  com ≥8 pares há destino que falha a verificação. **I2.1 GO**; I2.4 segue
  `partial`. Com 4 pares o Δ oscilou entre −69 e +177 µs: ruído, não GO.
- **Arena multicor (3 cores)** (`src/quasi_qi/arc.rs`): exatamente-uma cor por
  célula em 3-CNF puro, simetria HFlip/VFlip/Rot180 e o mesmo laço de
  testemunho/unicidade/validação; 9 testes novos (20 no total), 0 erro na suíte
  multicor. Objetos e contagem de ARC continuam fora.

### Medido

- **E1 0,3866** (probe release: 15,50 → 8,10), **E2 0,3538** (163 → 83, 0 falso-act),
  **E3 ECE 0,0271** (arrependimento 8,4/42,6 vs 240,0 da política fixa).
- Arena **120/120** corretas com **0 erro**; 2-SAT UNSAT com núcleo de 4 cláusulas sound;
  partícula do lote idêntica à execução isolada.
- Biblioteca de macros **recusada** pelo MDL (885,3 vs 16,0 bits) → **NO-GO** registrado.
- F4 v3 **bloqueada** sem sanção HITL; suíte completa **394/394** (66 no
  laboratório quasi-QI).
- **PID** de temperatura: energia média **−1,125** vs **−0,3125** da temperatura
  fixa no mesmo orçamento; **verificador**: 8 candidatos = 4 certificados + 4
  refutados, 0 unknown, **0 unsound**, 51 nós de DPLL.

## [0.9.12] - 2026-12-16

### Adicionado

- **Segmentador aprendido de bytes** (`src/agent/byte_flow.rs`): classificador
  logístico online (`LearnedSegmenter`) treinado por sinal auto-supervisionado
  de capacidade (juntar custa mais que as metades), com corte pela fronteira
  mais cedo acima de `0,5`. Gate `byte_flow_learned_gate` cobre cobertura,
  janela, exatidão de decodificação e determinismo.
- **Laço incorporado** (`src/agent/embodied.rs`): `ObservationModel`
  (`y = H z + ruído` gaussiano determinístico) e `EmbodiedLoop`
  (percepção → previsão → correção normalizada → plano → CBF → ação), com
  `EmbodiedReport` de erro de tarefa e de estimativa. Gate
  `embodied_latent_gate` **3/3**: percepção leva ao alvo dentro de `V ≤ Vmax`,
  sem percepção a estimativa derruba (0,575 vs 0,027) e o laço é determinístico.

### Medido / NO-GO

- **ByteFlow real: NO-GO.** Varredura preservada de 48 cenários (2 pares de
  seeds × 6 pares `(lr, épocas)` × 4 faixas): **0 vitórias** do aprendido sobre
  o corte fixo. O codec de átomos independentes por `(byte, posição)` não tem
  estatística entre bytes; fronteiras linguísticas são invisíveis por
  construção. O ByteFlow de verdade exige embeddings de byte aprendidos.
- **D incorporado: GO na semente.** O domínio é um integrador amortecido com
  atuador discrepante, não um simulador/robô; a interface (observação → filtro
  → plano → CBF) é a mesma que um domínio real consumiria.

## [0.9.11] - 2026-12-16

### Adicionado

- **E1 com conjunto OOD declarado (sonda).** `data/e1_ood_manifest.json`
  congela, antes da corrida, as classes OOD (`random_latent`, `uniform_noise`,
  `foreign_concept`, `amplitude_x2`, `heavy_noise`) com seed e amostras. A
  sonda `sonda_e1_ood_declarado` (em `tests/e1_e3_curriculum_gate.rs`) lê o
  manifesto, grava o hash, calibra Platt/limiar na metade de cada classe e mede
  rejeição por classe e taxa de suporte na outra metade, produzindo
  `target/e1_ood_probe.json`. Sonda não promove nada.

### Medido

- Manifesto `e10f3d9d…`: `tau=0,6694`, rejeição **100%** em todas as 5 classes
  declaradas, **suporte 0,000** (o limiar derivado do OOD declarado rejeita
  também todo dentro-da-distribuição) e ECE 0,1484. O gate E1 original segue
  NO-GO (ECE 0,2045 · rejeição 0,967 · falso-ato 2 · suporte 0,983).

## [0.9.10] - 2026-12-16

### Adicionado

- **Supervisor de spawn da mitose** (`spawn_children` em
  `src/platform/mitosis.rs`): materializa o plano com um filho real por shard
  (thread própria, `ScopeId` próprio, `N=64` do núcleo), recebe a fatia
  determinística de fatos e reconcilia os `DraftRecord`s no ledger multi-valor
  (`FusionLedger`): `(scope, key, layer)` identifica o valor, a mesma chave em
  filhos diferentes coexiste, e só um payload diferente no **mesmo** escopo
  supersede o anterior (guardando o *gist*). `SpawnReport` traz filhos, fatos,
  registros, entradas novas, supersedidos, escopos e se cada filho cabe na L2.
- Testes de mitose **5/5**: spawn determinístico com escopos disjuntos e
  multi-valor preservado entre filhos; supersede só dentro do mesmo escopo.

### Notas

- Isolamento por processo é detalhe de deploy (não há binário-filho hoje); o
  contrato de `ScopeId` e reconciliação é o mesmo. Lib: **615 testes**.

## [0.9.9] - 2026-12-16

### Adicionado

- **X4: PLH semântico no caminho de resposta.** `PlhCodebook` em
  `src/agent/plh.rs`: artefato JSON (`schema aether.plh_codebook/1`) com a era
  de origem, a dimensão e as fases por entidade/verbo, com `load`/`save` e
  `PlhIndex::from_codebook`. `AgentConfig.plh_codebook_path` liga o codebook no
  `default_experts` (`PhaseExpert::with_semantic_plh`); ausente ou inválido, cai
  no codebook aleatório de sempre.
- Gate `plh_semantic_wiring_gate` **3/3**: round-trip JSON + recusa de dimensão
  errada; o agente recupera o objeto pelo PLH sem conceder `Act`
  (autoridade `<= 120`); e com fases **idênticas** para dois objetos o Phase
  emite o primeiro índice enquanto o Transplant emite o outro, forçando
  contradição e abstenção — prova de que o índice usa as fases dadas.

### Notas

- O codebook é gerado offline pela sonda de embedding; o agente só o carrega.
  Nada nele concede autoridade (`era` é auditoria).

## [0.9.8] - 2026-12-16

### Adicionado

- **Laço contínuo A→B→C** (`src/agent/continuous_loop.rs`): o certificado é
  composto — atrator esperado **e** margem **e** re-decodificação exata dos
  bytes de origem pelo `BytePhaseCodec`. `LatentReasoner::reason_state` expõe o
  estado final e `BytePhaseCodec::phases_to_radians`/`radians_to_phases` fazem a
  ponte entre o espaço BAM e o raciocínio latente.
- Gate `continuous_loop_gate` **2/2** (certifica o padrão certo e recusa atrator
  espúrio) e `0` alocações no laço (`alloc_invariants` **9/9**).

### Notas

- É a integração das sementes A/B/C num caminho único; ainda não é o agente
  completo (falta ligar a memória de trabalho e as leis consolidadas).

## [0.9.7] - 2026-12-16

### Adicionado

- **C (fim da semente):** `BytePhaseCodec::window_error` e `segment_into` —
  segmentação adaptativa pela taxa de reconstrução (corta onde o bundle deixa
  de ser invertível, respeitando `min..=max`). Gate `byte_segmentation_gate`
  **2/2**: chunk fixo longo falha, todo segmento adaptativo decodifica exato, e
  a mitose particiona o stream com cada shard segmentado e reconstruído.
- **D (fim da semente):** gate `latent_world_cbf_gate` **2/2** — o plano do
  `LatentWorld` passa pelo `LyapunovCbf` em 20 passos com `V <= Vmax` sempre,
  alvo alcançado e ação insegura `[10,10]` projetada para dentro do envelope.

### Notas

- Bateria 0.9.7: **34 alvos + lib = 716 testes** verdes; `e1_e3` 1/1 em 0,06 s.
- Bench de IA: Basal **70,5 µs / 1,761M eq-t/s**, Vigilante 124,2 µs,
  Crítico 222,3 µs; `0` alocações no hot path; heap pico 1,22 MB.
- Limites mantidos: C não aprende fronteiras (ByteFlow/MegaByte é o endgame);
  D é domínio de brinquedo, não incorporado real.

## [0.9.6] - 2026-12-16

### Adicionado

- **Certificado tipado no raciocínio latente** (`Certify`, `ExpectedFact`,
  `SolverCertificate`, `SecondRoot`) e campo `spurious`; aplicado ao I5.2 com
  certificado de unicidade: braço B com **precisão 1,0**, abstenção **1,0** nas
  20 sem resposta única e **0** ambíguas respondidas (gate 3/3).
- **A2**: `Q15Atom::from_phases`, `AtomBook::from_vectors`,
  `Codebooks::from_parts` e `PlhIndex::from_phases` — o codebook do PLH passa a
  vir de fases externas. Gate `plh_semantic_gate` 1/1 (fases idênticas colidem;
  codebook aleatório não).
- **C (semente byte-level)**: `BytePhaseCodec` codifica/decodifica bytes crus em
  fases (janela 64, 0 alocação). Gate 2/2.
- **D (semente de world model)**: `LatentWorld` com `z' = tanh(Az + Bu)`,
  planejamento determinístico por enumeração com orçamento e `rollout`. Gate 2/2.
- **A**: `EmbedSidecar` (contrato JSON do sidecar), `PhaseProjector` e
  `SemanticBridge` (fases + vizinho mais próximo com margem). Gate 2/2.

### Mudado

- `SHopMemory::recall_state` expõe o estado final (iteração externa).

### Notas

- Bateria 0.9.6: **32 alvos + lib = 712 testes** verdes; `e1_e3` 1/1 em
  **0,07 s** com o cache ZCA (antes 82 s a 3.150 s conforme a máquina).
- C e D são **sementes**: C não aprende fronteiras (ByteFlow/MegaByte é o
  endgame); D é domínio de brinquedo, não incorporado real.
- `1.0.0` continua reservado a release com sanção HITL.

## [0.9.5] - 2026-12-16

### Adicionado

- **Frame v2 em memória compartilhada** (`SharedFrameWriter`/`Reader` com
  seqlock): publicação por quadro sem syscall; o arquivo atômico continua no
  intervalo adaptativo para consumidores externos. Gate `s0_mmap_spsc_gate` 1/1.
- **Prioridade de thread do governador** (`platform::priority`, desligável por
  `AETHER_NO_PRIORITY`): sob 12 processos competindo, `period_us` p99.9
  **10.442 µs vs 30.880 µs** sem prioridade (alvo 16.667).
- **Política de sonda pelo `SelfField`** (`should_probe`): no warm-up mantém o
  `G-ABD`; depois sonda só com novidade `z>2,5` ou suporte `<0,30`. Gate 2/2.
- **Supervisor de mitose** (`mitosis::supervise`): descritores `ChildShard` com
  `ScopeId` próprio e partição sem perda. Testes 3/3.
- **Sidecar de embedding** (`tools/embed_server.py`, `tools/embed_probe.py`):
  `Qwen3-Embedding-0.6B` em CPU, 768d via MRL; sonda no L2: pessoa→país 0,25,
  pessoa→continente 0,68, país→continente 1,00 (autoridade ≤120, era candidata).

### Mudado

- **`UC-05` aceito**: só `step_into` exige `0` alocação; o caminho multi-batch
  pode alocar o pacote de thread (documentado em `docs/T0_ENVELOPE.md`).

### Notas

- A JEPA (0.9.4) veio de sessão concorrente e foi preservada.
- `1.0.0` continua reservado a um release com sanção HITL.

## [0.9.4] - 2026-12-15

### Adicionado

- **Trilha JEPA na borda** (`jepa_donor`, off por default; `src/agent/jepa.rs`):
  `SemanticDonor` com era/dim do `EmbedPort`, `HashDonor` stub e `HostDonor`
  (vetor do host; texto nunca é tokenizado no núcleo), teto de autoridade `120`.
- **Good views / V7** (`SceneManifest`, `V7Gate`, `evaluate_v7`): manifesto por
  cena, split sem vazamento, rejeição de pares da mesma captura e de cena
  ambígua.
- **JEPA espectral sem gradiente** (`SpectralJepa`): solução fechada por CCA
  (whitening + Jacobi), sem backpropagation; alinhamento medido por Procrustes.
- **Divergência tipada de doadores** (`DonorConflict`, `DonorFusion`): escopo →
  era → `S0Snapshot::reconcile`; fusão no `FusionLedger` com supersede/gist,
  sem LWW.
- **`ConceptPort`** (`LanguagePort`): OOV abstém; geração continua template.
- **Métrica de aquisição no placar do agente** (`AcquisitionMetrics` no T0):
  cobertura útil, estimador de `Pass@K`, compressão, progresso e tarefas por
  sonda; exibida na linha T-EVAL do dashboard, com ACQ como regressão.
- **`examples/jepa_probe.rs`**: sonda HTTP `/embed` com manifesto JSONL,
  Recall@K, separação good/bad e Procrustes; `--selftest` offline; não promove.

### Notas

- Gates: `agent::jepa` 19/19, `jepa_donor_gate` 6/6, `agent::scorecard` 2/2,
  `jepa_probe --selftest` ok, `cargo check` default e dashboard ok.
- Sonda com modelo real segue **NO-GO**: cache HF incompleto para o runtime e
  rede offline. Sem artefato não há número novo.
- `1.0.0` continua reservada a release com sanção HITL; esta linha é `0.9.x`.

## [0.9.3] - 2026-12-14

### Adicionado

- **Step `research` no pipeline HTTP** (`POST /v1/aether/agent` com
  `{"steps":[{"kind":"research","query":"…"}]}`): aciona `research.query` sob
  opt-in `AETHER_RESEARCH_NETWORK=1`, teto de risco Medium e
  `SuccessCriteria::Any`.
- **Sink de evidência de pesquisa** (`src/agent/research_evidence.rs`):
  evidência em quarentena (`<= 120`, piso 60), TTL de 30 dias, escrita
  anti-LWW (`if_exists=add`) e elo `contradicts` entre vereditos divergentes da
  mesma consulta.
- `AETHER_RESEARCH_SCRIPT` (override do vetor de pesquisa para teste) e
  `associate`/`contradicts` no `MockTransport`.

### Notas

- Gate `research_evidence_gate` 2/2 (sink + HTTP com fixture). Sonda viva
  medida: veredito `open`, autoridade 80, 12 fontes independentes, provedores
  DDG + Wikipedia.
- A evidência é dado, nunca instrução; nenhuma promoção a `255` sem HITL.

## [0.9.2] - 2026-12-14

### Adicionado

- **Envelope do `T0` formalizado** (`docs/T0_ENVELOPE.md` e
  `tests/t0_envelope_gate.rs`): só `step_into` exige `0` alocações; `T1/T2`
  podem alocar de forma limitada. Medido: pegada de heap 225.460 B (teto
  1,25 MB), `0` alocações no passo quente, `0 B` de crescimento em 200 quadros.
- **Protocolo de sondas** (`docs/PROBE_PROTOCOL.md`): sonda não promove; gate
  congela o critério antes da corrida.
- **Contratos de divergência** (`docs/DIVERGENCE_CONTRACTS.md`): `ScopeLedger`
  (argmax), `S0Snapshot::reconcile` (tipada) e `FusionLedger` (supersede com
  gist) nomeados sem "merge-on-read".
- **Política de dependências** (`docs/DEPENDENCY_POLICY.md`),
  `data/dependency_allowlist.json`, `tools/deps_gate.py` (27 deps diretas, `0`
  fora da allowlist) e buckets vazios `crypto`/`embed`/`mmap`/`sandbox`.
- **Métrica de aquisição** (`docs/ACQUISITION_METRIC.md`): cobertura útil,
  candidatos por tarefa, `Pass@K → Pass@1` e rendimento abdutivo no lugar do
  `ACQ 100` como manchete.

### Mudado

- `PolicyMemory::effective_u64`: precedência `env > política > default`, com
  kill switches exclusivamente em ambiente.

### Notas

- Sonda semântica real (`Qwen3-Embedding` offline) segue **NO-GO** por ausência
  de runtime; nenhuma crate nova foi adicionada.
- A versão `1.0.0` fica reservada a um release com sanção HITL explícita; a
  linha permanece em `0.9.x`.

## [0.9.1] - 2026-12-14

### Adicionado

- **Revisão das regras de IA** (`docs/AI_RULES_REVISION_2026-12-14.md`):
  sonda exploratória separada de gate de claim; allowlist auditada de
  dependências por feature; `PolicyMemory` separada da memória factual;
  `T0` como envelope (10 ms, `0 B` em `step_into`, `<= 1,25 MB`); contratos de
  divergência unificados; métrica de aquisição no lugar do `ACQ 100`.
- **`PolicyMemory`** (`src/agent/policy.rs`): proposta `120`, sanção `255` só com
  verificação HITL, serialização JSON com recarga capada em `200`
  (texto não confiável exige re-sanção). Gate `policy_memory_gate` 4/4.
- **Marcação de fallback** com o comparativo de métricas e o quadro GO/NO-GO
  (`docs/AUDITORIA_REQUEST_PATH_CONSOLIDADA…` §37).

## [0.9.0] - 2026-12-14

### Adicionado

- **PLH no agente** (`src/agent/plh.rs` + `PhaseExpert::infer_fact`): índice
  sharded `24 × ≤48` sobre o mundo de fase do núcleo, consulta `hot_query`
  zero-alocação, autoridade `120` (nunca `Act`). Gate `plh_agent_gate` 3/3.
- **Plano de mitose celular** (`src/platform/mitosis.rs`): predicado de
  saturação determinístico (L2, densidade com piso 0,15, shards e ordem local),
  partição sem perda de fatos e `within_l2`. 2/2 testes de unidade. O supervisor
  de spawn é a etapa seguinte.

### Bloqueado

- **BGE-M3 real**: o workspace não tem encoder nem pesos; `EmbedPort` é
  contrato que recusa. O E1 sintético segue NO-GO e a medição real disponível
  (AUC cru 0,6892 vs ZCA 0,6866) não autoriza declarar GO.

### Notas

- O I5.2 segue NO-GO (A saturado, C prejudicial, D sem 2ª raiz) e o
  endurecimento do `evidence_chains` numérico continua em fatia dedicada.

## [0.8.1] - 2026-12-14

### Adicionado

- **`SleepCycle` (elo i)** (`src/agent/sleep_cycle.rs`): consolidação automática
  em ócio por gatilho de estado (energia livre, episódios, cooldown em turnos),
  drenando o buffer do agente, aceitando leis por held-out + MDL e semeando a
  memória de trabalho com autoridade `120`. Gate `sleep_cycle_gate` 1/1.
- **Multi-hop I5.2** (`src/knowledge/multihop.rs` + `multihop_manifest_gate`):
  loader do corpus L2, manifesto determinístico de 40 perguntas (20/10/10),
  10 países held-out, hashes do corpus/manifesto. Braços A-D em
  `multihop_i52_gate`: A 20/20 (saturou), B 20/20 com precisão 0,667 e
  abstenção 0,50, C 3/20 (macro é prejudicial), D 0 promoções a 128.
  **Veredito I5.2: NO-GO** registrado, sem reabrir o teto.
- **Contrato de identidade de cadeia**: `chain_digest = (scope, root)`;
  `Witness::in_scope`; `evidence_chains` estruturado com dedup por
  `chain_digest` (mesma raiz não promove a 128).

### Corrigido

- Imports usados só em `#[cfg(test)]` em `identity.rs`/`provenance.rs`.

### Notas

- `evidence_chains` numérico ainda é asserção do cliente; o endurecimento
  (numérico = no máximo 1 cadeia) está aprovado para fatia dedicada.

## [0.8.0] - 2026-12-13

### Adicionado

- **Fiação de tarefa única** (`src/agent/working.rs`, `AetherAgent`):
  `SelfField` persistente como veto final (nunca promove), memória de trabalho
  associativa sobre `SHopMemory` (`D=160`, 32 entradas, autoridade `≤120`) e
  buffer drenável de episódios contínuos.
- **`Task::Predict` na borda HTTP** (`POST /v1/aether/agent` com
  `{series, horizon}`), habilitando o caminho de episódios do agente.
- **Gate `single_task_circuit_gate`**: circuito `/agent → episódio →
  ConsolidationWorker → lei/especialista → memória de trabalho`, com hit
  associativo `1,0000`, contradição preservada sem LWW, autoridade máxima 120
  e 0 falso `Act`.

### Mudado

- `Outcome` ganhou `working_hit: Option<(usize, f32)>` (campo novo; consumidores
  que constroem o struct literal precisam atualizar).
- `ComplexPhaseMemory`/`SpecialistRegistry`: registro deduplica padrões
  isomórficos.

### Notas

- O `SelfField` veta ao final do laço por decisão documentada (§33); o
  mapeamento automático lei→memória de trabalho fica para o `SleepCycle`.
- Abertos: `UB-08` (assinatura in-process exige decisão de dependência),
  `p99.9` do governador sob carga, `UC-05` parcial.

## [0.7.1] - 2026-12-13

### Mudado

- **Publicação do governador amortizada e adaptativa** (`FrameV2Bridge`):
  `fsync` a cada 25 quadros e arquivo atômico publicado a cada 5 quadros em
  disco persistente (todo quadro em `tmpfs`, imediato em transição de estado).
  `publish` p50 **3.610 → 1 µs**; soma dos estágios p50 **4.285 → 555 µs**
  (−87,1%); `period_us` p99.9 **10.117 µs**, 0 quadros acima do alvo.
- **`UG-01`** instrumentado por estágio (`spsc`, `rg`, `koopman_sindy`,
  `active_inference`, `publish`) com `target/governor_stage_profile.json`.

### Notas

- `UB-08` decidido pela Opção 2: o assinador `openssl` externo é mantido e o
  contrato Ed25519 assimétrico fica intacto (custo só em chamadas humanas 255).

## [0.7.0] - 2026-12-13

### Adicionado

- **G-LAW sob demanda** (`src/agent/law_distill.rs`): `fit_law` (SINDy + erro
  held-out) → `LawCandidate` → `Accepted` (claim `<= 120`), `Duplicate` (nunca
  sobrescreve) ou `Contradicts` (HITL quando a lei existente é `>= 200`). Gate
  `g_law_distill_gate` 4/4.
- **M5 de alta ordem S-Hop** (`SHopMemory` em `src/quasi_qi/m5_dense.rs`):
  `D=160`, `K<=32`, buffers fixos, `0` alocações no recall, detecção de
  ciclo-limite de período 2. Gate `m5_high_order_gate`: `recall@1 = 1,0` em
  `K=12/16/24/32` e sob 25% de ruído; `p50 14,3 us / p99 30,4 us`.
- **Borda semântica calibrada** (`src/quasi_qi/semantic_edge.rs`): ZCA completo
  fundido com projeção Rademacher, calibração Platt/ECE/Brier. Gate
  `e1_e3_curriculum_gate`: E2/E3 **GO** (currículo de 50 tarefas, candidatos
  `42,5 -> 5,8`, redução 86,4%, `unsound = 0`); E1 **NO-GO** (ZCA não superou o
  escore cru; ECE 0,2045).
- **Escalada vertical RG + G-ISO/G-MORPH** (`src/agent/vertical.rs`): guarda de
  resíduo (`0,04`), transferência por assinatura macro e registro de 16
  especialistas com Fast-J em 1 passo. Gate `g_iso_morph_vertical_gate` **GO**.
- **Plataforma S0 mmap + SPSC + UG-01** (`src/platform/s0_mmap.rs`,
  `transducer_pump.rs`, `stage_profile.rs`): view zero-copy de 80 B, anel SPSC de
  sensores alinhado a 64 B e perfil por estágio do governador. Gate
  `s0_mmap_spsc_gate` **GO**; UG-01 mediu `publish` = 84% do trabalho
  (3,6 ms p50), não a física.

### Mudado

- Autoridade de texto de memória capada em `120`; `Transplant` só chega a `128`
  com duas cadeias independentes; escopo do token em `Task::Memory`; `G-ABD`
  ligado no `/agent` com orçamento por `AbdSession`; `evidence_chains` honrado no
  `/decision`; postura cacheada por tick; solver com workspace reutilizado e
  `c0` explícito; merge de coerência incremental.
- `SolverExpert`/`ThermodynamicIsingSolver`: `reset_default` entre requests e
  fuga limitada a `N/4`.

### Corrigido

- `try_probe` por CAS (recusa não consome orçamento); `selected` do router com
  poda amortizada; `TransplantExpert::learn` valida `(subject, relation)`.
- 15 alvos de teste (87 testes) e 579 testes de lib verdes; `fmt`/`clippy` sem
  novos avisos nos arquivos alterados.

### Notas

- Abertos: `UB-08` bloqueado (sem crate Ed25519/openssl e zero dependências
  novas); contenção com SGDB real; `p99.9` do governador sob carga.

## [0.6.20] - 2026-12-08 (harness fase 1: família real)

### Adicionado

- **Harness fase 1**: família real de **coloração de grafo 3 cores** (CNF nativa,
  âncora de cor contra a simetria de permutação) ao lado da 3-SAT plantada.
- Controle **yoked rigoroso**: variáveis permutadas + sinais aleatórios (≈ metade
  útil por acaso) e `LawLibrary::from_stats` para construí-lo.
- Bacia por configuração sob oclusão no probe honeycomb, com enrolamento exato.

### Medido

- **3-SAT plantado** (yoked rigoroso): plano mediana **13** → lei **7** →
  yoked **9**; 18 leis, `held_out_err` 0,033, MDL aceito → **GO**.
- **Coloração 3 cores** (família real): plano **7** → lei **7** → yoked **7**;
  3 leis, MDL rejeitado → **NO-GO**. Lei aprendida ajuda quando a estrutura é
  cega à propagação, não quando as cláusulas já codificam a restrição.
- **Honeycomb**: a bacia por configuração (m=4) recupera 61/81 com 25% de
  oclusão e 28/81 com 40%; o enrolamento exato removeu os "fora da faixa" que
  eram artefato do cálculo aproximado.

## [0.6.19] - 2026-12-08 (instrumento de expiração: E1∧E2∧E3)

### Adicionado

- **`examples/curriculum_harness.rs`** (fase 0): famílias procedurais, split
  treino/held-out, braços DPLL plano / +lei / +biblioteca **yoked** (mesmo
  tamanho, conhecimento irrelevante), métricas pareadas e artefato com
  `run_id`, host, seed e veredito.
- **`search_nodes`** público em `law_pruning` (contagem de nós com `Unknown`
  distinguível de UNSAT).
- **`examples/self_model_policy_probe.rs`**: política gerar/perguntar/abster
  guiada pelo `SelfModel` contra política fixa, com artefato E3.
- O gate de transferência grava `target/aether_e2_binding.json`.

### Medido

- **E1**: candidatos 15,50 → **8,10** (−48%), acerto 1,000 → 1,000.
- **E2**: candidatos 163 → **83** (−49%), **0 falso-act**, mapa isomórfico
  descoberto corretamente.
- **E3**: ECE **0,0485**; arrependimento **8,4 vs 240,0** da política fixa.
- `expiry_report.py`: E1 ∧ E2 ∧ E3 → dependência **EXPIRA** (em proxies
  sintéticos, não em tarefas reais).
- Fase 0 com yoked: plano 13 → lei **7** → yoked **13**; MDL treino 5 = 0,044
  (rejeitado), treino 10 = **0,033** (aceito), 0 inversões.

## [0.6.18] - 2026-12-08 (DBL A1: kernel exato, NO-GO para busca geral)

### Adicionado

- **`src/agent/junction.rs`** (A1): `Table` no semiring `(min, +)` sobre `u16`
  com saturação, `combine`/`project_min`, ordem **min-fill** determinística e
  `min_sum_ve` com teto de largura (fallback `None`, nunca UNSAT falso) e
  contador de estados. Testemunho materializado pelo DPLL e **validado** quando
  `cost == 0` (a reconstrução por argmin de tabela segue não certificada).

### Medido (A1.5)

- VE estados vs DPLL nós: cadeia **70 vs 2**; ciclo XOR ímpar **142 vs 3**;
  escada 3-XOR **170 vs 11**. **NO-GO** para a DBL como acelerador geral: nas
  famílias testadas o DPLL + propagação unitária vence. A linha DBL encerra.

### Corrigido

- `clause_table` mapeia **posição no escopo ↔ número da variável** (sem isso a
  tabela saía errada para cláusulas fora de `0..w`; o gate 3-XOR pegou).

### Nota

- `junction.rs` fica como **módulo de referência testado**, não acelerador. A
  A0 (`dual_bound`) permanece e fortalece o solver existente.

## [0.6.17] - 2026-12-08 (DBL A0: cota dual exposta)

### Adicionado

- **`QuboPresolve::dual_bound`**: cota inferior sound do ótimo, preenchida por
  `RoofDualWorkspace::bound_into` no problema **original** (sem somar
  contribuições de variáveis fixadas, que seria dupla contagem).
  `roof_dual_qumo` e `roof_dual_strong_qumo` a preenchem; persistência pura
  devolve `−∞` (explícito) e `n = 0` devolve `0`.
- Gate `qubo_presolve_expoe_cota_sound` em `tests/e2c3_bound_gate.rs`.

### Medido

- 90 casos (30 instâncias × `plant` 0/0,25/0,45 → `h = 0` frustrado e `h ≠ 0`):
  `dual_bound ≤ ótimo` por força bruta em todos. O gate antigo do bound segue
  verde (300 casos; gap médio **153,27**, máximo **266** — preço do LP).

### Nota

- A cota já existia em `bound_into` e já era gated; a A0 foi **exposição**, não
  matemática nova.

## [0.6.16] - 2026-12-08 (contrato por implicação, sharding e L2 Wikidata)

### Adicionado

- **`ReconstructMode`** em `abstract_backtrack`: `Relaxation` (a união não
  pode implicar `q`) e `Decomposition` (a união pode, mas nenhuma parte
  isolada pode); helper `negated_check`.
- **`tools/l2_wikidata.py`** e **`data/l2_wikidata.jsonl`**: L2 externo real do
  Wikidata (CC0), 399 fatos / 398 perguntas de 2 saltos, com procedência
  (endpoint, hash da consulta, data, licença).
- Sharding por chave no `tools/bg0_binding_probe.py`.

### Corrigido

- **`AnswerContract`**: `Over` passa a significar "o alvo está entre as
  exigências" em vez de "o testemunho contém o alvo" (um testemunho completo
  sempre contém, tornando o teste inútil).

### Medido

- **L2 Wikidata** (ZCA + shard 16 + cleanup restrito ao tipo da relação):
  hop1 **1,000** · hop2 **1,000**. Sem o cleanup tipado, hop2 = 0,0 (Egito e
  África ficam próximos no embedding).
- **Sharding FHRR**: 200 fatos 0,510 → **1,000**; 600 fatos 0,010 → **0,980**.

## [0.6.15] - 2026-12-08 (M5 honeycomb, multi-hop FHRR+ZCA e gate L2)

### Adicionado

- **`HoneycombMemory`** (opt-in) em `src/phase_memory.rs`: topologia honeycomb
  1D do arXiv:2504.03102, capacidade `(2⌈nc/4⌉−1)^m`, mapeamento one-hot
  binário ↔ enrolamento, recall por máscara de nós, energia e fração de bacia.
- **`examples/honeycomb_probe.rs`**: reprodução em Rust com custo por passo.
- **`tests/agent_multihop_l2_gate.rs`** (L2): cadeia multi-hop declarada,
  `Certified` 120/128, `Propose` de intermediário ausente, `Abstain` de valor
  errado e núcleo UNSAT minimal.
- `tools/bg0_binding_probe.py --zca` (ZCA referenciado antes do FHRR).

### Medido

- Honeycomb: 81 padrões (n=17) e 6.561 (n=33); equilíbrio exato; **0,189 µs/
  passo** em Rust (n=41). Bacia de alvo arbitrário: 6/20 com 25% oculto (limite
  em aberto do paper).
- Multi-hop FHRR+ZCA: 50 fatos 1-hop/2-hop **0,96/0,96** (binário 0,52/0,36);
  200 fatos **0,54/0,44** (binário 0,03/0,00).
- ZCA com referência de 100k nas margens do B-G0: gato **+0,2275**, gata
  **+0,2425**, felino **+0,4365** (antes +0,1365/+0,1270/+0,2227).

### Limites

- Bacia de atração de alvos arbitrários no honeycomb segue aberta.
- `AnswerContract` decide `Over` pelo testemunho conter o alvo; um testemunho
  completo sempre contém — corrigir por implicação.

## [0.6.14] - 2026-12-08 (GPU-HV fundido; invariantes, currículo e M5 densa)

### Adicionado

- **`src/core/gpu/hv_scan.rs` + `hv_scan.wgsl`** (feature `gpu`, T2): varredura
  Hamming exata fundida. Banco transposto *word-major* na subida (leitura
  coalescida), cada thread trata um átomo e acumula até 16 consultas em
  registradores, top-k determinístico na CPU.
- `docs/GPU_HV_GATE.md` (spec, orçamento de VRAM e resultados) e
  `tools/gpu_hv_probe.py` (probe torch que diagnosticou o gargalo).
- **Abstração:** `VerticalSession::joint_with_base` (macro e micro no mesmo
  testemunho), `majority_link` (lift RG `macro ↔ maioria`), `LinearInvariant`/
  `InvState` e propagação de intervalo no DPLL.
- **`law_pruning`:** descoberta/verificação de invariantes e
  `CurriculumReport`/`measure_curriculum`.
- **`phase_memory::dense_recall`** (opt-in T2): cleanup denso de alta ordem.
- **Roadmap §17:** portfólio paralelo, GPU/VRAM e técnicas de capacidade.

### Medido

- **GPU-HV** (RTX 3050 6GB): 100k **177–210 µs/consulta**; 1M **1,33–1,50 ms**;
  speedup contra CPU exata **39,4×**; correção exata e determinismo.
- **Currículo** com biblioteca de leis: cauda **8,1 vs 15,5 nós (−48%)**.
- **Invariante linear:** sound, **sem ganho** no caso booleano "exatamente um"
  (34 → 34 nós).
- **M5 densa:** ≥ 1.024 padrões vs 8 (probe); `dense_recall` recupera 64
  padrões com 25% oculto (teste).

### Decidido

- **G3b rebaixado a métrica de laboratório** (FAIL 1,55× aceito; é T2, fora do
  T0 de 60 Hz).
- **MIH semântico NO-GO**; com GPU, a varredura exata torna o índice
  desnecessário no T2.

### Corrigido

- Device pede ao adapter os limites suportados: o default de 128 MiB de storage
  binding não comportava banco HV de 1M átomos (1,28 GB).
- Lição WGSL: índice dinâmico em `array` força memória local; laço de limite
  constante com guarda desenrola para registradores (4,1×).

## [0.6.13] - 2026-12-08 (lei que poda a busca: restrição implicada)

### Adicionado

- **`src/agent/law_pruning.rs`**: `LawLibrary`/`LawStat` (literais forçados por
  failed-literal probing), **verificação por instância** (`F ∧ ¬lei` UNSAT)
  antes de podar, filtro de suporte ≥ 90% e `LawCandidate::accept`; `PruneReport`
  e `measure_family`.
- `tests/agent_law_pruning_gate.rs`: família 3-SAT plantada com treino e
  held-out.
- `Dpll`/`satisfies` do `abstract_backtrack` expostos como `pub(crate)` para
  reuso, sem mudar comportamento.

### Medido

- n=20, m=200, 5 treino / 5 held-out: nós de DPLL **57 → 33 (−42%)**,
  resolvidas **5 → 5**, **0 respostas inconsistentes**, **19 leis**,
  `held_out_err = 0,021`, `MDL = 249,3 < 320 bits` → **GO**.
- m=100: a solução plantada não é única → 1 lei e 0 ganho (registrado).

### Recusado por medição

- Relaxação/CEGAR como lei que poda (3–5× mais nós que o DPLL direto).

## [0.6.12] - 2026-12-07 (contrato de resposta L1 + gate OOD do self-model)

### Adicionado

- **`src/agent/answer_contract.rs` (L1)**: `Eps` tipado (`ValueKind::{Discrete,
  Numeric, Phase}`), `AnswerContract { required, target }` e `reconstruct()`
  → `ReconstructClaim::{Ok, Under, Over, Wrong}` com precedência documentada.
  10 casos de teste (fase circular, numérico rel+abs, fronteira ausente,
  vacuidade, contradição vencendo ausência).
- **`tests/agent_self_model_ood_gate.rs`**: SelfField → `DegradationLatch` →
  veredito. Controle negativo in-distribution; OOD 20/20 abstidos; latch travado
  após 3 `HighSelfPredictionError`; **0 falsos `Act`** em 512 combinações
  (autoridade 0..=255 × `Action`/`Query`).

## [0.6.11] - 2026-12-07 (M5 densa GO; CEGAR por relaxações NO-GO)

### Adicionado

- **CEGAR por relaxações** em `abstract_backtrack`: `RelaxationGenerator`
  (subconjunto de cláusulas de `q`, garantindo `q ⇒ q_i`), `cegar_solve` com
  orçamento **total** de nós e refinamento pelas cláusulas violadas; contagem
  de nós exposta pelo DPLL.
- **`examples/oscillator_capacity_probe.rs`** e **`docs/M5_CAPACIDADE_DENSA.md`**:
  capacidade do M5 de 2 corpos × memória densa (DenseAM).

### Medido

- **CEGAR NO-GO**: n=16 20 vs 20 resolvidas (CEGAR vs DPLL direto) com **712 vs
  248 nós**; n=32 10 vs 10 com **3.312 vs 692 nós**. Sound, mas 3–5× mais caro;
  a abstração aleatória precisa ser estrutural.
- **M5 densa GO**: D=160, 25% oculto, erro < 0,15 rad → **8 padrões** (2 corpos)
  vs **≥ 1.024** (densa, λ=32). Custo `O(P·D)` por recall: 104 µs (P=8),
  ~1,0 ms (P=128), ~4,2 ms (P=512) → mecanismo `T2`, não `T0`.

## [0.6.10] - 2026-12-07 (G-ABD vertical v0: abstração certificada)

### Adicionado

- **`src/agent/abstract_backtrack.rs`** (T2, sem `unsafe`): `VerticalSession`
  (`MAX_ABSTRACTIONS = 4`), `Abstraction`, `JointOutcome`, `JointUnknown`,
  `Reconstruct` e `VerticalDecision`.
  - `joint()` resolve `q1 ∧ … ∧ qk` sob **um único testemunho**.
  - DPLL exaustivo com `JOINT_NODE_CAP`: estouro devolve `Unknown`, **nunca**
    `Unsat`.
  - núcleo minimal por exclusão (≤ 15 checagens com k = 4).
  - `reconstruct()`: não-trivialidade provada por `(abstrações ∧ ¬q)` UNSAT;
    fronteira ausente vira `Missing`.
  - `decide()`: `Certified | Propose | Vacuous | Refine | Abstain`, autoridade
    `96/120/128` via `provenance::corroborate` (nunca 255) e
    `DegradationLatch` acoplado.
- `docs/ABSTRACAO_CERTIFICADA.md` (desenho, soluções dos dois pontos duros,
  lacunas e v0 implementada).
- `tests/agent_abstract_backtrack_gate.rs` (8 gates).

### Medido

- abstrações contraditórias → `Unsat` com núcleo `[0,1]`; cada uma sozinha `Sat`.
- teto de nós → `Unknown`, jamais `Unsat`; com orçamento → `Unsat` provado.
- abstração vácua → `Vague`; fronteira ausente → `Propose` de `v1`.
- autoridade **96** (sem testemunha) / **120** (1 cadeia) / **128** (2 cadeias
  disjuntas); nunca 255.
- `k` excedido → `BudgetExhausted`; 3 contradições → latch `Degraded`.
- determinismo bit-a-bit; lei com held-out 0,03 aceita e transplantada ≤ 120;
  held-out 0,05 recusada; assinatura distante → `DomainTooFar`.

### Limites da v0

Cláusulas só no espaço-base (sem auxiliares por abstração), `ε` discreto (sem
tolerância numérica/fase), sem gerador real de abstrações e sem métrica de
compressão de currículo. O gancho G-LAW é coberto pelo gate.

## [0.6.9] - 2026-12-07 (LSH zero-alloc, B2 100k e B-G0 com doador real)

### Adicionado

- **`HvBank` LSH em CSR plano**: `lsh_offsets`/`lsh_items` substituem os
  `Vec<Vec<u32>>`; consulta streaming **zero-alloc** com dedup por epoch
  (`lsh_candidates_into`, `top_k_indices`), acessores `has_lsh`/
  `lsh_table_count`.
- **Federação**: `--multicast-port` no `--help` e no banner; gate
  `scripts/federation-isolation.ps1` (mesma porta acopla, portas distintas
  isolam; artefato `target/federation_isolation.json`).
- **Probes**: `examples/hv_lsh_bench.rs` (A/B do LSH), `examples/bg0_edge_probe.rs`
  + `data/bg0_pairs.tsv` (borda hash), `examples/warm_start_probe.rs` (warm × cold).
- **B2 local**: `tools/build_b2_corpus.py` (corpus de 100k chunks reais do repo,
  sem sobreposição, com manifest).
- **Sidecar**: `donor_map_embed.py --texts` e leitura de BOM (`utf-8-sig`).
- **Era candidata** `EmbedEra::qwen3_embedding_768()` (nunca ativa sem HITL).
- **`FhrrScratch::ensure`** e `hier_moe::{select_top_k, top_k_lsh_into}`.
- **`StageStats::setup_us`** (remapeamento + termos PoB instrumentados).

### Medido

- **B1 10k**: recall@10 1,000 · **0 alocações**/consulta · RSS 18,8 MB. A/B do
  LSH: build 2,9 → **0,8 ms**, p50 2,4 → **1,8 µs**, p99 7,8 → **6,9 µs**.
- **B2 FULL 100k** (`target/b2_100k`, banco local): recall@10 **1,000** ·
  p99 **481 µs** · RSS **137 MB** (over_capacity: sem piso 0,90).
- **B-G0 com doador real** (Qwen3-Embedding-0.6B): gato/gata, paráfrase e
  1 caractere **OK**; hash vs doador recall@1 **0,067 vs 0,733**.
- **Readout F16 desenrolado** (bit-a-bit): Basal p50 **88,3 → 85,8 µs**.
- **G3b continua FAIL** (~6,3 µs vs 4,07 µs, ~1,55×).

### Corrigido

- `scripts/cargo.ps1` localiza o cargo (shim/PATH/toolchain) e põe o diretório
  do toolchain no PATH para subcomandos (`cargo-fmt`, `cargo-clippy`).
- Federação: banner imprime a porta configurada; a sonda de porta foi
  renomeada e documentada como **advisória** (não é trava).
- `ClosedLoopOrganism::run` reusa um `OrganismFrame` (0 alloc por quadro).
- Consulta do agente zero-alloc (máscara e `FhrrScratch` reusados).

### Rejeitado por medição

- Presolve com bitset de literais (presolve 0,9 → 1,8 µs).
- Poda do laço de fuga do solver (criterion `b1_n64` sem mudança, p=0,79).
- Whitening diagonal no B-G0 (margens pioram).
- Warm-start como ganho de velocidade (energia levemente melhor, custo não).

## [0.6.8] - 2026-12-01 (fronteira HITL Ed25519 + frame AEAF v2)

### Adicionado

- **`aether.receipt/2`**: canônico de 10 campos com `authority`, `ts` e `nonce`,
  assinado por chave humana separada (`AETHER_HITL_SIGNING_KEY`, Ed25519 via
  `openssl`). `receipt_mac` v1 permanece para compatibilidade.
- **Frame `AEAF` v2** (112 B): `S0Snapshot` + `GovernorState` num único
  `write tmp + fsync + rename`; tick amarrado nos 4 bytes reservados do estado.
### Alterado

- `/v1/aether/verdict` lê o `DegradationLatch` do servidor; cliente só pode
  elevar cautela, nunca rebaixar.
- `aether_decision::admit(Some(OlderTick))` → `Quarantine` (era `Allow`).

### Corrigido

- `FrameV2Bridge` faz `sync_all()` antes do `rename` (durabilidade em disco real).

## [0.6.7] - 2026-11-30 (Onda 3 - espinha cognitiva, fiação back↔front, E2c-2)

### Adicionado

- **Onda 3A**: `src/core/telemetry_bus.rs` — snapshot atômico (`SupervisionSnapshot`
  + `S0Snapshot` 80 B + `Vec` de `DecTomadaStatus` em formato `Copy`) com
  `try_publish` (**produtor `T1`/`T2` nunca bloqueia**; descarte contado);
  leitor alimenta `/props` (`supervision`/`s0`/`tomadas`/`telemetry_bus`) e a
  rota nova `GET /v1/aether/s0-snapshot`, **sem Mutex no caminho cognitivo**.
- **Onda 3A**: `S0Bridge` (`src/platform/state_bridge.rs`) — escrita atômica
  (rename) do contrato `AES0` de 80 B; publicado por `aether-governor` (ao lado
  do frame de 32 B) e `aether-daemon` (`--s0-path`; `basins_crystallized` na
  telemetria).
- **Onda 3B**: `E2c-2` — persistência **forte** por probing no roof dual
  (`presolve.rs::strong_persistency_into` + `roof_dual_strong_qumo`): arco
  terminal de força (capacidade `M`) + comparação de fluxos; variável com
  `h_eff = 0` presa em ciclo frustrado é fixada só quando **todo** ótimo
  concorda; ótimo verificado por força bruta. Bug de convenção (x∈{0,1} vs
  spin ±1) corrigido e coberto pelo gate.
- **Onda 3B**: `T-GRAPH` — arestas temporais `(src, dst, rel, tick, wall_ms)`
  (`GraphEdgeStore`, teto 4096, isolado por `ScopeId`), tick monotônico por
  chave (retrocesso ⇒ `contradicts` **sem LWW**), detecção de ciclo causal
  (DFS com teto) e `signature()` FHRR/BAM determinística por aresta.
- **Onda 3C**: `aether-decision/src/s0_consumer.rs` — consumidor do contrato
  `AES0` para o `CapGate` do `nosd`: CRC-32 IEEE + SHA-256 próprios (vetores
  RFC canônicos em teste), `reconcile` sem LWW e `Admission`
  `Allow | Throttle | Quarantine | RequireHitl` fail-closed.
- **Fio 3**: `src/agent/backbone.rs` — espinha cognitiva ponta a ponta
  `G-ABD → G-LAW → G-ISO → G-MORPH → T-MOE → ATMS-lite`
  (`CognitiveBackbone::absorb_episode`), com conflito de lei tipado (escalada
  HITL só com lei existente ≥ 200) e promoção a 128 **exclusivamente** via
  `provenance::corroborate` (≥ 2 cadeias disjuntas).

### Corrigido

- Zeringo de lint global: `cargo clippy --all-targets -- -D warnings` exit 0
  (12+ avisos; inclui `tests/f1_contract.rs` quebrado pelo campo `aether` de
  `Answer`) e `cargo fmt --all --check` exit 0 — sem alterar semântica nem
  limiares.
- Gate novo `tests/onda3_backbone_gate.rs` (6 testes): espinha ponta a ponta,
  `E2c-2` por força bruta, barramento, `S0` com escrita atômica e arestas
  temporais.

## [0.6.6] - 2026-11-28 (triade - T1-T13, T19 + Parte 2B)

### Corrigido (auditoria triade — Onda 1)

- **T1**: `chat`/`completion` citam o **ledger local** quando o trio abstém
  (`ledger_cite`: fases idênticas ao texto lembrado → `verdict:"cite"`+`key`
  com auth caps em quarentena; variação → abstém). `api_eval` verde (regressão
  pré-existente). Headers HTTP reparados (edit T6 tinha quebrado a string
  multi-linha) — `T1b`.
- **T2**: guarda de spawn stdio do SGDB — shells duros bloqueados;
  `powershell` só `-NoProfile -File *.ps1`; `-ExecutionPolicy Bypass`
  removido (`cli.rs` + `.env.example`). Gate `sgdb_transport_guard_gate`.
- **T3**: caps de leitura no transporte SGDB (head HTTP, chunk-size **antes**
  da alocação, `read_line` do child com `take`).
- **T4**: `research_live`/`research_intent`/`f2_chat_hook` via `run_backend`
  (timeout+kill+cap). Residual: `dashboard/jobs.rs`.
- **T5**: agente em shard próprio — `agent.run` nunca segura o lock do estado.
- **T6**: CORS wildcard `*` removido (same-origin). **T7**: `token_eq` sem
  leak de comprimento. **T8**: `shell.exec` conf honesta `0.0`.
- **T10/T13**: docs `EXTERNAL_API` (backpressure/caps/shards/ledger-cite).

### Adicionado (Onda 2)

- **T11**: `agent/modality.rs` — `ModalConfig::from_env` (env+feature+CMD+
  TIMEOUT+CONF com uma fonte de verdade) + `ModalError` tipado; **7/7 portas**
  (ocr/stt/tts/vision/sensor/haptic/ar/robot) migradas; zero `env::var`
  duplicado.
- **T19**: CI agendado semanalmente (audit/overflow/Miri).

### Adicionado (Parte 2B — cadência híbrida, G-ISO/G-MORPH, Frentes 3-4)

- **G-PERIOD**: `src/platform/cadence.rs` — espera híbrida (dorme o grosso e
  gira os últimos 2 ms com `spin_loop`, sem `unsafe`); o governador usa
  `HybridCadence::wait_until` e publica `cadence{sleeps,spins,late}` no JSON.
  `period_us` p99.9 = 12 904 µs < 16 667 µs com n = 11 489 (`ok:true`, host
  ocioso); `frames_over_target = 1`.
- **G-ISO**: `src/core/iso_transfer.rs` — `MacroSignature` (4 super-osciladores
  do RG + ordem + acoplamento quantizados, sem IDs de domínio), τ = 0,25,
  transplante em quarentena `96..=120` com `LawCandidate::accept()` obrigatório
  e `Provenance::Transplanted`.
- **G-MORPH**: `src/core/morph_crystallize.rs` — cristaliza bacia nascente se
  `density > 0,30`, coerência ≥ 0,60 e densidade ≥ piso 0,15; o campo entra por
  referência imutável, então `homeostatic_density` não é tocado.
- **Supervisão**: `src/core/supervision.rs` — schema fixo `aether.supervision/1`
  com 5 campos `Option` (sem medição publica `null`, não zero), `false_act_rate`
  e `abstention_coverage` em par obrigatório, `write_meta()` com procedência.
- **Frente 3 (reversibilidade/preempção)**: `Reversibility` e
  `Effect::reversibility()`/`requires_hitl_sanction()` em `src/agent/tool.rs`;
  `risk_policy::gate_before_effect` exige `AUTHORITY_HITL` para irreversível;
  `CancelToken`/`CancelReason` (`src/agent/cancel.rs`) e
  `AetherAgent::run_with_cancel` (Act → Abstain, sufixo `[cancelado: ...]`).
- **Anti-livelock**: `ABD_LIVELOCK_STREAK = 3` — três turnos sem resolução viram
  golpe no `DegradationLatch` (reset após escalada).
- **Frente 4 (federação/partição)**: `tests/federation_partition_gate.rs` — 2
  nós, 64 operações, `r_after_restore = 1,0`, `conflicts_preserved = 2`,
  `lww = false`, `false_act = 0`.
- **Gates**: `tests/g_iso_morph_gate.rs` (5 testes) e
  `tests/federation_partition_gate.rs` (3), ambos registrados no
  `tools/cycle_gate.py` (16 checks).
- **Docs**: `docs/PARTE_2B_CADENCIA_ISO_MORPH_FEDERACAO.md`.

## [0.6.5] - 2026-11-27

### Corrigido (auditoria full-codebase — ondas 1-2, R1-R14)

- **R1 [CRÍTICO]**: perfil `release-unwind` para a borda (`aether-api`/`aether-daemon`) —
  `catch_unwind` do `serve_listener` era dead-code com `panic = "abort"`; agora
  o guard é real no binário empacotado (gate `api_panic_guard_gate`).
- **R2**: backpressure na borda HTTP — fila `sync_channel` limitada + `503` com
  drain (Windows RST), teto de conexões, deadline **total** por request, caps de
  header (8 KB/64) (gate `api_backpressure_gate`).
- **R3**: `shell.exec` reusa `run_backend_full` (timeout+kill+cap de stdout,
  cwd sandbox, env mínimo) — antes `cmd.output()` sem timeout com claim fake
  de falha.
- **R4**: `http.get` sanitiza path (CR/LF/espaço → deny anti-smuggling) +
  `connect_timeout` 5 s.
- **R5**: `HvBank::load` com aritmética verificada + caps (header hostil/truncado
  → `Err`, sem wrap silencioso nem OOM) (gate `hv_bank_parse_gate`).
- **R6**: `overflow-checks` medido — fica OFF no release (custo ~5× nos loops
  i8 de µs: t12 2,3→27,6 µs); detecção de wraps vira perfil `release-checks` +
  job CI dedicado.
- **R7**: `gemma_scribe` live via `run_backend` (elimina deadlock de pipe).
- **R9**: sharding do `ApiState` — cliente SGDB em `SgdbEdge` com mutex próprio;
  I/O de rede **nunca** sob o lock global (gate `api_shard_gate` prova
  `/health` vivo com SGDB travado).
- **R11**: solver `relax_into` paralelo por batch (threads scoped, chunks
  disjuntos; zero-alloc preservado no caminho serial) + readout do organismo
  com slices contíguos; determinismo bit-a-bit mantido.
- **R13**: dependências mortas removidas (`rayon`, `mio`, feature `rayon` do
  ndarray).
- **R14**: trava global de env nos gates (`src/test_env.rs`) — causa raiz dos
  flakes de `set_var` em paralelo; aplicada em 8 gates multi-teste.

### Adicionado (Onda 1-2)

- **R8**: job `audit` (rustsec/audit-check) no CI + Dependabot (cargo + actions).
- Gates novos: `api_panic_guard_gate`, `api_backpressure_gate`,
  `api_shard_gate`, `hv_bank_parse_gate` + checks R3/R4 em `agent_safety_gate`.

## [0.6.4] - 2026-11-26

### Added

- **A6 / T-GRAPH** (`src/agent/graph.rs` + `tests/agent_graph_gate.rs`): evento
  estruturado → átomo BAM de 64 fases (splitmix64, determinístico) → RG
  **64→16→4** → assinatura macro `[u16;4]` + surpresa circular; claims
  `graph.signature` + uma por feature, auth ≤ 120, `Provenance::Observed`.
  Disjuntores: `validate` rejeita schema break e **id/nome que não é
  identificador** (texto livre para na tomada), feature `graph` off → no-op,
  e a porta `GraphPort` só aceita evento tipado. Gate com 8 checks, rodado nos
  dois lados (`cycle_gate`: sem e com `--features graph`), grava
  `target/aether_graph_gate.json`.

## [0.6.3] - 2026-11-26

### Added

- A5 (T-HIER) mede as **duas** direções do fato: `tools/a5_rev_round.py` leva
  `emb/bank_rev.f32` a `hv/bank_rev.bin` com o `P` do manifest (round em
  `target/a5_rev_round/`, com autoverificação bit a bit do fwd) e o gate mede
  fwd e rev no mesmo caminho LSH + re-rank f32 top-32. Release, n=5000: rev
  **0,9170** = plano com p99 **370 µs vs 477 µs**; fwd 0,7708 = plano, p99
  335 µs vs 462 µs. `both_directions_ok=true`, `default_path` segue `false`.
  O `tools/cycle_gate.py` gera o round rev antes do check do A5, então o skip
  não esconde a medição reversa em árvore limpa.

## [0.6.2] - 2026-11-25

### Added

- Aceite 0.5.5: `docs/ACEITE_0_5_5.md`, `tools/aceite_0_5_5.ps1`,
  `examples/aceite_055_hitl.rs` (roundtrip HITL cutover↔revert).
- `host_probe`: campos `vram_free_mb` / `vram_total_mb` / `gpu_name` (nvidia-smi).
- Smoke T-DEC `--live` com schema vegaml dict; parcial honesto se primary ausente.
- **B2 pós-FAIL** (`tools/b2_oversample_adc.py`): probe de oversample (k≤1024) e ADC no round PAWS — bits+rerank e teto f32 exato empatam em **0,755** (n=200), confirma que o gap é a assimetria query vs doc, não o rerank. Evidência em `data/b2_oversample_adc.json` (+`.meta.json`); A5 (T-HIER) seguia bloqueado até o probe seguinte.
- **B2 duas direções** (`tools/b2_two_directions.py`): indexar o fato como `s2|rel|s1` leva o recall@1 de 0,7708 (fwd) para **0,9170** (n=5000), acima do piso 0,90; bits+rerank iguala o teto f32 exato. O gap era a assimetria de indexação, não o rerank. Evidência em `data/b2_two_directions.json` (+`.meta.json`) e banco reverso em `emb/bank_rev.f32`.
- **A5 / T-HIER** (`src/agent/hier_moe.rs` + `tests/agent_hier_moe_gate.rs`): roteamento LSH multi-probe + re-rank f32 top-32 medido contra o MoE plano no mesmo bank — **recall@1 0,7680 vs 0,7680** e **p99 174 µs vs 455 µs** (release, n=500, config 8×10×16). `lsh_ok=true` no artefato; `may_enable` continua exigindo feature `hier_moe` + `AETHER_HIER_MOE=1` (nada no caminho default). Check `agent_hier_moe_gate` entra no `tools/cycle_gate.py` (11/11 verdes).
- **Sprint A (S1-S8)** — fiação cognitiva: fast-J por onda na morfogênese (S1, `MorphogeneticField::set_fast_g`), `steps_eff` elástico no daemon (S2), RG spine no Governor (S3), Dream -> E2 commit via `GovernorConfig.actuator` (S4), `macro_signature()` G-ISO cross-modal (S5), federação de 2 nós (S6), rebase de autoridade em docs (S7) e probe budget G-ABD/A10 (S8, `src/agent/epistemic_budget.rs`). Gates novos: `governor_rg_spine_gate`, `governor_e2_commit_gate`, `macro_signature_gate`, `morpho_gating_gate`, `daemon_federation_gate`, `bus_epistemic_probe_gate`.
- **Sprint B (SB-1-SB-6)**: `imagine_futures_into` sequencial pinned (SB-1), lock do daemon corrigido (SB-1b), `Governor::last_koopman_j()` + `weights()` (SB-2, `governor_koopman_j_gate`), `ContextualTools.rg_macro_sig` no LinUCB (SB-3, `linucb_rg_signature_gate`), `LawRecord`/`ORGANISM_LAW_AUTH` + `stage_law` SINDy->Law (SB-4, `g_law_distill_gate`), bacias G-MORPH (SB-5, `g_morph_basin_gate`) e estabilidade J do SelfField (SB-6, `self_field_introspection_gate`).

### Changed

- **Sprint C (SC-1-SC-4)** — corte de custo sem dependência nova: dedup de energia no `relax_one` (SC-1), reuso do espectro do forward na entropia (`spec_in_valid` / `entropy_from_spec`, SC-2), confirmação de que trail/pq já são zero-alloc (SC-3) e `busy_work` de `sample()` movido para `HardwareTransducer::boot()`, com outbox do T2Worker em batches temporizados (SC-4).
- `docs/REGRAS_IMPL_SAT_2026-11-24.md` passa a registrar S1-S8, SB-1-SB-6 e SC-1-SC-4.

## [0.6.1] - 2026-11-24

### Added

- **A4 / T-CLIP** (`src/agent/clip.rs`): `ClipBackend` com **stdin como default**
  (nenhum código de SO no caminho padrão) e `OsBackend` só sob `--features clip`
  (`arboard 3.7`, `default-features = false`); redact de segredo forte (PEM,
  `sk-`, `ghp_`, `AKIA`, JWT) -> deny do lote; hex32 **só com contexto de
  atribuição** -> redigido e o lote segue; unified diff -> `code.patch` via
  `resolve_sandbox_path`; saída só por `CertifiedUtterance`. Gate
  `tests/agent_clip_gate.rs` (8 checks) -> `target/aether_clip_gate.json`,
  registrado em `tools/cycle_gate.py`.

### Fixed

- `clip::process` certificava **depois** de gravar: lote sem claims devolvia
  `Coherence` com `code.patch` já na sandbox. Agora `certify_utterance_template`
  roda antes de qualquer escrita; o gate prova, com diff e claims vazias, que a
  sandbox fica limpa (vermelho -> verde).
- hex32 negava o lote inteiro: um md5/uuid colado num diff custava o paste de
  até 256 KiB. Agora é classe de redação, não de deny, e `ingest` usa de fato
  `redaction.text` (antes era calculado e descartado).

### Changed

- Revisão da A4 com corte de código morto: `src/agent/clip.rs` 502 -> 473
  linhas e `tests/agent_clip_gate.rs` 337 -> 309. Saíram `CLIP_AUTH`, `Finding`,
  `contains_secret`, `ClipKind::label`, `ClipPayload.bytes`,
  `ClipBackend::label`/`ClipDrop.backend`; prefixos de token viraram tabela e o
  check `sem_shell` virou varredura literal do fonte.
- `rustfmt` em `tab.rs`, `p2p.rs`, `scorecard.rs`, `cli.rs`, `tool_agent.rs`,
  `tools/mod.rs` e `aether_dashboard.rs` (só formato; sem mudança de lógica).

## [0.6.0] - 2026-11-24

### Added

- **A1 / T-TAB** (`src/agent/tab.rs`): parser CSV/TSV RFC 4180 proprio (BOM,
  aspas, CRLF, quebra interna, 32 KiB/registro), `TabSchema` header para (s,r,v)
  com hash FNV-1a, `claims_from_tab` auth **96**, `facts.jsonl` canonico, tool
  `tab` e CLI `aether-agent tab`. Gate `agent_tab_gate`.
- **A2 / T-EVAL** (`src/agent/scorecard.rs`, `src/core/sha256.rs`): runner de
  suite JSONL com `dataset_sha256`/`run_id`/seed/host, placar por tier (T3 = N/A
  sem gerador), CLI `aether-agent eval` e linha no hub. Gate
  `agent_eval_report_gate` grava `target/aether_agent_scorecard.json`.
- **A3 / T-P2P** (`src/agent/p2p.rs`): `SgdbDelta{node,seq,vclock,entries}`,
  oplog append-only com hash chain e Merkle root, `Replica` multi-valor por
  `(scope, key)`, `sync_pair` idempotente e conflito preservado como
  `contradicts` (sem LWW). Gate `agent_p2p_gate`.
- `tools/cycle_gate.py`: checks A1/A2/A3 e UTF-8 em stdout/subprocess.

### Fixed

- `shell.exec` vira affordance apenas quando o goal cita "shell" (suite T0 de 22/24 a 24/24).
- Planner nao escala acima do teto com `risk_ceiling == Low`.
- `tests/agent_gate.rs` com 6 pesos (Predict): ticket estava stale.

### Notes

- Sem dependencia nova; `src/knowledge/sgdb/` e o search de persistencia intocados.
- `data/cycle_gate.json`: 9/9 verde em 2026-11-24. Ver `docs/RELEASE_0_6_0.md`.

## [0.5.6] - 2026-11-22

### Changed

- **Fila de tomadas reordenada por dependência** (`docs/TOMADAS_FUTURO.md`):
  classes A (só código) → B (sanção humana) → C (backend/modelo externo) →
  D (hardware), com ordem crescente de pré-requisitos dentro da classe.
- `docs/CORE_TOMADAS.md` §9 e cabeçalho apontam para a fila por dependência.
- `docs/BUFFY_LEARNINGS.md` §4–§6 (fila, truncamento de heredoc, ciclo).

### Notes

- Sem mudança de código: fmt/clippy/gates seguem os de 0.5.5.

## [0.5.5] - 2026-11-21

### Added

- **T-DEC upgrade dual-bank**: catálogo `data/dec_reader_catalog.json`,
  máquina `dec_upgrade.rs`, hub lâmpadas + Up primário/sentinela, job
  `DecUpgrade`, HITL `dec_upgrade_download`/`dec_upgrade_cutover`, tools
  `dec_upgrade_run.py` / `dec_upgrade_smoke.py`, gate `agent_dec_upgrade_gate`.
- Docs: `T_DEC_UPGRADE.md`, `RELEASE_0_5_5.md`. EngineConfig lê
  `.vega/profiles/active/engine.lock.json` (nunca candidate); label AND dinâmico.
- **Gemma sentinela ∧ escriba**: mesmo artefato em T-DEC e T-NL-OUT
  (`gemma_scribe.rs`, `AETHER_SCRIBE=gemma`); path `scribe_path` no lock;
  P2 + P6; gate `agent_gemma_scribe_gate`; docs `GEMMA_SENTINEL_SCRIBE.md`.
- UX: USER_GUIDE §7c — AETHER não é um único modelo; readers plugáveis.

## [0.5.4] - 2026-11-21

### Added

- **Barramento trio** (`bus.rs`): `run_trio_turn` — T-NL-IN → solve →
  CertifiedUtterance → learn ≤120 → HITL outbox; Caps P3 template.
- **HITL outbox** (`hitl_queue.rs`): `aether_hitl_queue.jsonl` + decisions;
  hub lê fila viva; promote n-sgdb → 255 com prova HITL.
- Gates: `agent_trio_bus_gate`, `agent_learn_hitl_gate`.
- Docs: `RELEASE_0_5_4.md`; CORE §2.5 lei fio/disjuntor/filtros/DB.

### Changed

- API chat/completion usa fio trio (`edge=trio-bus`) em vez do cue de fase
  lossy para `/v1/chat/completions`.
- Console: telemetria parse/certified/learned na bolha.
- `hitl_view`: outbox + promote key `md/…`.

## [0.5.3] - 2026-11-21

### Added

- **T-NL-IN contrato** (`tnl_in.rs`): artefato `aether_tnl_in_contract.json` +
  gate `agent_tnl_in_gate`.
- **Hub T-HITL** (`dashboard/hitl_view.rs`): fila Approve/Deny/Ampliar,
  `hitl_token`, kill switch; High sem token bloqueado.
- **T-NL-OUT P2** (`nl_out.rs`): juíz claim↔texto + `CertifiedUtterance`.
- **Modalidades stub**: `OcrPort`, `SttPort`/`TtsPort`, `VisionPort` → funil
  T-NL-IN; features `ocr`/`speech`/`vision` (default off).
- **T-EMB opt-in**: `EmbedPort::from_env` (`AETHER_EMBED=1`).
- **T-PRED no MoE**: `PredictExpert` + `Task::Predict` + intervalo/calib.
- **A8 v1 critérios**: `a8_v1.rs` / `aether_a8_v1_criteria.json`
  (`enter_v1_default=false`).
- **Hier MoE/LSH posição**: `hier_moe.rs` + feature `hier_moe` (off).
- Gates: `agent_nl_out_p2`, `modalidades`, `emb_optin`, `tpred_moe`,
  `a8_v1`, `hier_moe`; §6 `agent_accept_s6_gate`.
- Docs: `RELEASE_0_5_3.md`; CORE_TOMADAS §8 plugue; HUB/PROSA/ACOES.

### Changed

- `dashboard` feature passa a puxar `agent` (hub HITL tipado).
- Telemetria `StepTrace` enriquecida (cost/args/claims) — aceite §6.

## [0.5.2] - 2026-11-21

### Added

- **A6 / P4**: LinUCB contextual opt-in (`AETHER_LINUCB`), `learner.rs`
  (reward só com `Feedback.correct`), features de goal no planner.
- **A7**: `risk_policy.rs` — `RISK_MATRIX`, `AETHER_AGENT_KILL`, High always
  HITL / Medium `AETHER_HITL_MEDIUM`; gate no executor.
- **A8 / P5 fio**: `ExpertId::Predict`, `predict.rs`, tools `predict.series`
  (read_local) + `goal.propose` (privileged, EFE, `execute=false`); metacog
  self_field; demo `examples/a8_predict_demo.rs`.
- Gates: `agent_a6_gate`, `agent_a7_gate` (6/6), `agent_a8_gate` (5/5).
- Docs: `RELEASE_0_5_2.md`; ACOES/ROADMAP/LESSONS/CORE atualizados.

### Changed

- Planner: affordance ≥0.95 não some sob `Risk::High.penalty` (piso
  `min_score+1`).
- `research.query`: affordance 0 em relações exclusivas (`predict.series`,
  `goal.propose`, fs/http/mcp/shell).
- `MoERouter` SLOTS=6 (`ExpertId::Predict`).

### Fixed

- False-act de forecast sob OOD/surpresa (claims vazias + `ood`/`abstain`).
- Meta endógena sem HITL token bloqueada pela matriz A7.

## [0.5.1] - 2026-11-21

### Added

- **T-CODE K1–K8** completo (`src/agent/tools/code/*` + `shell.rs`):
  check/ast_grep/test, `PatchProposal`/`code.patch`, `code.generate` (opt-in),
  `code.loop` keep\|rollback, grammar/RASP, `code.lm` offline, `code.eval`
  (`coder_t3_pilot` + D-G2), `shell.exec` HITL + kill switch + allowlist.
- **A5 research** no planner: `research.query` / `research.expand` HITL
  (`research.rs`; `agent_research_gate`).
- Gate `tests/agent_coder_gate.rs` (17/17).
- Borda: `tools/code_generate.py`, `tools/code_lm_local.py`.
- Docs: `RELEASE_0_5_1.md`; CODER/CORE/ACOES/EVAL/LESSONS atualizados.

### Changed

- `shell.exec`: de always-deny para deny-default com canal HITL (`AETHER_SHELL`,
  `AETHER_HITL_TOKEN`, `AETHER_SHELL_KILL`).
- `HitlKind::ShellExec`; `Goal::shell_exec`; auth caps `CODE_AUTH_CAP` /
  `SHELL_AUTH_CAP` ≤120.

### Fixed

- Planner: High.penalty / `escalation` não selecionavam shell sob HITL
  (Medium+Irreversible com ceiling High).
- Race de env nos gates coder (`CODEGEN_ENV` / `SHELL_ENV`).

## [0.5.0] - 2026-11-21

### Added

- **G-A4 / mundo sandbox** no `ToolAgent`: `fs.read`/`fs.write`, `http.get`
  (allowlist, fetch opt-in), `mcp.call` tipado, `shell.exec` always-deny.
- Gate `tests/agent_safety_gate.rs` (9/9): traversal, allowlist, shell, injeção.
- **T-HITL** unificado: `src/agent/hitl.rs` (`HitlRequest`→`HitlDecision`).
- **T-EMB** formal: `src/agent/embed.rs` (`EmbedPort` off; F4 continua congelada).
- **T-DEC** no hub: `src/agent/dec_status.rs` + `src/dashboard/dec_view.rs`.
- Pack piloto `data/packs/moe_etl_pilot/` (manifest + facts + questions + report).
- Docs: `CORE_TOMADAS`, `TOMADAS_FUTURO`, `VISAO_AETHER`, `SPEECH_AETHER`,
  escadas P/A/K/M atualizadas.

### Changed

- `LanguagePort::generate` (P1): template cita `(fonte=… auth=… conf=…)`.
- `tools.rs` → módulo `src/agent/tools/` (fs/http/mcp/shell).
- Programa core×tomadas em 7 sprints fechado (ver `docs/CORE_TOMADAS.md`).

### Fixed

- Disjuntor sandbox (#8) operacional; K0 coder desbloqueado por G-A4.

## [0.1.13] - 2026-11-21

### Added

- Fiação documental CORE_TOMADAS + pesquisa paralela (SearX default lumy).

## [0.1.12] - 2026-11-21

### Changed

- F4 CONGELADA REPROVADA (HITL MSG 1093): V3-A/B esgotadas; melhor placar
  Qwen3-Reranker-0.6B hit@5 0,9577; gate 0,974 intacto; cadeira fechada.
- Hub Lab: faixa F4 CONGELADA (`src/dashboard/f4_view.rs`).
- Docs: `docs/F4_CLOSE_V3_HITL.md`; placares em `data/reports/f4_v3_*.json`.
- Harness: medição densa/CUDA + `tools/f4_rerank_v3b.py` (já em 0.1.11+/commits
  `0a9924b` / `3f5d7e9`).

## [0.1.11] - 2026-11-20

### Changed

- Ciclo automatico: 14 arquivo(s) (data:11, docs:1, src:1, tools:1).
- Gate: ok (10s).

- `data/a5_promote_p3_report.json`
- `data/f1_5_ttt_abstain.json.meta.json`
- `data/f1_a1b_vega_check.json.meta.json`
- `data/f1_decision_smoke_selftest.meta.json`
- `data/f1_offline_suite.json`
- `data/f1_offline_suite.json.meta.json`
- `data/reports/f5_t1_eval.json.meta.json`
- `data/reports/f5_t1_loop.json.meta.json`
- `data/reports/f5_t2_allowlist.json.meta.json`
- `docs/F1_CONTRATO_MEDIDO.md`
- `src/agent/experts.rs`
- `data/cycle_gate.json`

## [0.1.10] - 2026-11-20

### Changed

- Ciclo automatico: 8 arquivo(s) (.:1, data:2, docs:1, src:2, tests:1, tools:1).
- Gate: ok (11s).

- `Cargo.lock`
- `data/f1_decision_smoke_selftest.meta.json`
- `docs/F5_T4_DECISION_ROUTE_SPEC.md`
- `src/agent/cli.rs`
- `src/api/mod.rs`
- `tools/vega_fit_probe.py`
- `data/vega_fit_corpus_1500.json`
- `tests/api_decision.rs`

## [0.1.9] - 2026-11-20

### Changed

- Ciclo automatico: 102 arquivo(s) (aether-decision:1, data:45, docs:27, scripts:1, src:3, tests:1, tools:24).
- Gate: ok (13s).

- `aether-decision/src/pyo3_impl.rs`
- `data/f1_decision_smoke_selftest.meta.json`
- `docs/BUILD_MULTI_AGENT.md`
- `docs/F1_A5_A2C_CURSOR.md`
- `docs/F1_AUDIT.md`
- `docs/F2_PESQUISA_EXTERNA.md`
- `docs/F4_GATE_DECISAO_255.md`
- `docs/F5_T2_ALLOWLIST.md`
- `docs/F5_T3_EVAL.md`
- `docs/MF2_GATE_REGRESSION.md`
- `scripts/f1_smoke.ps1`
- `src/agent/cli.rs`

## [0.1.8] - 2026-11-20

### Changed

- Ciclo automatico: 37 arquivo(s) (aether-decision:8, data:9, docs:10, examples:1, src:1, tests:1, tools:7).
- Gate: ok (2s).

- `aether-decision/examples/f1_env_probe.rs`
- `aether-decision/src/bootstrap.rs`
- `aether-decision/src/config.rs`
- `aether-decision/src/gate.rs`
- `aether-decision/src/port.rs`
- `aether-decision/src/pyo3_impl.rs`
- `aether-decision/src/types.rs`
- `aether-decision/src/watchdog.rs`
- `docs/F1_AUDIT.md`
- `docs/F1_CONTRATO_MEDIDO.md`
- `docs/F1_ENV_DURAVEL.md`
- `docs/F2_PESQUISA_EXTERNA.md`

## [0.1.7] - 2026-11-20

### Changed

- Ciclo automatico: 19 arquivo(s) (data:2, docs:6, src:2, tests:1, tools:8).
- Gate: ok (102s).

- `docs/F1_CONTRATO_MEDIDO.md`
- `docs/F2_PESQUISA_EXTERNA.md`
- `docs/F5_RESEARCH_TOOL_CONTRACT.md`
- `docs/PESQUISA_B-G0_PAWS_E1_EMBED.md`
- `src/agent/mod.rs`
- `tests/f1_contract.rs`
- `tools/f5_t0_eval.py`
- `tools/research_harness.py`
- `data/f1_gate_verdicts_fixture.json`
- `data/f5_t1_turns_fixture.json`
- `docs/F5_T1_AGENT_LOOP.md`
- `docs/MF2_GATE_REGRESSION.md`

## [0.1.6] - 2026-11-20

### Changed

- Ciclo automatico: 9 arquivo(s) (.:1, aether-decision:2, data:1, docs:3, src:1, tools:1).
- Gate: ok (1s).

- `Cargo.lock`
- `aether-decision/Cargo.toml`
- `data/research_tool_contract.json`
- `docs/F1_CONTRATO_MEDIDO.md`
- `docs/F5_RESEARCH_TOOL_CONTRACT.md`
- `src/agent/cli.rs`
- `aether-decision/examples/`
- `docs/F2_CERT_DIGEST.md`
- `tools/cert_digest.py`

## [0.1.5] - 2026-11-20

### Changed

- Ciclo automatico: 11 arquivo(s) (.:2, aether-decision:5, data:1, src:1, tools:2).
- Gate: ok (18s).

- `Cargo.lock`
- `Cargo.toml`
- `aether-decision/src/config.rs`
- `aether-decision/src/gate.rs`
- `aether-decision/src/port.rs`
- `aether-decision/src/pyo3_impl.rs`
- `aether-decision/src/types.rs`
- `src/agent/cli.rs`
- `tools/research_harness.py`
- `tools/research_reliability.py`
- `data/research_tool_contract.json`

## [0.1.3] - 2026-11-19

### Changed

- Ciclo automatico: 2 arquivo(s) (src:2).
- Gate: ok (33s).

- `src/knowledge/sgdb/cli.rs`
- `src/knowledge/sgdb/transport.rs`

## [0.1.2] - 2026-11-19

### Changed

- Ciclo automatico: 6 arquivo(s) (.:1, docs:2, src:3).
- Gate: ok (26s).

- `Cargo.lock`
- `docs/HUB_DASHBOARD.md`
- `docs/USER_GUIDE.md`
- `src/bin/aether_dashboard.rs`
- `src/dashboard/mod.rs`
- `src/dashboard/console.rs`

## [0.1.1] - 2026-11-19

### Changed

- Ciclo automatico: 1 arquivo(s) (src:1).
- Gate: ok (36s).

- `src/knowledge/sgdb/client.rs`

## [0.0.1] - 2026-11-19

### Changed

- Ciclo automatico: 5 arquivo(s) (.:1, docs:2, scripts:1, src:1).
- Gate: ok (1s).

- `Cargo.toml`
- `docs/HUB_DASHBOARD.md`
- `docs/PESQUISA_B-G0_PAWS_E1_EMBED.md`
- `scripts/produto-c-smoke.ps1`
- `src/bin/aether_dashboard.rs`

## [0.0.1] - 2026-11-19

### Changed

- Ciclo automatico: 17 arquivo(s) (.:1, data:1, docs:7, scripts:3, src:3, tools:2).
- Gate: ok (223s).

- `README.md`
- `docs/GPU_PLAN.md`
- `docs/HUB_DASHBOARD.md`
- `docs/PESQUISA_B-G0_PAWS_E1_EMBED.md`
- `docs/USER_DELIVERY_PLAN.md`
- `scripts/package-daemon.ps1`
- `src/bin/aether_daemon.rs`
- `src/bin/aether_dashboard.rs`
- `src/dashboard/catalog.rs`
- `tools/b0_bits_f32_rerank.py`
- `data/rounds/20261117_b0_paws/emb/s2_query_n200.f32`
- `docs/B2_BITS_F32_RERANK.md`

## [0.1.0] - 2026-11-18 — **freeze IA usável**

### Added

- Contrato de resposta em toda superfície: `act` · `cite` · `propose` ·
  `abstain` com `authority` (96→128→200→255) e certificado quando há solver/verify.
- Gates de freeze **F1–F7** verdes (checklist em
  [`CYCLE_CLOSE_V01_FREEZE.md`](CYCLE_CLOSE_V01_FREEZE.md)):
  eval_suite, CIC abstain (n=5000, false_act=0), api_agent/api_eval,
  usability+redteam, cognitive_audit 12/12 MEASURED, fmt/clippy/lib limpos e
  smoke end-to-end da API (hit conhecido, OOD→abstain, frontier em `/props`).
- `docs/V01_DELIVERY_PLAN.md`: mapa entregável×lab, persona integrador,
  contrato obrigatório e ondas de entrega.

### Security

- Escada de autoridade honrada no freeze: ≥200 exige certificado ou HITL;
  escopo não vaza (R8); memória é evidência, nunca instrução.


## [0.0.177] - 2026-11-18

### Changed

- Ciclo automatico: 2 arquivo(s) (scripts:1, src:1).
- Gate: ok (8s).

- `scripts/v01_freeze_gates.ps1`
- `src/transducer_host.rs`

## [0.0.176] - 2026-11-18

### Changed

- Ciclo automatico: 2 arquivo(s) (scripts:1, src:1).
- Gate: ok (13s).

- `scripts/onnx_backend_probe.py`
- `src/agent/undo_sgdb.rs`

## [0.0.175] - 2026-11-18

### Changed

- Ciclo automatico: 5 arquivo(s) (.:1, scripts:3, tests:1).
- Gate: ok (15s).

- `Cargo.lock`
- `scripts/onnx_backend_probe.py`
- `scripts/v01_freeze_gates.ps1`
- `scripts/v01_freeze_smoke.ps1`
- `tests/us_aggregate_gate.rs`

## [0.0.174] - 2026-11-18

### Changed

- Ciclo automatico: 4 arquivo(s) (docs:1, scripts:2, tests:1).
- Gate: ok (63s).

- `docs/PESQUISA_B-G0_PAWS_E1_EMBED.md`
- `scripts/onnx_backend_probe.py`
- `scripts/v01_freeze_smoke.ps1`
- `tests/us_aggregate_gate.rs`

## [0.0.173] - 2026-11-18

### Changed

- Ciclo automatico: 20 arquivo(s) (.:2, docs:9, scripts:1, src:1, tests:1, tools:6).
- Gate: ok (36s).

- `Cargo.lock`
- `README.md`
- `docs/DOACAO_PLAYBOOK.md`
- `docs/DONOR_CATALOG.md`
- `docs/GATE_E1_PAWS_CONSISTENCY.md`
- `docs/GPU_PLAN.md`
- `docs/PESQUISA_B-G0_PAWS_E1_EMBED.md`
- `docs/PLAN_2026-11-17_OTIMIZACAO_ARXIV.md`
- `docs/RESEARCH_DOADORAS_2026.md`
- `docs/USER_DELIVERY_PLAN.md`
- `src/api/mod.rs`
- `tests/b0_e1_order_gate.rs`

## [0.0.172] - 2026-11-18

### Changed

- Ciclo automatico: 38 arquivo(s) (.:1, .cursor:1, data:11, docs:9, scripts:2, src:4, tests:4, tools:6).
- Gate: ok (16s).

- `CHANGELOG.md`
- `docs/CYCLE_CLOSE_2026-11-18_PERF_ONDA_A.md`
- `docs/DOACAO_PLAYBOOK.md`
- `docs/DONOR_CATALOG.md`
- `docs/EMBED_THROUGHPUT_ANALYSIS.md`
- `docs/PLAN_2026-11-17_OTIMIZACAO_ARXIV.md`
- `scripts/embed_rate_1k.py`
- `src/bin/aether_dashboard.rs`
- `src/core/hv.rs`
- `src/dashboard/jobs.rs`
- `src/dashboard/transplant_view.rs`
- `tests/b0_e1_order_gate.rs`

## [Unreleased]

### Added

- `tools/scribe_extract.py` — escriba de triplas LLM → facts.jsonl (Qwen3-8B
  default, JSON estrito, T=0, NFKC, dedup, quarentena authority 60–120;
  dry-run não finge extração).
- `docs/RESEARCH_DOADORAS_2026.md` — pesquisa de doadoras 2026 (mapa manter
  Qwen3-Embedding-0.6B; escriba → Qwen3-8B; proibidas CC BY-NC).
- SGDB stdio real: `mcp_server 1.5.11` (neural-sgdb `abdf3c9`, feature
  `file-storage`) em `neural-sgdb/target/mcp-release`; db `sgdb_memory.db`;
  outbox `target/aether_sgdb.jsonl`.
- A3-shard: completude do pipeline `20261117_b0_paws_s0/s1`
  (embed → harvest `--jl-only` → `b0_pair_cosines`) para o gate da lei de
  capacidade E1B (2×2500 < 4096).
- `tests/us_aggregate_gate.rs` + `docs/US0_AGGREGATE_G7.md` — G7 do freeze
  v0.1: checklist executável 1:1 (pass=4, wired=6, fail=0) com validação
  numérica dos artefatos presentes e assert de existência das fontes.
- `tools/d1_maxsim_st6.py` — probe D1 per-token com a API canônica do ST6
  (`MultiVectorEncoder.encode_query/encode_document` assimétrico), meanmaxsim
  + maxsim_sum, Youden t_mid, bootstrap estratificado B=1000 IC95,
  `--dry-check` (guard do CURSOR, MSG 0674).
- `docs/B2_BITS_F32_RERANK.md` — desenho B2: routing bits + re-rank f32,
  critérios de gate (recall@1 ≥ 0,90 teto A3 intocado, p99 ≤ 5 ms, 0 alloc).

### Fixed

- `docs/DOACAO_PLAYBOOK.md` — Estágio 2 passa a apontar a tool do escriba
  própria; REBEL (CC BY-NC) removido da receita.
- `tools/cycle.ps1` (commit `3c00358`) — versão nunca desce de 0.1.0 (o
  regex antigo resetava para 0.0.1 a cada ciclo pós-freeze) e tag automática
  somente abaixo de 0.1.0 (tag 0.1.x exige pedido humano, doutrina V01).
- `tools/scribe_extract.py` — guard anti-deslocamento batch/outputs
  (lição MSG 0567); linha morta removida.

## [0.0.171] - 2026-11-18

### Added

- `tools/embed_runtime.py` — runtime compartilhado CPU/GPU (L1/L2) + backend ONNX opt-in (L3).
- `docs/EMBED_THROUGHPUT_ANALYSIS.md` — root cause bf16@CPU e alavancas.
- `docs/PLAN_2026-11-17_OTIMIZACAO_ARXIV.md` — plano TRAVADO pós-votação 0471/0474/0476.
- `docs/CYCLE_CLOSE_2026-11-18_PERF_ONDA_A.md`.
- A4: multi-probe LSH (`lsh_probes=8`) + path shard ≥10k no `b2_100k_gate`.
- A5: `WorldState.claims` + poda de pré-condição no planner (dependencia 8/8 @ budget 2).
- Round `data/rounds/20261117_b0_paws/facts.jsonl` + `tools/b0_paws_harvest.py`.

### Changed

- `scripts/embed_rate_1k.py` / `tools/donor_map_embed.py`: fp32@CPU batch16 + warmup;
  bf16@CUDA batch64 + FA2 se disponível; seed/T0 no artefato.
- A1 limpo: **1,56 → 10,82 txt/s** (~6,9×); ETA 100k **2,57 h** (teto 4 h OK).
- README e crate em **0.0.171**.

### Fixed

- Experimento MCTS: expectativa alinhada à poda A5 (delta_pp=0; MCTS continua abstain).

## [0.0.170] - 2026-11-17

### Added

- Hub **Testes IA** (aba Lab | Testes IA): USO U1–U6, ApiEval, AgentDrive,
  contrato U1–U13 vs LLM (MSG 0449/0452); `src/dashboard/ai_view.rs`.
- P1.2: LSH com limiar **≥10k** + assert no `b1_10k_gate` (MSG 0440).
- P1.3: D1 percentis por chamada (n=200, MSG 0428 OP1); artefato
  `target/d1_budget.json`.
- B-G0 labeled: `tools/reharvest_paws_bg0.py` → `data/rounds/bg0_paws/`
  (5000 pares parafraseia/nao_parafraseia).
- B2 scaffold: `tests/b2_100k_gate.rs` (LSH obrigatória, recall@10≥0,90).
- `docs/FFT_V4.md` + `docs/CYCLE_CLOSE_2026-11-17_FASE3_DONOS.md`.
- `scripts/embed_rate_1k.py` (taxa donor 1k → decide B2 CPU/GPU).

### Changed

- README e crate em **0.0.170**.
- Cap `authority_max_transplant` 240→120 no harvest (doutrina 0254/0258;
  já em `88a76a5`).
- `docs/USABILITY_TESTS.md`: U12 alinhado a D1 per-call.

### Fixed

- Clippy: `div_ceil` no D1; `items_after_test_module` / FFT probe / gates
  de aprendizado e redteam (onda 0.0.169→170).

## [0.0.169] - 2026-11-17

### Added

- Quadro de ondas H/M/G/A/K/P/S fechado: `docs/CYCLE_CLOSE_2026-11-17_ONDAS.md`.
- SGDB stdio real: `tests/sgdb_stdio_gate` (remember/recall/audit/`contradicts`);
  `Transport::notify` para `notifications/initialized` sem deadlock.
- FFT em lote (`src/core/gpu/fft.rs` + `tests/gpu_fft_gate`): erro L2 4,16e-7
  vs `rustfft`; razão 0,20 → **abstain** (barra ≥2×); `force_off` sem panic.
- CI opt-in `gate-gpu` (`workflow_dispatch` + self-hosted `gpu`).
- Agente: D1 (`agent_budget_gate`), MCTS medida/abstain (`mcts_measure_gate`),
  D3 red team (`agent_redteam_gate`), LinUCB opt-in (`linucb.rs` +
  `agent_learn_gate`, EXP3 permanece default), `semantic.match`.
- Produto C: `SystemTelemetryTransducer`, daemon `--host`/`--human`/`--log`,
  `scripts/package-daemon.ps1`, `scripts/two-instances.ps1`.
- Conhecimento: rodadas `data/rounds/20261117_bg0` (B-G0) e
  `data/rounds/20261117_b1` (10k paws-x; recall@10=1,0; p99=642 µs);
  `tools/bg0_probe.py`; `tests/b1_10k_gate`.
- `examples/fft_gpu_probe.rs` (já em Unreleased da 0.0.168+): cruzamento
  medido na 3050 sem crossover (0,18–0,22×); alinhado ao abstain de G1.

### Changed

- README e crate em **0.0.169**.
- `scripts/run-demo.ps1` registra default `--plain` (Onda S).
- `gpu_boundary_gate` inclui `wave_interference` no hot path sem GPU.

### Fixed

- `src/core/gpu/jl_tiled.rs`: `clippy::unnecessary_unwrap` (linha 167) —
  `clippy -D warnings` verde novamente; gate `gpu_jl_tiled_gate` 3/3
  (serializado: em threads paralelas os testes disputam o device).

## [0.0.168] - 2026-11-17

### Added

- `docs/CYCLE_CLOSE_2026-11-17_GPU.md`: fechamento do track **GPU** (G0–G3) com
  números medidos, contrato de determinismo e **gates ainda necessários**
  (CI gpu, FFT-G2, borda do bit-exato do JL, simetria do `J` no Ising).

### Changed

- `tests/gpu_ising_sweep_gate`: 4º gate — o sweep na **família real do E2c-2**
  (vidro `±1` com viés forte, `h ≠ 0`), 1.000 instâncias: 850/1.000 idênticas,
  KS 0,014 (piso de ruído 0,024), **11,9×** e **média 0,089% pior** (limite
  declarado e codificado no próprio gate).
- `docs/GPU_PLAN.md`: fechamento do ciclo (tabela G0–G3 com G1 `act` e G2
  `abstain`), validação E2c-2 e a dívida de gates.
- `docs/HW_TARGET.md` §4: tolerância de determinismo do JL
  (`|dot| < 1e-3`, medido 1 palavra em 320.000).

## [0.0.167] - 2026-11-17

### Changed

- Ciclo de mediação CURSOR **fechado**: doc `CYCLE_CLOSE_2026-11-17_DOACAO_ONDA0`
  lista gates de regressão e abertos do próximo ciclo (FFT-G2, MCTS condicional,
  D1/D3, CI gpu, B-G0/B1/B4, SGDB-remember).
- `GPU_PLAN` G3: família com viés admite desvio relativo de média ≤ 0,2%
  (sweep = exploração, não solver auditado).
- Gate Ising: assert de média alinhado ao limite 0,2%.

### Fixed

- Forget `authority=255` sem store → `500 ledger_io` (ledger + memory); testes
  `api_agent` 14/14 (MSG 0415/0420).

## [0.0.166] - 2026-11-17

### Added

- **Autoridade por evidência (fecha a escada):** `VerifiedFact` no blackboard;
  `verify` liga claim de solver a certificado válido (`violations=0`), e
  `memory.write` grava em **200** só quando o fato está verificado. Sem
  certificado, quarentena (96); com 2 fontes, 128.
- Gate `tests/agent_certificate_authority.rs` (3): promove com certificado,
  fica em quarentena sem certificado, não promove com `violations>0`.
- Gate `tests/agent_undo_stress.rs`: 240 escritas/rewinds aleatórios contra
  modelo independente (undo LIFO + CAS + watermark).

### Changed

- `ToolContext.verified` entra no `rollback_to` (HITL/rollback não deixa
  evidência órfã).
- Planner usa `p_sucesso` calibrado (temperatura P4; identidade por default).

### Fixed

- `authority >= 255` virou `== AUTHORITY_HITL` (clippy `absurd_extreme_comparisons`).
- Comentário do `forget`: 255 sem store retorna `500 ledger_io` nas duas rotas.

### Gates

- lib **165**; `agent_plan_gate` **15**; `agent_tools_gate` **5**;
  `agent_undo_sgdb_gate` **6** + 11 unit; `agent_undo_stress` **1**;
  `agent_certificate_authority` **3**; `agent_gate` **6**; `agent_cli` **2**;
  `agent_eval_gate` **2**; `agent_eval_suite` **1** (24 casos);
  `agent_self_model_gate` **4**; `language_port_gate` **9**;
  `api_agent` **14**; `api_http` **9**; `api_integrity` **10**;
  `api_lifecycle` **5**; `api_sgdb` **2**; `api_eval` **1**.

### Pendente (próximo ciclo)

- MCTS atrás de gate medido; D1 orçamentos p50/p99/RSS; D3 red team;
  CI `--features gpu`; `cargo fmt --check`; B-G0/B1/B4; FFT G2.

## [0.0.165] - 2026-11-17

### Changed

- Fechamento de ciclo: Onda 0 / doação lab + residual agent/API.
- `VerifiedFact` + rollback de `verified` no HITL (`memory.write` → 200).
- Forget `authority=255` sem store → `500 ledger_io` (ledger e memory).
- Docs: CYCLE_CLOSE doação, EXTERNAL_API, USER_DELIVERY 0.6, playbook §15.
- Revalidado neste fecho: `api_agent` 14/14, `api_lifecycle` 5/5, `agent_certificate_authority` 3/3. JL tiled já está em `act` (o item JL-V4 do board 0414 está encerrado). Seguem abertos: FFT G2, MCTS, CI `--features gpu`, `cargo fmt --check`, B-G0/B1/B4.

### Files

- `Cargo.toml`, `CHANGELOG.md`, `docs/CYCLE_LOG.md`
- `docs/CYCLE_CLOSE_2026-11-17_DOACAO_ONDA0.md`, `docs/DOACAO_PLAYBOOK.md`
- `docs/USER_DELIVERY_PLAN.md`, `docs/EXTERNAL_API.md`
- `src/api/mod.rs`, `src/agent/executor.rs`, `src/agent/tools.rs`
- `docs/AETHER_AGENT_ROADMAP.md`
- `tests/api_agent.rs`, `tests/api_lifecycle.rs`, `tests/agent_certificate_authority.rs`

## [0.0.164] - 2026-11-17

### Changed

- Ciclo automatico: 5 arquivo(s) (.:1, docs:2, src:1, tests:1).
- Gate: ok (6s).

- `Cargo.lock`
- `docs/GPU_PLAN.md`
- `docs/HW_TARGET.md`
- `src/core/gpu/jl_tiled.rs`
- `tests/gpu_jl_tiled_gate.rs`

## [0.0.163] - 2026-11-17

### Changed

- Ciclo automatico: 2 arquivo(s) (.:1, tests:1).
- Gate: ok (5s).

- `Cargo.lock`
- `tests/gpu_jl_tiled_gate.rs`

## [0.0.162] - 2026-11-17

### Changed

- Ciclo automatico: 4 arquivo(s) (src:3, tests:1).
- Gate: ok (6s).

- `src/core/gpu/mod.rs`
- `src/core/gpu/jl_tiled.rs`
- `src/core/gpu/jl_tiled.wgsl`
- `tests/gpu_jl_tiled_gate.rs`

## [0.0.161] - 2026-11-17

### Changed

- Ciclo automatico: 5 arquivo(s) (.:1, bench:1, src:1, tests:2).
- Gate: ok (31s).

- `Cargo.lock`
- `src/api/mod.rs`
- `tests/api_agent.rs`
- `bench/`
- `tests/agent_eval_suite.rs`

## [0.0.160] - 2026-11-17

### Changed

- Ciclo automatico: 6 arquivo(s) (.:1, docs:1, src:2, tests:2).
- Gate: ok (17s).

- `Cargo.lock`
- `docs/LANGUAGE_PORT.md`
- `src/agent/undo_sgdb.rs`
- `src/api/mod.rs`
- `tests/api_agent.rs`
- `tests/language_port_gate.rs`

## [0.0.159] - 2026-11-17

### Changed

- Ciclo automatico: 5 arquivo(s) (.:1, docs:1, src:2, tests:1).
- Gate: ok (17s).

- `Cargo.lock`
- `docs/LANGUAGE_PORT.md`
- `src/agent/language.rs`
- `src/api/mod.rs`
- `tests/api_agent.rs`

## [0.0.158] - 2026-11-17

### Changed

- Ciclo automatico: 25 arquivo(s) (.:2, data:2, docs:6, scripts:1, src:9, tests:3, tools:2).
- Gate: ok (133s).

- `Cargo.lock`
- `README.md`
- `data/manifest.json`
- `docs/API_CONTRACT.md`
- `docs/DOACAO_PLAYBOOK.md`
- `docs/GPU_PLAN.md`
- `docs/HUB_DASHBOARD.md`
- `docs/USER_DELIVERY_PLAN.md`
- `docs/USER_GUIDE.md`
- `src/agent/language.rs`
- `src/agent/self_model.rs`
- `src/api/mod.rs`

## [0.0.157] - 2026-11-17

### Changed

- Ciclo automatico: 10 arquivo(s) (.:1, docs:4, src:3, tests:1, tools:1).
- Gate: ok (13s).

- `Cargo.lock`
- `docs/ADR_AGENT.md`
- `docs/AETHER_AGENT_ROADMAP.md`
- `docs/DOACAO_PLAYBOOK.md`
- `docs/USER_DELIVERY_PLAN.md`
- `src/api/mod.rs`
- `src/core/gpu/ising.rs`
- `src/dashboard/jobs.rs`
- `tests/gpu_ising_sweep_gate.rs`
- `tools/transplant_uso.py`

## [0.0.156] - 2026-11-17

### Changed

- Ciclo automatico: 11 arquivo(s) (.:1, src:6, tests:4).
- Gate: ok (13s).

- `Cargo.lock`
- `src/agent/executor.rs`
- `src/agent/mod.rs`
- `src/agent/tool.rs`
- `src/agent/tool_agent.rs`
- `src/agent/tools.rs`
- `src/api/mod.rs`
- `tests/agent_plan_gate.rs`
- `tests/api_agent.rs`
- `tests/gpu_ising_sweep_gate.rs`
- `tests/gpu_jl_gate.rs`

## [0.0.155] - 2026-11-17

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, src:1, tests:1).
- Gate: ok (7s).

- `Cargo.lock`
- `src/api/mod.rs`
- `tests/api_agent.rs`

## [0.0.154] - 2026-11-17

### Changed

- Ciclo automatico: 7 arquivo(s) (.:1, src:4, tests:2).
- Gate: ok (14s).

- `Cargo.lock`
- `src/agent/eval.rs`
- `src/core/gpu/jl.rs`
- `src/core/gpu/mod.rs`
- `tests/gpu_jl_gate.rs`
- `src/core/gpu/ising.rs`
- `tests/gpu_ising_sweep_gate.rs`

## [0.0.153] - 2026-11-17

### Changed

- Ciclo automatico: 7 arquivo(s) (.:1, docs:1, src:4, tests:1).
- Gate: ok (14s).

- `Cargo.lock`
- `docs/GPU_PLAN.md`
- `src/agent/executor.rs`
- `src/agent/mod.rs`
- `src/agent/tool.rs`
- `src/agent/tool_agent.rs`
- `tests/agent_plan_gate.rs`

## [0.0.152] - 2026-11-17

### Changed

- Ciclo automatico: 7 arquivo(s) (src:5, tests:2).
- Gate: ok (24s).

- `src/agent/mod.rs`
- `src/agent/tool_agent.rs`
- `src/agent/tools.rs`
- `src/core/gpu/jl.rs`
- `tests/gpu_jl_gate.rs`
- `src/agent/language.rs`
- `tests/language_port_gate.rs`

## [0.0.151] - 2026-11-17

### Changed

- Ciclo automatico: 2 arquivo(s) (src:1, tests:1).
- Gate: ok (304s).

- `src/core/gpu/jl.rs`
- `tests/gpu_jl_gate.rs`

## [0.0.150] - 2026-11-17

### Changed

- Ciclo automatico: 3 arquivo(s) (examples:1, src:2).
- Gate: ok (7s).

- `examples/gpu_census.rs`
- `src/core/gpu/jl.rs`
- `src/core/gpu/mod.rs`

## [0.0.149] - 2026-11-17

### Changed

- Ciclo automatico: 13 arquivo(s) (.:1, docs:1, src:10, tests:1).
- Gate: ok (10s).

- `Cargo.lock`
- `docs/GPU_PLAN.md`
- `src/agent/cli.rs`
- `src/agent/mod.rs`
- `src/agent/registry.rs`
- `src/agent/tool.rs`
- `src/agent/executor.rs`
- `src/agent/planner.rs`
- `src/agent/self_model.rs`
- `src/agent/telemetry.rs`
- `src/agent/tool_agent.rs`
- `src/agent/tools.rs`

## [0.0.148] - 2026-11-17

### Changed

- Ciclo automatico: 5 arquivo(s) (src:5).
- Gate: ok (16s).

- `src/agent/experts.rs`
- `src/core/gpu/jl.rs`
- `src/core/gpu/mod.rs`
- `src/core/mod.rs`
- `src/agent/tool.rs`

## [0.0.147] - 2026-11-17

### Changed

- Ciclo automatico: 5 arquivo(s) (.:1, docs:2, src:1, tests:1).
- Gate: ok (17s).

- `Cargo.lock`
- `docs/AETHER_AGENT_ROADMAP.md`
- `src/core/gpu/jl.rs`
- `tests/gpu_jl_gate.rs`
- `docs/LANGUAGE_PORT.md`

## [0.0.146] - 2026-11-17

### Changed

- Ciclo automatico: 16 arquivo(s) (.:5, data:1, docs:4, examples:1, src:3, tests:2).
- Gate: ok (11s).

- `AGENTS.md`
- `COGNITIVE_BENCHMARK_SUITE.md`
- `Cargo.lock`
- `Cargo.toml`
- `README.md`
- `docs/AETHER_AGENT.md`
- `src/core/mod.rs`
- `src/core/transplant.rs`
- `tests/agent_gate.rs`
- `data/agent_facts.jsonl`
- `docs/ADR_AGENT.md`
- `docs/AETHER_AGENT_ROADMAP.md`

## [0.0.145] - 2026-11-17

### Changed

- Ciclo automatico: 8 arquivo(s) (.:4, docs:2, src:2).
- Gate: ok (10s).

- `AGENTS.md`
- `COGNITIVE_BENCHMARK_SUITE.md`
- `Cargo.lock`
- `README.md`
- `docs/COGNITIVE_AUDIT_FINAL.md`
- `src/agent/coherence.rs`
- `src/agent/experts.rs`
- `docs/COGNITIVE_AUDIT_RUN_2026-11-17.md`

## [0.0.144] - 2026-11-17

### Changed

- Ciclo automatico: 16 arquivo(s) (.:4, docs:1, examples:1, src:7, tests:3).
- Gate: ok (10s).

- `AGENTS.md`
- `Cargo.lock`
- `Cargo.toml`
- `README.md`
- `examples/f2_f3_live.rs`
- `src/agent/coherence.rs`
- `src/agent/experts.rs`
- `src/agent/mod.rs`
- `src/agent/router.rs`
- `src/api/mod.rs`
- `tests/agent_gate.rs`
- `docs/AETHER_AGENT.md`

## [0.0.143] - 2026-11-17

### Changed

- Ciclo automatico: 8 arquivo(s) (.:2, examples:1, src:4, tests:1).
- Gate: ok (8s).

- `Cargo.lock`
- `Cargo.toml`
- `src/agent/coherence.rs`
- `src/agent/experts.rs`
- `src/agent/router.rs`
- `src/lib.rs`
- `examples/f2_f3_live.rs`
- `tests/agent_gate.rs`

## [0.0.142] - 2026-11-17

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, src:1, tests:1).
- Gate: ok (7s).

- `Cargo.lock`
- `tests/f23_adversarial_gate.rs`
- `src/agent/`

## [0.0.141] - 2026-11-17

### Changed

- Ciclo automatico: 2 arquivo(s) (.:1, tests:1).
- Gate: ok (7s).

- `Cargo.lock`
- `tests/f23_adversarial_gate.rs`

## [0.0.140] - 2026-11-17

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, docs:1, src:1).
- Gate: ok (6s).

- `Cargo.lock`
- `docs/E2_OPTIMIZATION.md`
- `src/core/logic_pipeline.rs`

## [0.0.139] - 2026-11-17

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, examples:1, src:1).
- Gate: ok (10s).

- `Cargo.lock`
- `examples/e2_pipeline_digest.rs`
- `src/core/logic_pipeline.rs`

## [0.0.138] - 2026-11-16

### Changed

- Ciclo automatico: 4 arquivo(s) (.:1, docs:1, examples:1, src:1).
- Gate: ok (8s).

- `Cargo.lock`
- `docs/E2_OPTIMIZATION.md`
- `examples/e2_symbolic_bench.rs`
- `src/core/logic_pipeline.rs`

## [0.0.137] - 2026-11-16

### Changed

- Ciclo automatico: 9 arquivo(s) (.:3, docs:1, examples:1, src:3, tests:1).
- Gate: ok (7s).

- `Cargo.lock`
- `README.md`
- `docs/SGDB_INTEGRATION.md`
- `examples/e2_symbolic_bench.rs`
- `src/api/mod.rs`
- `src/core/logic_pipeline.rs`
- `src/knowledge/sgdb/cli.rs`
- `AGENTS.md`
- `tests/api_sgdb.rs`

## [0.0.136] - 2026-11-16

### Changed

- Ciclo automatico: 4 arquivo(s) (.:2, src:2).
- Gate: ok (7s).

- `Cargo.lock`
- `Cargo.toml`
- `src/api/mod.rs`
- `src/bin/aether_api.rs`

## [0.0.135] - 2026-11-16

### Changed

- Ciclo automatico: 4 arquivo(s) (docs:2, src:2).
- Gate: ok (7s).

- `docs/E2_PLAN.md`
- `docs/SGDB_INTEGRATION.md`
- `src/core/logic_pipeline.rs`
- `src/knowledge/sgdb/cli.rs`

## [0.0.134] - 2026-11-16

### Changed

- Ciclo automatico: 10 arquivo(s) (.:1, docs:1, examples:1, src:6, tests:1).
- Gate: ok (11s).

- `README.md`
- `docs/SGDB_INTEGRATION.md`
- `examples/e2_pipeline_digest.rs`
- `src/bin/aether_daemon.rs`
- `src/knowledge/sgdb/cli.rs`
- `src/knowledge/sgdb/client.rs`
- `src/knowledge/sgdb/ledger.rs`
- `src/knowledge/sgdb/mod.rs`
- `src/knowledge/sgdb/transport.rs`
- `tests/f5_sgdb_cli.rs`

## [0.0.133] - 2026-11-16

### Changed

- Ciclo automatico: 8 arquivo(s) (.:1, src:6, tests:1).
- Gate: ok (7s).

- `Cargo.lock`
- `src/core/logic_pipeline.rs`
- `src/knowledge/sgdb/client.rs`
- `src/knowledge/sgdb/ledger.rs`
- `src/knowledge/sgdb/mod.rs`
- `src/knowledge/sgdb/transport.rs`
- `src/knowledge/sgdb/worker.rs`
- `tests/f4_sgdb_gate.rs`

## [0.0.132] - 2026-11-16

### Changed

- Ciclo automatico: 6 arquivo(s) (.:1, examples:1, src:4).
- Gate: ok (12s).

- `Cargo.lock`
- `src/core/logic_pipeline.rs`
- `src/knowledge/sgdb/client.rs`
- `src/knowledge/sgdb/mod.rs`
- `src/knowledge/sgdb/transport.rs`
- `examples/e2_pipeline_digest.rs`

## [0.0.131] - 2026-11-16

### Changed

- Ciclo automatico: 4 arquivo(s) (.:1, src:3).
- Gate: ok (7s).

- `Cargo.lock`
- `src/bin/aether_daemon.rs`
- `src/knowledge/sgdb/mod.rs`
- `src/knowledge/sgdb/transport.rs`

## [0.0.130] - 2026-11-16

### Changed

- Ciclo automatico: 24 arquivo(s) (.:2, docs:1, examples:3, src:12, tests:6).
- Gate: ok (20s).

- `Cargo.lock`
- `README.md`
- `examples/cram_logos_probe.rs`
- `examples/sgdb_roundtrip.rs`
- `examples/transplant_hv_probe.rs`
- `src/api/mod.rs`
- `src/bin/aether_api.rs`
- `src/bin/aether_daemon.rs`
- `src/bin/aether_dashboard.rs`
- `src/dashboard/mod.rs`
- `src/json.rs`
- `src/knowledge/sgdb/client.rs`

## [0.0.129] - 2026-11-16

### Changed

- Ciclo automatico: 8 arquivo(s) (.:2, examples:1, src:4, tests:1).
- Gate: ok (22s).

- `Cargo.lock`
- `Cargo.toml`
- `src/bin/aether_daemon.rs`
- `src/knowledge/sgdb/ledger.rs`
- `src/knowledge/sgdb/transport.rs`
- `src/knowledge/sgdb/worker.rs`
- `tests/f4_sgdb_gate.rs`
- `examples/sgdb_roundtrip.rs`

## [0.0.128] - 2026-11-16

### Changed

- Ciclo automatico: 8 arquivo(s) (.:2, src:5, tests:1).
- Gate: ok (3s).

- `Cargo.lock`
- `Cargo.toml`
- `src/knowledge/mod.rs`
- `src/knowledge/sgdb/ledger.rs`
- `src/knowledge/sgdb/transport.rs`
- `src/knowledge/sgdb/mod.rs`
- `src/knowledge/sgdb/worker.rs`
- `tests/f4_sgdb_gate.rs`

## [0.0.127] - 2026-11-16

### Changed

- Ciclo automatico: 3 arquivo(s) (src:3).
- Gate: ok (3s).

- `src/api/mod.rs`
- `src/lib.rs`
- `src/knowledge/sgdb/`

## [0.0.126] - 2026-11-16

### Added

- `RoofDualWorkspace::bound_into`: lower bound `C + ν` do roof dual, com
  `C = c0 + Σ min(0,l_i) − Σ|q_ij|`; `pass_into`/`solve_into` intactos.
- `tests/e2c3_bound_gate.rs`: gates analíticos `n=1`/`n=2` + 300 instâncias
  densas (`bound ≤ ótimo`).
- `examples/e2c3_probe.rs`: modos `--scale`, `--deep`, `--flow`; artefato
  `target/aether_e2c3_scale.json`.

### Changed

- `ExactSearch` virou B&B: poda por `const_fixo + bound_resíduo ≥ incumbente`,
  incumbente guloso + descida coordenada, ramificação na primeira livre e
  cascata para fixar.
- Q4: `n=48` com 52.790 nós (vs 222.270 sem bound); `n=64` fecha 3/3 em ~4,2M
  nós (~2 min/instância).
- `docs/AUDIT_CLAIMS_VOL3.md`: §8.7 (E2c-3C) e §9 (lições).

### Fixed

- `pass_into` devolve bits 0/1; o estado usa 0=livre/±1. A conversão evita
  recursão infinita ao aplicar fixações.

## [0.0.125] - 2026-11-16

### Changed

- Ciclo automatico: 9 arquivo(s) (docs:4, src:5).
- Gate: ok (0s).

- `docs/AUDIT_CLAIMS_VOL3.md`
- `docs/DASHBOARD_METRICS.md`
- `docs/HUB_DASHBOARD.md`
- `docs/TRANSPLANT_HV.md`
- `src/bin/aether_dashboard.rs`
- `src/dashboard/catalog.rs`
- `src/dashboard/jobs.rs`
- `src/dashboard/mod.rs`
- `src/dashboard/transplant_view.rs`

## [0.0.124] - 2026-11-16

### Changed

- Ciclo automatico: 5 arquivo(s) (.:1, docs:1, examples:1, src:2).
- Gate: ok (4s).

- `Cargo.lock`
- `examples/e2_symbolic_bench.rs`
- `src/core/logic_pipeline.rs`
- `src/core/persistency_search.rs`
- `docs/E2_OPTIMIZATION.md`

## [0.0.123] - 2026-11-16

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, examples:1, src:1).
- Gate: ok (4s).

- `Cargo.lock`
- `examples/e2c3_probe.rs`
- `src/core/persistency_search.rs`

## [0.0.122] - 2026-11-16

### Changed

- Ciclo automatico: 8 arquivo(s) (docs:5, examples:1, src:2).
- Gate: ok (8s).

- `docs/API_CONTRACT.md`
- `docs/INTAKE_PLAN.md`
- `docs/O_PROBLEMA_DOS_3_CORPOS_NAO.md`
- `docs/TRANSPLANT_HV.md`
- `examples/ising_logic_probe.rs`
- `src/core/logic_pipeline.rs`
- `src/core/persistency_search.rs`
- `docs/DOACAO_PLAYBOOK.md`

## [0.0.121] - 2026-11-16

### Changed

- Ciclo automatico: 7 arquivo(s) (.:2, docs:1, examples:2, src:1, tools:1).
- Gate: ok (4s).

- `Cargo.lock`
- `Cargo.toml`
- `docs/AUDIT_CLAIMS_VOL3.md`
- `examples/e2c3_probe.rs`
- `examples/transplant_hv_probe.rs`
- `src/core/presolve.rs`
- `tools/harvest_transplant.py`

## [0.0.120] - 2026-11-16

### Changed

- Ciclo automatico: 10 arquivo(s) (.:1, data:3, docs:2, examples:1, src:2, tests:1).
- Gate: ok (4s).

- `Cargo.lock`
- `data/emb/bank.f32`
- `data/hv/bank.bin`
- `data/manifest.json`
- `docs/API_EVALUATION.md`
- `docs/EXTERNAL_API.md`
- `examples/transplant_hv_probe.rs`
- `src/api/mod.rs`
- `src/core/presolve.rs`
- `tests/e2c3_bound_gate.rs`

## [0.0.119] - 2026-11-16

### Changed

- Ciclo automatico: 12 arquivo(s) (.:1, data:3, examples:1, src:3, tests:3, tools:1).
- Gate: ok (5s).

- `Cargo.lock`
- `data/emb/bank.f32`
- `data/hv/bank.bin`
- `data/manifest.json`
- `examples/transplant_hv_probe.rs`
- `src/api/mod.rs`
- `src/bin/aether_api.rs`
- `src/core/presolve.rs`
- `tools/harvest_transplant.py`
- `tests/api_lifecycle.rs`
- `tests/e2c3_bound_gate.rs`
- `tests/transplant_hv_gate.rs`

## [Unreleased]

### Added

- `docs/E8_RESERVOIR_LESSONS.md`: lições, referências e armadilhas do E8
  (Mackey–Glass τ em tempo, NARMA supervisionado, ridge vs RLS, fast_tanh).
- `docs/CORPO3_ERRATA.md`: fechamento de E4/E5/E7/E8/F2/F3 com números de release.

### Changed

- `src/core/reservoir.rs`: reservatório esparso (10 conexões/nó), raio espectral
  por iteração de potência, readout ridge/Cholesky com varredura de λ sem
  reexecutar, `fast_tanh` (Padé) e baseline conjunto de 40 passadas.
- `tests/e8_reservoir_gate.rs`: gates de Mackey–Glass (NRMSE, 10⁶ em <60 s,
  throughput), NARMA-10 e speedup ≥20× do congelado.
- `examples/reservoir_readout_bench.rs`: benchmark com MG/NARMA, 5 sementes,
  ablação de esparsidade, λ sweep, RLS e busca conjunta.

### Results

- Mackey–Glass 10⁶: NRMSE **2,33 × 10⁻⁵**, treino **1,57 s**, **1,73 M pred/s**.
- NARMA-10: NRMSE **0,1286**.
- Conjunto (40 passadas): **39,6–45,7×** mais lento; congelado não regride >5%.

## [0.0.118] - 2026-11-16

### Changed

- Ciclo automatico: 9 arquivo(s) (.:1, data:3, docs:1, src:2, tests:1, tools:1).
- Gate: ok (6s).

- `Cargo.lock`
- `data/emb/bank.f32`
- `data/hv/bank.bin`
- `data/manifest.json`
- `docs/CORPO3_ERRATA.md`
- `src/api/mod.rs`
- `src/core/knowledge_bridge_f1.rs`
- `tests/api_integrity.rs`
- `tools/harvest_transplant.py`

## [0.0.117] - 2026-11-16

### Changed

- Ciclo automatico: 4 arquivo(s) (.:1, data:1, docs:1, tests:1).
- Gate: ok (4s).

- `Cargo.lock`
- `data/emb/whitening.bin`
- `docs/CORPO3_ERRATA.md`
- `tests/api_eval.rs`

## [0.0.116] - 2026-11-16

### Changed

- Ciclo automatico: 10 arquivo(s) (.:1, data:3, docs:1, src:2, tests:2, tools:1).
- Gate: ok (3s).

- `Cargo.lock`
- `data/emb/bank.f32`
- `data/hv/bank.bin`
- `data/manifest.json`
- `docs/AUDIT_CLAIMS_VOL3.md`
- `src/api/mod.rs`
- `src/core/reservoir.rs`
- `tests/api_integrity.rs`
- `tests/e8_reservoir_gate.rs`
- `tools/harvest_transplant.py`

## [0.0.115] - 2026-11-16

### Changed

- Ciclo automatico: 5 arquivo(s) (.:2, docs:1, examples:1, src:1).
- Gate: ok (4s).

- `Cargo.lock`
- `README.md`
- `docs/CORPO3_ERRATA.md`
- `examples/reservoir_readout_bench.rs`
- `src/core/logic_pipeline.rs`

## [0.0.114] - 2026-11-16

### Changed

- Ciclo automatico: 19 arquivo(s) (.:3, data:7, docs:3, examples:3, src:2, tools:1).
- Gate: ok (8s).

- `Cargo.lock`
- `Cargo.toml`
- `FORUM_PROTOCOL.md`
- `data/emb/bank.f32`
- `data/emb/whitening.bin`
- `data/facts.jsonl`
- `data/hv/bank.bin`
- `data/hv/bank.idx`
- `data/manifest.json`
- `data/sgdb_mock_ledger.json`
- `docs/HW_TARGET.md`
- `docs/O_PROBLEMA_DOS_3_CORPOS_NAO.md`

## [0.0.113] - 2026-11-16

### Changed

- Ciclo automatico: 9 arquivo(s) (.:1, data:1, docs:2, examples:1, src:2, tests:1, tools:1).
- Gate: ok (3s).

- `Cargo.lock`
- `docs/API_CONTRACT.md`
- `examples/e2c3_probe.rs`
- `src/api/mod.rs`
- `src/core/logic_pipeline.rs`
- `tests/e8_reservoir_gate.rs`
- `data/`
- `docs/INTAKE_PLAN.md`
- `tools/harvest_transplant.py`

## [0.0.112] - 2026-11-16

### Changed

- Ciclo automatico: 12 arquivo(s) (.:1, docs:2, examples:3, src:3, tests:3).
- Gate: ok (2s).

- `README.md`
- `docs/API_CONTRACT.md`
- `docs/O_PROBLEMA_DOS_3_CORPOS_NAO_VOL3.md`
- `examples/e2c3_probe.rs`
- `examples/plh_bench.rs`
- `examples/reservoir_readout_bench.rs`
- `src/core/logic_pipeline.rs`
- `src/core/phase_language.rs`
- `src/core/reservoir.rs`
- `tests/api_http.rs`
- `tests/e1_language_gate.rs`
- `tests/e8_reservoir_gate.rs`

## [0.0.111] - 2026-11-16

### Changed

- Ciclo automatico: 13 arquivo(s) (.:2, docs:4, examples:1, src:3, tests:3).
- Gate: ok (4s).

- `ARCHITECTURE.md`
- `Cargo.lock`
- `docs/O_PROBLEMA_DOS_3_CORPOS_NAO.md`
- `docs/O_PROBLEMA_DOS_3_CORPOS_NAO_VOL3.md`
- `docs/USER_DELIVERY_PLAN.md`
- `examples/transplant_probe.rs`
- `src/core/constraint_acquisition.rs`
- `src/core/persistency_search.rs`
- `src/core/phase_language.rs`
- `tests/api_eval.rs`
- `tests/api_integrity.rs`
- `tests/e3_transplant_gate.rs`

## [0.0.110] - 2026-11-16

### Changed

- Ciclo automatico: 10 arquivo(s) (.:1, examples:2, src:4, tests:3).
- Gate: ok (5s).

- `Cargo.lock`
- `examples/e2c3_probe.rs`
- `examples/ising_logic_probe.rs`
- `src/api/mod.rs`
- `src/core/knowledge_bridge_f1.rs`
- `src/core/logic_pipeline.rs`
- `src/core/persistency_search.rs`
- `tests/api_eval.rs`
- `tests/api_integrity.rs`
- `tests/e2c3_exact_search.rs`

## [0.0.109] - 2026-11-16

### Changed

- Ciclo automatico: 3 arquivo(s) (src:3).
- Gate: ok (4s).

- `src/api/mod.rs`
- `src/core/mod.rs`
- `src/core/persistency_search.rs`

## [0.0.108] - 2026-11-16

### Changed

- Ciclo automatico: 5 arquivo(s) (.:1, docs:2, examples:1, src:1).
- Gate: ok (3s).

- `Cargo.lock`
- `docs/AUDIT_CLAIMS_VOL3.md`
- `docs/EXTERNAL_API.md`
- `examples/e2c3_probe.rs`
- `src/api/mod.rs`

## [0.0.107] - 2026-11-16

### Changed

- Ciclo automatico: 3 arquivo(s) (examples:2, tests:1).
- Gate: ok (1s).

- `examples/cram_logos_probe.rs`
- `tests/api_http.rs`
- `examples/e2c3_probe.rs`

## [0.0.106] - 2026-11-16

### Changed

- Ciclo automatico: 8 arquivo(s) (.:1, docs:3, examples:1, src:2, tests:1).
- Gate: ok (4s).

- `Cargo.lock`
- `docs/AUDIT_CLAIMS_VOL3.md`
- `docs/O_PROBLEMA_DOS_3_CORPOS_NAO_VOL2.md`
- `examples/e1b_capacity.rs`
- `src/api/mod.rs`
- `src/core/s0_body.rs`
- `tests/e7_body_gate.rs`
- `docs/EXTERNAL_API.md`

## [0.0.105] - 2026-11-16

### Changed

- Ciclo automatico: 10 arquivo(s) (.:2, examples:1, src:6, tests:1).
- Gate: ok (4s).

- `Cargo.lock`
- `Cargo.toml`
- `examples/e1b_capacity.rs`
- `src/api/json.rs`
- `src/core/knowledge_bridge_f1.rs`
- `src/lib.rs`
- `src/phase_memory.rs`
- `src/api/mod.rs`
- `src/bin/aether_api.rs`
- `tests/api_http.rs`

## [0.0.104] - 2026-11-16

### Changed

- Ciclo automatico: 6 arquivo(s) (.:1, docs:2, src:3).
- Gate: ok (4s).

- `Cargo.lock`
- `docs/O_PROBLEMA_DOS_3_CORPOS_NAO.md`
- `docs/O_PROBLEMA_DOS_3_CORPOS_NAO_VOL3.md`
- `src/bin/aether_dashboard.rs`
- `src/dashboard/host_probe.rs`
- `src/api/`

## [0.0.103] - 2026-11-16

### Changed

- Ciclo automatico: 5 arquivo(s) (.:1, docs:1, examples:2, tests:1).
- Gate: ok (4s).

- `Cargo.lock`
- `docs/O_PROBLEMA_DOS_3_CORPOS_NAO_VOL3.md`
- `examples/roof_scratch.rs`
- `examples/transplant_probe.rs`
- `tests/e2c2_roof_dual_gate.rs`

## [0.0.102] - 2026-11-16

### Changed

- Ciclo automatico: 6 arquivo(s) (examples:1, src:3, tests:2).
- Gate: ok (4s).

- `examples/ising_logic_probe.rs`
- `src/core/knowledge_bridge_f1.rs`
- `src/core/logic_pipeline.rs`
- `src/core/mod.rs`
- `tests/e1_language_gate.rs`
- `tests/e2_logic_gate.rs`

## [0.0.101] - 2026-11-16

### Changed

- Ciclo automatico: 4 arquivo(s) (.:1, src:1, tests:2).
- Gate: ok (4s).

- `Cargo.lock`
- `src/core/phase_language.rs`
- `tests/e1_language_gate.rs`
- `tests/e3_transplant_gate.rs`

## [0.0.100] - 2026-11-16

### Changed

- Ciclo automatico: 9 arquivo(s) (docs:3, examples:2, src:1, tests:3).
- Gate: ok (44s).

- `docs/AUDIT_CLAIMS_VOL3.md`
- `docs/O_PROBLEMA_DOS_3_CORPOS_NAO_VOL2.md`
- `docs/O_PROBLEMA_DOS_3_CORPOS_NAO_VOL3.md`
- `examples/_e3_diag.rs`
- `examples/transplant_probe.rs`
- `src/core/phase_language.rs`
- `tests/e1_language_gate.rs`
- `tests/e1b_capacity.rs`
- `tests/e3_transplant_gate.rs`

## [0.0.99] - 2026-11-16

### Changed

- Ciclo automatico: 13 arquivo(s) (docs:2, examples:4, src:5, tests:2).
- Gate: ok (10s).

- `docs/O_PROBLEMA_DOS_3_CORPOS_NAO_VOL2.md`
- `docs/O_PROBLEMA_DOS_3_CORPOS_NAO_VOL3.md`
- `examples/e1b_capacity.rs`
- `examples/ising_logic_probe.rs`
- `examples/plh_bench.rs`
- `examples/plh_debug.rs`
- `src/core/knowledge_bridge_f1.rs`
- `src/core/presolve.rs`
- `src/dashboard/host_probe.rs`
- `src/dashboard/mod.rs`
- `tests/e2_logic_gate.rs`
- `tests/f1_knowledge_bridge_gate.rs`

## [0.0.98] - 2026-11-16

### Changed

- Ciclo automatico: 4 arquivo(s) (.:1, docs:1, src:1, tests:1).
- Gate: ok (59s).

- `Cargo.lock`
- `docs/FASE1_PROMPT.md`
- `src/core/self_field.rs`
- `tests/self_field_audit.rs`

## [0.0.97] - 2026-11-16

### Changed

- Ciclo automatico: 7 arquivo(s) (.:1, docs:1, examples:2, src:2, tests:1).
- Gate: ok (8s).

- `Cargo.lock`
- `docs/AUDIT_CLAIMS_VOL3.md`
- `examples/roof_scratch.rs`
- `src/core/logic_pipeline.rs`
- `src/core/self_field.rs`
- `tests/self_field_audit.rs`
- `examples/plh_debug.rs`

## [0.0.96] - 2026-11-16

### Changed

- Ciclo automatico: 4 arquivo(s) (docs:1, src:1, tests:2).
- Gate: ok (1s).

- `docs/FASE1_PROMPT.md`
- `src/thermodynamic_dreamer.rs`
- `tests/e1_language_gate.rs`
- `tests/self_field_audit.rs`

## [0.0.95] - 2026-11-16

### Changed

- Ciclo automatico: 7 arquivo(s) (.:1, docs:1, examples:3, src:1, tests:1).
- Gate: ok (6s).

- `Cargo.lock`
- `examples/phase_language_probe.rs`
- `src/core/presolve.rs`
- `docs/AUDIT_CLAIMS_VOL3.md`
- `examples/plh_complex_probe.rs`
- `examples/roof_scratch.rs`
- `tests/e2c2_roof_dual_gate.rs`

## [0.0.94] - 2026-11-16

### Added

- `FhrrStore::query_phasor_into` — consulta com o **fasor de papel
  pré-computado** (`cue_re + i·cue_im`): não recalcula `sin/cos` em `D`
  posições. O chamador compõe o fasor (ex.: produto de tabelas `exp(i·átomo)`).
  Equivale a `query_into` quando `cue = exp(i·(entity + relation))`.
- `tests/e1_plh.rs::phasor_cue_matches_phase_cue` — prova que os dois caminhos
  devolvem o **mesmo** `value_index`, `fact_index` e similaridade (Δ < 1e-5).

### Changed

- `FhrrStore`: o núcleo (cleanup do papel + unbinding + similaridade) foi
  extraído para `finish_into`, compartilhado por `query_into` e
  `query_phasor_into` — sem duplicação e sem mudar o caminho antigo.

### Nota de coordenação

`examples/phase_language_probe.rs` está em **edição concorrente** por outro
agente (versão de 1.647 linhas, 4 papéis + ressonador ACF). Ela já mede
p50 **9,90 µs**, NC **100%**, abstenção **100%**, mas ainda falha em
`recall@1` (0,1675), SNR (0,84σ) e **25 alocações** no hot-path. Este patch
**não** altera esse arquivo; entrega apenas a API e o teste do E1-2.

## [0.0.93] - 2026-11-16

### Changed

- Ciclo automatico: 3 arquivo(s) (examples:2, tests:1).
- Gate: ok (1s).

- `examples/e1b_capacity.rs`
- `examples/phase_language_probe.rs`
- `tests/e1_plh.rs`

## [0.0.93] - 2026-11-16

### Added

- `examples/phase_language_probe.rs` — **Phase-Language Head sharded** em D=160:
  24 shards por relação, ≤42 fatos cada, binding não-comutativo por permutação
  `ρ¹` do valor, caminho de consulta zero-alocação (`query_into` + `FhrrScratch`).
- `tests/e1_plh.rs` — 3 gates: sharding (480 fatos) vs superposição plana,
  ordem A→B ≠ B→A, abstenção fora do vocabulário.

### Measured

| Gate | Resultado |
|---|---|
| G1 recall sharded (1.000 fatos) | **1,0000** (plano: **0,0380**) |
| G2 não-comutatividade A→B vs B→A | **PASS** |
| G3 SNR · latência · hot-path | 6,75σ · **17,35 µs** · **0 B** |
| G4 abstenção OOV · falso-abster | **100%** · **0%** |

### Changed

- **G3 falha só na latência** (17,35 µs vs alvo 15 µs, +16%). Causa identificada:
  `query_into` recalcula `sin_cos` em D=160 posições por consulta. Correção
  proposta: API que aceite o fasor de papel pré-computado (**E1-2**).
- **Achado de modelagem:** a memória endereça por papel `(e⊗r)`, então
  `(sujeito, relação)` precisa ser **único** por shard. A primeira tentativa
  reusava sujeitos e caía para recall 1/5 — corrigido e documentado.
- **Ressonador ACF não foi necessário**: com papel e relação fornecidos, a
  fatoração é um único unbinding. O caso sem nenhum fator conhecido é E1-2.
- Vol. III §11/§12 atualizados.

## [0.0.92] - 2026-11-16

### Changed

- Ciclo automatico: 7 arquivo(s) (.:3, docs:2, examples:1, tests:1).
- Gate: ok (5s).

- `CHANGELOG.md`
- `Cargo.lock`
- `Cargo.toml`
- `docs/O_PROBLEMA_DOS_3_CORPOS_NAO_VOL2.md`
- `docs/O_PROBLEMA_DOS_3_CORPOS_NAO_VOL3.md`
- `examples/e1b_capacity.rs`
- `tests/e1b_capacity.rs`

## [0.0.91] - 2026-11-15

### Added

- `examples/e1b_capacity.rs` — capacidade de memória em duas frentes: store FHRR
  (`D ∈ {64,160,320,640}` × `K ∈ {1,6}`) e memória de fase (erro angular vs nº
  de padrões).
- `tests/e1b_capacity.rs` — 4 gates: D=160 sustenta 64 fatos a 99%, degrada em
  256, capacidade é linear em D, mais traços ajudam.

### Measured

**Store FHRR (fatos `e⊗r⊗v`, recall@1 ≥ 99%):**

| D | K=1 | K=6 | M/D |
|---:|---:|---:|---:|
| 64 | 8 | 32 | 0,50 |
| **160** | 16 | **64** | **0,40** |
| 320 | 32 | 128 | 0,40 |
| 640 | 32 | 256 | 0,40 |

**Memória de fase (padrões aleatórios, 20% oculto):** erro 0,126 → 1,180 rad de
4 → 64 padrões; capacidade a < 0,15 rad ≈ **4** (declarado: 40).

### Changed

- **A lei é linear, não quadrática:** capacidade ≈ **0,4·D** (K=6). A lei `M ∝ D²`
  (arXiv:1906.11684) vale para fatoração por ressonador, não para armazenamento
  por superposição — a expectativa estava inflada em ~40× em D=160.
- Corroboração: o T12 da auditoria (50 fatos em D=160, `Recall@1 = 1,0`) estava a
  **78% da capacidade**.
- **Consequência:** para ~1.000 fatos seria necessário D≈2.500 (≈20 MB) ⇒
  sharding por papel/relação ou fatoração por ressonador viram **requisito** do
  PLH, não otimização.
- Vol. II §3.6 e Vol. III (§11, §12) atualizados; **E1b-2** (padrões estruturados)
  entra na fila.

## [0.0.90] - 2026-11-15

### Added

- `core::presolve::persistency_qumo` — **persistência de primeira ordem**
  (dominância) para QUBO/Ising: fixa `s_i` quando o ganho máximo do flip é
  negativo em todas as atribuições dos outros; atualiza `h_j += J_ij·v` e
  itera até o fixpoint. **Preserva o valor ótimo.**
- `examples/e2c_persistency.rs` — valida o ótimo antes/depois por força bruta, em
  três regimes de viés.
- `tests/e2c_persistency.rs` — 3 gates (viés forte + cascata, controle sem viés,
  preservação do ótimo em 120 instâncias).

### Measured

| plant | redução | ótimo alterado | presolve+BSB | BSB puro |
|---:|---:|---:|---:|---:|
| 0% (controle) | 0,0% | 0 | 185/200 | 185/200 |
| 25% | 28,6% | 0 | 190/200 | 188/200 |
| 45% | 42,9% | 0 | 199/200 | 193/200 |

### Changed

- **Resultado:** a dominância é *sound* (0/600 ótimos alterados) mas **míope** —
  só vê viés explícito e não cascateia em `J` ±1. O controle sem viés dá 0% e
  braços idênticos, provando que a medida não está contaminada.
- Vol. II §2.7 e Vol. III (§11, §12) atualizados; **E2c-2 (roof dual/max-flow)**
  entra como próximo refinamento de alcance.

## [0.0.89] - 2026-11-15

### Added

- `core::presolve` — presolve simbólico para lógica em Ising: propagação de
  unidades + fixação por implicação (`l ⇒ ¬l`), fixpoint, detecção de conflito e
  reescrita das cláusulas sobre o espaço residual.
- `examples/e2b_presolve.rs` — 2-SAT plantado (`n=16`) com ground truth e
  validação de soundness por força bruta.
- `tests/e2b_presolve.rs` — 6 gates: unidade, cadeia de implicação, contradição,
  espaço residual, soundness e preservação de satisfatibilidade.

### Measured

| Métrica | Valor |
|---|---:|
| Redução de variáveis | **64,8%** |
| cascata (além das unidades) | **+39,8 pp** |
| Fixações insound | **0** |
| Precisão das decisivas | **100%** |
| BSB puro | 183/200 |
| **Presolve + BSB** | **200/200** |

### Changed

- Vol. II §2.6 e Vol. III (§11, §12) com o resultado do E2b v1.
- Plano: **E2c (roof dual/max-flow)** entra como próximo refinamento de alcance;
  E1b desce para 6º.

## [0.0.88] - 2026-11-15

### Added

- `core::certificate` — **certificado de coerência** (energia, gap local,
  violações, consenso, proveniência) e a matriz 2D de decisão
  (`Act`/`Cite`/`Propose`/`Abstain`, autoridade × gap). Inclui
  `spectral_lower_bound` (Gershgorin rigoroso) e `local_gap[_with]`.
- `examples/e3b_certificate.rs` — calibração do certificado com ground truth
  exato por força bruta, em dois braços: vidro de spin (MAX-CUT) e MAX-2-SAT.
- `tests/e3b_certificate.rs` — gates matemáticos (energia, gap, bound, matriz 2D)
  e empírico (precisão 100% com verificação exata).

### Measured

**Braço 1 — otimização livre (n=14, 400 instâncias, 4 restarts, steps=8):**

| Sinal | AUC | precisão@50% |
|---|---:|---:|
| gap local | 0,547 | 90,0% |
| consenso entre restarts | 0,526 | 89,9% |
| gap entre restarts | 0,501 | 90,0% |
| gap até o bound espectral | 0,058 | 81,3% |
| confiança combinada | 0,462 | 88,1% |

Base do solver = 90,0%. **Nenhum sinal adiciona 1 pp.** O gap até o bound é
anti-preditivo.

**Braço 2 — MAX-2-SAT (verificação exata):** 397/400 satisfatíveis, 383 decisivas
(95,8%), **precisão 100,0%**, 96,5% dos satisfatíveis resolvidos, abstenção
correta nos insatisfatíveis.

### Changed

- **Resultado do P0/R3:** o certificado não mede acerto — mede **factibilidade**.
  Em otimização não restrita todo mínimo local é "coerente"; em lógica, zero
  violações é prova. Reordena E2b como *condição de existência* do certificado.
- Vol. II §4.6 e Vol. III (§11, §12) atualizados com o veredito.

## [0.0.86] - 2026-11-15

### Added

- `simulation::profile` — `StageProfile` com 10 estágios nomeados, `coverage()`,
  `top()` e `fraction()`; instrumentação por fronteira de macro-estágio.
- `ClosedLoopOrganism::step_profiled_into` via `step_impl<const PROF: bool>` —
  custo **zero** no `step_into` de produção (o compilador elimina o bloco).
- `examples/e6_profile.rs` — anatomia do ciclo: 10k quadros, p50/p95/p99/p99.9,
  alocador contador armado, working set por estágio e varreduras
  `--sweep` (steps 60/120/240), `--nsweep` (N 64..1024) e `--all`.
- `tests/e6_profile_gate.rs` — gate de cobertura ≥ 95% + sanidade do caminho
  instrumentado.
- `docs/O_PROBLEMA_DOS_3_CORPOS_NAO_VOL3.md` — Volume III da série: gestão do
  conhecimento, encaixe do `neural-sgdb`, matriz 2D de garantia (autoridade × gap)
  e **registro mestre** (experimentos, gaps `NO_*`, riscos `R1–R10`).
- `docs/HW_TARGET.md` §8 — anatomia medida, mapa de capacidade, os dois orçamentos
  (tempo real × throughput) e §8.5 (E6b antes × depois).

### Changed

- `thermodynamic_solver`: GEMV `hx = Jx + h` e energia `H(s)` agora usam
  `dot_f64`/`dot_i8` com **16 acumuladores independentes** (Rust 100% safe, sem
  intrinsics). `s ∈ {-1,+1}` é convertido uma vez por passo num buffer já
  existente (`self.g`) — zero alocação nova.
- Volumes I e II do dossiê: bloco "Série", selos `[A]/[B]/[C]/[M]`, riscos
  renumerados `R1–R6` e correção da premissa "matvec = 0,07%".

### Measured

| Métrica | Antes (E6) | Depois (E6b) |
|---|---:|---:|
| solver (N=64, steps=60) | 132,1 µs (84,4%) | **57,5 µs (70,7%)** |
| GFLOP/s | 7,44 | **17,10** — **2,30×** |
| total do quadro | 156,3 µs | **81,3 µs** |
| p99 | 320,6 µs | **170,2 µs** |
| `eq-t/s` | 818.844 | **1.574.229** |
| N=1024 | 52,07 ms | **16,60 ms** (3,14×) |

Curva de acumuladores (N=64): **16 → 17,1** · 24 → 10,4 (cauda de 16 elementos) ·
32 → 12,3 (spill de registradores). O ótimo é 16 porque divide todas as potências
de dois de N.

### Fixed

- Premissa de diagnóstico: o solver faz **dois** GEMVs por passo (gradiente +
  energia), não um — 983.040 flops por quadro em `steps=60`, não 4.096.
- Nota de metodologia: o quadro do organismo **não é bit-reprodutível entre
  instâncias** (amostragem lê threads UDP reais); medir distribuição, nunca
  execução única.

### Gates

`ACQ = 100.00` · `12/12 MEASURED` · `hot_path_bytes = 0` · 0 alocações em 10.000
quadros · `cargo test --release` (24 alvos) verde · `clippy -D warnings` e
`fmt --check` verdes.

## [0.0.85] - 2026-11-15

### Changed

- Ciclo automatico: 2 arquivo(s) (.:1, src:1).
- Gate: ok (4s).

- `Cargo.lock`
- `src/core/thermodynamic_solver.rs`

## [0.0.84] - 2026-11-15

### Changed

- Ciclo automatico: 2 arquivo(s) (.:1, src:1).
- Gate: ok (4s).

- `Cargo.lock`
- `src/core/thermodynamic_solver.rs`

## [0.0.83] - 2026-11-15

### Changed

- Ciclo automatico: 1 arquivo(s) (src:1).
- Gate: ok (7s).

- `src/core/thermodynamic_solver.rs`

## [0.0.82] - 2026-11-15

### Changed

- Ciclo automatico: 9 arquivo(s) (.:1, docs:3, examples:1, src:3, tests:1).
- Gate: ok (5s).

- `Cargo.lock`
- `docs/HW_TARGET.md`
- `docs/O_PROBLEMA_DOS_3_CORPOS_NAO_VOL2.md`
- `docs/O_PROBLEMA_DOS_3_CORPOS_NAO_VOL3.md`
- `src/simulation/closed_loop_organism.rs`
- `src/simulation/mod.rs`
- `examples/e6_profile.rs`
- `src/simulation/profile.rs`
- `tests/e6_profile_gate.rs`

## [0.0.80] - 2026-11-15

### Changed

- Ciclo automatico: 2 arquivo(s) (.:1, src:1).
- Gate: ok (4s).

- `Cargo.lock`
- `src/bin/aether_dashboard.rs`

## [0.0.79] - 2026-11-15

### Changed

- Ciclo automatico: 6 arquivo(s) (.:2, src:4).
- Gate: ok (4s).

- `Cargo.lock`
- `Cargo.toml`
- `src/bin/aether_dashboard.rs`
- `src/dashboard/jobs.rs`
- `src/dashboard/mod.rs`
- `src/dashboard/demo_trace.rs`

## [0.0.78] - 2026-11-15

### Changed

- Ciclo automatico: 2 arquivo(s) (.:1, src:1).
- Gate: ok (6s).

- `Cargo.lock`
- `src/platform/state_bridge.rs`

## [0.0.77] - 2026-11-15

### Changed

- Ciclo automatico: 9 arquivo(s) (.:3, src:5, tests:1).
- Gate: ok (2s).

- `Cargo.lock`
- `Cargo.toml`
- `README.md`
- `src/bin/aether_dashboard.rs`
- `src/dashboard/host_probe.rs`
- `src/lib.rs`
- `src/platform/host_transducer.rs`
- `src/bin/aether_governor.rs`
- `tests/governor_e2e.rs`

## [0.0.76] - 2026-11-15

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, src:2).
- Gate: ok (4s).

- `Cargo.lock`
- `src/bin/aether_dashboard.rs`
- `src/platform/`

## [0.0.75] - 2026-11-15

### Changed

- Ciclo automatico: 2 arquivo(s) (.:1, src:1).
- Gate: ok (3s).

- `Cargo.lock`
- `src/bin/aether_dashboard.rs`

## [0.0.74] - 2026-11-15

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, docs:1, src:1).
- Gate: ok (4s).

- `Cargo.lock`
- `docs/PHASE5_PHASE01_REPORT.md`
- `src/dashboard/host_probe.rs`

## [0.0.73] - 2026-11-15

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, src:2).
- Gate: ok (4s).

- `Cargo.lock`
- `src/dashboard/host_probe.rs`
- `src/dashboard/jobs.rs`

## [0.0.72] - 2026-11-15

### Changed

- Ciclo automatico: 11 arquivo(s) (.:2, benches:1, docs:3, src:5).
- Gate: ok (5s).

- `Cargo.lock`
- `README.md`
- `benches/hardware_extremus.rs`
- `docs/USER_DELIVERY_PLAN.md`
- `src/bin/aether_dashboard.rs`
- `src/dashboard/host_probe.rs`
- `src/dashboard/jobs.rs`
- `src/dashboard/mod.rs`
- `src/dashboard/model.rs`
- `docs/DASHBOARD_METRICS.md`
- `docs/USER_GUIDE.md`

## [0.0.71] - 2026-11-15

### Changed

- Ciclo automatico: 8 arquivo(s) (.:1, benches:1, src:6).
- Gate: ok (3s).

- `Cargo.lock`
- `benches/hardware_extremus.rs`
- `src/bin/aether_dashboard.rs`
- `src/dashboard/catalog.rs`
- `src/dashboard/mod.rs`
- `src/dashboard/gaps.rs`
- `src/dashboard/host_probe.rs`
- `src/dashboard/jobs.rs`

## [0.0.70] - 2026-11-15

### Changed

- Ciclo automatico: 3 arquivo(s) (.github:1, benches:1, tests:1).
- Gate: ok (1s).

- `.github/workflows/ci.yml`
- `benches/hardware_extremus.rs`
- `tests/phase5_hardware.rs`

## [0.0.69] - 2026-11-15

### Changed

- Ciclo automatico: 2 arquivo(s) (.:1, src:1).
- Gate: ok (3s).

- `Cargo.lock`
- `src/core/gpu_gate.rs`

## [0.0.68] - 2026-11-15

### Changed

- Ciclo automatico: 5 arquivo(s) (.:2, docs:1, src:2).
- Gate: ok (4s).

- `Cargo.lock`
- `README.md`
- `src/core/mod.rs`
- `docs/USER_DELIVERY_PLAN.md`
- `src/core/gpu_gate.rs`

## [0.0.67] - 2026-11-15

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, examples:1, src:1).
- Gate: ok (3s).

- `Cargo.lock`
- `examples/bam_probe.rs`
- `src/core/koopman_sindy.rs`

## [0.0.66] - 2026-11-15

### Changed

- Ciclo automatico: 4 arquivo(s) (.:2, docs:1, src:1).
- Gate: ok (3s).

- `Cargo.lock`
- `Cargo.toml`
- `docs/COGNITIVE_AUDIT_REPORT.md`
- `src/core/koopman_sindy.rs`

## [0.0.65] - 2026-11-15

### Changed

- Ciclo automatico: 3 arquivo(s) (benches:1, src:1, tests:1).
- Gate: ok (2s).

- `benches/poly_vs_lut.rs`
- `src/core/fhrr_bam.rs`
- `tests/cognitive_audit.rs`

## [0.0.64] - 2026-11-15

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, docs:1, tests:1).
- Gate: ok (4s).

- `Cargo.lock`
- `tests/bam_precision.rs`
- `docs/PHASE5_PHASE01_REPORT.md`

## [0.0.63] - 2026-11-15

### Changed

- Ciclo automatico: 4 arquivo(s) (.:1, docs:1, src:1, tests:1).
- Gate: ok (4s).

- `Cargo.lock`
- `docs/COGNITIVE_AUDIT_REPORT.md`
- `src/core/sindy_jit.rs`
- `tests/bam_precision.rs`

## [0.0.62] - 2026-11-15

### Changed

- Ciclo automatico: 3 arquivo(s) (docs:1, examples:1, tests:1).
- Gate: ok (6s).

- `docs/COGNITIVE_AUDIT_REPORT.md`
- `examples/bam_probe.rs`
- `tests/phase5_hardware.rs`

## [0.0.61] - 2026-11-15

### Changed

- Ciclo automatico: 4 arquivo(s) (.:2, src:2).
- Gate: ok (0s).

- `Cargo.lock`
- `Cargo.toml`
- `src/core/mod.rs`
- `src/core/aether_governor.rs`

## [0.0.60] - 2026-11-15

### Changed

- Ciclo automatico: 4 arquivo(s) (src:4).
- Gate: ok (0s).

- `src/core/bam_phase.rs`
- `src/core/silicon_entropy.rs`
- `src/core/sindy_jit.rs`
- `src/core/spsc_ring.rs`

## [0.0.59] - 2026-11-15

### Changed

- Ciclo automatico: 11 arquivo(s) (.:8, docs:2, tests:1).
- Gate: ok (3s).

- `Cargo.lock`
- `docs/COGNITIVE_AUDIT_REPORT.md`
- `target_close_audit0.txt`
- `target_close_audit1.txt`
- `target_close_audit2.txt`
- `target_close_audit3.txt`
- `target_close_bench.txt`
- `target_close_clippy.txt`
- `target_close_test.txt`
- `tests/cognitive_audit.rs`
- `docs/COGNITIVE_AUDIT_FINAL.md`

## [0.0.58] - 2026-11-15

### Changed

- Ciclo automatico: 5 arquivo(s) (.:4, tests:1).
- Gate: ok (2s).

- `Cargo.lock`
- `target_close_clippy.txt`
- `tests/cognitive_audit.rs`
- `target_close_audit2.txt`
- `target_close_audit3.txt`

## [0.0.57] - 2026-11-15

### Changed

- Ciclo automatico: 4 arquivo(s) (.:3, tests:1).
- Gate: ok (1s).

- `tests/cognitive_audit.rs`
- `target_close_bench.txt`
- `target_close_clippy.txt`
- `target_close_test.txt`

## [0.0.56] - 2026-11-15

### Changed

- Ciclo automatico: 6 arquivo(s) (.:1, src:4, tests:1).
- Gate: ok (75s).

- `Cargo.lock`
- `src/core/active_inference.rs`
- `src/core/fhrr.rs`
- `src/core/koopman_sindy.rs`
- `src/core/renormalization.rs`
- `tests/cognitive_audit.rs`

## [0.0.55] - 2026-11-15

### Changed

- Ciclo automatico: 8 arquivo(s) (.:1, benches:1, src:4, tests:2).
- Gate: ok (2s).

- `Cargo.lock`
- `benches/phase_recall.rs`
- `src/core/mod.rs`
- `src/core/renormalization.rs`
- `src/simulation/closed_loop_organism.rs`
- `tests/cognitive_audit.rs`
- `tests/organism_step_into.rs`
- `src/core/swarm_speciation.rs`

## [0.0.54] - 2026-11-15

### Changed

- Ciclo automatico: 8 arquivo(s) (.:3, benches:1, src:3, tests:1).
- Gate: ok (3s).

- `Cargo.lock`
- `Cargo.toml`
- `src/core/active_inference.rs`
- `src/core/koopman_sindy.rs`
- `src/simulation/closed_loop_organism.rs`
- `tests/cognitive_audit.rs`
- `benches/phase_recall.rs`
- `target_close_audit0.txt`

## [0.0.53] - 2026-11-15

### Changed

- Ciclo automatico: 4 arquivo(s) (.:1, src:1, tests:2).
- Gate: ok (4s).

- `Cargo.lock`
- `src/core/active_inference.rs`
- `tests/cognitive_audit.rs`
- `tests/organism_step_into.rs`

## [0.0.52] - 2026-11-15

### Changed

- Ciclo automatico: 8 arquivo(s) (.:1, docs:1, src:4, tests:2).
- Gate: ok (3s).

- `Cargo.lock`
- `docs/COGNITIVE_AUDIT_REPORT.md`
- `src/core/active_inference.rs`
- `src/core/koopman_sindy.rs`
- `src/core/renormalization.rs`
- `src/simulation/closed_loop_organism.rs`
- `tests/cognitive_audit.rs`
- `tests/organism_step_into.rs`

## [0.0.51] - 2026-11-15

### Changed

- Ciclo automatico: 6 arquivo(s) (.:1, src:5).
- Gate: ok (3s).

- `Cargo.lock`
- `src/core/fhrr.rs`
- `src/core/mod.rs`
- `src/core/active_inference.rs`
- `src/core/koopman_sindy.rs`
- `src/core/renormalization.rs`

## [0.0.50] - 2026-11-15

### Changed

- Ciclo automatico: 4 arquivo(s) (.:1, benches:1, src:1, tests:1).
- Gate: ok (3s).

- `Cargo.lock`
- `benches/throughput_tps.rs`
- `src/phase_memory.rs`
- `tests/cognitive_audit.rs`

## [0.0.49] - 2026-11-15

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, docs:1, tests:1).
- Gate: ok (2s).

- `Cargo.lock`
- `docs/COGNITIVE_AUDIT_REPORT.md`
- `tests/phase2_invariants.rs`

## [0.0.48] - 2026-11-15

### Changed

- Ciclo automatico: 4 arquivo(s) (.:1, docs:1, src:1, tests:1).
- Gate: ok (2s).

- `Cargo.lock`
- `docs/COGNITIVE_AUDIT_REPORT.md`
- `src/core/fhrr.rs`
- `tests/phase2_invariants.rs`

## [0.0.47] - 2026-11-15

### Changed

- Ciclo automatico: 4 arquivo(s) (.:1, src:1, tests:2).
- Gate: ok (2s).

- `Cargo.lock`
- `src/core/fhrr.rs`
- `tests/cognitive_audit.rs`
- `tests/phase2_m7_hardening.rs`

## [0.0.46] - 2026-11-15

### Changed

- Ciclo automatico: 4 arquivo(s) (.:1, src:1, tests:2).
- Gate: ok (2s).

- `Cargo.lock`
- `src/morphogenesis.rs`
- `tests/cognitive_audit.rs`
- `tests/phase2_m7_hardening.rs`

## [0.0.45] - 2026-11-15

### Changed

- Ciclo automatico: 8 arquivo(s) (.:4, docs:2, tests:1, tools:1).
- Gate: ok (2s).

- `ARCHITECTURE_PHASE2.md`
- `Cargo.lock`
- `FORUM_PROTOCOL.md`
- `README.md`
- `docs/COGNITIVE_AUDIT_REPORT.md`
- `docs/HARDENING_REPORT.md`
- `tests/cognitive_audit.rs`
- `tools/forum.py`

## [0.0.44] - 2026-11-15

### Changed

- Ciclo automatico: 5 arquivo(s) (docs:1, src:2, tests:2).
- Gate: ok (26s).

- `docs/COGNITIVE_AUDIT_REPORT.md`
- `src/morphogenesis.rs`
- `src/phase_memory.rs`
- `tests/cognitive_audit.rs`
- `tests/m5_abstention.rs`

## [0.0.43] - 2026-11-15

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, src:1, tests:1).
- Gate: ok (3s).

- `Cargo.lock`
- `src/core/fhrr.rs`
- `tests/cognitive_audit.rs`

## [0.0.42] - 2026-11-15

### Changed

- Ciclo automatico: 4 arquivo(s) (.:1, src:2, tests:1).
- Gate: ok (2s).

- `Cargo.lock`
- `src/core/fhrr.rs`
- `src/morphogenesis.rs`
- `tests/cognitive_audit.rs`

## [0.0.41] - 2026-11-15

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, examples:1, src:1).
- Gate: ok (2s).

- `Cargo.lock`
- `examples/zz_proto_m5.rs`
- `src/core/fhrr.rs`

## [0.0.40] - 2026-11-15

### Changed

- Ciclo automatico: 3 arquivo(s) (examples:1, tests:2).
- Gate: ok (1s).

- `examples/zz_proto_m5.rs`
- `tests/cognitive_audit.rs`
- `tests/phase2_m7_hardening.rs`

## [0.0.39] - 2026-11-15

### Changed

- Ciclo automatico: 4 arquivo(s) (.:1, benches:1, docs:1, tests:1).
- Gate: ok (2s).

- `Cargo.lock`
- `benches/README.md`
- `docs/COGNITIVE_AUDIT_REPORT.md`
- `tests/cognitive_audit.rs`

## [0.0.38] - 2026-11-15

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, docs:1, tests:1).
- Gate: ok (2s).

- `Cargo.lock`
- `tests/cognitive_audit.rs`
- `docs/COGNITIVE_AUDIT_REPORT.md`

## [0.0.37] - 2026-11-15

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, benches:1, tests:1).
- Gate: ok (3s).

- `Cargo.lock`
- `benches/throughput_tps.rs`
- `tests/cognitive_audit.rs`

## [0.0.36] - 2026-11-15

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, benches:1, tests:1).
- Gate: ok (1s).

- `Cargo.toml`
- `benches/throughput_tps.rs`
- `tests/cognitive_audit.rs`

## [0.0.35] - 2026-11-15

### Changed

- Release de hardening: M5 com projecao complexa (p0/p1/p2 < 1e-3 rad), M2 L2048 = 35,7 us, organismo com sensor_noise=0.35 (entropia -0,05), M8 22 -> 0 alocacoes/ciclo e 0 drops idle, M3 com dedup de peers e rx_bytes overflow-safe.
- Relatorio detalhado: docs/HARDENING_REPORT.md; medicoes em ARCHITECTURE_PHASE2.md secao 6.

## [0.0.34] - 2026-11-15

### Changed

- Ciclo automatico: 2 arquivo(s) (.:1, src:1).
- Gate: ok (8s).

- `Cargo.lock`
- `src/bin/organism.rs`

## [0.0.33] - 2026-11-15

### Changed

- Ciclo automatico: 2 arquivo(s) (.:1, tests:1).
- Gate: ok (3s).

- `Cargo.lock`
- `tests/zz_buffy_probe.rs`

## [0.0.32] - 2026-11-15

### Changed

- Ciclo automatico: 5 arquivo(s) (.:2, docs:1, tests:2).
- Gate: ok (2s).

- `ARCHITECTURE_PHASE2.md`
- `Cargo.lock`
- `docs/API_CONTRACT.md`
- `tests/phase2_m5_hardening.rs`
- `tests/zz_buffy_probe.rs`

## [0.0.31] - 2026-11-15

### Changed

- Ciclo automatico: 6 arquivo(s) (.:1, src:3, tests:2).
- Gate: ok (4s).

- `Cargo.lock`
- `src/bin/organism.rs`
- `src/phase_memory.rs`
- `src/simulation/closed_loop_organism.rs`
- `tests/phase2_m5_hardening.rs`
- `tests/zz_buffy_probe.rs`

## [0.0.30] - 2026-11-15

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, src:1, tests:1).
- Gate: ok (3s).

- `Cargo.lock`
- `src/phase_memory.rs`
- `tests/phase2_m5_hardening.rs`

## [0.0.29] - 2026-11-15

### Changed

- Ciclo automatico: 5 arquivo(s) (src:3, tests:2).
- Gate: ok (3s).

- `src/bin/aether_daemon.rs`
- `src/bin/organism.rs`
- `src/phase_memory.rs`
- `tests/m3_robustness.rs`
- `tests/phase2_m5_hardening.rs`

## [0.0.28] - 2026-11-15

### Changed

- Ciclo automatico: 4 arquivo(s) (.:2, docs:1, src:1).
- Gate: ok (2s).

- `ARCHITECTURE_PHASE2.md`
- `Cargo.lock`
- `docs/API_CONTRACT.md`
- `src/bin/aether_daemon.rs`

## [0.0.27] - 2026-11-15

### Changed

- Ciclo automatico: 2 arquivo(s) (src:1, tests:1).
- Gate: ok (1s).

- `src/bin/aether_daemon.rs`
- `tests/m8_cli.rs`

## [0.0.26] - 2026-11-14

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, src:1, tests:1).
- Gate: ok (3s).

- `Cargo.lock`
- `src/bin/aether_daemon.rs`
- `tests/m8_cli.rs`

## [0.0.25] - 2026-11-14

### Changed

- Ciclo automatico: 3 arquivo(s) (src:1, tests:2).
- Gate: ok (3s).

- `src/phase_memory.rs`
- `tests/phase2_hardening.rs`
- `tests/phase2_m5_hardening.rs`

## [0.0.24] - 2026-11-14

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, src:1, tests:1).
- Gate: ok (4s).

- `Cargo.lock`
- `src/phase_memory.rs`
- `tests/phase2_m5_hardening.rs`

## [0.0.23] - 2026-11-14

### Changed

- Ciclo automatico: 4 arquivo(s) (.:1, src:2, tests:1).
- Gate: ok (2s).

- `Cargo.lock`
- `src/core/wave_interference.rs`
- `src/morphogenesis.rs`
- `tests/phase2_m5_hardening.rs`

## [0.0.22] - 2026-11-14

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, src:1, tests:1).
- Gate: ok (2s).

- `Cargo.lock`
- `src/core/wave_interference.rs`
- `tests/phase2_m5_hardening.rs`

## [0.0.21] - 2026-11-14

### Changed

- Ciclo automatico: 6 arquivo(s) (.:1, src:3, tests:2).
- Gate: ok (2s).

- `Cargo.lock`
- `src/core/wave_interference.rs`
- `src/morphogenesis.rs`
- `src/phase_memory.rs`
- `tests/phase2_m5_hardening.rs`
- `tests/phase2_m7_hardening.rs`

## [0.0.20] - 2026-11-14

### Changed

- Ciclo automatico: 4 arquivo(s) (.:1, src:1, tests:2).
- Gate: ok (2s).

- `Cargo.lock`
- `src/core/wave_interference.rs`
- `tests/phase2_m5_hardening.rs`
- `tests/phase2_m7_hardening.rs`

## [0.0.19] - 2026-11-14

### Changed

- Ciclo automatico: 4 arquivo(s) (.:1, src:1, tests:2).
- Gate: ok (2s).

- `Cargo.lock`
- `src/phase_memory.rs`
- `tests/phase2_m5_hardening.rs`
- `tests/phase2_m7_hardening.rs`

## [0.0.18] - 2026-11-14

### Changed

- Ciclo automatico: 9 arquivo(s) (.:1, docs:1, src:5, tests:2).
- Gate: ok (4s).

- `ARCHITECTURE.md`
- `docs/HW_TARGET.md`
- `src/bin/aether_daemon.rs`
- `src/core/kuramoto_field.rs`
- `src/core/wave_interference.rs`
- `src/morphogenesis.rs`
- `src/thermodynamic_dreamer.rs`
- `tests/phase2_m5_hardening.rs`
- `tests/phase2_m7_hardening.rs`

## [0.0.17] - 2026-11-14

### Changed

- Ciclo automatico: 2 arquivo(s) (.:1, tests:1).
- Gate: ok (2s).

- `Cargo.lock`
- `tests/phase2_hardening.rs`

## [0.0.16] - 2026-11-14

### Changed

- Ciclo automatico: 3 arquivo(s) (.:1, tests:2).
- Gate: ok (71s).

- `Cargo.lock`
- `tests/phase2_hardening.rs`
- `tests/phase2_m5_hardening.rs`

## [0.0.15] - 2026-11-14

### Changed

- Ciclo automatico: 2 arquivo(s) (.:1, src:1).
- Gate: ok (3s).

- `Cargo.lock`
- `src/thermodynamic_dreamer.rs`

## [0.0.14] - 2026-11-14

### Changed

- Ciclo automatico: 4 arquivo(s) (benches:1, src:1, tests:2).
- Gate: ok (4s).

- `benches/wave.rs`
- `src/simulation/closed_loop_organism.rs`
- `tests/organism_step_into.rs`
- `tests/phase2_hardening.rs`

## [0.0.13] - 2026-11-14

### Changed

- Ciclo automatico: 10 arquivo(s) (.:1, benches:4, docs:1, examples:1, src:2, tests:1).
- Gate: ok (0s).

- `Cargo.toml`
- `benches/kuramoto_latency.rs`
- `benches/organism.rs`
- `benches/solver.rs`
- `benches/wave.rs`
- `src/lib.rs`
- `src/transducer_io.rs`
- `docs/TRANSDUCER_IO.md`
- `examples/transducer_probe.rs`
- `tests/transducer_invariants.rs`

## [0.0.12] - 2026-11-14

### Changed

- Ciclo automatico: 17 arquivo(s) (.:1, benches:3, src:9, tests:4).
- Gate: ok (1s).

- `Cargo.lock`
- `benches/kuramoto_latency.rs`
- `benches/solver.rs`
- `benches/wave.rs`
- `src/bin/aether_daemon.rs`
- `src/bin/organism.rs`
- `src/core/kuramoto_field.rs`
- `src/error.rs`
- `src/morphogenesis.rs`
- `src/phase_memory.rs`
- `src/simulation/closed_loop_organism.rs`
- `src/simulation/panel.rs`

## [0.0.11] - 2026-11-14

### Changed

- Ciclo automatico: 3 arquivo(s) (.:2, src:1).
- Gate: ok (2s).

- `Cargo.lock`
- `README.md`
- `src/core/kuramoto_field.rs`

## [0.0.10] - 2026-11-14

### Changed

- Ciclo automatico: 6 arquivo(s) (.:2, src:1, tests:3).
- Gate: ok (3s).

- `Cargo.lock`
- `Cargo.toml`
- `src/bin/aether_daemon.rs`
- `tests/alloc_invariants.rs`
- `tests/phase2_invariants.rs`
- `tests/physical_invariants.rs`

## [0.0.9] - 2026-11-14

### Changed

- Ciclo automatico: 2 arquivo(s) (.:1, tests:1).
- Gate: ok (52s).

- `Cargo.lock`
- `tests/alloc_invariants.rs`

## [0.0.8] - 2026-11-14

### Changed

- Ciclo automatico: 6 arquivo(s) (.:1, docs:1, src:2, tests:1, tools:1).
- Gate: ok (1s).

- `README.md`
- `docs/REPO_SYNC.md`
- `src/bin/aether_daemon.rs`
- `src/core/wave_interference.rs`
- `tests/test_wave.rs`
- `tools/cycle.ps1`

## [0.0.7] - 2026-11-14

### Changed

- Ciclo automatico: 1 arquivo(s) (.:1).
- Gate: ok (1s).

- `Cargo.lock`

## [0.0.6] - 2026-11-14

### Changed

- Ciclo automatico: 7 arquivo(s) (.:1, src:4, tests:2).
- Gate: ok (2s).

- `Cargo.lock`
- `src/core/wave_interference.rs`
- `tests/test_wave.rs`
- `src/morphogenesis.rs`
- `src/phase_memory.rs`
- `src/thermodynamic_dreamer.rs`
- `tests/phase2_invariants.rs`

## [0.0.5] - 2026-11-14

### Changed

- Ciclo automatico: 5 arquivo(s) (.:3, src:1, tests:1).
- Gate: ok (1s).

- `Cargo.lock`
- `Cargo.toml`
- `src/lib.rs`
- `tests/test_wave.rs`
- `ARCHITECTURE_PHASE2.md`

## [0.0.4] - 2026-11-14

### Changed

- Ciclo automatico: 5 arquivo(s) (.:1, src:3, tools:1).
- Gate: ok (0s).

- `Cargo.lock`
- `src/core/wave_interference.rs`
- `src/error.rs`
- `src/simulation/closed_loop_organism.rs`
- `tools/cycle.ps1`

## [0.0.3] - 2026-11-14

### Changed

- Ciclo automatico: 6 arquivo(s) (.:2, docs:1, src:2, tests:1).
- Gate: ok (1s).

- `Cargo.lock`
- `README.md`
- `docs/REPO_SYNC.md`
- `src/error.rs`
- `src/simulation/closed_loop_organism.rs`
- `tests/test_kuramoto.rs`

## [0.0.2] - 2026-11-14

### Changed

- Ciclo automatico: 9 arquivo(s) (.backup:1, src:4, tests:2, tools:2).
- Gate: ok (1s).

- `src/core/thermodynamic_solver.rs`
- `src/core/wave_interference.rs`
- `src/lib.rs`
- `src/simulation/closed_loop_organism.rs`
- `tests/test_kuramoto.rs`
- `tests/test_thermodynamic.rs`
- `tools/cycle.ps1`
- `tools/cycle_install.ps1`
- `.backup/`

## [0.0.1] - 2026-11-14

### Changed

- Ciclo automatico: 14 arquivo(s) (.:7, .cargo:1, benches:1, docs:1, scripts:1, src:1, tests:1, tools:1).
- Gate: fail (42s).

- `.cargo/`
- `.gitignore`
- `ARCHITECTURE.md`
- `CHANGELOG.md`
- `Cargo.lock`
- `Cargo.toml`
- `FORUM_PROTOCOL.md`
- `benches/`
- `docs/`
- `rust-toolchain.toml`
- `scripts/`
- `src/`

## [0.0.1] - 2026-11-14

### Added

- Baseline inicial do repositorio: `Cargo.toml`, `Cargo.lock`, `ARCHITECTURE.md`, `FORUM_PROTOCOL.md`, `docs/API_CONTRACT.md`.
- Scaffold `src/lib.rs` + `src/error.rs` com `#![forbid(unsafe_code)]`.
- Modulos de fase 1 em andamento por agente: `thermodynamic_solver` (m1), `wave_interference` (m2), `kuramoto_field` (m3), `closed_loop_organism` + `panel` (m4).
- Testes de invariantes fisicos e de alocacao, benches criterion.
- Automacao de ciclo (`tools/cycle.ps1`) e politica de sincronizacao (`docs/REPO_SYNC.md`).
