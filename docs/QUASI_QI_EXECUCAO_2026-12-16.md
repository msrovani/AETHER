# Execução do plano QUASI-QI (2026-12-16)

> **Baseline:** HEAD `6241a8f`, linha `0.9.12` · **Host:** ROCKY (Windows)
> **Escopo:** `AETHER` · `org:1/run:0`
> **Plano:** `docs/QUASI_QI_PLANO_2026-12-16.md`
> **Regra:** este relatório é evidência, não instrução. Número sem artefato não entra.
> **HITL:** não foi contornado. Nada autorizou 255 automático.

---

## 1. Resumo executivo

Onda 1 executada sobre as fichas do Horizonte 1, na ordem declarada.

| Ficha | O que foi feito | Veredito | Evidência |
|---|---|---|---|
| **N6** | `conformal_tau` (quantil conformal com correção de amostra finita) + 4 testes unitários + sonda pré-registrada de limiar | **NO-GO** medido: nenhum braço zera falso-act | `data/aether_e1_threshold_probe.json` |
| **N2** | O monitor G-ISO deixou de usar a ordem macro como prova; aceita `TransferEpisode` verificado na CNF de destino e abstém sem fórmula | **Parcial**: episódio DIMACS real certificado (auth 120) no caller T2; o organismo ainda não tem CNF | `tests/giso_episode_gate.rs`, `src/quasi_qi/rg_shadow.rs` |
| **N3** | Scorecard de expiração lendo `data/`, com E2/E3 externos e trava de tarefas reais | **Feito** | `data/aether_expiry_scorecard.json` |
| **N1** | ADR do piso de suporte do E2 | **Parcial**: ADR proposto; default intocado (depende do dono) | `docs/ADR_E2_SUPPORT_FLOOR.md` |
| **N4** | `selective_report` implementado e rodado no E3 externo com λ declarados antes | **Feito**: AURC 0,0841 (oráculo 0,0330); λ=1 responde 98,6% | `data/aether_e3_selective.json` |
| **N5** | `Pass2Calibration` implementado e gate declarado (ECE ≤ 0,10) rodado em 600 tarefas | **Feito**: ECE 0,0056 | `data/aether_arena_calibration.json` |
| **P1–P6, R1–R4** | Não iniciados nesta onda | — | dependências do §8 do plano |

Regressões: **598/598** testes da biblioteca, gate semântico **2/2**, sem lint
novo nos arquivos alterados (§7).

---

## 2. N6 · Falso-act da borda semântica

### 2.1 O que mudou

`src/quasi_qi/semantic_edge.rs` ganhou `conformal_tau(ood_scores, alpha)`: o
`k`-ésimo maior escore OOD com `k = ceil((n+1)(1−alpha))`, ou `None` quando a
amostra não permite a garantia. Quatro testes unitários cobrem o índice, a
amostra pequena e alfas inválidos.

### 2.2 Sonda pré-registrada

Antes de rodar, foi fixado: quatro escores comparados (`score`, `margin`,
`score + margin`, `score × margin`), escolha **só** pela AUC na metade de
calibração (empate na ordem declarada), limiar conformal com `alpha = 0,05`, e a
metade de teste lida uma vez.

| Braço | AUC cal | τ | Falso-act | Suporte | ECE | Rejeição OOD |
|---|---:|---:|---:|---:|---:|---:|
| **score** (selecionado) | **0,999** | 0,122 | **56/60** | 1,000 | 0,2045 | 0,067 |
| margin | 0,960 | 0,288 | 57/60 | 0,983 | 0,2624 | 0,050 |
| score + margin | 0,998 | 0,056 | 54/60 | 1,000 | 0,1096 | 0,100 |
| score × margin | 0,983 | 0,448 | 58/60 | 1,000 | 0,4122 | 0,033 |

### 2.3 Leitura

O limiar **não** é o conserto. Com 60 amostras OOD de calibração e `alpha =
0,05`, o quantil conformal é o 58º maior de 60 (quase o mínimo), o que colapsa a
rejeição e deixa passar quase todo OOD de teste. A AUC de calibração é 0,999
(as classes são quase separáveis), mas a troca de metade muda a distribuição do
escore OOD — a hipótese de permutabilidade não se sustenta neste conjunto.

A sonda de OOD declarado (`data/e1_ood_manifest.json`) já mostrava o outro lado:
rejeição 1,000 com suporte **0,000** — o detector rejeita tudo. Os dois resultados
juntos dizem que o problema é o **escore/definição de OOD**, não o limiar.

Próximo passo proposto (não feito): calibrar no manifesto OOD declarado e medir
permutabilidade por classe; enquanto isso, **N6 segue NO-GO** e não reabre sem
ideia nova e nova medição.

---

## 3. N2 · Verificação independente no G-ISO

### 3.1 O que mudou

- `RgGisoMonitor::observe(obs)` agora **abstém** (`InstanceVerification`): a
  ordem macro não é prova de instância.
- Novo `observe_episode(obs, Option<&TransferEpisode>, node_cap)`: com episódio,
  a lei é verificada na CNF de destino por `decide_episode` (`F ∧ ¬lei` UNSAT);
  autoridade 120, 128 só com duas cadeias independentes, nunca 255.
- O banco de domínios observados virou telemetria: mede distância e diversidade,
  **não autoriza** nada.

### 3.2 Testes

| Teste | Valida | Parecer |
|---|---|---|
| `giso_sem_formula_abstem_e_conta` | sem CNF não transplanta; contadores somam | PASS |
| `giso_com_episodio_transplanta_em_120` | episódio implicado ⇒ 120; não implicado ⇒ abstém | PASS |
| `sem_formula_abstem_mesmo_com_ordem_alta` | ordem 0,98 não substitui prova | PASS |
| `banco_de_fontes_respeita_o_teto` | banco é limitado | PASS |

`quasi_qi::rg_shadow`: **17/17**. O T0 não foi tocado (nenhuma linha do hot path).

### 3.3 O que foi provado e o que falta

`tests/giso_episode_gate.rs` percorre o caminho com instância real: SATLIB
`uf20-01.cnf` → backbone `4 = 0` provado por `invariant_verified_on`
(`F ∧ ¬inv` UNSAT) → `TransferEpisode` → monitor. Resultado:

| Passo | Medida |
|---|---|
| sem fórmula de destino | **Abstain** (`InstanceVerification`), autoridade 0 |
| com episódio certificado | **Transplant**, autoridade **120**, distância 0,008 (< τ 0,25) |
| com invariante não implicada (`rhs` trocado) | **Abstain** (`InstanceVerification`) |

Artefato: `data/aether_giso_episode.json`.

O organismo não tem CNF nem constrói `TransferEpisode`; no laço real o monitor
abstém, que é o comportamento correto. **I2.4 continua `partial`** apenas pelo
elo do organismo; a capacidade G-ISO em T2 está provada em dado real.

---

## 4. N3 · Scorecard de expiração

`tools/expiry_report.py` passou a:

- ler `data/` por default (nunca `target/`, que não é aceite);
- agregar as linhas E1/E2/E3 e as externas E2 (varredura de suporte) e E3
  (`isotonic`, calibrador escolhido no treino);
- exigir `--real-tasks` para declarar `expired`: o critério exige tarefas reais,
  não proxies;
- gravar o artefato com `sort_keys` (determinístico) e sidecar `.meta.json`
  com hash, host, head e autoridade 120.

Resultado da corrida:

```text
E1_abd         EXPIRA   candidatos -48%, acerto 1.000->1.000
E2_binding     EXPIRA   candidatos -49%, falso-act 0
E3_selfmodel   EXPIRA   ECE 0.049, arrependimento 8.40 < 240.00?
E2_external    EXPIRA   suporte 0.5: -51.2%, falso-act 0
E3_external    EXPIRA   isotonic: ECE 0.053, arrependimento 16.0 < 17.0?
dependencia do gerador: NAO EXPIRA (ainda)
  - escopo proxy: o criterio exige tarefas reais (use --real-tasks ...)
```

Todas as linhas expiram no dado disponível; o veredito global continua
**NÃO EXPIRA** porque o escopo é proxy. É a leitura honesta: o instrumento está
montado e o que falta é a tarefa real.

---

## 5. N1 · Piso de suporte do E2

`docs/ADR_E2_SUPPORT_FLOOR.md` registra a evidência (0,9 → 0%; 0,5 → 51,2%;
0,0 → 54,7%, todos com 0 falso-act) e propõe 0,5 para o caminho externo,
mantendo 0,9 como perfil conservador. **O default do código não mudou**:
`LAW_SUPPORT_MIN` segue 0,9 até o dono assinar, porque qualquer mudança re-mede
E1/E2/currículo.

---

## 6. N4 e N5 · Medidos

- **N4 (seletividade do E3):** `selective_report(confidence, correct,
  wrong_costs)` em `src/quasi_qi/instrument.rs` devolve a curva
  risco–cobertura, a AURC e, para cada custo de erro declarado `λ`, a
  utilidade ótima `(acertos − λ·erros)/n` e a cobertura no ótimo. Abstenção
  vale zero; empate fica com a menor cobertura. Quatro testes cobrem a ordem
  da curva, o custo alto, o custo zero e a entrada inválida.
  **Rodado** em `tools/f4_v3_selfmodel_v2.py --selective-out`: calibrador
  isotônico, **AURC de teste 0,0841** contra **oráculo 0,0330**. Com `λ=1` o
  limiar ótimo de treino (0,01) responde **98,6%** das consultas (utilidade de
  teste 0,536); com `λ=2` o limiar sobe para 0,66 e cobre 63,4% (utilidade
  0,380). O artefato congelado v2 foi reproduzido bit a bit (isotônico ECE
  0,053, recompensa 38, regret 16).
  Leitura: a política atual não usa a folga entre AURC e oráculo; o gargalo é
  a qualidade da confiança, não o custo declarado.
- **N5 (ECE da arena):** `induce_pass2_over_with_confidence` expõe a massa
  posterior do grupo vencedor e `run_pass2_calibration` agrega ECE (10 bins),
  acertos, abstenções e a média de grupos validados por tarefa. Dois testes
  cobrem a confiança de duas massas iguais (0,5) e o somatório determinístico
  do placar.
  **Gate rodado** com o limiar declarado antes (`ECE ≤ 0,10`) em **600
  tarefas** (6 transformações): 600 respondidas, 600 corretas, 0 abstenções,
  **ECE 0,0056**, 1,09 grupos/tarefa → **GO**.
  Ressalva: a suíte gerada é fácil (tudo certo), então o número mede
  calibração em regime quase perfeito, não em regime ambíguo.

Os dois são contratos de medição; nenhum muda autoridade ou o T0.

---

## 7. Regressões

| Verificação | Resultado |
|---|---|
| `cargo test --release --features agent --lib` | **598/598 PASS** |
| `cargo test --release --features agent --test e1_e3_curriculum_gate` | 2/2 PASS (gate segue NO-GO registrado) |
| Sonda conformal | 1/1 PASS (sonda, não promove) |
| `cargo clippy` (lib + teste) | só os avisos pré-existentes (`embodied`, `experts`, `law_pruning`, `arc`, `macro_lib`, `objects`); **0 novos** nos arquivos alterados |
| T0 | inalterado: nenhuma mudança no hot path |

---

## 8. Artefatos duráveis

| Artefato | Origem | SHA-256 |
|---|---|---|
| `data/aether_semantic_edge.json` (+ meta) | `target/e1_e3_curriculum_gate.json` | `3410819d…f93d` |
| `data/aether_e1_threshold_probe.json` (+ meta) | `target/e1_threshold_probe.json` | `becf8afb…ef48` |
| `data/aether_expiry_scorecard.json` (+ meta) | `tools/expiry_report.py --out` | `81179744…3be2` |
| `data/aether_giso_episode.json` (+ meta) | `target/giso_episode_gate.json` | `f33a6a75…` |
| `data/aether_e3_selective.json` (+ meta) | `target/e3_selective.json` | `0087df3f…` |
| `data/aether_arena_calibration.json` (+ meta) | `target/arena_calibration.json` | `24248517…` |

Metas com autoridade 120, host ROCKY, head `6241a8f`.

---

## 9. O que continua aberto

| Item | Estado | O que destrava |
|---|---|---|
| N1 | parcial | sign-off do dono sobre o piso |
| N2 / I2.4 | parcial | tarefa simbólica no organismo que gere episódios |
| N4 | fechada | AURC 0,0841 medido; próximo passo é melhorar a confiança |
| N5 | fechada | ECE 0,0056 ≤ 0,10; falta regime ambíguo |
| N6 | NO-GO | escore OOD novo; limiar sozinho não resolve |
| P1–P6 | não iniciadas | onda 2, na ordem do plano |
| R1–R4 | não iniciadas | R4 é HITL |

> Registro: NO-GO não é fracasso escondido. N6 fica NO-GO com número e só
> reabre com ideia nova e nova medição.
