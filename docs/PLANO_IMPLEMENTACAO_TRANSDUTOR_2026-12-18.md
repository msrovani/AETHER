# Plano de implementação do transdutor semântico (I5.0)

> **Data:** 2026-12-18 · **Baseline:** v0.9.14 · **Origem:** `docs/ANALISE_TRANSDUTOR_SEMANTICO_2026-12-18.md`
> **Regra:** 1 contrato tipado + 1 gate vermelho→verde + 1 artefato durável + feature off.
> Cada etapa tem teste parcial e bench; etapa que perde não vira gate.

---

## Agrupamento por ressonância e custo

**A · Núcleo (memória de fase / PLH)** — onde a semântica vira memória
| Item | Custo | Por quê |
|---|---|---|
| P1 codebook PLH semântico | M | único que leva semântica ao consumidor no núcleo (X4) |
| P7 magnitude + cleanup na memória | M/A | evidência externa: fase pura perde |

**B · Borda semântica (embedding, ZCA, calibração)**
| Item | Custo | Por quê |
|---|---|---|
| P3 projeção (32→64 toques) e `ε` | B | barato, mensurável no gate E1 |
| P6 calibração 2-features + OOD por classe | B | ECE 0,2045 e falso-act 2 hoje |
| P2 instrumento relacional | B (decisão do dono) | PAWS subestima o uso |
| P4 fusão de doadores + instrução | M | dois doadores erram diferente? |
| P5 métrica não-linear | A | caro, overfit em <5k pares |

**C · Retrieval / agente**
| Item | Custo | Por quê |
|---|---|---|
| P8 retrieval híbrido como fonte | B | F4 0,9718; embedding não é o gargalo |

---

## Etapas de execução

### Etapa 0 · Linha de base
- `cargo test --lib` e `cargo bench --bench phase_recall` (baseline registrada).
- Saída: números de referência antes de tocar em nada.

### Etapa 1 · P3 (projeção esparsa)
- **Muda:** `SEM_TAPS` 32 → 64 em `src/quasi_qi/semantic_edge.rs`.
- **Teste parcial:** `cargo test --test e1_e3_curriculum_gate -- --nocapture`
  (ECE, falso-act, suporte; o gate segue NO-GO por contrato).
- **Bench:** `cargo bench --bench phase_recall`.
- **Critério:** ECE ou falso-act melhoram sem perder suporte. Se iguais/piores,
  reverte e registra o NO-GO.

### Etapa 2 · P1 (codebook PLH semântico)
- **Muda:** `tools/plh_codebook.py` (gera fases das entidades/verbos do doador) +
  `examples/plh_semantic.rs` (compara `PlhIndex::new` vs `from_codebook`).
- **Teste parcial:** acurácia e margem `sim_obj/sim_mod` na fixture de fatos.
- **Bench:** `cargo bench --bench phase_recall`.
- **Critério:** margem mediana sobe com o codebook e a acurácia não cai. Se não
  subir, P1 morre com número (o PLH não aproveita semântica).

### Etapa 3 · P6 (calibração e OOD por classe)
- **Muda:** `Calibration`/Platt 2-features (score + margem) em
  `semantic_edge.rs`; sonda OOD por classe declarada.
- **Teste parcial:** gate E1 (ECE, falso-act, suporte) e sonda OOD declarada.
- **Critério:** ECE cai e falso-act = 0 no mesmo banco.

### Etapa 4 · Análise e refinamento
- Compara etapa a etapa; aprofunda o item que deu o maior delta com testes novos
  de refinamento (ex.: varredura de `ε`, bins, número de toques).

### Etapa 5 · Fechamento
- Suíte completa, commit e push com o que trouxe ganho; NO-GOs documentados.

---

## Ordem justificada

P3 é o discriminador mais barato (1 constante + gate existente). P1 é o de maior
valor para a tese. P6 depende do resultado de P3 (se a projeção for o problema,
calibrar em cima dela é cedo). P2/P4/P5/P8 ficam para depois do sinal de P1.

---

## Execução (2026-12-18)

| Etapa | Medida | Veredito |
|---|---|---|
| 0 baseline | lib 626/626; `phase_recall` kernel N32 962,6 µs · N64 987,7 µs · N200 3,00 ms (legado 2,72/4,35/18,14 ms) | referência |
| 1 P3 (64 toques) | ECE 0,2045→**0,2149**; falso-act 2→**0**; OOD 0,967→1,000; **suporte 0,983→0,583** | **NO-GO** (suporte desabou); revertido para 32 |
| 2 P1 (codebook PLH do doador) | fallback **58/63** acertos · margem **0,9693** vs semântico **56/61** · **0,9740** | **NO-GO** (margem +0,005, acerto −2) |
| bench pós-etapas | `phase_recall` sem mudança (N32 949 µs · N64 978 µs · N200 2,92 ms; legado N32 −2,95%) | sem regressão |

**Análise:** nenhum item otimizou de forma líquida. Há dois efeitos parciais, cada
um com um custo que reprova:
- 64 toques zeram o falso-act e melhoram a rejeição OOD, mas derrubam o suporte
  (0,583): o limiar fica bom em rejeitar e ruim em aceitar.
- O codebook semântico sobe a margem (+0,005) mas perde 2 acertos: as fases
  semânticas são correlacionadas e aumentam o crosstalk do S-Hop.

**Testes de refinamento gerados (próxima rodada):**
1. Varredura de toques (16/32/48/64) medindo o trio (ECE, falso-act, suporte) para
   achar o ponto de Pareto, em vez de dois extremos.
2. Codebook semântico **ortogonalizado** (normalização/ortonormalização das fases)
   contra o cru, para separar "semântica" de "correlação".
3. Margem como feature de calibração (score + margem) com o OOD declarado por
   classe, depois que 1 e 2 fixarem o escore.

### Rodada de refinamento (segunda, 2026-12-18)

**1 · Varredura de toques** (`AETHER_SEM_TAPS`, gate E1):

| toques | ECE | OOD rej. | falso-act | suporte |
|---:|---:|---:|---:|---:|
| 16 | **0,1802** | 0,950 | 3 | 0,983 |
| 32 | 0,2045 | 0,967 | 2 | **0,983** |
| 48 | 0,2056 | 1,000 | **0** | 0,783 |
| 64 | 0,2149 | 1,000 | **0** | 0,583 |

Nenhum ponto domina: mais toques zeram o falso-act mas colapsam o suporte; 32 é
o único com suporte alto. Default fica 32.

**2 · Codebook ortogonalizado** (Gram-Schmidt complexo):

| código | acertos | margem |
|---|---:|---:|
| fallback por id | **58/63** | 0,9693 |
| semântico | 56/61 | **0,9740** |
| ortogonalizado | 2/54 | 0,9458 |

O ortogonalizado colapsa: a margem semântica não era só correlação — a estrutura
de fase importa para o S-Hop. **Nenhum refinamento deu ganho líquido**; o
transdutor semântico segue NO-GO em todos os eixos medidos.

**3 · P6 · OOD por classe** (AUC de cada classe declarada contra o
in-distribution, na sonda existente):

| classe | AUC vs in |
|---|---:|
| random_latent | 1,000 |
| uniform_noise | 1,000 |
| foreign_concept | 0,999 |
| heavy_noise | 0,994 |
| **amplitude_x2** | **0,486** |

`amplitude_x2` não é OOD para um escore por cosseno (escalar o vetor não muda
o cosseno). É ela que domina o τ (0,6694) e derruba o suporte a 0,000. O piso
furado é defeito do manifesto, não da capacidade: excluir classes invariantes
por norma e recalibrar τ por classe é a mitigação.

**4 · P7 · magnitude** (limite registrado): no `SemanticEdge` o score já usa o
vetor real projetado (magnitude preservada); a perda de magnitude real está na
memória de fase do PLH (`BVec`/`phase_language`), cujo contrato é do núcleo.
Testá-la exige um modo magnitude-aware no núcleo, com gate de T0 próprio. A
evidência externa (HRR real vs FHRR só-fase; memória fase-codificada com
amplitude) sustenta a hipótese, mas não há teste barato fora do núcleo.

### Rodada 2026-12-19 · P6 · mitigação do OOD por classe (sonda, não promove)

Sonda `sonda_e1_ood_por_classe` em `tests/e1_e3_curriculum_gate.rs` (v2; não
altera o gate nem `data/e1_ood_manifest.json`). Pré-registro: excluir a classe
invariante por norma (`kind == "amplitude"`; AUC 0,486 na v1), Platt na
calibração, τ agrupado sem a invariante e τ por classe; GO mitigação se
rejeição ≥ 0,95 em toda classe não invariante, falso-ato = 0, suporte ≥ 0,90 e
ECE ≤ 0,05.

| Medida | v1 (pool com amplitude_x2) | v2 (sem a invariante) |
|---|---:|---:|
| τ | 0,6694 | 0,5000 |
| rejeição OOD por classe | 1,000 em todas | 1,000 nas 4 não invariantes (τ agrupado e τ por classe) |
| falso-ato | 0 | 0 |
| **suporte** | **0,000** | **0,833** |
| ECE | 0,1484 | 0,1962 |
| AUC vs in (`amplitude_x2`) | 0,486 | 0,486 (excluída) |

**Veredito: NO-GO no critério pré-registrado** (suporte 0,833 < 0,90; ECE
0,1962 > 0,05). Ganho real: o suporte sai de 0,000 para 0,833 e o falso-ato
fica 0; o piso furado era mesmo o manifesto. O que resta não é separabilidade
OOD (AUC ≈ 1 em todas as classes), é a **calibração do Platt** (ECE
0,1962, τ no piso 0,5): 5/30 in-dist caem abaixo de 0,5. Próximo passo único:
calibração com 2 features (score + margem) ou por classe, medindo o mesmo
trio. Artefato: `target/e1_ood_class_probe.json` →
`data/aether_e1_ood_class_probe.json` (+ meta).

### Rodada 2026-12-19 · P6 · Platt 2-features (sonda v3, não promove)

Sonda `sonda_e1_ood_2feat` em `tests/e1_e3_curriculum_gate.rs`. Mesmo
manifesto, seeds, metades e exclusão de `amplitude` da v2. Platt
`p = σ(a·score + c·margin + b)` só na calibração. Critério igual ao da v2.

| Medida | v2 (Platt 1-D) | v3 (score+margem) |
|---|---:|---:|
| suporte | 0,833 | **0,883** |
| ECE | 0,1962 | **0,1584** |
| falso-ato | 0 | 0 |
| rejeição (4 classes) | 1,000 | 1,000 |
| τ pool | 0,5000 | 0,5000 |

**Veredito: NO-GO** (suporte 0,883 < 0,90; ECE 0,1584 > 0,05). A margem
ajuda, mas não fecha o piso. Diagnóstico posterior: nenhum p OOD de
calibração chega a 0,5 (máximos 0,355 / 0,347 / 0,296 / 0,362). O
`τ_pool = 0,500001` vem do piso `fold(0.5)` herdado da regra do gate, não
de OOD mal separado. Artefato:
`target/e1_ood_2feat_probe.json` → `data/aether_e1_ood_2feat_probe.json`
(+ meta). Gate E1 intocado.