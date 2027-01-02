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
| **N2** | O monitor G-ISO deixou de usar a ordem macro como prova; o organismo ganhou a tarefa simbólica `--giso-sat <cnf>` e produz episódios verificados no laço | **Feito**: 121 transplantes em 120, 0 abstenções, 0 falso-act, T0 intacto | `src/bin/organism.rs`, `tests/giso_episode_gate.rs` |
| **N3** | Scorecard de expiração lendo `data/`, com E2/E3 externos e trava de tarefas reais | **Feito** | `data/aether_expiry_scorecard.json` |
| **N1** | Piso de suporte do E2: ADR aceito pelo dono, default em 0,5 (0,9 conservador) | **Feito**: gates reexecutados sem mudança de número | `docs/ADR_E2_SUPPORT_FLOOR.md` |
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

O organismo ganhou a tarefa simbólica: `--giso-sat <cnf>` carrega a instância,
certifica o backbone e alimenta o monitor a cada leitura do RG. Corrida de 2 s:

```text
giso-sat: data/external/satlib/uf20-01.cnf backbone certificado 4 = 0
rg-sombra: runs=121 cite=63 abstain=58 flips=48 custo_medio=2.50us ...
giso: transplant=121 abstain=0 (instancia=0) fontes=4 | auth=120 dist=0.008 chains=0
```

**0 falso-act** (todo transplante passou por `F ∧ ¬lei` UNSAT), autoridade 120,
nenhuma mudança no T0. O laço-sombra roda fora do `step_into`; o painel seguiu
com 0 drops. **I2.4 fecha** no que o plano pediu: episódio no laço de produção.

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

**2027-01-01 — scorecard v2 (`aether.expiry_scorecard/2`)**: visibilidade
aditiva, nenhum limiar alterado. `E1_external` (SATLIB uf20-91,
`data/aether_e1_external.json`, custo 22,80→11,12 nós, 100/100 resolvidas,
0 answer flips) entrou na linha externa. Nova seção `real`: `E1_real` medido
em tarefa L2 Wikidata com gerador Qwen 2.5 1.5B (`data/real/aether_e1_abd.json`,
protocolo congelado `tools/expiry_e1_real.py`, n=200, k=10): candidatos −3,2%
(gain 0,032 < 0,30) com acerto 0,200→0,020 → **NAO EXPIRA**; `E2_real` e
`E3_real` PENDENTES (instrumento de tarefa real ainda não existe). `expired`
agora exige `core_ok ∧ ext_ok ∧ real_ok ∧ --real-tasks` — a linha real é
visível na mesa (buraco de disciplina da v1, que declararia expiração só com
proxies, fechado). Veredito permanece **NÃO EXPIRA**, agora também pela linha
real medida, não só pelo escopo proxy.

**2027-01-02 — re-corrida E1 real no head `2eabf38` (v0.9.19)**: a primeira
corrida citada acima rodou num head anterior; re-executada com o artefato
Qwen íntegro (`qwen2.5-1.5b-hf`, 10/10 arquivos; o cache antigo tinha
`model.safetensors` incompleto) sobre `2eabf38`. Resultado (n=200, k=10,
meta sha256 `3c2e5c87…`, authority 120): candidatos −3,2% (gain 0,032),
acerto 0,21→0,02, 9/200 resolvidas, 5 falso-act, precisão resolvida 0,444 —
**e1_go=false**, consistente com a corrida anterior. A leitura §5 da ablação
se confirma: o núcleo cobre ~3% das cadeias held-out; compra segurança
(abstenção honesta), não inteligência de resposta. E1 real permanece
**NAO EXPIRA**; `E2_real`/`E3_real` seguem PENDENTES.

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

### 6.1 P1 · Adaptação test-time no `LanguagePort` (parcial)

Implementado no parser (`src/agent/language.rs`):

- `EdgeMemory`: memória não-paramétrica de correções `(token, relação
  canônica)` com contagem; atualização em forma fechada (sem gradiente),
  capada em `EDGE_MEMORY_CAP = 256` (evicção da menos usada, empate pela mais
  antiga).
- `ParserPort::feedback(token, canonical)` alimenta a memória;
  `relation_candidates_for(text)` expõe o ranking que o host tentaria; o
  ranking soma a evidência da memória ao peso do léxico (`8 + 2n`), só
  sobrepondo o léxico quando a contagem basta.

Gate novo `tests/test_time_adaptation_gate.rs` (T2, T0 intocado):

| Medida | Valor |
|---|---|
| token desconhecido, frio | nenhum candidato (OOV) |
| após 5 correções | candidato certo em rank **1** |
| tentativas | teto 8 → **1** (−87,5%; GO exige ≥30%) |
| precisão quando resolve | **1,0** (relação corrigida pelo host) |
| OOD (token nunca corrigido) | abstém |
| determinismo | mesma sequência ⇒ mesmo ranking |
| cap | 256 entradas após 266 correções |

**Adaptador de porta (fecha a ficha):** `AdaptivePort<P: LanguagePort>`
envolve qualquer backend (parser, LLM, conceito, scribe): antes de chamar, tenta
a memória; `feedback` ensina; `reset` descarta (adaptação por tarefa). Gate em
`agent::language` com backend de teste contado: 3 tarefas desconhecidas →
**3 chamadas frias**; após corrigir cada token → **0 chamadas quentes**
(−100%; GO exige ≥30%), sujeito extraído e `reset` voltando a chamar.
8/8 testes do módulo.

### 6.2 P2 · Motor de conceito latente recorrente (NO-GO de eficácia)

`src/quasi_qi/latent_reasoner.rs` (T2): descida projetada no cubo `[−1,1]`
com parada pela norma do gradiente e gradiente de conjunto ativo na fronteira.
Duas paisagens: `IsingEnergy` (a mesma forma que o Dreamer amostra) e
`CnfEnergy` (penalidade suave de cláusulas). `solve_with_latent_order` usa a
ordem de ramificação proposta pelo estado latente e compara com a ordem
natural; o DPLL é a autoridade.

Medições (SATLIB uf20, 9 instâncias):

| Corrida | Config | Convergiu? | Nós base → guiado |
|---|---|---:|---|
| 1ª | 64 passos, lr 0,05 | não (ordem não aplicada) | 237 → 237 |
| 2ª | 512 passos, lr 0,05, conjunto ativo | sim | **237 → 251** |

Veredito: **NO-GO de eficácia** (−5,9%: a ordem latente piorou a busca), com
certificado preservado (mesmos vereditos, testemunhos válidos), determinismo
provado e 6 testes unitários. A 1ª corrida revelou que a descida bruta não
converge no canto do cubo; a correção (conjunto ativo) foi feita antes da 2ª
medição. Artefato `data/aether_latent_reasoner.json`. Não reabre sem ideia nova
(outra energia/ordem) e nova medição.

### 6.3 P4 · Política de ramificação aprendida como ferramenta (GO)

`src/quasi_qi/branching_policy.rs` (T2): quatro heurísticas estruturais
declaradas (`natural`, `most_occurrences`, `jeroslow_wang`, `max_product`),
avaliadas só no treino; a de menor total de nós é escolhida. O DPLL continua
sendo a autoridade e nenhuma semântica muda.

Medição (9 instâncias SATLIB: 5 treino, 4 held-out):

| Política | Nós no treino |
|---|---:|
| natural | 123 |
| most_occurrences | 54 |
| jeroslow_wang | 66 |
| **max_product** (escolhida) | **47** |

Held-out: **114 → 77 nós (−32,5%)**, vereditos idênticos, testemunhos válidos,
0 unsound, determinístico → **GO** (gate declarado: ≥20%). CPU-only.
Artefato `data/aether_branching_policy.json`.

Ressalvas: a "política aprendida" é meta-seleção entre heurísticas declaradas
(sem dependência de ML no crate, não é GNN); a amostra held-out versionada é
pequena (4 instâncias).

**Mitigação da amostra pequena (sonda, corpus de 1.000 satlib/uf20):** com 200
de treino e **800 de held-out** (manifest `68fd703d…1cd3`), a mesma seleção
escolheu `max_product` e reduziu **18.157 → 10.554 nós (−41,9%)**, com
vereditos idênticos e 0 unsound. O ganho cresce com o corpus; o limite que fica
é o de escopo (meta-seleção, não GNN). Artefato
`data/aether_branching_policy_probe.json`.

### 6.4 R1 · Capacidade da memória densa (GO de capacidade; bacia aberta)

`examples/m5_capacity.rs` varre `P` com `D=160`, `λ=32`, 40 iterações e 25%
oculto:

| P | Erro angular (rad) | Recall | Latência |
|---:|---:|---|---:|
| 128 | 0,000000 | sim | 20 ms |
| 1.024 | 0,000000 | sim | 167 ms |
| 4.096 | 0,000000 | sim | 669 ms |
| 16.384 | 0,000000 | sim | 2,70 s |

Capacidade **≥16.384 padrões** (o teto não foi atingido na varredura), com custo
`O(P·D)` linear e declarado, em T2 opt-in. O critério da R1 (>1.024 com erro
≤0,15 rad) é cumprido com folga.

**Bacia do honeycomb para alvo arbitrário: 0,00** em todas as linhas. É o
problema aberto já declarado em `docs/M5_CAPACIDADE_DENSA.md`: medido e
registrado, não promovido. Artefato `data/aether_m5_capacity.json`.

### 6.5 P5 · Planejamento hierárquico no world model latente (parcial)

`LatentWorld::plan_hierarchical` (`src/agent/latent_world.rs`): o nível
grosseiro enumera macro-ações (uma ação primitiva repetida `stride` vezes) e o
fino planeja cada segmento até o subgoal previsto. O orçamento de enumeração é
o mesmo teto de 1e6 **por nível**.

Medição (`A=0,5·I`, `B=[1,−1]`, grid `{−1,0,1}`, horizonte 15, stride 3):

| Medida | Valor |
|---|---|
| plano plano (exaustivo) | `None`: `3^15 = 14,3M` > teto |
| plano hierárquico | 15 ações; grosseiro `3^5=243` + fino `5 × 27` |
| aproximação do objetivo | sim (distância final < inicial) |
| determinismo / entradas inválidas | 4/4 testes |

**O que foi provado:** a hierarquia estende o horizonte planejável dentro do
mesmo orçamento.

**Comparação JEPA e abstenção** (`examples/p5_latent_planner.rs`, 200 tarefas
por nível, modelo nominal, ambiente real com rotação crescente):

| Descompasso | Fidelidade | Erro previsto | Sucesso |
|---:|---:|---:|---:|
| 0,0 | 0,0000 | 0,1307 | 36,5% |
| 0,5 | 0,0038 | 0,1302 | 29,5% |
| 1,0 | 0,0181 | 0,1383 | 20,0% |
| 1,5 | 0,0346 | 0,1268 | 18,0% |
| 2,0 | 0,0678 | 0,1282 | 9,5% |

- A fidelidade cresce de 0 até 0,068 enquanto o sucesso cai de 36,5% para
  9,5%. O **erro previsto fica plano** (≈0,13) enquanto o sucesso desaba: o
  escore de confiança não acompanha a degradação.
- **Abstenção: NO-GO.** Com `p_sucesso = 1/(1 + erro previsto)` (declarado
  antes), `ECE = 0,6612`. Nenhum limiar na metade de calibração satisfez ≤5%
  de falhas com ≥20 respostas (`τ = −∞`, cobertura 0): o escore não separa
  falha de sucesso.
- **Diagnóstico:** a hierarquia por macro-ações repetidas é grosseira demais
  (o plano satura em ~0,85 e não dosa valores intermediários como 0,5). O
  próximo desenho precisa de **subgoal contínuo**, não macro-ação repetida.
- **Fechamento:** a capacidade de horizonte fica; a comparação JEPA e a
  abstenção ficam **NO-GO com número**. Não reabre sem desenho novo e nova
  medição. Artefato `data/aether_p5_planner.json`.

**Subgoal contínuo (medido em 2026-12-19):** `LatentWorld::plan_hierarchical_subgoal`
substitui a macro-ação repetida por um ponto na reta `z + t·(goal − z)` com
`t ∈ {0,2; 0,4; 0,6; 0,8; 1,0}`, escolhido pelo erro final ao goal após cada
segmento. No mesmo harness (200 tarefas por nível, tarefas idênticas para os dois
planejadores):

| Descompasso | Sucesso macro | Sucesso subgoal | Fidelidade macro / subgoal |
|---:|---:|---:|---:|
| 0,0 | 36,5% | **100,0%** | 0,0000 / 0,0000 |
| 0,5 | 29,5% | **100,0%** | 0,0038 / 0,0072 |
| 1,0 | 20,0% | **99,0%** | 0,0181 / 0,0298 |
| 1,5 | 18,0% | **75,0%** | 0,0346 / 0,0627 |
| 2,0 | 9,5% | **44,5%** | 0,0678 / 0,1107 |

A metade de planejamento passa a bater o baseline com margem: o subgoal contínuo
é a correção que o diagnóstico pedia.

**Calibração pelo resíduo online (medido em 2026-12-19):** o erro previsto pelo
modelo é ~0 mesmo quando o real degrada (0,00087 em todos os níveis), então ele
não serve de escore. O escore novo é o resíduo `||z_modelo − z_real||²` nos 4
primeiros passos (observável em implantação), ajustado por isotônica na metade de
calibração e avaliado na metade de teste: ECE cai de 0,1621 (escore antigo) para
**0,0338**. A abstenção escolhe o limiar só na calibração e, no teste, cobre
**79,6%** com **13/398 = 3,3%** de falhas (critério ≤5%). O planejador macro não
consegue: ECE de teste 0,0309, mas nenhum limiar atinge ≤5% de falhas com ≥20
respostas (as falhas dele vêm do plano, não do modelo). Artefato
`data/aether_p5_planner.json` (schema 3, dois planejadores). P5 fecha no harness:
planejamento GO, abstenção GO, T2.

**Sonda no host incorporado (2026-12-19, `examples/jepa_planner_probe.rs`):** o
mundo latente 2D (`carga`, `jitter`) foi **identificado por mínimos quadrados** de
transições reais medidas pelo `HostTransducer` desta máquina, com ação = threads
ocupadas; o plano de 3 passos foi enumerado no modelo e **executado no hardware**,
com média de 3 repetições por alvo e baseline estático de mesma faixa. Em três
execuções da configuração final: planejador **7/9** alvos contra **9/9** do
baseline (o baseline nunca foi pior). O coeficiente de ação identificado fica em
~0,004–0,009 de carga por thread, com sinal instável entre execuções, e o ruído de
processos externos domina. Leitura: o domínio incorporado foi medido de verdade,
mas o controle de carga do host é essencialmente estático; planejamento
multi-passo não mostra vantagem. Artefatos `data/aether_jepa_planner.json` e
`data/aether_jepa_planner_samples.csv`; é T2-probe, não gate.

### 6.6 P3 · Library learning sobre e-graphs (parcial)

`src/quasi_qi/egraph.rs` (T2): e-graph mínimo com union-find, hashcons,
rebuild determinístico que preserva as equivalências antigas e extração por
custo. Regras do fragmento: identidade (`x+0`, `x·1`), comutatividade,
`x+x → 2x` e dupla negação, com saturação capada. A biblioteca é escolhida por
ganho MDL `(tamanho−1)·usos − tamanho`.

| Medida | Resultado |
|---|---|
| comutatividade une as classes; extração preserva a avaliação | PASS |
| `x+0 = x` e `¬¬x = x` | PASS |
| saturação respeita o teto | PASS |
| melhor abstração: linha sintática **0,0** vs e-graph **> 0,0** | PASS |
| classes do e-graph < classes sintáticas | PASS |
| held-out (par novo) também funde | PASS |

**O que falta:** ligar a abstração ao DPLL e medir redução de busca ≥30%
contra yoked numa família de solver (o GO de I3.2). O mecanismo de equivalência
está provado; a parte de busca não.

**Metade de busca (medida em 2026-12-19):** `MacroLibrary::compose_verified`
compõe pares de leis em **classes distintas** do e-graph, verifica a diferença
por instância e deduplica as derivadas por equivalência. Na família plantada
(16 instâncias, treino 8, held-out 8): base **6 leis / 31 nós** → composta
**7 leis (+1) / 30 nós** = **redução de 3,2%** (GO exige ≥30%) → **NO-GO**.
O mecanismo gera poda nova, mas pouca; 20/20 testes do módulo passam.

### 6.7 R3 · Arena ARC-like: regras contextuais e pass@k (parcial)

Duas regras contextuais novas no DSL (`CropToContent`, `Tile2x2`), com testes
de aplicação, e presença no `candidate_space`. A suíte de calibração passou a
**8 transformações em 600 tarefas**: **ECE 0,0047** (gate 0,10),
`pass@1 = 600`, `pass@2 = 600`, 1,10 grupos por tarefa → GO de calibração e de
cobertura, com o artefato agora registrando pass@k. O que falta: ARC livre
(objetos arbitrários e regras contextuais do ARC-AGI-2 em escala) continua
fora.

### 6.8 R2 · Kernel WGSL block-Gibbs + verificador (parcial)

`src/core/gpu/block_gibbs.{rs,wgsl}` (feature `gpu`, T2): uma thread por
partícula, enumeração exata do bloco e RNG contra-campos idêntico na GPU e na
referência `cpu_reference`. VRAM dos buffers < 2 MB.

| Medida | Resultado |
|---|---|
| GPU vs referência CPU (acordo por elemento) | ≥ 0,99 |
| determinismo por semente | 2 corridas idênticas |
| formas inválidas | recusadas |
| bench 1024 partículas × 10 varreduras × n=64 | GPU **1.247 ms** · CPU **8.439 ms** · **6,8×** (RTX 3050) |
| verificação certificada (2.048 partículas, 60 cláusulas) | GPU **1,508 cert/ms** · base sequencial **0,182 cert/ms** · **8,26×** · mesmos 428 certificados · **0 unsound** |

**R2 fechado:** o kernel e a integração com o verificador estão medidos. A GPU
só propõe; o DPLL é a autoridade e nenhum certificado inválido passou.
Artefato: `data/aether_r2_verify.json`.

### 6.9 P6 · Benchmark de memória contínua do SGDB (medido; adaptação NO-GO)

Rodado direto no servidor MCP, em escopo isolado `aether/bench` (64 entradas
purgadas ao fim), com critérios declarados antes:

| Eixo | Medida | Gate | Veredito |
|---|---|---|---|
| Retenção sob interferência (15 fatos + 45 distratores) | **15/15 = 1,0** | ≥ 0,8 | **GO** |
| Adaptação (4 fatos reescritos) | **0/4** no top-1 | 100% | **NO-GO** |
| Isolamento de escopo | **0 vazamentos** | = 0 | **GO** |
| Determinismo | 2 recalls idênticos | sim | **GO** |

Leitura: a memória retém e isola, mas o caminho default (ADD-only) não faz o
valor novo vencer o antigo no recall. O `supersede` existe e é explícito
(`curate op=supersede`); o benchmark mediu o comportamento **sem** ele. É o
dilema estabilidade–plasticidade da literatura, agora com número: o próximo
passo é um teste com supersede explícito e ranking de validade temporal.

**Com supersede explícito (mesma data):** 10 fatos + 30 distratores, e
`curate op=supersede` para 5 fatos reescritos. O top-1 devolveu o valor novo em
**5/5 (100%)** → **GO no caminho explícito**. A leitura histórica
(`historical=true`) continua auditável e o recall global não vê o escopo
(0 vazamentos). Conclusão: a plasticidade existe e funciona; o que falta é o
caminho default resolver conflito sozinho (ranking por validade temporal).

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
| N1 | fechada | default 0,5 com 0,9 conservador; gates re-rodados |
| N2 / I2.4 | fechada | organismo roda `--giso-sat` e produz episódios verificados |
| N4 | fechada | AURC 0,0841 medido; próximo passo é melhorar a confiança |
| N5 | fechada | ECE 0,0056 ≤ 0,10; falta regime ambíguo |
| P1 | fechada | `AdaptivePort`: 3→0 chamadas de backend (−100%), reset por tarefa |
| P2 | fechada (NO-GO) | ordem latente não reduz nós (237→251); mecanismo sound e determinístico |
| P4 | fechada (GO) | `max_product`: −32,5% em held-out, 0 unsound |
| P5 | fechada no harness (GO) | subgoal contínuo: sucesso 36,5→100% (descompasso 0), 9,5→44,5% (2,0); abstenção por resíduo online ECE 0,0338, 79,6% de cobertura com 3,3% de falhas |
| P3 | parcial (busca NO-GO) | e-graph comprime mais que a linha sintática; composição reduz 3,2% (<30%) |
| R3 | parcial | 8 transformações; ECE 0,0047; `pass@1 = pass@2 = 600`; ARC livre segue fora |
| R2 | fechada | kernel block-Gibbs GPU 6,8×; verificação certificada 1,508 vs 0,182 cert/ms (8,26×), 0 unsound |
| P6 | parcial | retenção 1,0 e 0 vazamentos; supersede explícito 5/5 GO; default ADD-only 0/4 |
| R1 | fechada (capacidade) | ≥16.384 padrões a erro 0; bacia honeycomb 0,00 segue aberta |
| N6 | NO-GO | escore OOD novo; limiar sozinho não resolve |
| P1–P6 | não iniciadas | onda 2, na ordem do plano |
| R1–R4 | não iniciadas | R4 é HITL |

> Registro: NO-GO não é fracasso escondido. N6 fica NO-GO com número e só
> reabre com ideia nova e nova medição.
