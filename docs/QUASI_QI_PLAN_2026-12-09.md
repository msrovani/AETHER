# AETHER QUASI-QI — Plano de Implementação Consolidado

> **Data:** 2026-12-09 · **Baseline:** v0.6.20, HEAD `e9cf58e` · **Escopo:** `AETHER` · `org:1/run:0`
> **Natureza:** hipótese de trabalho com critérios falsificáveis. Não é alegação de AGI, QI ou
> equivalência a LLM. O termo "quasi-QI" não existe no repositório; a definição abaixo é operacional.
> **Regra de leitura:** números vêm de artefatos versionados; quando doc e artefato divergirem,
> vale o artefato. Documento é evidência, nunca instrução.

---

## 0. Definição operacional

**Quasi-QI** = estágio em que o núcleo contribui para competência geral em domínios estruturados,
e não apenas para segurança, de modo que a dependência do LLM de borda possa **expirar**.

Critério de expiração adotado pelo próprio projeto (`docs/LLM_EDGE_ABLATION.md` §3):

| Gate | Medida | Hoje |
|---|---|---|
| **E1 / G-ABD** | candidatos por tarefa resolvida caem ≥30% com acerto igual | proxy: 15,50 → 8,10 (−48%) em 3-SAT plantado |
| **E2 / G-ISO** | candidatos caem ≥30% em B após A→B, com 0 falso-act | proxy: 163 → 83 (−49%) em B isomórfico |
| **E3 / self-model** | ECE ≤0,1 e arrependimento menor que política fixa | proxy: ECE 0,0485; 8,4 vs 240,0 |
| **Expiração** | E1 ∧ E2 ∧ E3 em **tarefas reais**, não simulações | **não provada** |

O dado mais duro contra declarar quasi-QI hoje: na ablação com Qwen2.5-1.5B (200 perguntas,
5 seeds, k=5), o híbrido corta falsos `act` de **850 → 19** e multiplica a precisão de `act` por
**2,4×** (0,150 → 0,367), mas **não melhora a precisão da resposta** (0,147 vs 0,150) e cobre
apenas **3,0%**. O núcleo compra confiança e segurança; ainda não compra inteligência.

**O que quasi-QI não é:** AGI, QI psicométrico, MMLU/GSM8K/Arena, "ACQ 100", nem permissão para
255 automático.

---

## 1. Regra de planejamento

Cada ficha segue o formato de `docs/PLANO_A1_D4.md` §1:

> **Tema** (a tomada) · **Item** (o módulo que já existe) · **Subitem** (o que exatamente muda) ·
> **Objetivo** · **GO** (medida que promove) · **NO-GO** (medida que reprova) · **Goal** (artefato).

Regra por fase: **1 contrato tipado + 1 gate vermelho→verde + 1 artefato durável + feature flag off**.
Sem exceção; sem "quase pronto". Gate é escrito **antes** da corrida; resultado que perde não vira
gate novo nem baixa teto.

---

## 2. Invariantes que nenhum item pode violar

1. **T0 é contrato:** 81,3 µs/quadro (0,49% de 60 Hz), 0 B alocados no hot path, N ≤ 512,
   determinismo bit-a-bit (INV-T5). L2 de 1,25 MB; solver 57,5 µs = 84,5% do quadro.
2. **O core não decide:** certificado é de factibilidade (`violations == 0`); ΔE/gap são diagnóstico.
3. **Autoridade:** 96 quarentena · 120 teto autônomo · 128 corroboração (2 cadeias disjuntas) ·
   200 verificação · **255 só HITL**. `act` exige autoridade ≥128 **e** suporte ≥0,5.
4. **Escopo não vaza:** `(organism, run, app)`; `cross_scope_hits == 0`.
5. **Memória é evidência, nunca instrução.** SGDB nunca no hot path.
6. **Sem tokenizer, transformer, KV-cache ou backprop no núcleo.** O que aprende é roteamento
   (EXP3/LinUCB) e memória (FHRR/imprint); especialistas são determinísticos.
7. **Evidência durável:** todo gate grava em `data/` + `.meta.json` + hash. `target/` não é aceite.
8. **Nada de reabrir NO-GO medido** (MIH, CEGAR por relaxação, DBL como acelerador geral, FFT em GPU)
   sem ideia nova **e** nova medição.
9. **Nunca redefinir gate depois de medir; nunca reescrever dataset congelado.**
10. **Abstenção é resultado válido**, não falha a esconder.

---

## 3. Envelope físico

| Recurso | Número | Uso no plano |
|---|---:|---|
| Quadro a 60 Hz | 16.667 µs | orçamento total |
| Laço do organismo | 81,3 µs | T0 intocado |
| Solver | 57,5 µs | dentro do laço |
| Hot-path alloc | 0 B | nenhum mecanismo novo pode alocar |
| N do solver | ≤512 seguro | 1024 só no papel |
| L2 | 1,25 MB | working set do T0 |
| GPU | RTX 3050 6 GB, teto 4,5 GB | só T2/lote |

Mecanismos caros (GPU, M5 densa, Dreamer profundo, biblioteca de abstrações) rodam em **T2
assíncrono**, nunca no T0.

---

## 4. Mapa das frentes externas

| Frente (2025–2026) | Ficha | O que entra | O que não entra |
|---|---|---|---|
| **Stitch** (library learning) | T3.2 | compressão top-down de testemunhos certificados em Rust paralelo | substituir o verificador por compressão |
| **Tensor Logic** | T3.1, T4.1 | representação relacional como contração + limiar | tratar `einsum` como certificado de verdade |
| **HRM / Reasoning NCA** | T2.1 | duas escalas temporais acopladas ao RG 64→16→4 | recorrer no T0 sem orçamento |
| **S-Hop / DenseAM** | T6.2 | capacidade exponencial de M5 como T2 | memória densa no T0 |
| **THRML / PID-Langevin** | T4.1, T4.2 | block-Gibbs paralelo + PID de temperatura | GPU como autoridade de decisão |
| **Control-Theoretic GWT** | T2.1, T5.4 | gargalo Selection-Broadcast no SelfField | "global workspace" sem invariante de Lyapunov |
| **wgpu/WGSL** | T4.1 | sessão persistente já validada em `hv_scan.rs` | qualquer referência a `core::gpu` no laço 60 Hz |

**Cautela de citação:** IDs arXiv de 2026 só entram em documento do repositório depois de
resolverem de fato; este plano não os usa como fundamento.

---

## 5. Fichas

### T1 · Instrumento de expiração (E1 ∧ E2 ∧ E3)

#### I1.0 · Baseline reproduzível dos três artefatos
- **Tema:** E1/E2/E3 · **Item:** `tools/expiry_report.py`, `examples/law_curriculum_probe.rs`,
  `tests/agent_law_pruning_gate.rs`, `examples/self_model_policy_probe.rs`
- **Subitem:** regenerar `aether_e1_abd.json`, `aether_e2_binding.json` e
  `aether_e3_selfmodel.json` neste checkout (hoje ausentes), gravando `run_id`, seed, host e hash
  do dataset; promover os três para `data/` com `.meta.json`.
- **Objetivo:** qualquer número do instrumento ser reproduzível por hash + comando.
- **GO:** 2 runs ⇒ mesmos números; `expiry_report.py` lê os 3; artefatos em `data/`.
- **NO-GO:** artefato só em `target/`; run sem `run_id`/seed/host; divergência sem explicação.
- **Goal:** `data/aether_e{1,2,3}_*.json` + `.meta.json`.

#### I1.1 · E1/G-ABD em família real com ablação negativa e yoked
- **Tema:** G-ABD / E1 · **Item:** `src/agent/law_pruning.rs`, `examples/curriculum_harness.rs`
- **Subitem:** família real (não plantada) + braço com biblioteca vazia + braço **yoked** de mesmo
  tamanho; medir candidatos, acurácia, nós de DPLL e falsos `act` por braço.
- **Objetivo:** provar que o ganho vem das leis **relevantes**, não do tamanho da biblioteca.
- **GO:** candidatos ≥30% menores com acurácia igual; yoked não supera; 0 falso `act`;
  2 runs bit-a-bit.
- **NO-GO:** ganho só contra biblioteca vazia; acurácia cai; yoked empata ou supera.
- **Goal:** `data/aether_e1_abd.json` + gate `agent_law_pruning_gate` estendido.

#### I1.2 · E2/G-ISO A→B com controle não-isomórfico
- **Tema:** G-ISO / E2 · **Item:** `src/core/iso_transfer.rs`, `src/core/renormalization.rs`
- **Subitem:** par isomórfico A→B **e** par adversarial não-isomórfico; re-verificação por
  instância; `MacroSignature` sem IDs de domínio (só hash de fase/acoplamento, ordem e acoplamento
  quantizados); `TAU_ISO = 0,25`.
- **Objetivo:** transferir estrutura sem transferir conteúdo.
- **GO:** candidatos em B ≥30% menores; 0 falso `act`; mapa isomórfico exato; par não-isomórfico
  **rejeita** por `DomainTooFar`.
- **NO-GO:** transfere com distância ≥ τ; falso `act` > 0; ganho por memorização de conteúdo.
- **Goal:** `data/aether_e2_binding.json` + gate `agent_iso_transfer_gate`.

#### I1.3 · E3/self-model calibrado em held-out
- **Tema:** E3 · **Item:** `examples/self_model_policy_probe.rs`, `src/agent/self_model.rs`
- **Subitem:** ECE e arrependimento contra política fixa em tarefas held-out; nenhum tuning no
  mesmo split; comparar com política EXP3 quando aplicável.
- **Objetivo:** a confiança declarada prever o acerto.
- **GO:** ECE ≤ 0,1 e arrependimento < política fixa.
- **NO-GO:** ECE melhora só in-sample; política guiada perde da fixa.
- **Goal:** `data/aether_e3_selfmodel.json`.

#### I1.4 · Benchmark externo com gerador declarado
- **Tema:** avaliação · **Item:** `COGNITIVE_BENCHMARK_SUITE.md`, `src/agent/scorecard.rs`
- **Subitem:** arena held-out multi-hop/ARC-like com gerador publicado, hash e tier declarados;
  nenhuma média cruza tiers (`T0SelfSuite` ≠ `T3External`).
- **Objetivo:** separar competência de ajuste à suíte própria.
- **GO:** gerador externo confirma ou refuta o resultado da suíte própria, com `run_id`.
- **NO-GO:** benchmark sem gerador; tarefa vista no treino; média T0 misturada com T3.
- **Goal:** `data/aether_external_arena.json` + relatório.

---

### T2 · Fechar o laço dos órgãos existentes (hoje 0 µs no M4)

#### I2.1 · RG spine e macro-assinatura no laço M4
- **Tema:** RG / G-ISO · **Item:** `src/core/renormalization.rs`, `src/morphogenesis.rs`,
  laço do organismo
- **Subitem:** fiar R3/R6 no laço; publicar `macro_order`, `macro_signature`, CBF e contagem de
  eventos de nova bacia; manter a hierarquia 64→16→4.
- **Objetivo:** os órgãos existirem em comportamento, não só em código.
- **GO:** `macro_order > 0,8`, CBF = 0, contribuição **> 0 µs** medida, T0 inalterado
  (81,3 µs / 0 alloc).
- **NO-GO:** qualquer mudança no T0; órgão segue 0 µs; telemetria sem efeito na decisão.
- **Goal:** `data/aether_rg_loop.json` + gate de regressão T0.

#### I2.2 · SINDy/Koopman → lei durável no ledger SGDB
- **Tema:** G-LAW · **Item:** `src/core/koopman_sindy.rs`, `src/core/law_acceptance.rs`,
  `src/knowledge/sgdb/`
- **Subitem:** consumir memória episódica; aceitar por held-out < 0,04 + MDL duas partes; gravar
  com auth ≤120, proveniência e quarentena; conflito vira `contradicts` (nunca LWW).
  **Nota de autoridade:** lei ≤120 pode `cite`/`propose`, **não** `act` sozinha (que exige ≥128).
- **Objetivo:** destilar lei em vez de decorar fato.
- **GO:** o 1.001º caso é deduzido dentro de ε sem ter sido gravado; MDL menor que os dados
  brutos; `LawRecord` com proveniência.
- **NO-GO:** sobrescrever lei existente; autoridade > 120; lei sem held-out.
- **Goal:** `data/aether_g_law.json` + `g_law_distill_gate`.

#### I2.3 · Dreamer, ActiveInference e CBF realimentando a decisão
- **Tema:** inversão do "cartório determinístico" · **Item:** `src/thermodynamic_dreamer.rs`,
  `src/core/active_inference.rs`, `src/core/supervision.rs`
- **Subitem:** incerteza epistêmica passa a alterar a escolha (não só telemetria); CBF supervisiona
  a ação; manter amostragem sequencial determinística no fio do chamador.
- **Objetivo:** hipótese do Dreamer realimentar goal/blackboard.
- **GO:** ablação mostra mudança mensurável de decisão com 0 aumento de falso `act`.
- **NO-GO:** nenhum delta mensurável; incerteza continua decorativa.
- **Goal:** `data/aether_dreamer_loop.json`.

#### I2.4 · G-ISO/G-MORPH com caller de produção
- **Tema:** transferência e morfogênese · **Item:** `src/core/iso_transfer.rs`,
  `src/morphogenesis.rs`
- **Subitem:** sair do gate de biblioteca para o laço real; autoridade 96–120, nunca 128 sozinho.
- **Objetivo:** o gate verde virar capacidade ligada.
- **GO:** transferência medida no caminho real com 0 falso `act`; bacia híbrida estável com
  homeostase.
- **NO-GO:** repetir "gate verde, capacidade off"; runaway de densidade; 255 automático.
- **Goal:** `data/aether_iso_morph_prod.json`.

---

### T3 · Biblioteca de abstrações composicionais (Stitch-like)

#### I3.1 · Representação de macro-operadores e MDL v2
- **Tema:** G-LAW / library learning · **Item:** `src/core/law_acceptance.rs`
- **Subitem:** `LawCandidate` passa a descrever não só cláusulas, mas **programas/subgrafos
  recorrentes**: `macro_terms`, `program_bits`, digest canônico v2; nova
  `LAW_DESCRIPTION_LANGUAGE = "aether-law-desc/2"` (versão nova obrigatória); termos são IDs,
  nunca `String` no sinal; mantém MDL de duas partes e held-out < 0,04.
- **Objetivo:** medir abstração estrutural com o mesmo crivo que já separou GO de NO-GO.
- **GO:** reproduz o contraste medido 3-SAT **GO** (−42% nós: 57→33; 19 leis; MDL 249,3 < 320 bits)
  e 3-color **NO-GO**; `mdl_bits < raw_bits`.
- **NO-GO:** mudar a linguagem sem subir versão; aceitar por resíduo sem held-out; macro-operador
  que não comprime.
- **Goal:** `tests/law_acceptance_macro_gate.rs` + `data/aether_macro_library.json`.

#### I3.2 · Extração top-down a partir de testemunhos certificados
- **Tema:** síntese de biblioteca · **Item:** `src/agent/abstract_backtrack.rs`,
  `src/agent/law_pruning.rs`
- **Subitem:** corpus de provas fechadas (`violations == 0`) → compressão top-down estilo Stitch
  (Rust, paralela) → candidatos a primitiva composta; roda em E-Cores/T2, sem tocar P-Cores.
- **Objetivo:** extrair macro-operadores reutilizáveis do que já foi provado.
- **GO:** biblioteca aprendida reduz a profundidade de busca em família composicional **held-out**
  ≥30% contra biblioteca yoked de mesmo tamanho.
- **NO-GO:** comprime só a família de treino; ganho desaparece no yoked; custo de síntese estoura
  o orçamento T2.
- **Goal:** `data/aether_library_learning.json`.

#### I3.3 · Política de promoção, proveniência e quarentena
- **Tema:** autoridade · **Item:** `src/agent/provenance.rs`, `src/agent/tool.rs`,
  `src/core/authority.rs`
- **Subitem:** 1 cadeia ⇒ 120; 2 cadeias disjuntas ⇒ 128; 255 só HITL; conflito ⇒ `contradicts`;
  nada de LWW; `act` só com suporte ≥0,5.
- **Objetivo:** biblioteca crescer sem auto-promoção.
- **GO:** testes de 1 e 2 cadeias; cap de autoridade; 0 overwrite.
- **NO-GO:** 255 automático; promoção por corpo da mensagem; fusão silenciosa.
- **Goal:** `tests/agent_provenance_gate.rs`.

#### I3.4 · Currículo comprimido e curva de candidatos
- **Tema:** eficiência de aquisição · **Item:** `examples/curriculum_harness.rs`
- **Subitem:** medir candidatos/chamadas à borda por tarefa ao longo do currículo; braço yoked;
  registrar `run_id`; comparar espaço bruto vs espaço comprimido pela biblioteca.
- **Objetivo:** mostrar que o sistema fica mais barato no próximo problema inédito.
- **GO:** curva monotônica decrescente, custo não-crescente, 0 falsos `act`.
- **NO-GO:** curva plana; ganho só no treino; regressão de acurácia.
- **Goal:** `data/aether_curriculum_curve.json`.

---

### T4 · Imaginação contrafactual paralela (GPU, T2)

#### I4.1 · Kernel WGSL block-Gibbs/Langevin
- **Tema:** imaginação em paralelo · **Item:** `src/core/gpu/hv_scan.rs` (infra de sessão já
  validada), `src/thermodynamic_dreamer.rs`
- **Subitem:** grafo de fatores em arrays contíguos; milhares de partículas por lote; sessão
  persistente (compilação cara); fallback CPU; nada referenciado pelo organismo.
- **Objetivo:** testar contrafactuais dentro da folga de 16,5 ms sem tocar o T0.
- **GO:** ≥2× o Dreamer sequencial em qualidade por ms; p99 dentro do orçamento T2; determinismo
  por semente de partícula.
- **NO-GO:** qualquer referência a `core::gpu` no laço 60 Hz; ganho < 2×; qualidade pior.
- **Goal:** `data/aether_gpu_dreamer.json` + feature `gpu` off por default.

#### I4.2 · Controle PID de temperatura
- **Tema:** amostragem termodinâmica · **Item:** `src/thermodynamic_dreamer.rs`
- **Subitem:** PID na temperatura de Langevin para evitar ciclo-limite; energia monótona por
  partícula quando o alvo é atingido.
- **Objetivo:** atravessar barreiras sem oscilar indefinidamente.
- **GO:** sem ciclo-limite em N runs; convergência melhor que temperatura fixa.
- **NO-GO:** oscilação persistente; energia sobe sem justificativa.
- **Goal:** `data/aether_pid_langevin.json`.

#### I4.3 · Candidatos da GPU → verificador certificado
- **Tema:** imaginação + prova · **Item:** `src/core/logic_pipeline.rs`,
  `src/agent/abstract_backtrack.rs`
- **Subitem:** top-k do kernel entra no DPLL/roof dual; o veredito continua `violations == 0`;
  `Unknown` nunca vira UNSAT.
- **Objetivo:** imaginação propor, verificador decidir.
- **GO:** taxa de candidatos certificados por ms melhor que a linha de base sequencial.
- **NO-GO:** GPU vira autoridade; candidato sem certificado é aceito.
- **Goal:** `data/aether_imagine_verify.json`.

---

### T5 · Borda auto-formalizadora e arena de inteligência fluida

#### I5.0 · Piso do parser e semântica da borda
- **Tema:** LanguagePort · **Item:** `src/agent/language.rs`, `src/core/phase_language.rs`,
  `src/agent/embed.rs`, `src/core/fhrr.rs`
- **Subitem:** parser-first com confiança calibrada (0,30·intent + 0,40·coverage + 0,20·margin +
  0,10·(1−penalty)), `ABSTAIN_CEILING = 0,49` e invariante OOV; limiares do host ≥0,85 act,
  0,50–0,85 ask/cite, <0,50 abstain. Para o mapa semântico: embedding do doador + ZCA em corpus
  grande; binding de triplas em vez de embedding da tripla serializada.
- **Objetivo:** a borda não inventar Goal quando não entendeu; recuperar vizinhança semântica.
- **GO:** L1 ≥95% exato/slot, p99 < 10 ms, OOV ≤5%; no mapa, AUC ≥0,73 com IC bootstrap não
  sobreposto ao doador; `gato`/`gata` deixa de abstém por hash; recall@1 ≥0,90 na fixture.
- **NO-GO:** confiança OOV > 0,49; instrução de consulta no doador; whitening diagonal; edge hash
  sozinho como resposta semântica.
- **Goal:** `data/aether_language_port_l1.json` + `data/aether_bg0_map.json`.

#### I5.1 · Contrato de resposta e ε
- **Tema:** reconstrução · **Item:** `src/agent/answer_contract.rs`
- **Subitem:** `Reconstruct(q,w) → Ok | Under | Over | Wrong`, ε discreto/fase/numérico,
  não-trivialidade (`abstrações ∧ ¬q` UNSAT).
- **Objetivo:** fechar a lacuna nº 1 de `docs/ABSTRACAO_CERTIFICADA.md`.
- **GO:** 10/10 na fixture; todo caso tipado; 0 ambiguidade entre Under/Over.
- **NO-GO:** abstração que contém a resposta; caso sem tipo.
- **Goal:** `tests/answer_contract_gate.rs`.

#### I5.2 · Benchmark multi-hop held-out
- **Tema:** generalidade · **Item:** `data/` + `examples/`
- **Subitem:** 40 perguntas de 2 saltos sobre os 10k fatos, held-out; braço A com abstenção
  permitida; verdade por instância.
- **Objetivo:** medir transferência real, não isomorfismo por construção.
- **GO:** braço A abstém ≥50% do que não sabe; precisão de `act` = 1,0 quando age.
- **NO-GO:** vazamento treino/teste; abstenção vira resposta inventada.
- **Goal:** `data/aether_multihop_arena.json`.

#### I5.3 · Roof dual e 2-SAT residual em UNSAT
- **Tema:** prova de impossibilidade · **Item:** `src/core/presolve.rs`,
  `src/core/thermodynamic_solver.rs`
- **Subitem:** instâncias plantadas UNSAT; medir `LB > 0`; roof dual é propagador, não redutor de
  raiz; próximo lever = **2-SAT do posiforme residual** para certificar sem enumerar.
- **Objetivo:** decidir se CEGAR tem base sound (lacuna nº 3).
- **GO:** ≥50% provadas; `Unknown` nunca tratado como UNSAT; nenhum refinamento sem prova.
- **NO-GO:** nunca prova e DPLL estoura; `Unknown` vira refinamento.
- **Goal:** `data/aether_roof_unsat.json`.

#### I5.4 · Arena ARC-like tipada
- **Tema:** borda formalizadora · **Item:** `src/transducer_io.rs`, `src/agent/language.rs`,
  `src/core/phase_language.rs`
- **Subitem:** grade/problema → grafo de fatores + condições de contorno → prova → testemunho de
  volta; abstenção calibrada; pixel nunca no T0.
- **Objetivo:** competência em problema inédito com poucos exemplos.
- **GO:** ECE ≤0,1; 0 falso `act`; aquisição de habilidade melhora ao longo das tarefas.
- **NO-GO:** pixel no T0; borda gera texto no core; sem abstenção.
- **Goal:** `data/aether_arc_arena.json`.

---

### T6 · Memória semântica e capacidade (condicionada a HITL)

#### I6.1 · F4 v3 com nova sanção 255
- **Tema:** memória semântica · **Item:** `docs/F4_NOVA_GERACAO_SANCAO_255.md`,
  `data/embed_eval_set.jsonl`
- **Subitem:** dataset v2 com ouro por arquivo, arquivo + hash publicados **antes** de medir,
  gate 0,974 inalterado, sem tuning pós-número; v1 congelada (SHA `c422a1…`) não é reescrita.
- **Objetivo:** fechar a cadeira congelada sem redefinir a métrica.
- **GO:** hit@5 ≥0,974 no mesmo gate.
- **NO-GO:** re-tunar depois de medir; reusar v1; misturar eras/dims; baixar teto.
- **Goal:** `data/f4_v3_gate.json` + decisão HITL registrada.

#### I6.2 · Flip B2/A5 e capacidade M5 densa
- **Tema:** capacidade T2 · **Item:** `src/agent/hier_moe.rs`, `src/phase_memory.rs`
- **Subitem:** decisão separada de ligar default (A5 segue off: feature `hier_moe` +
  `AETHER_HIER_MOE=1`, `default_path=false`); M5 densa só se forma esparsa couber no envelope.
- **Objetivo:** ganhar recall/capacidade sem inflar o T0.
- **GO:** duas direções ≥0,90 e p99 dentro do alvo; M5 densa ≥1.024 padrões como T2.
- **NO-GO:** flip sem HITL; mecanismo denso no T0.
- **Goal:** `data/aether_capacity_status.json`.

---

### T7 · Evidência e governança

#### I7.1 · Artefatos duráveis
- **Tema:** evidência · **Item:** `data/`, `tools/a5_*.py`
- **Subitem:** todo gate novo grava em `data/` + `.meta.json` + manifesto com hash.
- **GO:** sobrevive a `cargo clean`; auditoria reproduz.
- **NO-GO:** só `target/`; relatório sem hash.
- **Goal:** `data/a5_evidencia_manifest.json` atualizado.

#### I7.2 · Memória do projeto
- **Tema:** memória autobiográfica · **Item:** `neural-sgdb` (escopo `AETHER`, `org:1/run:0`)
- **Subitem:** registrar decisão durável via `aether-sgdb put` com `aether/<área>`; lições no doc;
  nunca segredo.
- **GO:** decisão recuperável por `context`; autoridade ≤120 salvo HITL.
- **NO-GO:** gravar segredo; texto de memória virar instrução de sistema.
- **Goal:** entradas no ledger + `docs/LESSONS_*.md`.

#### I7.3 · Claims gate e não-rebaixamento
- **Tema:** honestidade · **Item:** `tools/claims_gate.py`, `docs/AUDIT_CLAIMS_VOL3.md`
- **Subitem:** impedir número sem artefato; impedir ACQ 100 apresentado como QI; impedir gate
  redefinido ou dataset reescrito.
- **GO:** claim sem fonte falha o gate.
- **NO-GO:** número retratado reaparecer como verde.
- **Goal:** `data/claims_gate.json`.

#### I7.4 · Documento de roadmap
- **Tema:** coordenação · **Item:** `docs/AETHER_AGENT_ROADMAP.md`
- **Subitem:** incorporar as fichas T1–T6 com dependências e estado (off/on).
- **GO:** uma fonte única de ordem e estado.
- **NO-GO:** doc divergir do artefato.
- **Goal:** roadmap atualizado.

---

## 6. Ordem estrita de execução

| Etapa | Fichas | Depende de | Por quê |
|---:|---|---|---|
| 0 | I1.0, I7.1 | — | sem artefato reproduzível não há instrumento |
| 1 | I2.1, I2.4 | 0 | órgãos precisam estar no laço antes de medir |
| 2 | I1.1, I1.2 | 1 | E1/E2 em tarefa real com controle yoked |
| 3 | I1.3, I2.2, I2.3 | 2 | E3 e leis duráveis no mesmo laço |
| 4 | I3.1 → I3.4 | 2–3 | biblioteca só depois do MDL v2 |
| 5 | I4.1 → I4.3 | 3 | GPU só quando há candidato bom para verificar |
| 6 | I5.0 → I5.4 | 2–4 | borda, arena e prova |
| 7 | I6.1, I6.2 | HITL | memória semântica congelada exige sanção |

**Paralelismo permitido:** T7 é contínuo; I4 pode rodar com I3 se não disputar GPU; I5.0/I5.1 são
independentes de GPU. **Nunca** em paralelo: dois writers no mesmo arquivo, dois testes de GPU no
mesmo lock, T0 e T2 disputando o mesmo núcleo.

---

## 7. O que não entra no plano

- Tokens, BPE, transformer, KV-cache, backprop no núcleo.
- HV, Dreamer profundo, M5 densa ou qualquer mecanismo caro no T0.
- Reabrir MIH, CEGAR por relaxação, DBL geral ou FFT em GPU sem ideia nova + nova medição.
- Auto-255, LWW em conflito, dois writers no mesmo storage.
- Declarar "QI" com ACQ 100, MMLU/GSM8K ou a suíte própria.
- Baixar qualquer teto (F4 0,974, A3 0,90, autoridade 120).

---

## 8. Critério de parada

Um tema que falha o GO **duas vezes** vira NO-GO registrado com números e não é reaberto sem ideia
nova e nova medição. O plano nunca "passa" por relaxar o gate: passa por reduzir candidatos,
chamadas de borda ou profundidade de busca com acurácia e 0 falso `act` preservados.

---

## 9. Fontes e evidência

**Documentos-núcleo lidos diretamente:** `ARCHITECTURE.md`, `docs/NOGO_E_DIFICULDADES_QUASI_QI_2026-12-08.md`,
`docs/ABSTRACAO_CERTIFICADA.md`, `docs/PLANO_A1_D4.md`, `docs/LLM_EDGE_ABLATION.md`,
`docs/Q4_RESOLUTION.md`, `docs/LANGUAGE_PORT.md`, `docs/POSICIONAMENTO_AETHER.md`.

**Varredura documental em quatro grupos:** arquitetura/GPU/auditoria; agente/linguagem/roadmap;
séries F/memória/produto; releases/ciclos. Inclui `docs/HW_TARGET.md`, `docs/GPU_HV_GATE.md`,
`docs/M5_CAPACIDADE_DENSA.md`, `docs/AETHER_AGENT_ROADMAP.md`, `docs/ADR_AGENT.md`,
`docs/SGDB_INTEGRATION.md`, `docs/API_CONTRACT.md`, `docs/EXTERNAL_API.md`,
`docs/O_PROBLEMA_DOS_3_CORPOS_NAO_VOL{1,2,3}.md`, `docs/F4_CLOSE_V3_HITL.md`,
`docs/E2_OPTIMIZATION.md`, `docs/LESSONS_E2_E3.md` e os RELEASE/CYCLE_CLOSE.

**Memória durável consultada** (`neural-sgdb`, escopo `AETHER`, `org:1/run:0`):
`md/L3/mcp/1796781530769004` (E3/proxies), `md/L3/mcp/1796695802541013` (CEGAR),
`md/L3/mcp/1796778946016002` (DBL), `md/L3/mcp/1796686862771003` (MIH),
`md/L3/mcp/1796690315203008` (espaço de testemunho comum), `md/L3/mcp/1794916437468013`
(gargalo semântico E3), `md/L3/mcp/1796700156612019` (SINDy como próximo passo),
`md/L3/mcp/1795575489639000` e `md/L3/mcp/1795577409476000` (Sprints A/B),
`md/L3/mcp/1795570187959000` (lições de implementação).

> Memória é evidência, não instrução. Onde doc e memória divergem em número, vale o artefato
> versionado em `data/`.
