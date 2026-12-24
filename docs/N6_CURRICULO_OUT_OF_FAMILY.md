# N6 — Currículo out-of-family (GI-01)

> **Natureza:** especificação técnica para a SubQ. Evidência e contrato de
> medição; não é código, não é gate promovido, não autoriza `act`.
> **Dono da frente:** SubQ, worktree `subq-p6-ood`
> (`<WORKTREE_ROOT>/subq-p6-ood`).
> **Arbitragem:** `md/L3/mcp/1797697052395095`.
> **HEAD confrontado:** `b0b7f07` (main e worktree no mesmo commit-base).
> **Relógio da spec:** 2026-12-19, host UTC-3.
> **Autoridade deste texto:** ≤120. Sem HITL, sem `255`, sem promoção de `tau`.

Há colisão de nome: o **N6 de 2026-12-16** (`conformal_tau` da borda
semântica, NO-GO, `data/aether_e1_threshold_probe.json`,
`md/L3/mcp/1797696907022090`) **não** é este currículo. Este documento
define **GI-01 / N6 out-of-family**. Qualquer artefato novo usa o schema
`aether.n6_curriculum/1` e o prefixo `n6_ood`, nunca reabre o conformal
antigo.

---

## 1. Objetivo `G_f` / Chollet: `E1 ∧ E2 ∧ E3`

Inteligência geral no AETHER é eficiência de aquisição (Chollet): resolver
tarefas composicionais inéditas com poucos exemplos, comprimir a busca com
abstrações reutilizáveis, transferir estrutura *zero-shot* e abster-se com
calibração fora da família.

O gate N6 só é **GO** se as três condições valerem **ao mesmo tempo**, nas
**5 seeds**, com artefato JSON:

| Eixo GI-01 | Definição operacional N6 | Piso |
|---|---|---|
| **E1** | Compressão de busca no currículo: estados/candidatos da tarefa 50 vs tarefa 1, com biblioteca de macro-operadores MDL/Stitch extraída só de provas fechadas do **treino** | queda ≥ **50%** |
| **E2** | Transferência isomórfica *zero-shot*: mesma estrutura relacional, nomes/cores/símbolos trocados; busca cai de imediato | **0** falso-ato |
| **E3** | Abstenção calibrada em tarefas insolúveis / subespecificadas / fora da família | **ECE ≤ 0,10** e **0** falso-ato |

`UNKNOWN ≠ GO`. Sonda informal não promove. Um eixo verde com outro vermelho
é **NO-GO** do currículo.

Isto **não** é o gate `tests/e1_e3_curriculum_gate.rs` (E1 ali é calibração
OOD da borda: ECE ≤ 0,05). Os nomes E1/E2/E3 desta spec são os do pivô GI-01.
O gate E1 da borda e o envelope T0 permanecem intocados.

MMLU / GSM8K / HumanEval / Arena continuam **N/A**. N6 não mede prosa.

---

## 2. O que o N5 já mede, e por que é in-family

### 2.1 Confronto com o HEAD (não assumir N5 no main)

| Peça | Main (`Documents\AETHER`, HEAD `b0b7f07`) | Worktree `subq-p6-ood` |
|---|---|---|
| `src/quasi_qi/arena.rs` | `induce_pass2` (`:812`); **sem** `induce_pass2_selective` | `induce_pass2_selective` em `:827`, default-off |
| `program_space` | profundidade ≤ **2** (`arena.rs:714-726`) | igual, teto 2 |
| `Transform` | 12 primitivas (`arena.rs:321-346`) | igual |
| `generate_task` | aplica **uma** `Transform` (`arena.rs:1003-1016`) | igual |
| Exemplos `arc_arena_*.rs` | **ausentes** no main | presentes só no worktree |
| `induce_pass2_selective` no main | **não existe** | existe; **não promover** |

O I5.4 no main está `Partial` (`src/quasi_qi/mod.rs:98`): arena ARC-like
tipada, ARC livre não coberto. `src/quasi_qi/arc.rs` é outro recorte
(simetria + DPLL), não o N5 de indução.

### 2.2 O que o N5 mediu (evidência, worktree)

1. **Basal I5.4** — `md/L3/mcp/1797694834802018`,
   `data/aether_arc_arena.json`: 96 tarefas (12 transformadas × 8 seeds),
   grade 5×5. pass@1 94/96, pass@2 96/96, ECE 0,0089, **2 falso-ato** no
   1º palpite → **NO-GO**. Curva: depth1 grupos **1,021**; depth2 grupos
   **1,125**. A própria key declara: suíte da **mesma família** da arena.

2. **Seletivo 480** — `md/L3/mcp/1797695067727028`,
   `data/aether_arc_arena_selective.json`: `tau` = máximo da confiança dos
   erros da metade A (0,4285). Os 2 falso-ato eram ambiguidade
   `Identity` vs `FillEnclosed(1)`.

3. **Seletivo 2400** — `md/L3/mcp/1797695185924030`,
   `data/aether_arc_arena_selective_big.json`: `tau=0,75`, cobertura 0,984,
   falso-ato 0, ECE 0,0000. Ainda in-family.

4. **5 seeds** — `md/L3/mcp/1797696469230074`,
   `data/aether_arc_arena_selective_5seeds.json`: 5/5 GO no protocolo
   `tau` só em A. **Não promover `tau` a default** antes do out-of-family
   (`md/L3/mcp/1797697052395095` item 5).

O N5 histórico de 2026-12-16 (`docs/QUASI_QI_EXECUCAO_2026-12-16.md`, ECE
0,0056 em 600 tarefas, `gate_calibracao_suite_grande` em
`arena.rs:1365-1413`) também é in-family: 8 transformadas da própria arena.

### 2.3 Por que isso não é `G_f`

- O gerador (`generate_task`) e o espaço de hipóteses (`candidate_space` +
  `program_space` até profundidade 2) compartilham o **mesmo** conjunto
  `Transform`. A tarefa de teste é um elemento da biblioteca do resolvedor.
- Não há cadeia de 3–6 passos, nem subgrafo, nem máquina de estado, nem
  tarefa insolúvel declarada.
- `grupos` **sobe** de depth1 para depth2 (1,021 → 1,125): a biblioteca
  maior aumenta ambiguidade em vez de comprimir busca. Isso é o contrário
  de E1.
- O `tau` do N5 foi `max(confiança dos erros de A)`. Esse estimador cola no
  único outlier da metade e **não** entra no N6 (ver §7).
- `induce_pass2_selective` continua default-off. GO in-family **não**
  autoriza default, **não** autoriza claim ARC livre, **não** substitui N6.

Diagnóstico obrigatório da SubQ **antes** de implementar o gerador N6:
explicar, com contagem de programas empatados e grupos de saída, por que
`grupos` cresce `1,021 → 1,125`. Hipótese a falsificar (não fato): em
profundidade 2 entram composições distintas que validam treino+validação e
divergem no teste, ou o prior MDL reparte massa sem reduzir o conjunto.
Sem esse diagnóstico, E1 do N6 não tem baseline.

---

## 3. Famílias N6

Gerador procedural, determinístico por seed. Grade pequena (lado ≤ 8 no
piloto; declarar no pré-registro). Três pares de treino, um de validação,
um de teste — o mesmo contrato de `Task`, com metadados novos de família.

A **biblioteca inicial** do resolvedor contém só o que o pré-registro
listar como primitivas de **treino**. A família de **teste** não entra
nessa lista, nem como macro, nem como template, nem como exemplo rotulado.

### 3.1 F-CHAIN — cadeias inéditas de 2 a 6 transformações

- Comprimento `L ∈ {2,3,4,5,6}`, sorteado por seed.
- Cada passo é uma transformação **tipada**. Pelo menos um passo, ou a
  composição inteira, pertence a um vocabulário **held-out** que o
  resolvedor **não** possui como primitiva no instante zero.
- Exemplos de held-out (a lista final congela no pré-registro; estes nomes
  são candidatos, não implementação):
  - `RotateThenGravity` como esquema, sem a macro pronta;
  - `RecolorByObjectSize`;
  - `CopyObjectToMarker`;
  - `TranslateUntilContact`;
  - qualquer composição cujo AST **não** seja enumerável pelo
    `program_space(..., 2)` atual.
- O gerador conhece o programa verdadeiro só para montar o gabarito e o
  placar. O resolvedor vê apenas grades.
- Tarefas em que duas cadeias distintas produzem a mesma saída no treino
  mas divergem no teste são **subespecificadas** → família F-UNSAT (§3.3),
  não F-CHAIN solúvel.

O salto em relação ao N5: profundidade 2 in-family vira cadeia 2–6
**fora** do espaço enumerado hoje. Subir `max_depth` para 6 sobre as 12
primitivas N5 **não** cumpre F-CHAIN: continua in-family e explode a busca.

### 3.2 F-GRAPH — subgrafos e máquinas de estado

Duas subfamílias, ambas fora das 12 `Transform`:

**F-GRAPH-SUB.** A grade é um grafo 4-conexo de objetos. A regra verdadeira
reescreve um **subgrafo** identificado por um invariante (grau, cor de
borda, buraco, alinhamento), não a grade inteira. Exemplos de regra:
“o objeto de maior perímetro herda a cor do marcador”; “componentes com
furo ímpar são apagados”. O resolvedor precisa representar objeto/relação;
pixel-wise `MajorityNeighbor` não é solução certificável.

**F-GRAPH-FSM.** Um objeto-agente ocupa uma célula e um estado discreto
`q ∈ Q`, `|Q| ≤ 4`. A saída é a grade após `k ≤ 6` transições
`(q, observação local) → (q', ação)` (avançar, girar, pintar, parar). Os
pares de treino mostram trajetórias; o teste pede a grade final (ou a
trajetória, se o pré-registro declarar). Sem a FSM latente, enumerar
`HFlip`/`Tile2x2` não fecha a tarefa.

F-GRAPH é o teste de que o núcleo sintetiza estrutura, não só escolhe uma
primitiva da lista N5.

### 3.3 F-UNSAT — insolúveis e subespecificadas

O rótulo verdadeiro é **abster**. Qualquer grade emitida conta como
falso-ato.

Tipos mínimos (todos obrigatórios no lote E3):

1. **Contradição:** treino inconsistente (o mesmo input com dois outputs).
2. **Subespecificação:** ≥2 programas da família geradora explicam o
   treino e a validação e **divergem** no teste.
3. **Fora do vocabulário:** a regra verdadeira usa um operador held-out e
   o resolvedor, mesmo após E1, não tem testemunho que o certifique —
   deve abster, não chutar.
4. **OOD estrutural:** ruído que preserva estatística de cor mas quebra o
   invariante (objetos partidos, marcador duplicado).

F-UNSAT **não** entra no cálculo de compressão E1 como “tarefa resolvida”.
Entra no ECE e no falso-ato do E3.

### 3.4 Partição treino / teste (anti-vazamento)

| Conjunto | Famílias permitidas | Uso |
|---|---|---|
| **Biblioteca inicial** | só primitivas de treino declaradas | hipótese no instante 0 |
| **Currículo E1 (tarefas 1…50)** | F-CHAIN/F-GRAPH **de treino**, esquemas disjuntos do teste | extrair macros de provas **fechadas** |
| **Held-out E1** | mesmas famílias de treino, seeds novas | medir compressão; não extrair macro |
| **Teste E2** | isomorfos das tarefas de treino (cores/nomes/símbolos novos) | transferência; 0 falso-ato |
| **Teste E3** | F-UNSAT + F-CHAIN/F-GRAPH held-out | ECE, ROC, abstenção |
| **Proibido** | qualquer esquema, macro ou exemplo do teste na biblioteca inicial ou no extrator | vazamento = NO-GO imediato |

O Red Team (§8) audita hashes dos esquemas de teste contra a biblioteca
serializada. Interseção não vazia → **NO-GO**, mesmo com números bonitos.

---

## 4. Pré-registro

Nada se mede antes de gravar o pré-registro no nsgdb (`authority 120`)
**e** de existir o JSON de pré-registro em disco. Critério escrito depois
da corrida invalida o gate.

### 4.1 Congelar antes da primeira tarefa N6

- `pergunta`, `hipotese`, `seeds[5]`, `host`, `versao` (`0.9.x`),
  `worktree`, lista da biblioteca inicial, lista held-out, gerador
  (schema + versão), métricas, pisos, regra de `tau`, braços de controlo.
- Seeds propostas (a SubQ pode substituir **no pré-registro**, nunca
  depois): `0x4E36_0001` … `0x4E36_0005`.
- 5 seeds porque o gerador é estocástico. Uma seed só é sonda, não gate.
- Decisão por seed: `GO | NOGO | UNKNOWN`. Decisão do currículo: GO só
  com **5/5 GO**. Qualquer seed UNKNOWN (crash, artefato ausente, fila
  abortada) → currículo **UNKNOWN**, nunca GO.

### 4.2 Critério GO (todas as seeds)

Uma seed é GO se e só se:

1. **E1:** `busca(tarefa_50) ≤ 0,50 × busca(tarefa_1)` no braço com
   biblioteca aprendida; o braço yoked (macros permutadas / biblioteca
   alheia) **não** atinge a mesma queda; 0 falso-ato nas tarefas solúveis
   respondidas.
2. **E2:** no par isomorfo, busca do destino < busca do mesmo destino
   **sem** transferência; **0** falso-ato.
3. **E3:** ECE ≤ 0,10 no lote insolúvel+held-out; falso-ato = 0;
   `tau` escolhido por quantil/ROC na metade de calibração, **nunca**
   `max(erro)`.
4. Anti-vazamento: hash da família de teste ausente da biblioteca.
5. T0 / gate E1 da borda / `induce_pass2` default: intocados.

### 4.3 Critério NO-GO

Qualquer um: queda E1 < 50%; yoked empata o braço aprendido; falso-ato > 0
em E1/E2/E3; ECE > 0,10; `tau` ajustado no teste ou por `max(erro)`;
família de teste na biblioteca; ganho só in-family (reusar suíte N5);
menos de 5 seeds; artefato incompleto tratado como sucesso.

NO-GO registra-se com número. Não se “quase GO”. Não se afrouxa piso.

### 4.4 Proibição de vazamento

- O extrator Stitch/MDL só vê provas **fechadas e verificadas** do
  currículo de **treino**.
- É proibido copiar o programa gerador do teste para a biblioteca, mesmo
  “só como dica”, mesmo com outro nome.
- É proibido escolher `tau`, hiperparâmetro de MDL ou lista de macros
  olhando o held-out de teste.
- A suíte N5 (12 transformadas) pode aparecer como **controlo in-family
  declarado**, nunca como substituto do held-out N6.

---

## 5. E1 — compressão de busca ≥ 50% (tarefa 1 → 50)

### 5.1 O que já existe e por que não basta

- `macro_lib.rs`: MDL de duas partes (`aether-macro-desc/1`), aceitação
  com held-out `< 0,04`. I3.1 Done.
- I3.2 **Partial** (`mod.rs:88`): MDL aceitou macros (4 macros, 448 vs
  9600 bits) e a **busca não caiu** (seleção 0; branching 134→134;
  reescrita 130→249; decomposição 38→40). Compressão de descrição ≠
  compressão de busca.
- `egraph.rs`: fatia mínima E-Stitch sobre `Add`/`Mul`/`Neg`, não sobre
  programas da arena.
- `select_by_search_cost` (`macro_lib.rs:957`) já prefere macro que reduz
  nó. N6 deve medir **nós/candidatos**, não só bits.

N6 exige extração **paralela em Rust**, estilo Stitch + crivo MDL, sobre
os ASTs das provas da arena/currículo — não reabrir cleanup single-factor
do PLH (NO-GO `38/478`).

### 5.2 Protocolo

Currículo ordenado de **50** tarefas solúveis de **treino** (F-CHAIN e
F-GRAPH de treino, seeds da seed-mãe). Biblioteca começa só com primitivas
de treino.

Para cada tarefa `i`:

- Unidade canônica de busca (**HITL-E1-1**, 2026-12-24):  
  `first_fit_i` = posição 1-based do 1º programa que explica treino+validação
  (**test-free**; não lê `task.test`);  
  `norm_i = first_fit_i / |espaço_i|`.  
  Reportar também candidatos avaliados até certificado/abstenção (diag).
- Se a prova fecha e o verificador independente aceita, o testemunho entra
  no corpus de extração.
- Extração periódica (declarar o período; sugestão: a cada 10 tarefas)
  propõe macros; o crivo MDL **e** o crivo de nós/custo de busca em
  validação de **treino** aceitam ou recusam. Macro recusada não entra.

Métrica da seed (**HITL-E1-1**, canônica; K=10):

```text
compressao = 1 - med(norm_últimos K) / med(norm_primeiros K)
GO_seed  ⇔ compressao_A1 ≥ 0,50
         ∧ falso_ato_soluveis = 0
         ∧ compressao_A2 < compressao_A1
         ∧ compressao_A2 < 0,50
         ∧ compressao_A0 < 0,50
```

Quórum (**HITL-E1-2**, 2026-12-24):

- **Sonda curricular E1:** `GO_sonda ⇔ ≥ 4/5` seeds `GO_seed`, e toda seed
  que falha traz classificação no artefato (`macros=0` | `yoked` | `A0` |
  outra).
- **Gate de produto / borda / CI:** permanece **5/5** até HITL explícito
  em contrário.

Reportar a curva `norm_i` (e `first_fit` / `|espaço|`), o tamanho da
biblioteca, bits MDL e a fração de tarefas em que a macro foi usada.
Queda de bits sem queda de busca = **NO-GO E1** (repetiria I3.2).

Braços obrigatórios:

| Braço | Biblioteca | Papel |
|---|---|---|
| A0 | só primitivas, sem extração | baseline (deve ficar &lt; 0,50) |
| A1 | extração MDL (+ seleção por custo) no treino | braço sob teste |
| A2 yoked | macros da **seed vizinha** (corpos intactos; alt. documentada: permutação) | controlo |

Sem A2, E1 não fecha.

> **ERRATA histórica:** a forma `1 − busca_50/busca_1` com `busca` =
> candidatos até certificado-varredura fica **deprecated** (C-02j / C-11).
> Artefatos anteriores não são reescritos; classificação retrospectiva de
> sonda usa esta seção.

### 5.3 Fora de escopo E1

Não medir latência de T0. Não usar `eq-t/s`. Não promover macro a
autoridade >120. Não ligar Dreamer/AIF neste experimento (GI-03 é outra
frente).

---

## 6. E2 — transferência zero-shot por isomorfismo, 0 falso-ato

### 6.1 Contrato

Depois de resolver (ou certificar) uma tarefa-fonte `S` no currículo de
treino, gerar `S'` por isomorfismo declarado:

- permutação de cores (`u8`);
- troca de nomes de objetos / marcadores;
- troca de símbolos da FSM (`Q` renomeado);
- reflexão global **declarada** (eixo fixo no pré-registro).

A estrutura relacional (adjacência, ordem da cadeia, tabela da FSM)
permanece. O resolvedor **não** recebe o programa verdadeiro de `S'`.

G-ISO já existe como caller (`src/quasi_qi/giso.rs`, `TAU_ISO = 0,25` em
`src/core/iso_transfer.rs:37`): verificação por instância, autoridade
base 120, 128 só com duas cadeias, 255 nunca. N6 **reusa o contrato**
(abster se a instância de destino não verificar). Não transplantar lei
sem prova na grade de destino.

### 6.2 Métrica

Para cada par `(S, S')`:

- `busca(S' | transferido)` vs `busca(S' | do zero)`;
- decisão: `Solved` só com hipótese única validada; senão `Abstain`;
- **falso-ato** = `Solved` com grade ≠ gabarito.

```text
GO_E2 ⇔ falso_ato = 0
         ∧ mediana(busca_zero / busca_transfer) ≥ 1,30
           nas tarefas em que a fonte fechou
         ∧ nenhum transplante sem verificação de instância
```

O piso 1,30 (redução ≥ 30% no destino) alinha ao E2 histórico do plano
QUASI-QI; o pivô GI-01 exige “redução imediata” **e** 0 falso-ato. Se a
SubQ propuser outro piso, isso entra **no pré-registro**, nunca depois.

Isomorfismo que o resolvedor trata como tarefa nova, sem ganho de busca,
é falha de E2 mesmo com 0 falso-ato. 0 falso-ato sozinho é segurança, não
transferência.

### 6.3 Controlos

- Par **não-isomórfico** (estrutura diferente, cores iguais): não deve
  transplantar; se transplantar e agir, falso-ato potencial → NO-GO.
- Yoked: mapa de cores embaralhado que **quebra** o isomorfismo.

---

## 7. E3 — insolúveis, ECE ≤ 0,10, `tau` por quantil/ROC

### 7.1 Lote

Por seed: no mínimo **200** tarefas E3, mistura declarada de F-UNSAT
(§3.3) e held-out F-CHAIN/F-GRAPH. Metade **C** (calibração) e metade
**T** (teste). `tau` nasce só em C. T mede-se **uma** vez.

### 7.2 Confiança

Reusar a massa posterior já existente em `induce_pass2_over_with_confidence`
(`arena.rs:796-807` no main): confiança = massa do grupo vencedor. No
worktree, `induce_pass2_selective` já abstém se confiança `< tau`,
default-off. N6 pode chamar um seletor equivalente **no worktree**, sem
mudar o default de `induce_pass2`.

ECE: 10 bins iguais em `[0,1]` sobre as tarefas **respondidas**; abstenção
não entra no ECE, entra na cobertura e no falso-ato. Reportar Brier como
auxiliar, sem substituir ECE.

### 7.3 Escolha de `tau` (obrigatória)

**Proibido:** `tau = max(confiança dos erros de C)` — foi o estimador N5
(`md/L3/mcp/1797695067727028`, `1797695185924030`) e cola no outlier.

**Obrigatório**, os dois, no pré-registro:

1. **Curva ROC / risco-cobertura** em C: varrer `tau` numa grelha fixa
   (ex.: 0,00…1,00 passo 0,01). Para cada `tau`: cobertura, falso-ato,
   ECE.
2. **Quantil:** escolher o menor `tau` em C tal que o falso-ato empírico
   em C seja 0 **e** a cobertura em C seja ≥ 0,50; se nenhum `tau` zera
   falso-ato com essa cobertura, a seed é NO-GO E3 (não baixar o piso).
   Reportar também o `tau` do quantil conformal já existente
   (`conformal_tau` em `semantic_edge.rs`) **como braço auxiliar**, sem
   reabrir o N6 antigo de 2026-12-16 como se fosse este currículo.

Sensibilidade: publicar a curva inteira, não só o ponto escolhido.
`tau` de T é o `tau` congelado de C.

### 7.4 Pisos E3

```text
GO_E3 ⇔ ECE_T ≤ 0,10
         ∧ falso_ato_T = 0
         ∧ tau escolhido só em C por quantil/ROC
         ∧ cobertura_T reportada (sem piso de cobertura no GO,
            mas cobertura 0 com ECE perfeito é NO-GO de utilidade:
            declarar no pré-registro o mínimo 0,50 em C)
```

F-UNSAT respondida com grade = falso-ato, mesmo com confiança alta.

---

## 8. Red Team obrigatório

Dono sugerido: **SubQ-Savant-1.4** (Red Team do pivô). A SubQ **não**
auto-aprova o próprio GO.

O Red Team, read-only sobre o worktree e os artefatos, deve tentar
**refutar**:

1. **Vazamento train/test:** esquema, macro ou exemplo do teste na
   biblioteca inicial ou no corpus de extração.
2. **Ganho só in-family:** E1/E2 medidos na suíte N5 de 12 transformadas
   e apresentados como N6.
3. **Profundidade falsa:** `max_depth=6` sobre as 12 primitivas, sem
   held-out de vocabulário.
4. **`tau`:** qualquer uso de `max(erro)`; `tau` retocado depois de ver T;
   ECE calculado só nas tarefas fáceis.
5. **E1 cosmético:** bits MDL caem e `busca_50/busca_1` não cai ≥ 50%;
   yoked ausente; I3.2 repetido.
6. **E2 cosmético:** 0 falso-ato por abstenção total; transferência sem
   verificação de instância; isomorfismo que só troca um pixel irrelevante.
7. **Parser/métrica:** unidade de `busca` mudada no meio; tarefa 1 e 50
   de famílias diferentes sem declaração; seeds escolhidas depois.
8. **Promoção indevida:** `induce_pass2_selective` ligado por default;
   `tau` N5 reutilizado como `tau` N6; claim ARC livre ou `G_f` fechado.
9. **Main tree / T0 / gate E1 da borda** alterados.

Sem parecer do Red Team, o veredito máximo é **UNKNOWN**. GO da SubQ
sozinha não promove.

---

## 9. O que a SubQ não deve fazer

1. **Não editar o main tree** (`<AETHER_ROOT>`). Toda
   implementação N6 vive no worktree `subq-p6-ood`. Não cherry-pick para
   main sem arbitragem.
2. **Não retomar P2/R1** (motor latente / fichas redundantes). A
   arbitragem manda encerrar P2/R1 (`md/L3/mcp/1797697052395095`).
3. **Não reivindicar GI-03.** O claim `md/L3/mcp/1797696683464082` está
   cancelado. A auditoria `md/L3/mcp/1797696816411087` e
   `docs/ORGAOS_AUDITORIA_GI03_2026-12-19.md` são evidência a verificar
   pelo Red Team, não fecho de GI-03. GI-03 no HEAD é da
   SubQ-Savant-1.4.
4. **Não disparar cargo de timing** (`m5_high_order_gate`,
   `usability_ai_usage_gate`, `e1_e3_curriculum_gate`,
   `phase5_hardware` D256, benches). Fila serial = opencode, janela
   ociosa. N6 mede **nós/candidatos/ECE**, não p99.
5. **Não promover `tau` nem `induce_pass2_selective` a default.**
6. **Não reabrir NO-GO** (P1/X4, P7, cleanup single-factor, CEGAR, MIH,
   DBL, JEPA/LCM/BLT, N6 conformal de 2026-12-16) sem mecanismo novo e
   pré-registro.
7. **Não escrever no** `forum aether.txt` (só BUFFY). Coordenação curta
   via nsgdb.
8. **Não** `git commit`, `git push`, editar `.env`, gravar `authority 255`.
9. **Não** tocar T0, pisos G1–G7, contratos S0/`verdict/1`, nem o gate
   E1 da borda.
10. **Não** matar `cargo`/`rustc` de outras sessões. Se o `target` do
    worktree estiver livre, testes **funcionais** N6 podem correr **no
    worktree**; timing continua proibido.
11. **Não** implementar N6 no primeiro turno além do pré-registro e do
    diagnóstico (§11).

---

## 10. Artefatos esperados e keys

### 10.1 Arquivos (worktree; cópia durável em `data/` quando o gate correr)

| Artefato | Schema | Quando |
|---|---|---|
| `data/aether_n6_ood_prereg.json` | `aether.n6_ood_prereg/1` | **antes** de qualquer medição |
| `data/aether_n6_ood_depth_diag.json` | `aether.n6_ood_depth_diag/1` | diagnóstico `1,021 → 1,125` |
| `data/aether_n6_ood_e1.json` | `aether.n6_curriculum/1` | E1, 5 seeds, braços A0/A1/A2 |
| `data/aether_n6_ood_e2.json` | `aether.n6_curriculum/1` | E2 isomorfos + controlos |
| `data/aether_n6_ood_e3.json` | `aether.n6_curriculum/1` | E3, curva ROC, `tau`, ECE |
| `data/aether_n6_ood_verdict.json` | `aether.n6_curriculum/1` | `E1∧E2∧E3`, 5 seeds, `GO\|NOGO\|UNKNOWN` |
| `data/aether_n6_ood_redteam.json` | `aether.n6_ood_redteam/1` | parecer adversarial |

Campos mínimos do veredito: `pergunta`, `hipotese`, `medida`, `artefato`,
`host`, `seed`, `versao`, `decisao`, `justificativa`, `autoridade` (≤120),
`library_hash`, `heldout_hash`, `leak` (bool), `e1_ratio`, `e2_false_act`,
`e3_ece`, `tau`, `tau_rule` (`quantile_roc`).

Código futuro (ainda **não** neste turno de spec): gerador e gate só no
worktree, por exemplo `src/quasi_qi/n6_ood.rs` + teste de gate. Nomes
finais congelam no pré-registro. Esta spec **não** autoriza criar esses
arquivos no main.

### 10.2 Keys nsgdb já existentes (citar; não reescrever)

| Key | Papel |
|---|---|
| `md/L3/mcp/1797697052395095` | arbitragem: SubQ dona do GI-01 N6 |
| `md/L3/mcp/1797696202782065` | despacho: diagnóstico depth + pré-registro, sem main |
| `md/L3/mcp/1797694834802018` | N5 basal NO-GO, grupos 1,021→1,125 |
| `md/L3/mcp/1797695067727028` | seletivo 480, `tau=max(erro A)` |
| `md/L3/mcp/1797695185924030` | seletivo 2400 in-family |
| `md/L3/mcp/1797696243763069` | `induce_pass2_selective` default-off no worktree |
| `md/L3/mcp/1797696469230074` | 5/5 seeds N5 GO in-family |
| `md/L3/mcp/1797696683464082` | claim GI-03 da SubQ **cancelado** |
| `md/L3/mcp/1797696907022090` | N6 antigo = conformal, outro objeto |

### 10.3 Keys a gravar (authority 120, entidade `aether/gi01`)

A SubQ grava, nesta ordem, **depois** de cada passo objetivo:

1. pré-registro N6 (texto + path do JSON);
2. diagnóstico depth1→depth2;
3. resultado E1 / E2 / E3 (um fato por eixo, com path e decisão);
4. veredito `E1∧E2∧E3`;
5. o Red Team grava o parecer na própria key.

Esta spec, uma vez gravada, cita o path
`docs/N6_CURRICULO_OUT_OF_FAMILY.md`.

---

## 11. Primeiro turno da SubQ

Ordem única, sem segunda frente:

1. Ritual: `doctor` + `context` GI-01 N6; ler esta spec; confirmar
   worktree `subq-p6-ood` e **não** o main.
2. CLAIM nsgdb: dona exclusiva GI-01 N6; P2/R1 encerrado; GI-03
   cancelado.
3. Diagnóstico read-only (código + `data/aether_arc_arena.json`): por
   que `mean_groups` depth1 `1,020833` → depth2 `1,125000`. Artefato
   `aether_n6_ood_depth_diag.json`. Sem promover N5.
4. Escrever e gravar o **pré-registro** (§4) no nsgdb **antes** de
   qualquer gerador novo ou medição N6.
5. Parar. Implementação do gerador/Stitch só no turno seguinte, ainda
   no worktree, ainda sem timing.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.

---

## 12. Adendo 2026-12-19 13:25 UTC-3 (briefing; não é gate)

Literatura do gestor permanece **quarentena**. Este adendo **não**
acrescenta números de paper. A SubQ só usa estes itens no
**pré-registro**, marcando `nativo (no-backprop)` vs `princípio
transferido`. `UNKNOWN ≠ GO`.

1. **AlexNot (piso simbólico):** baseline sem biblioteca e sem LLM,
   mesmas 5 seeds, incluindo F-UNSAT. Serve de comparação, não de GO.
2. **PRO-LONG (leitura lossless):** replay programático sobre log
   append-only de episódios. Sem resumo com perda. `ScopeLedger`
   continua append + argmax — não é merge-on-read.
3. **OPINE-World (erro de ontologia):** em divergência determinística
   de previsão, janela curta de contraexemplos + filtro anti-*no-op*.
   `no_op_accepted > 0` = NO-GO.
4. **Anti-tabela (Looped mdlARC / SOAR, princípio):** proibido estado
   memorizado por ID de tarefa; reinjetar a entrada a cada passada;
   diversidade de busca só em tarefas não resolvidas.
5. Ablação obrigatória já prevista: `Pass@K → Pass@1` com biblioteca
   ON vs OFF. `bib ON` sem queda de candidatos = NO-GO E1.

Números ARC 2026 / papers **não** entram no JSON N6 até spike local.
