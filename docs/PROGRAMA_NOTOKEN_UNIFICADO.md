# Programa unificado não-token: um laço, seis operações

Data: **2026-12-21** · Revisão **R1** (2026-12-21): B0 baseline, S7 controles negativos,
cinco números por sonda, split/holdout, regra de parada, decisões HITL pendentes e ciclo 1
minimizado.
Status: **proposta de pesquisa** (sonda, não gate) · nenhuma dependência nova, nenhum
default alterado.
Doutrina: *o núcleo não tokeniza, não prevê próximo token e não faz backprop; a informação
trafega como sinal contínuo; o motor devolve evidência com certificado ou abstenção; LLM de
borda é adaptador opcional (`<= 120`), nunca fonte de `255`* (`docs/ADR_POST_TOKEN.md`).

Relacionados: `docs/PESQUISA_NOTOKEN_2026-12.md` (a pesquisa que sustenta cada linha),
`docs/LANGUAGE_PORT.md` (porta de linguagem), `docs/T0_ENVELOPE.md` (orçamento),
`docs/ACQUISITION_METRIC.md` (régua), `docs/PROBE_PROTOCOL.md` (sonda ≠ gate),
`docs/DEPENDENCY_POLICY.md` (dependências), `docs/PLANO_INCLUSAO_JEPA_AETHER.md` (JEPA
doador), `docs/ONDA0_FECHAMENTO_2026-12-18.md` (baseline B0).

> **Tese da unificação.** A pesquisa de dez/2026 não pede que o AETHER escolha uma linha.
> Ela mostra que as linhas aderentes e convergentes são **etapas de um mesmo laço** — e esse
> laço já existe no repositório em pedaços separados (`core/fhrr.rs`, `phase_memory.rs`,
> `core/thermodynamic_solver.rs`, `core/reservoir.rs`, `core/active_inference.rs`,
> `core/certificate.rs`). Unificar é **ligar os pedaços e medir o laço**, não importar modelos.

---

## 0. Regras de execução

1. **HW atual = dev/test.** Tudo aqui roda nesta máquina (Windows/CPU), com as features já
   usadas nos gates correspondentes (`agent`, `m1`, `m4`, `api`) e **sem crate nova**.
   GPU, Loihi, chip Ising e fotônica não estão disponíveis.
2. **Itens C degradam para o núcleo matemático.** Ising = QUBO do solver existente;
   fotônico = aritmética de fase do FHRR; neuromórfico = eventos/contagem de spikes.
   O que não é testável é a energia real do hardware — **proxy nunca será reportado como
   joule medido**.
3. **Sonda ≠ gate.** Sonda registra comando, commit, hash de corpus/manifesto, seed e
   números; não muda default, não cria gate e não baixa teto (`docs/PROBE_PROTOCOL.md`).
   Promoção a gate exige métrica, baseline e critério congelados **antes** da corrida,
   artefato durável e HITL.
4. **Baseline forte obrigatório.** A lição do F4 v3: `data/reports/f4_v3_bge_m3_eval.json`
   mostra `hit5_min = 0,974`, `embed_pass = false`, `hybrid_pass = false`, com o lexical
   BM25 à frente do embedding denso. Sonda que vence espantalho não conta.
5. **Nada de autoridade por corpo.** Texto, modelo ou memória não promovem fato a `255`;
   só o canal HITL.
6. **Cinco números por sonda** (ver §4.1): qualidade, amostras, CPU, heap e interferência.
   Sétimo número opcional: proxy de energia, sempre rotulado como proxy.
7. **Split antes da corrida** (ver §9): nenhum hiperparâmetro é ajustado no conjunto de teste.

---

## 1. Os muros que encontramos

| Muro | O que é | Evidência no projeto |
|---|---|---|
| **M1** | Aprender sem retropropagação | premissa do núcleo (`docs/ADR_POST_TOKEN.md`); `G4` |
| **M2** | Capacidade de memória sob `T0` | `docs/T0_ENVELOPE.md` (`<= 1,25 MB`, `0 B` em `step_into`); F4 v3 |
| **M3** | Raciocínio composicional além do memorizado | `G2` (multi-hop `>= 85%`) |
| **M4** | Planejamento/ação sem placebo | `G3` (rollback, HITL, `>= 75%`) |
| **M5** | Energia/latência | `G6` (`T0` + p50 `<= 50 ms`) |
| **M6** | Confiança, abstenção e auditoria | `G5`/`G7` (`false_act = 0`, OOV `<= 0,49`) |
| **M7** | Linguagem sem LLM no centro | `docs/LANGUAGE_PORT.md` §6 |
| **M8** | Evidência sem inflar | `docs/PROBE_PROTOCOL.md`; sonda ≠ gate |

---

## 2. O laço

```text
entrada (bytes/fatos)
        │
        ▼
┌─────────────────────┐
│ 1 CODIFICAR         │  FHRR / qFHRR / byte-phase
│   fase = símbolo    │
└──────────┬──────────┘
           ▼
┌─────────────────────┐
│ 2 ASSENTAR          │  Hopfield cleanup + Ising/bSB
│   energia mínima    │  (o MESMO solver do QUBO)
└──────────┬──────────┘
           ▼
┌─────────────────────┐
│ 3 SITUAR            │  reservoir de fase (dinâmica fixa)
│   contexto temporal │
└──────────┬──────────┘
           ▼
┌─────────────────────┐      ┌───────────────────────────┐
│ 4 DECIDIR           │─────▶│ act / cite / propose /    │
│   EFE + abstenção   │      │ abstain (com autoridade)  │
└──────────┬──────────┘      └───────────────────────────┘
           ▼
┌─────────────────────┐
│ 5 APRENDER          │  readout local: ridge / EP / PC
│   sem backprop      │  ← feedback verificado
└──────────┬──────────┘
           ▼
┌─────────────────────┐
│ 6 VERIFICAR         │  certificado SAT/QUBO + probe VSA
│   evidência         │  violations = 0 · escopo · 255 só HITL
└──────────┬──────────┘
           ▼
  borda (porta 2): parser / template / conceito / difusão
```

| Etapa | Operação | Módulo que já existe | Linha de pesquisa que a sustenta | Muro |
|---|---|---|---|---|
| 1 Codificar | bytes/fatos → fases | `core/fhrr.rs`, `agent/byte_phase.rs`, `core/phase_language.rs` | VSA/FHRR (**A**), qFHRR (**A**), byte-level (**B**) | M2, M7 |
| 2 Assentar | mínimo de energia, atrator | `phase_memory` (cleanup Hopfield), `core/thermodynamic_solver.rs`, `core/logic_pipeline.rs` | Hopfield/Energy Transformer (**A**), Ising (**C**) | M3, M4 |
| 3 Situar | estado temporal fixo + readout | `core/reservoir.rs`, `core/kuramoto_field.rs`, `core/wave_interference.rs` | reservoir/ESN (**A**), osciladores (**A**), SSM (**B**) | M2, M5 |
| 4 Decidir | EFE + abstenção | `core/active_inference.rs`, `core/aether_governor.rs`, `core/verdict.rs` | active inference (**A**), energy gap (**A**) | M4, M6 |
| 5 Aprender | regra local no readout | `core/reservoir.rs` (ridge), `core/constraint_acquisition.rs` (pseudolikelihood) | EP/PC/FF (**A**), TTT (**B**) | M1 |
| 6 Verificar | certificado + probe + autoridade | `core/certificate.rs`, `core/logic_pipeline.rs`, `core/self_field.rs`, `core/knowledge_bridge_f1.rs` | neuro-simbólico (**A**), VSA probe (**A**) | M6, M8 |
| 7 Falar | parser/template/conceito | `agent/language.rs`, LanguagePort | parser/gramática (**B**), concept/difusão (**B**) | M7 |

**O protótipo desse laço já existe.** `core/constraint_acquisition.rs` treina custos
pairwise por pseudolikelihood **sem BPTT**, resolve via `BsbCore` e emite certificado. A
unificação é aplicar o mesmo padrão à memória de fase.

---

## 3. Por que as linhas se completam

| Linha | O que só ela dá | O que ela não dá | Quem completa |
|---|---|---|---|
| FHRR/VSA | composição, binding, endereçamento | dinâmica, aprendizado | Hopfield/Ising (assentar), reservoir (tempo) |
| Hopfield/Ising | atrator, memória associativa, mínimo | representação composicional | FHRR (binding), EFE (objetivo) |
| Reservoir | estado temporal barato, readout fechado | raciocínio, composição | FHRR (entrada), EFE (decisão) |
| EP/PC/Forward-Forward | aprender sem backward global | representação, objetivo | FHRR (estado), reservoir (readout) |
| Active inference/EFE | objetivo, exploração, abstenção | modelo, memória | JEPA/world model, FHRR |
| Neuro-simbólico | garantia, certificado | proposta, semântica | Ising (proposta), FHRR (semântica) |
| Conceito/LCM/difusão | falar, decodificar | garantia, núcleo | certificado + probe (auditoria) |
| Spiking/oscilador/fotônico | energia, substrato | algoritmo, precisão | todo o resto (o substrato só executa) |

Consequência prática: **não construir um mini-LLM**. Cada linha entra apenas na etapa em que
é insubstituível.

---

## 4. Sondas

### 4.1 Os cinco números (obrigatórios em toda sonda)

| Número | Definição | Por quê |
|---|---|---|
| **Qualidade** | métrica primária da sonda | é o claim |
| **Amostras** | `n` de treino/teste consumidos | mede a parede de dados |
| **CPU** | tempo de CPU, não wall-clock | sobrevive à contenção |
| **Heap** | pico de working set / alocações | mede `T0` |
| **Interferência** | queda de recall do antigo depois de gravar novo | mede esquecimento |

Opcional: **proxy de energia** (operações contadas, spikes, passos de solver, bytes movidos),
sempre rotulado `proxy`; nunca joule inventado (§11).

Toda comparação usa **seeds pareadas (>= 10)**, **IC 95% por bootstrap** e **tamanho de
efeito**; GO/NO-GO é a conclusão, não a métrica.

### 4.2 Resumo

| ID | Nome | Unifica | Muro | Camada | Baseline | GO | Morte |
|---|---|---|---|---|---|---|---|
| **B0** | Baseline ponta a ponta | parser + template + FHRR + Ising | M7/M8 | T2 | Onda 0 congelada | registrar como régua | n/a |
| **S1** | Capacidade × precisão de fase | FHRR + Hopfield + qFHRR | M2/M5 | T1/T2 | FHRR float | `K_max(8 bits) >= 0,9·K_max(float)` com cleanup `<= 8` iterações e heap `<= 1,25 MB` | 8 bits `< 0,5·` float **ou** cleanup `> 8` |
| **S2** | Aprendizado local no readout | ridge + EP/PC/FF + TTT | M1 | T2 | ridge e feedback atual | redução de candidatos `>= 30%`, `false_act = 0` | EP/FF `> 1,2×` NMSE do ridge |
| **S3** | Reservoir de fase | FHRR + reservoir + osciladores | M2/M5 | T0/T1 | reservoir `tanh` | NMSE `<= 2×` tanh, p50 `<= 10 ms`, 0 B em 200 quadros | NMSE `> 2×` |
| **S4** | Solver guiado por proposta | Ising + Hopfield + neuro-simbólico + EFE | M3/M4 | T1 | init aleatório, holdout de família | `>= 30%` menos passos com mesmo sucesso e certificado idêntico | sem ganho com IC |
| **S5** | Lacuna de energia normalizada | energia + active inference + probe VSA | M6 | T2 | confiança atual | AUC com IC `> 0,8`; abstenção `>= 95%` OOD; cobertura `>= 70%`; `false_act = 0` | AUC `<= 0,6` |
| **S6** | Conceito na borda com auditoria | concept + difusão restrita + probe VSA | M7 | T2 (porta 2) | template atual | probe reconstrói o conceito com certificado | sem certificado |
| **S7** | Controles negativos | todas | M8 | T1/T2 | rótulos/fases/readout embaralhados | o controle falha como deve | o controle “passa” (sinal de vazamento) |

B0 não é sonda de mecanismo: é a régua. S7 não preenche muro: ele valida as outras.

### B0 — Baseline ponta a ponta

- **Pergunta:** o laço unificado acrescenta algo ao que a Onda 0 já entrega?
- **Régua congelada:** `target/onda0/onda0_q3_roteiro_report.json` e
  `docs/ONDA0_FECHAMENTO_2026-12-18.md` — cobertura Q3 `1,00`, T1/T2/T3 `1,00`, workflows
  `>= 3` passos `1,00`, redução de candidatos `0,75`, p50 T2 `1,271 ms`, `false_act = 0`.
- **Regra:** cada sonda reporta delta na sua dimensão contra B0. Sonda que não supera B0 na
  sua dimensão é informativa, mas não promove nada.
- **M7:** B0 já exercita o caminho de saída por template; prosa continua fora.

### S1 — Capacidade de memória × precisão de fase

- **Pergunta:** fase quantizada em 8 bits mantém a capacidade do FHRR em ponto flutuante?
- **Unifica:** FHRR (**A**) + cleanup Hopfield (**A**) + qFHRR (**A**, arXiv:2604.25939).
- **Montagem:** `D = 384` (dimensão atual), `K` fatos de 10 a 200, bits de fase de 4 a 12,
  100 sementes fixas. Gravar, consultar, medir recall, **iterações de cleanup** e heap.
- **Baseline:** FHRR em `f32` (implementação atual).
- **Correções R1:** teto de **8 iterações** de cleanup; reportar iterações usadas junto do
  recall; não reduzir bits sem medir o custo de cleanup.
- **Controle (S7):** fases aleatórias e rótulos embaralhados devem cair ao acaso.
- **Métrica:** `K_max(bits) / K_max(float)` com recall `>= 0,95`; bytes de working set
  (teto `1.250.000` de `docs/T0_ENVELOPE.md`).
- **Morte:** 8 bits com menos de 50% da capacidade do float **ou** cleanup acima do teto.
- **Registro:** `target/notoken/s1_phase_precision.json`; seed `0xA37E_2026`.
- **Destranca:** orçamento de memória do `T0` e a decisão de quantizar fase.

### S2 — Aprendizado local no readout

- **Pergunta:** uma regra local de duas passagens chega perto do ridge e supera o feedback
  atual em aquisição?
- **Unifica:** ridge readout (**A**) + EP/predictive coding (**A**) + forward-forward (**A**)
  + adaptação test-time (**B**).
- **Montagem:** `mackey_glass`/`narma10` de `core/reservoir.rs` e a tarefa de
  `tests/test_time_adaptation_gate.rs`. Comparar: (a) ridge fechado, (b) EP duas fases,
  (c) forward-forward, (d) feedback atual.
- **Baseline:** ridge e feedback atual.
- **Correções R1:** seed pareada e IC; controle com readout aleatório e rótulos
  embaralhados; reportar amostras e interferência (treinar A depois B e medir A).
- **Métrica:** redução de candidatos (`Pass@K → Pass@1`) `>= 30%`
  (`docs/ACQUISITION_METRIC.md`) com `false_act = 0`; NMSE relativo ao ridge.
- **Morte:** EP/FF pior que `1,2×` o NMSE do ridge.
- **Registro:** `target/notoken/s2_local_learning.json`; seed `0xA37E_2026`.
- **Destranca:** `G4` sem violar “sem backprop”.
- **Bloqueio H1:** EP aproxima o gradiente localmente. Se a premissa for “sem passo para
  trás global”, EP adere; se for “sem qualquer gradiente”, não adere. A sonda pode rodar
  como exploratória, mas **não é promovível a gate** antes da decisão do dono.

### S3 — Reservoir de fase

- **Pergunta:** um reservoir de fasores iguala o reservoir `tanh` gastando menos estado?
- **Unifica:** FHRR (**A**) + reservoir (**A**) + osciladores (**A**) + ideia de SSM (**B**).
- **Montagem:** substituir `tanh(Wx + w_in u)` por estado complexo unitário com acoplamento
  esparso e leak; mesmos benchmarks (`mackey_glass`, `narma10`, `quasi_periodic`); medir
  NMSE, p50 e alocações após warm-up.
- **Baseline:** reservoir `tanh` atual.
- **Correções R1:** declarar explicitamente o tratamento de *wrapping* de fase (usar estado
  complexo e reportar desembrulho), a margem de estabilidade (raio espectral do
  acoplamento) e o leak; controle com readout não treinado.
- **Métrica:** NMSE `<= 2×`; p50 `<= 10 ms`; 0 B de crescimento em 200 quadros.
- **Morte:** NMSE `> 2×`.
- **Registro:** `target/notoken/s3_phase_reservoir.json`; seed `0xA37E_2026`.
- **Destranca:** contexto temporal no `T0` sem token e sem BPTT.

### S4 — Solver guiado por proposta

- **Pergunta:** semear o `ThermodynamicIsingSolver` com proposta de fase/EFE reduz passos
  até a solução sem mudar o certificado?
- **Unifica:** Ising (**C**) + Hopfield/energia (**A**) + neuro-simbólico (**A**) + EFE (**A**).
- **Montagem:** instâncias SAT/QUBO já usadas nos gates; init aleatório (baseline) vs.
  proposta por similaridade de fase ou política EFE; medir passos, sucesso e `violations`.
- **Baseline:** inicialização aleatória.
- **Correções R1:** **holdout de família** — ajustar a proposta em uma família de instâncias
  e testar em outra; controle com features embaralhadas.
- **Métrica:** `>= 30%` menos passos com a mesma taxa de sucesso, **certificado idêntico**
  (`violations = 0`), com IC.
- **Morte:** nenhum ganho estatístico.
- **Registro:** `target/notoken/s4_solver_guided.json`; seed `0xA37E_2026`.
- **Destranca:** `G2`/`G3`; é o item **C** (Ising) testado no que tem de algorítmico.

### S5 — Lacuna de energia normalizada

- **Pergunta:** `ΔE = E2 − E1` (melhor vs. segundo atrator), **normalizado pela escala da
  instância**, separa OOD/ambíguo de respondível melhor que o limiar atual?
- **Unifica:** assentamento de energia (**A**) + active inference (**A**) + probe VSA (**A**)
  + gate de abstenção existente.
- **Montagem:** conjuntos de `tests/cic_abstain_gate.rs`; comparar abstenção por `ΔE/|E1|`
  (ou z-score) com a confiança atual.
- **Baseline:** limiar atual de confiança.
- **Correções R1:** normalizar `ΔE`; reportar AUC com IC; controle com rótulos OOD
  embaralhados.
- **Métrica:** AUC `> 0,8`; abstenção `>= 95%` em OOD/negativas/ambíguas, cobertura útil
  `>= 70%`, `false_act = 0`.
- **Morte:** AUC `<= 0,6`.
- **Registro:** `target/notoken/s5_energy_gap.json`; seed `0xA37E_2026`.
- **Destranca:** `G5` com sinal físico (energia) em vez de limiar arbitrário.

### S6 — Conceito na borda com auditoria (opcional, adiada)

- **Pergunta:** se um backend de conceito for plugado na porta 2, o probe VSA reconstrói o
  conceito do latente com certificado?
- **Unifica:** concept/latent (**B**) + difusão restrita (**B**) + probe VSA (**A**).
- **Montagem:** fixture offline, sem rede; backend mock neste HW.
- **Métrica:** reconstrução certificada; nenhuma promoção de autoridade.
- **Morte:** latente sem probe → não entra nem na porta 2.
- **Registro:** `target/notoken/s6_concept_probe.json`.
- **Destranca:** linguagem de saída sem colocar LLM no centro.

### S7 — Controles negativos (transversal)

| Sonda | Controle | O que conta como falha |
|---|---|---|
| S1 | fases aleatórias; rótulos embaralhados | recall alto sem estrutura |
| S2 | readout aleatório; rótulos embaralhados | acurácia alta com rótulo aleatório |
| S3 | readout não treinado; entrada embaralhada | NMSE igual ao reservoir treinado |
| S4 | proposta de features embaralhadas | mesmo ganho de passos |
| S5 | rótulos OOD embaralhados | AUC alto sem separação real |

Regra: se o controle “passa” (tem o mesmo desempenho do experimento), há vazamento ou
artefato; a sonda é inválida, não vencedora.

---

## 5. Matriz muro × sonda

| Muro | B0 | S1 | S2 | S3 | S4 | S5 | S7 |
|---|---|---|---|---|---|---|---|
| **M1** aprender sem backprop | | | ● | | | | ● |
| **M2** memória/capacidade sob T0 | | ● | | ● | | | ● |
| **M3** raciocínio composicional | | | | | ● | ● | ● |
| **M4** planejamento/ação | | | | | ● | | |
| **M5** energia/latência | | ● | | ● | | | |
| **M6** confiança/abstenção/auditoria | | | | | | ● | ● |
| **M7** linguagem/prosa | ● | | | | | | |
| **M8** evidência (não inflar) | ● | ● | ● | ● | ● | ● | ● |

M7 fica deliberadamente sem sonda de prosa agora: B0 exercita o template; porta 2 é o limite.

---

## 6. Itens C sem hardware

| Item C | O que é testável hoje | O que não é | Regra |
|---|---|---|---|
| Ising machine | o solver `ThermodynamicIsingSolver` e a paisagem QUBO (S4) | velocidade/energia do chip | certificado igual; sem claim de hardware |
| Fotônico/in-memory | aritmética de fase FHRR/qFHRR (S1/S3) | latência e joules ópticos | é matemática, não fotônica |
| Neuromórfico | eventos/spikes simulados, contagem de operações | energia real (proxy ≠ medida) | reportar como proxy |
| Muralha de memória | heap do `T0` (`tests/t0_envelope_gate.rs`) | banda HBM/CXL | `0 B` em `step_into` já é a medida |

---

## 7. Ordem de execução

**Ciclo 1 (mínimo, o que começa agora):**

1. **B0** — ler o baseline congelado (sem corrida).
2. **S1** — matemática pura, com teto de cleanup e controle negativo.
3. **S2** — aprendizado local; exploratório enquanto H1 não for decidido.
4. **S4** — independente; roda em paralelo.

**Adiadas:** S5 (depende de S1+S2), S3 (mais especulativa), S6 (porta 2).
**S7** é executado junto de cada sonda, não depois.

Rationale: S1 e S2 cobrem as duas travas mais duras (memória e aprendizado) com o menor custo; S4 usa o solver existente; S3 e S5 só valem depois que S1/S2 mostrarem a capacidade real do estado de fase.

---

## 8. O que não entra

- Treinar um modelo grande ou um chatbot; `Console IA` continua fora.
- Crate nova, GPU, hardware neuromórfico/fotônico/Ising ou mudança de dependência sem
  allowlist + revisão de cadeia + HITL.
- Conceito/latente/JEPA/SSM/byte-level como **núcleo**; eles ficam na porta 2 ou como doadores.
- Autoridade promovida por texto ou por modelo: `255` só pelo canal HITL.
- Relaxar `T0`, `false_act = 0` ou escopo para “fazer a sonda passar”.
- Aumentar o número de sondas no ciclo 1.

---

## 9. Split e holdout

| Sonda | Treino/calibração | Teste (nunca toca hiperparâmetro) |
|---|---|---|
| S1 | metade dos conjuntos de fatos e bits | outra metade, K disjunto |
| S2 | sequências iniciais | trecho futuro |
| S3 | trecho inicial do benchmark | trecho final |
| S4 | família A de instâncias | família B |
| S5 | metade dos conjuntos para o limiar | outra metade, OOD separado |

Sem split declarado, a sonda não é registrada.

---

## 10. Regra de parada

- **1 NO-GO por sonda.** Reabrir só com experimento novo declarado (`docs/PROBE_PROTOCOL.md`).
- **S1 falhou** → não quantizar fase; manter `f32` e reduzir `K`.
- **S2 falhou** → M1 continua aberto; não abrir gate de aprendizado; registrar NO-GO.
- **S3 falhou** → manter reservoir `tanh`; não insistir.
- **S4 falhou** → manter init aleatório; o certificado já garante o resultado.
- **S5 falhou** → manter limiar atual de confiança.
- **Controle S7 “passou”** → a sonda é inválida; não conta nem como GO nem como NO-GO.

---

## 11. Decisões HITL pendentes

| # | Pergunta | Por que bloqueia | Default se não decidir |
|---|---|---|---|
| **H1** | EP é “sem backward global” ou “sem qualquer gradiente”? | **DECIDIDA em 2026-12-21 pelo dono: “sem backward global”** (não “sem gradiente”); EP/PC/delta aderem como regras locais de duas passagens | — |
| **H2** | Hardware entra no próximo ciclo? | define se itens C são roadmap ou só evidência | manter só o núcleo matemático |
| **H3** | Alguma sonda pode virar gate? | exige critério congelado e artefato | permanece sonda |
| **H4** | Artefatos em `target/notoken/` ou `data/reports/`? | proveniência durável | `target/notoken/` |
| **H5** | Autoridade exibida no `context` (`0`) diferente da gravada (`120`/`200`): bug ou política? | confiança na leitura de autoridade | investigar antes de usar autoridade como critério |

---

## 12. Contabilidade de energia

`T0` mede **alocação**, não joule. Permitido como proxy:

- operações contadas (matmul, passes de solver);
- spikes ou eventos;
- passos até convergência;
- bytes movidos.

Proibido: escrever “economia de energia” sem watt medido. Escrever “proxy de X” e o valor.

---

## 13. Registro mínimo de cada sonda

Por `docs/PROBE_PROTOCOL.md`, cada corrida registra:

- comando exato (ex.: `.\scripts\cargo.ps1 test --release --test notoken_unified_probe -- s1 --nocapture`);
- commit;
- hash do corpus/manifesto;
- seed (`0xA37E_2026` por default);
- os cinco números (§4.1), IC e tamanho de efeito;
- artefato em `target/notoken/`.

A conclusão vai para o documento consolidado marcada **`SONDA`** (nunca `GATE`).

---

## 14. Próximo passo

Implementar B0+S1 como teste novo (`tests/notoken_unified_probe.rs`) usando só FHRR/cleanup
existentes, com teto de cleanup e controle negativo, rodar com
`.\scripts\cargo.ps1 test --release --test notoken_unified_probe`, e registrar o resultado
como sonda. Nenhuma dependência, nenhum default e nenhuma autoridade mudam nesse passo.

---

## 15. Resultados das sondas (R1, 2026-12-21)

Comando: `.\scripts\cargo.ps1 --% test --release --no-default-features --features m1,m5,m7 --test notoken_unified_probe -- --include-ignored --nocapture`.
Tudo é **SONDA**, não gate; H1 (semântica de EP) continua pendente.

| Sonda | Artefato | Qualidade | Amostras | CPU (wall) | Heap | Interferência | Veredito |
|---|---|---|---|---|---|---|---|
| **B0** | `target/notoken/b0_baseline.json` | régua Onda 0: cobertura `1,00`, `false_act = 0`, redução `0,75`, p50 T2 `1,271 ms` | — | — | — | — | régua |
| **S1** | `target/notoken/s1_phase_precision.json` | `ratio8 = 1,000` (`K_max = 64` em 4…24 bits) | 3.024 | 21,17 s | 666.112 B | −0,094 | **GO-8bit** |
| **S2** | `target/notoken/s2_local_learning.json` | `delta/ridge = 9,833` | 24.000 | 0,261 s | 2.424 B | +0,3005 | **NO-GO-local** |
| **S2b** | `target/notoken/s2b_local_learning_tuned.json` | `delta/ridge = 4,281` | 24.000 | 0,526 s | 2.424 B | −0,0483 | **NO-GO-local-tuned** |
| **S4** | `target/notoken/s4_solver_guided.json` | vitórias `0,00`, `ΔH = +1,907` | 360 | 0,064 s | 19.056 B | +2,286 | **NO-GO-prior** |

Leituras:
- **S1:** o braço FHRR é o resultado forte (8 bits sem perda de capacidade no ponto atual).
  O braço denso saturou o teto do sweep (`M = 8192` já com 1 iteração), então o teto de 8
  iterações foi respeitado trivialmente e a fronteira real não foi localizada.
- **S2/S2b:** o tuning por validação reduz o gap de 9,83× para 4,28×, mas não fecha o
  critério de 1,2×. A interferência vira negativa com η pequeno: o esquecimento da S2 era
  dirigido pelo η grande, não pela localidade. RLS é a melhor regra local (1,11× no NARMA).
  O grid bateu nos limites (η mínimo, épocas máximas).
- **S4:** a proposta média de fase não transfere entre instâncias com `J` diferente e piora
  a energia; o controle embaralhado também piora, então parte do dano é perturbação
  genérica. A proposta machuca mais quando está longe da solução baseline. Próxima
  hipótese: recuperação por instância em vez de média, ou `λ` escolhido em A.
- Registros: `md/L3/mcp/1797902139994012` (S1), `md/L3/mcp/1797902527229000` (S2),
  `md/L3/mcp/1797902987685001` (S2b), `md/L3/mcp/1797902995542002` (S4).

---

## 16. Ciclo 2 (P1–P5, 2026-12-21)

**H1 decidida pelo dono:** “vamos tentar sem backward” = a premissa cobre *sem passo para
trás global*, não *sem qualquer gradiente* (`md/L3/mcp/1797903452044004`). EP/predictive
coding/delta aderem como regras locais de duas passagens; nada vira gate sem critério
congelado.

| Sonda | Artefato | Qualidade | Amostras | CPU (wall) | Heap | Interferência | Veredito |
|---|---|---|---|---|---|---|---|
| **S2c** RLS focado | `target/notoken/s2c_rls_tuned.json` | `rls/ridge = 0,487` (MG `0,033`; NARMA `0,941`) | 24.000 | 1,714 s | 1.616 B | −0,1823 | **GO-rls** |
| **S4b** proposta FHRR por instância | `target/notoken/s4b_fhrr_proposal.json` | vitórias `0,00`, `ΔH = +4,432` | 360 | 0,067 s | 131.136 B | +1,4287 | **NO-GO-fhrr-prior** |
| **S5** lacuna de energia como abstenção | `target/notoken/s5_energy_gap.json` | AUC(gap) `0,515`; role `1,000` | 192 | 0,008 s | 666.112 B | −0,2563 | **NO-GO-gap** |
| **S1b** fronteira do cleanup denso | `target/notoken/s1b_dense_boundary.json` | `M8/M1 = ∞` (`M1 = 0`; `M8 = 256`) com 128 ocultas | 480 | 23,174 s | 5.242.880 B (m=8192) | +256 | **GO-iters** |
| **S3** reservoir de fase | `target/notoken/s3_phase_reservoir.json` | `phase/tanh = 27.176` | 12.000 | 0,521 s | 340.408 B | +24,2297 | **NO-GO-phase** |

Leituras:
- **S2c:** RLS é a melhor regra local e **bate o ridge** nos dois benchmarks (NARMA `0,941`,
  MG `0,033`). É segunda ordem (usa a inversa da correlação), mas não usa backward global;
  com H1 decidida, adere à premissa. Não é gate.
- **S4b:** a proposta FHRR por instância piora mais que a média; o controle embaralhado
  também piora. A perturbação de `h` em λ=1 é o problema dominante. Próxima hipótese, se
  houver: λ pequeno escolhido em A.
- **S5:** a lacuna de energia **não separa** (AUC `~0,51`); o warrant/papel existente separa
  perfeitamente (`1,000`). Abstenção deve usar o segundo, não a margem.
- **S1b:** com 128 ocultas, 1–2 iterações falham e 4–8 passam → o teto de 8 é útil e 4 é o
  mínimo efetivo nessa escala. Capacidade densa é `T1/T2`: 5,2 MB em 8192 padrões, muito
  acima do `T0`.
- **S3:** reservoir de fase é rapidíssimo (p50 6–7 µs) e pequeno (340 KB), mas a qualidade é
  inutilizável com os parâmetros fixos (leak 0,3; coupling 0,5; input 0,5). NO-GO; tunar
  esses parâmetros seria experimento novo.
- Registros: `md/L3/mcp/1797903452044004` (H1). Sondas do ciclo 2: ver §17.

## 17. Registro das sondas do ciclo 2

- `md/L3/mcp/1797904097122005` (S2c)
- `md/L3/mcp/1797904097130006` (S4b)
- `md/L3/mcp/1797904097134007` (S5)
- `md/L3/mcp/1797904097139008` (S1b)
- `md/L3/mcp/1797904097159009` (S3)

## 18. Quatro hipóteses do ciclo 3 (2026-12-21)

| Item | Ensaio/sonda | Resultado | Veredito |
|---|---|---|---|
| **1** G4-RLS | ensaio de gate (`docs/SPEC_G4_RLS_GATE.md`) | seeds novas: MG `0,036`; NARMA `1,020`; média `0,528`; interferência `−0,2432` | **PASS técnico + autorizado pelo dono (2026-12-21); `255` server-side pendente** |
| **2** S4c | λ escolhido em A | λ `0,1` (`ΔH_A −0,025`); em B: vitórias `0,04`, `ΔH +0,094`, controle `+0,026`; gap A→B `+0,120` | **NO-GO-lambda-A** |
| **3** S5b | `role` calibrado para abstenção | cobertura `1,000`; abst. OOD `1,000`; ambígua `1,000`; `false_act 0`; margem `0,793` | **GO-role** |
| **4** T0-coexistência | soma de `memory_bytes` | PLH `92.160` + FHRR `666.112` + organismo `225.460` = `983.732` B | **cabe** (79% do envelope) |

Leituras:
- **G4:** PASS técnico não é gate. A promoção é HITL e `255` não foi concedido. RLS é
  segunda ordem local; não cobre EP não-linear nem redes profundas.
- **S4c:** escolher λ em A não salvou a proposta de fase — o ganho em A era `−0,025` e virou
  `+0,094` em B. A linha “prior de fase no solver” fica fechada salvo mecanismo diferente.
- **S5b:** o warrant separa perfeitamente (margem `0,79`), calibra para cobertura total e
  abstém todo OOD/ambíguo; a margem de energia não. Abstenção deve usar warrant.
- **T0:** com `terms = 20` por shard (~480 entidades) o PLH mede `92.160` B, não os `920 KB`
  citados pela outra sessão; o total cabe com ~266 KB de folga. O número de `920 KB` exige a
  configuração explícita. Isto é soma de `memory_bytes` declarados, **não** medição do
  allocador no `step_into`.
- Registros: `md/L3/mcp/1797904740018010` (G4), `md/L3/mcp/1797904740043011` (S4c),
  `md/L3/mcp/1797904740059012` (S5b), `md/L3/mcp/1797904740064013` (T0-coexistência).

## 19. Integração do laço e G-T0 com RLS (2026-12-21)

| Corrida | Artefato | Resultado | Veredito |
|---|---|---|---|
| **G-T0** com `rls_edge_readout` ligada | `t0_envelope_gate` | footprint `227.380` B (teto `1.250.000`), `hot_allocs = 0`, pico `0,22 MB` | **PASS** — a fiação RLS custa `0 B` no `T0` |
| **S-LAÇO** (6 etapas num fluxo) | `target/notoken/notoken_loop.json` | cobertura `0,92` vs baseline `1,00`; acerto `0,92`; `false_act 0,25` nos dois; abst. OOD `0,00` nos dois; one-hot do solver `1,00`; `cpu 0,004 s` | **GO técnico pelo critério fraco; NO-GO pela invariante `false_act = 0`** |

Leituras:
- O laço **integra**: as seis etapas executam sobre um `NotokenState` tipado, o QUBO one-hot
  resolve (`1,00`) e o artefato sai. Mas ele **não abstém OOD** e comete `false_act`.
- **O critério congelado era fraco**: comparei com o baseline em vez de exigir a invariante
  do projeto (`false_act = 0`). Pela invariante, o resultado é NO-GO. Lição para os próximos
  probes: critério absoluto primeiro, comparação relativa depois.
- Causa provável: a similaridade FHRR não cai em OOD e a margem não separa (consistente com
  S5); o sinal que separa é `role` (S5b, AUC `1,0`). O próximo probe deve usar `role` na
  decisão, com critério novo congelado.
- `docs/T0_ENVELOPE.md` congela `225.460` B; a corrida de hoje mede `227.380` B. O drift de
  `+1.920` B é anterior à feature RLS e continua dentro do teto, mas o doc precisa ser
  reconciliado.
- Registros: `md/L3/mcp/1797906446727016` (G-T0), `md/L3/mcp/1797906446735017` (S-LAÇO).

## 20. S-LAÇO-2: `role` na decisão (2026-12-21)

Critério congelado antes da corrida: `false_act = 0` · `abst_OOD >= 0,95` ·
`cobertura >= 0,70` · acerto entre respondidos `>= 0,90`.

| Métrica | S-LAÇO-2 | Baseline | Critério |
|---|---|---|---|
| Cobertura | `1,00` | `1,00` | `>= 0,70` — ok |
| Acerto entre respondidos | `0,92` | — | `>= 0,90` — ok |
| `false_act` | `0,12` | `0,25` | `= 0` — **FALHOU** |
| Abstenção OOD | `0,75` | `0,00` | `>= 0,95` — **FALHOU** |
| One-hot do solver | `1,00` | — | validade |

**Veredito: `GO=false`.** Ganho real sobre a v1: `false_act 0,25 → 0,12` e
`abst_OOD 0,00 → 0,75`.

Diagnóstico por consulta (`target/notoken/notoken_loop_v2.json`):
- **q0:** respondível com valor errado, mas `role = 1,0` e `gap = 0,0001` → aceito. A decisão ignora a lacuna quando o papel é alto.
- **q12:** OOD com `role = 0,14` aceito pelo EFE (`G_act 0,10 < G_abstain 0,17`); o RLS só corrigiu depois do erro (q13–15 abstêm).

Conclusão: `role` é necessário, mas não suficiente. O próximo probe deve combinar **piso de
role** com **lacuna** na decisão, sob critério novo congelado.

Registro: `md/L3/mcp/1797906773712018`.
