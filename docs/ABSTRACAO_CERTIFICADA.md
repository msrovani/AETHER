# Abstração certificada — escalada vertical do G-ABD

> **Status:** v0 implementado em 2026-12-07 (`src/agent/abstract_backtrack.rs` +
> `tests/agent_abstract_backtrack_gate.rs`, 8/8). O desenho completo (auxiliares
> por abstração, ε numérico, gerador real) segue como proposta.
> **Escopo:** `AETHER` · `org:1/run:0` · camada `T2` (`src/agent/abd.rs`,
> `src/agent/backbone.rs`, `src/core/iso_transfer.rs`, `src/core/law_acceptance.rs`).
> **Regra:** nada aqui altera `docs/API_CONTRACT.md`; é hipótese com gates, não contrato.

## 1. O problema

`src/agent/abd.rs` hoje investiga **horizontalmente**: diante de `should_abstain`,
abre sondas sobre o mesmo par `(sujeito, relação)`, com coalescing, teto de 3
sondas/turno, orçamento de 16 e autoridade ≤ 120. Se o fato específico não existe
nos shards, a resposta continua `Abstain`.

A escalada **vertical** propõe: subir abstrações da pergunta, certificá-las,
validar o conjunto e descer de volta à pergunta original.

## 2. Nomes na literatura

| Peça | Nome | Fonte |
|---|---|---|
| Abstrair → validar princípio → voltar | **Step-Back Prompting** | Zheng et al., arXiv:2310.06117 |
| Árvore de abstrações/recuperação | **RAPTOR** | Sarthi et al., ICLR 2024 |
| Múltiplos ramos + verificador | **Tree of Thoughts**, self-consistency, process verifiers | Yao et al.; Lightman et al. |
| Fatoração em VSA/FHRR | **Resonator Networks** | Frady, Kent, Olshausen, Sommer |
| Abstrair, achar contraexemplo, refinar | **CEGAR / CEGIS** | Clarke et al.; síntese com verificador |
| Abstrações que se justificam em conjunto | **Library learning** | DreamCoder; Stitch (arXiv:2211.16605); LILO (arXiv:2310.19791) |
| Validar subclaims em conjunto | **Decompose-Then-Verify** / *alignment bottleneck* | arXiv:2602.10380, 2505.12348 |

Não há convergência pronta: o laço do AETHER é a **combinação** de decomposição
abdutiva + conjunção com testemunho único + certificado do núcleo + CEGAR.
Step-Back é prompting, RAPTOR é recuperação, ToT é busca, ressonador é fatoração.

## 3. O laço proposto

```text
abstain(q)
  └─ sobe: q1..qk abstrações de q (template/parser, G-ISO, Step-Back em quarentena)
       └─ certifica cada qi no núcleo  → (Ei, ΔEi, viori, testemunha_i)
            └─ conjunta: resolve(q1 ∧ … ∧ qk) com UM testemunho w
                 ├─ SAT + w reconstrói q em ε   → desce e responde (≤128)
                 ├─ SAT mas não reconstrói      → abstração vácua → sobe ou abstém
                 ├─ UNSAT provado              → unsat core → refina (CEGAR)
                 └─ Unknown                    → Abstain/Propose (não refina)
  limites: k ≤ 4, epistemic_budget, DegradationLatch (ABD_LIVELOCK_STREAK = 3)
```

## 4. Contrato do núcleo (não negociável)

- A decisão é **`violations == 0`**; `ΔE`/`gap` são diagnóstico/telemetria
  (`docs/API_CONTRACT.md`). O piso `gap ≥ 0,50` do `abd.rs` é confiança de
  sonda, não regra do solver.
- Subclaim certificada entra com autoridade **≤ 120** (`LEARN_AUTH_CAP`).
- **128** só com ≥ 2 cadeias de proveniência disjuntas; **255** só HITL.
- Testemunho conjunto **não promove autoridade**.

## 5. Ponto difícil 1 — UNSAT sound

O certificado do núcleo é testemunho de factibilidade. **"O Ising não achou" não
é prova de UNSAT.** Solução em camadas:

| Camada | Prova | Custo |
|---|---|---|
| A — presolve simbólico (`Prop3`) | conflito de propagação = refutação por resolução; o *trail* é o núcleo | µs |
| B — roof dual (`roof_dual_qumo`) | cota inferior sound do QUBO; `LB > 0` ⇒ nenhuma atribuição com energia 0 | ms, cap `ROOF_MAX_N` |
| C — DPLL completo | busca com teto de nós; ao estourar devolve **`Unknown`** | exponencial limitado |

Regras:
1. O solver Ising só entra no lado **SAT** (propõe `w`), que é verificado
   exatamente contra as cláusulas.
2. `Unsat(core)` só com prova de A, B ou C.
3. `Unknown` ⇒ `Abstain`/`Propose`; **nunca** refinar.
4. Núcleo UNSAT: `k ≤ 4` ⇒ ≤ 15 subconjuntos checados; mínimo por exclusão,
   não heurística.

## 6. Ponto difícil 2 — espaço de testemunho comum

Abstrações em níveis diferentes não podem viver em modelos separados.

```rust
struct Abstraction {
    level: u8,
    base_mask: Vec<bool>,
    aux: Range<usize>,      // auxiliares próprias (offset por abstração)
    clauses: Vec<Clause3>,  // sobre base ∪ aux
    lift: Option<LiftMap>,  // macro -> micro (RG), se level > 0
}
```

- Todas as `base` são índices do **mesmo** espaço `0..n`; auxiliares nunca colidem.
- **Macro por RG** entra por igualdade: `macro_m ↔ f_micro(componente_m)`
  (cláusulas de equivalência). O testemunho micro projeta no macro pelo mapa.
- **Macro existencial** (ex.: "há carga alta em algum nó") vira variável livre
  ligada por cláusulas no mesmo problema.
- **Lei G-LAW** entra como vínculo linear/intervalo sobre `base`.

Reconstrução:
1. projeta `w` em `base[0..n]` → `ŝ`;
2. compara por tipo: igualdade (discreto), `|Δθ| < ε_fase`, erro relativo `< ε_num`;
3. aplica `lift` e checa consistência macro/micro;
4. **não-trivialidade:** a abstração não pode mencionar a variável-resposta;
5. só responde se `ŝ` reconstrói `q` em `ε`.

## 7. Espaço-base e capacidade

Três "n" distintos: `N` do solver, `D` do hipervetor e `n_base` do problema conjunto.

| `N` do solver | `J` f32 | Cache | Viabilidade |
|---:|---:|---|---|
| 64 | 16 KB | L1 | trivial |
| 128–256 | 64–256 KB | L2 | ok |
| **512** | **1 MB** (working set 2,1 MB) | L2 no limite | **teto de tempo real** |
| 1024 | 4 MB | L3 | só T2/assíncrono |
| 2048 | 16 MB | L3→DRAM | inviável no T0 |

- 60 Hz = **16,67 ms/quadro**; organismo usa ~81 µs; folga ~16,5 ms.
- HV: `D = 10.240` bits = 1,28 KB/átomo; lei E1B ≈ `0,4·D` ≈ 4.096 átomos/shard.
- M5: 2 corpos ⇒ ~4–8 padrões em D=160; capacidade exponencial exige ordem alta.
- `n_base`: limitado na prática pelas **variáveis livres após propagação**; acima
  de ~1.000 exige decomposição por componentes.

## 8. Lacunas antes do plano de implementação

| # | Lacuna | Estudo barato | Fecha quando |
|---|---|---|---|
| 1 | contrato de resposta e `ε` | formalizar `Reconstruct(q,w) → Ok/Under/Over/Wrong` | 10/10 na fixture |
| 2 | benchmark multi-hop real | 40 perguntas de 2 saltos dos 10k fatos, held-out | braço A abstém ≥ 50% |
| 3 | roof dual prova UNSAT? | instâncias plantadas UNSAT, medir `LB > 0` | ≥ 50% provadas |
| 4 | gerador de abstrações | taxa "válida/proposta" por template, G-ISO, Step-Back | ≥ 70% com 1 certificável |
| 5 | mapa RG micro/macro | ler `renormalization`/`iso_transfer` | mapa declarado e testado |
| 6 | custo/orçamento | instrumentar por etapa | ≤ 2× o braço A |
| 7 | proveniência disjunta | ler `provenance.rs`/ATMS-lite | regra testada 1 e 2 cadeias |
| 8 | ponto de integração | ler `backbone.rs::absorb_episode` + `abd.rs` | um só lugar |
| 9 | semântica de falha | enum de motivo na telemetria | todo run tipado |
| 10 | determinismo/injeção | 2 runs bit-a-bit; cap de autoridade | idênticos; 0 texto como instrução |

**Prioridade:** 1+2 (sem gate não há experimento), 3 (aposta técnica mais
incerta), 5 (decide se "testemunho único" é literal).

## 9. O que falsificaria

- A conjunção nunca contradiz certificados individuais ⇒ validação conjunta não
  agrega (vira decompose-then-verify).
- Roof dual não prova UNSAT e DPLL estoura ⇒ CEGAR sem base sound.
- Reconstrução falha em toda abstração certificada ⇒ as abstrações são vácuas.
- `false_act > 0` em qualquer rodada ⇒ o desenho viola a regra de ouro.
- Candidatos necessários por tarefa não caem ao longo do currículo ⇒ o núcleo
  filtra, mas não aprende.

## 10. Lei que poda a busca (v0, 2026-12-07)

Quatro desenhos foram avaliados: (A) relaxação/CEGAR, (B) modelo preditivo,
(C) restrição implicada aprendida, (D) invariante linear do SINDy.
**(A) foi rejeitado por medição** (3–5× mais nós); **(B)** não é sound sem bound;
**(C)** foi implementado; **(D)** é o próximo passo natural.

`src/agent/law_pruning.rs`:
- descoberta por *failed literal probing* (mesmo mecanismo do presolve);
- **verificação por instância** antes de usar (`F ∧ ¬lei` UNSAT) — sound mesmo
  que a lei não seja universal;
- durabilidade filtrada por suporte ≥ 90% e por
  [`LawCandidate::accept`] (held-out < 0,04 + MDL duas partes).

Medido numa família 3-SAT plantada (n=20, m=200, 5 treino / 5 held-out):
nós de DPLL **57 → 33 (−42%)**, resolvidas **5 → 5**, **0 respostas
inconsistentes**, **19 leis** aprendidas, `held_out_err = 0,021`,
`MDL = 249,3 < 320 bits` → **GO**. Ressalva: a busca absoluta é pequena; a
próxima medição é uma família mais difícil.

## 11. Implementado (v0, 2026-12-07)

`src/agent/abstract_backtrack.rs`, exportado por `aether_engine::agent`:

- `Abstraction { level, clauses }` e `VerticalSession` com teto `MAX_ABSTRACTIONS = 4`.
- `joint(&[Clause3]) -> JointOutcome`: conjunção com **testemunho único**; `Unsat`
  só por DPLL exaustivo dentro de `JOINT_NODE_CAP`; estouro = `Unknown(NodeCap)`.
- Núcleo minimal por exclusão (≤ 15 checagens para k = 4).
- `reconstruct(w, q) -> {Ok, Vague, Wrong, Missing}`: não-trivialidade provada por
  `abstrações ∧ ¬q UNSAT`; fronteira ausente reportada por variável não tocada.
- `decide(q, witnesses) -> VerticalDecision`: `Certified | Propose | Vacuous |
  Refine | Abstain`, com autoridade `96/120/128` via `provenance::corroborate`
  (nunca 255) e `DegradationLatch` acoplado.
- Gancho G-LAW coberto pelo gate: `LawCandidate::accept` (held-out < 0,04 + MDL)
  e `iso_transfer::transfer` (autoridade ≤ 120).

- **CEGAR por relaxações** (`RelaxationGenerator`, `cegar_solve`): sound
  (testemunho sempre rechecado em `q`; `Unsat` validado por DPLL com orçamento
  maior). Medido em 30 instâncias 3-SAT (n=16, cap=2.000): **20 vs 20**
  resolvidas contra DPLL direto, mas **784 vs 248 nós** (3,2× mais caro;
  remedição 2026-12-19 — o valor histórico 716 era de execução anterior).
  **NO-GO** para promoção: o kernel fica, a estratégia de abstração
  (subconjuntos aleatórios) precisa mudar. A alternativa estrutural
  (`RelaxStrategy::VarSubset`, projeção por subconjunto de variáveis) foi pior:
  n=16 20/20 com **2.642 nós**; n=32 **8/10** com **5.646 nós**. A linha CEGAR
  fica em NO-GO até existir uma abstração que reduza busca de verdade.

Limites declarados da v0: cláusulas só no espaço-base (sem auxiliares por
abstração); ε discreto (sem tolerância numérica/fase); gerador de abstrações e
métrica de compressão de currículo ainda não implementados.

## 12. Referências

- Step-Back: arXiv:2310.06117 · CEGAR: Clarke et al. · CEGIS: síntese com verificador.
- Library learning: DreamCoder; Stitch arXiv:2211.16605; LILO arXiv:2310.19791.
- Decompose-Then-Verify: arXiv:2602.10380, 2505.12348, 2602.21857.
- Memória associativa: Hopfield moderno/DenseAM arXiv:2507.06211; capacidade
  exponencial de osciladores arXiv:2504.03102, 2604.01469; Kuramoto de ordem
  superior arXiv:2507.21984.
- Ressonadores: Frady et al., *Neural Computation*; VSA-Lisp arXiv:2511.08767.
- Inteligência como eficiência de aquisição: Chollet, arXiv:1911.01547.
