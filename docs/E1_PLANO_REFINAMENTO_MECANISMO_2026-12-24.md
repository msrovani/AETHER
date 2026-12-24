# Plano completo de refinamento — mecanismo E1 / library learning N6

> **2026-12-24** · Cursor (Global Workspace) · autoridade ≤ 120 · `UNKNOWN ≠ GO`
> nsgdb ACK: `md/L3/mcp/1798118693629074`.
> Base: auditoria E1 (`md/L3/mcp/1798118072387071`), C-09/C-10/C-11 NO-GO,
> spec-mãe [`N6_CURRICULO_OUT_OF_FAMILY.md`](N6_CURRICULO_OUT_OF_FAMILY.md) §5–§7.
> Princípio transferido (quarentena→operacional): Cuculich 2026 — selecionar
> abstrações por **custo de busca futuro**, não só MDL de soluções passadas.
> **Este documento é plano**, não gate. Nenhuma fatia abaixo está autorizada
> a afrouxar o piso 0,50 nem a promover N6 pleno sem Red Team + E2∧E3.

---

## 0. Objetivo e não-objetivos

### Objetivo
Fechar um caminho falsificável até **GO_E1 curricular** (forma da spec §5.2)
com unidade de busca **não degenerada**, controle yoked **discriminante**,
seleção de macro que minimize custo de busca, e currículo sem artefato de
ponta — depois acoplar E2∧E3 sem reabrir NO-GOs.

### Não-objetivos (kill imediato se proposto)
- Afrouxar `compressão ≥ 0,50` ou dropar `yoked < 0,50` / `yoked < aprendida`.
- Declarar GO_E1 / N6 / “inteligência” sem artefato (sonda ≥4/5 ou
  produto 5/5 conforme HITL-E1-2) + Red Team.
- Reabrir: anti-atalho (C-09), MDL soft como promoção (C-10), equiv≡literal
  (C-08), certificado=varredura como `busca` (C-02j), cleanup S-Hop
  single-factor, CEGAR/MIH/DBL, crates Stitch/E-Stitch (GPL / HITL).
- Polir UI/docs cosméticos, `eq-t/s`, latência T0, Dreamer/AIF neste eixo.
- Retune pós-dado na mesma fatia (uma corrida; smoke ≠ retune).

### Invariantes AETHER
Pós-token no T0; `#![deny(unsafe_code)]`; default-off em sondas; auth ≤ 120;
anti-LWW; fail-closed; `task.test` **nunca** alimenta métrica de compressão
nem seleção de macro (C-02n).

---

## 1. Estado do mecanismo (mapa de camadas)

```text
[Currículo] → [Busca/certificado] → [Provas] → [Extrator MDL]
                                                    ↓
                                            [Seleção por custo]
                                                    ↓
                                            [Átomos no espaço]
                                                    ↓
                                         [Métrica + yoked A0/A1/A2]
                                                    ↓
                                              e1_verdict / GO
```

| Camada | O que é | Estado 2026-12-24 | Bloqueio residual |
|---|---|---|---|
| Currículo | 50 tarefas, famílias, extrair @10 | rampa + motivos plantados | pontas com dificuldade desigual (C-11 A0=0,97) |
| Busca / certificado | `search_n6*` + poda C-05 | resolve ~50/50 em suítes densas | certificado=varredura degenera `evaluated` |
| Unidade `busca` | candidatos vs `first_fit` | C-11 adotou `first_fit` | absoluto (não norm); ponta-a-ponta |
| Extrator | janelas 2..=3 + MDL | produção estrito; soft C-10 diag | alcance < primitivas depth6 (C-10) |
| Seleção custo | 1 candidata vs baseline holdout | C-11 default-off | sem seleção de **conjunto**; macros no fim da lista |
| Yoked A2 | corpo invertido | fraco sob `first_fit` (A2≈A1) | spec também permite “outra seed” — **não usado** |
| Veredito | ≥0,50 ∧ yoked ∧ 5/5 ∧ false_act=0 | forma intacta | 0/5 no C-11 |
| E2 / E3 | iso + abst OOD | fora do slice E1 | N6 pleno exige ∧ |

### Já refutado (não reabrir sem mecanismo qualitativamente novo)

| Fatia | Hipótese | Resultado |
|---|---|---|
| C-02j | normalizar `evaluated` | degeneração M=1 |
| C-07 | transferência entre cadeias | T < P |
| C-08 | equiv observacional no extrator | ≡ literal |
| C-09 | filtrar provas curtas | T_long piora |
| C-10 | MDL soft len=3 | +13 vs MDL, ainda < P |
| C-11 | `first_fit` + select 1-a-1 | 0/5; yoked fraco; artefato pontas |

### Evidência parcial a preservar
C-06 GO_C06 (macros vs depth); C-10 sinal de extrator; C-11 posições ~13
(átomo-macro real); false_act=0 recorrente em sondas densas.

---

## 2. Princípios de desenho do refinamento

1. **Uma hipótese por fatia** · pré-registro + seeds novas + artefato JSON
   antes de qualquer retórica de GO.
2. **Mudar a camada culpada** · C-11 culpou yoked + razão ponta-a-ponta, não
   o extrator — próximo slice não volta a MDL soft.
3. **Controle deve poder falhar** · se A2 acompanha A1 sempre que A1≥0,50,
   o controle é inválido (medir `gap = a1 − a2` e exigir gap≥δ no pré-reg).
4. **A0 é auditoria de artefato** · se A0 sozinho ≥0,50, a métrica/currículo
   está contaminado (stop da fatia = UNKNOWN ou NO-GO por desenho).
5. **Promoção ≠ sonda** · GO_Cn não promove gate E1 da borda; N6 pleno só
   após E1∧E2∧E3 + Red Team.
6. **Fila serial** · um `cargo` pesado por vez; sem matar builds alheios.

---

## 3. Backlog ordenado (fatias C-12 … C-18)

Cada fatia: **pergunta → mecanismo → currículo/seeds → critério GO → stop →
artefato**. IDs únicos; dono único por vez.

---

### Fase A — Tornar a métrica e o controle honestos (bloqueia GO hoje)

#### C-12 · Norma + mediana de bloco + yoked cross-seed
**Pergunta:** `norm_i = first_fit_i / |espaço_i|`, compressão =
`1 − med(norm_últimos K) / med(norm_primeiros K)` (K=10), e A2 = macros de
**seed vizinha** (circular), fecham GO_E1 forma ≥0,50 com A0&lt;0,50?

**Por quê agora:** C-11 matou ponta-a-ponta absoluto e yoked-invertido.

**Mecanismo (default-off):**
- Unidade: `first_fit` test-free (inalterado).
- Agregação: mediana dos blocos `[0,K)` e `[n−K,n)` — não `busca_1/busca_50`.
- Norma por tarefa: divide por `space_size` daquela tarefa.
- A2: biblioteca = macros selecionadas da seed `(s+1) mod 5`, corpos **sem**
  inverter (controle de conteúdo, não de ordem de ops).
- Seleção: igual C-11 (1-a-1 vs baseline holdout) — **não** mudar duas
  coisas; se C-12 misturar seleção-conjunto, split em C-13.

**Currículo:** mesmos 50×4 motivos×3 ops, train8/val3, depth3, period10.
**Seeds:** `0x4E360071..75` (novas).
**Critério:** por seed: `comp_A1≥0,50 ∧ comp_A2<comp_A1 ∧ comp_A2<0,50 ∧
comp_A0<0,50 ∧ false_act=0`. Pré-reg C-12 = 5/5; **pós HITL-E1-2** sondas
seguintes = ≥4/5 + falha classificada (produto/CI = 5/5).
**Stop / NO-GO:** A0≥0,50 em ≥2 seeds (artefato); A1≡A2 em ≥3 seeds com
A1≥0,50 (controle morto); &lt;5 seeds ⇒ UNKNOWN.
**Artefato:** `data/n6_c12_norm_block_yoked_cross_2026-12-24.json`.
**Dependências:** C-11 código (`select_macros_by_search_cost`,
`motif_family_tasks`) reutilizado.

#### C-12b · (só se C-12 NO-GO por A0) Fixar motivo idêntico nas pontas
Mesma métrica C-12, mas tarefas `0..K-1` e `n−K..n-1` usam **o mesmo**
motivo canônico; miolo cicla os 4. Seeds `0x4E360076..7A`. Não rodar se
C-12 já GO.

---

### Fase B — Seleção e disposição da biblioteca

#### C-13 · Seleção gulosa de **conjunto** (forward selection)
**Pergunta:** escolher até `B_max` macros por ganância (maior queda de
mediana `norm` no holdout, com early-stop se ganho &lt; ε) supera seleção
1-a-1 do C-11/C-12 e mantém yoked cross-seed discriminante?

**Mecanismo:** candidatas = `extract_macros`; loop: adiciona a que mais
reduz med(norm) holdout; para se nenhuma reduzir ≥ ε ou `|lib|=B_max`
(pré-reg: `B_max=4`, `ε=0,02` em norm).
**Seeds:** `0x4E360081..85`.
**GO_C13 (sonda):** ≥4/5 na forma C-12 **e** mediana `comp_A1` estritamente
&gt; mediana do braço 1-a-1 na mesma seed (ablação interna); falha
classificada. Produto/CI continua a exigir 5/5.
**Stop:** lib satura sem ganho em ≥3 seeds; false_act&gt;0.
**Artefato:** `data/n6_c13_set_select_2026-12-24.json`.

#### C-14 · Posição do átomo-macro no espaço
**Pergunta:** inserir macros **no início** da lista de átomos (antes das
primitivas) vs no fim (status quo) reduz `first_fit` sem aumentar false_act?

**Mecanismo:** flag `MacroAtomOrder::{Append, Prepend}` só no path C-1x.
**Pareado** na mesma seed/espaço de candidatas.
**GO_C14:** mediana `first_fit_prepend/first_fit_append ≤ 0,50` em ≥4/5
**e** false_act_prepend=0 **e** certificado/vencedor estável onde ambos
certificam (diff=0).
**Não** promove E1 sozinho — é alavanca para C-12/C-13.
**Seeds:** `0x4E360091..95`.
**Artefato:** `data/n6_c14_macro_atom_order_2026-12-24.json`.

#### C-15 · Best-first MDL × seleção por custo (pareado)
**Pergunta:** `n6_space_best_first` (C-04) + lib C-13 domina ordem gerativa
em med(norm) sem false_act?

**GO_C15:** ≥4/5 seeds com med(norm_bf) &lt; med(norm_gerativa) ∧ false_act=0.
**Seeds:** `0x4E3600A1..A5`.
**Artefato:** `data/n6_c15_best_first_x_cost_2026-12-24.json`.
**Nota:** C-04 já existiu; aqui o fator novo é o cruzamento com lib
selecionada por custo — não remedir C-04 isolado.

---

### Fase C — Currículo alinhado à spec-mãe (sair do “lab de motivos”)

#### C-16 · Held-out E1 sem re-extrair
**Pergunta:** biblioteca congelada após as 50 de treino comprime
med(norm) em 50 held-out **mesma família, seeds novas**, sem extrair?

**Protocolo spec §5 / held-out E1:** extrair só no treino; held-out só
avalia. Braços A0/A1/A2 no held-out com lib de treino.
**GO_C16:** 5/5 com forma C-12 no **held-out** ∧ false_act=0 ∧
macros_heldout_extract==0 (invariante).
**Seeds treino/held-out:** pares disjuntos `0x4E3600B1..B5` /
`0x4E3600C1..C5`.
**Artefato:** `data/n6_c16_heldout_e1_2026-12-24.json`.
**Stop:** se só GO em motivos plantados e NO-GO em rampa OOF da spec —
reportar **alcance limitado**, não promover.

#### C-17 · Rampa OOF da spec (F-CHAIN) com métrica C-12
**Pergunta:** a métrica/seleção que passou C-12–C-16 sobrevive à rampa
`ramp_tasks` depth3 train8/val3 (famílias da seed-mãe), sem motivos
plantados?

**GO_C17:** 5/5 forma C-12 na rampa ∧ A0&lt;0,50 ∧ false_act=0.
**Seeds:** `0x4E3600D1..D5`.
**Artefato:** `data/n6_c17_ramp_oof_metric_2026-12-24.json`.
**Este é o candidato a “GO_E1 curricular de sonda”** — ainda ≠ gate de borda.

---

### Fase D — Fechar N6 (depois de E1 de sonda)

#### C-18 · Pacote E1∧E2∧E3 (um pré-reg conjunto)
**Só abre se C-17 = GO** (ou C-16+C-17 com Red Team amarelo aceito).

| Eixo | Critério ( Congelar no pré-reg C-18) |
|---|---|
| E1 | forma C-12/C-17, 5/5, false_act=0 |
| E2 | iso declarado: queda imediata de busca, false_act=0 |
| E3 | insolúveis: ECE ≤ 0,10, sem τ sobreajustado a 1 outlier |

**Seeds:** `0x4E3600E1..E5`. Artefato único
`data/n6_c18_e1e2e3_bundle_2026-12-24.json`.
**Promoção N6 pleno:** exige Red Team dedicado + revisão Cursor + HITL se
for gate de produto; sonda GO ≠ release.

---

## 4. Ordem de execução e paralelismo

```text
C-12 ──┬── (NO-GO A0) → C-12b ──┐
       └─────────── GO/parcial ─┴→ C-13 → C-14 (opcional paralel diag)
                                      ↓
                                   C-15
                                      ↓
                                   C-16 → C-17 → [Red Team] → C-18
```

- **Serial obrigatório:** C-12 → C-13 → C-16 → C-17 → C-18.
- **Diag paralelo (worktree / outro dono):** C-14, C-15 — não bloqueiam
  C-13 se a lib 1-a-1 já discrimina; incorporam-se se melhorarem med(norm).
- **Um dono por arquivo** `n6_ood.rs` / probe; fila `cargo` única.

Cadência sugerida: 1 fatia por sessão (pré-reg → impl → smoke 2 → 5 seeds →
resultado → put nsgdb). Não abrir C-n+1 na mesma sessão se C-n NO-GO sem
ler a causa.

---

## 5. Protocolo obrigatório por fatia (checklist)

1. `Get-Date` UTC-3 · `git status` · `nsgdb doctor` · `context` do tema.
2. **CLAIM** verbal no put de pré-reg (dono + arquivos).
3. Doc `docs/W31cNN_PREREG_*.md` **antes** de editar código de corrida.
4. `put` pré-reg auth 120 → citar key só com ACK.
5. Implementação default-off; testes unitários da hipótese; `rustfmt`.
6. Smoke `AETHER_N6_CNN_SMOKE=1` (2 seeds, sem artefato).
7. Corrida 5 seeds → JSON em `data/` (não sobrescrever rastreados).
8. Doc resultado + `put` com números + GO|NOGO|UNKNOWN.
9. Fecho: *Sem commit, sem push, sem `.env`, sem authority 255* — até o
   gestor pedir commit.

---

## 6. Critérios de promoção (escada)

| Nível | Significado | Quem autoriza |
|---|---|---|
| Sonda GO_Cn | hipótese da fatia não refutada | artefato + put ≤120 |
| GO_E1 curricular (sonda) | C-17 (ou eq. rampa) ≥4/5 + falha classificada | Cursor + Red Team |
| Gate E1 produto/CI | 5/5 | HITL explícito para mudar |
| Gate E1 de borda / produto | piso em CI / hub | HITL explícito |
| N6 pleno | E1∧E2∧E3 + anti-vazamento | HITL + Red Team |
| Auth &gt;120 / 255 | nunca por sonda | só HITL |

`UNKNOWN ≠ GO`. Paper/web = quarentena até spike.

---

## 7. Red Team (obrigatório antes de C-18 e de qualquer promoção)

Checklist mínimo (IDE Red Team, *read-only* no main se outra IDE constrói):

1. Grep zero de `task.test` / `test.1` em caminhos de métrica e seleção.
2. Permutar gabarito de teste **não** muda `first_fit` / norm / seleção.
3. A0≥0,50 ⇒ acusar artefato de currículo/métrica.
4. Yoked: gap A1−A2; se gap≈0 com A1≥0,50 ⇒ controle inválido.
5. Vazamento train→held-out (C-16): confirma `extract==0` no held-out.
6. Sensibilidade a K (tamanho do bloco) e a `B_max` — reportar, não retunar
   na mesma fatia.
7. Confirmar que GO não reabre NO-GO listado na §1.

---

## 8. Riscos e mitigação

| Risco | Mitigação |
|---|---|
| Norma esconde crescimento de espaço “bom” | reportar sempre first_fit **e** norm; GO só em norm se pré-reg disser |
| Cross-seed yoked ainda ecoa (motivos correlatos) | C-12 stop se A1≡A2; fallback yoked = átomos lixo de mesma cardinalidade (nova fatia, não retune) |
| Seleção gulosa overfit holdout da janela | held-out E1 (C-16) como juiz externo |
| Espaço explode com prepend + depth3 | cap de macros (B_max); medir peak; OverBudget ⇒ UNKNOWN |
| Pressão por “precisamos GO” | este plano prefere NO-GO honesto a GO cosmética |

---

## 9. Fora deste plano (encaminhar a outros eixos GI)

- **GI-02** EmbedPort / P6 conformal — borda semântica, não E1.
- **GI-03** órgãos 0 µs — laço contínuo, não library learning.
- **GI-04** wgpu / tensor logic — escala T2, só após E1 métrica estável.
- Transfusão Wikidata / modo V — evidência factual, não compressão de busca.

---

## 10. Próximo passo único (agora)

C-12 corrido (NO-GO 5/5; **GO_sonda** sob HITL-E1-2). HITL E1-1…4
sancionados (`docs/HITL_E1_SANCAO_2026-12-24.md`).

**Próximo:** pré-registrar e executar **C-13** (seleção de conjunto /
robustez `macros=0`). E1-3 crate só se C-13 falhar.

---

## 11. Índice de evidência (keys / docs)

| Item | Ref |
|---|---|
| Auditoria E1 | `docs/E1_AUDITORIA_PROFUNDA_2026-12-24.md` · `md/L3/mcp/1798118072387071` |
| C-09 NO-GO | `md/L3/mcp/1798117695664068` |
| C-10 NO-GO | `md/L3/mcp/1798118005959070` |
| C-11 pré-reg / NO-GO | `md/L3/mcp/1798118268626072` / `md/L3/mcp/1798118542965073` |
| Spec N6 §5 | `docs/N6_CURRICULO_OUT_OF_FAMILY.md` |
| Este plano | `docs/E1_PLANO_REFINAMENTO_MECANISMO_2026-12-24.md` |

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
