> **ERRATA (2026-12-19, W-02):** este texto é **P6 conformal**, não N6. O
> pré-registro N6 verdadeiro continua em `data/aether_n6_ood_prereg.json`. A
> cópia corrigida está em `docs/PRE_REGISTRO_P6_CONFORMAL_SUBQ_2026-12-19.md`.
> Nada foi apagado.

> **ERRATA (2026-12-19, W-02):** este documento é o pré-registro do **P6 conformal da
> borda semântica**, não do currículo N6 out-of-family. É a versão de nome correto do
> antigo `docs/PRE_REGISTRO_N6_2026-12-19.md` (rótulo errado). O pré-registro N6
> verdadeiro é `data/aether_n6_ood_prereg.json`.

# P6 conformal · Pré-registro do fechamento dos falso-act da borda semântica (2026-12-19)

> **Agente:** SubQ · **Frente:** GI-01 N6 (worktree `subq-p6-ood`, sem main)
> **Regra:** escrito ANTES da corrida. Não reabre NO-GO sem ideia nova; não afrouxa piso;
> não remede P6 v4 (decisão do gestor). Não muda `T0`.

## 1. Diagnóstico (evidência existente, sem nova corrida)

| Observação | Número | Fonte |
|---|---|---|
| E1 com ZCA (Platt no score) | ECE 0,2045 · Brier 0,0607 · OOD rejeitado 0,9667 · suporte 0,9833 · **false_act = 2** | `md/L3/mcp/1797206948646005`, `docs/QUASI_QI_PLANO_2026-12-16.md` §1 |
| Comparador cru | ECE 0,0655 | idem |
| Classe `amplitude_x2` no manifesto OOD | AUC vs in 0,486 → **invariante por norma**; dominava o τ e derrubava o suporte a 0,000 | `docs/PLANO_IMPLEMENTACAO_TRANSDUTOR_2026-12-18.md` §Rodada (3) |
| Excluindo a classe invariante (Platt 2-features) | suporte 0,883 · ECE 0,1584 · false_act 0 · rejeição 1,000 · τ 0,500001 | `data/aether_e1_ood_2feat_probe.json` |
| τ sem piso 0,5 | NO-GO (não remede per ordem) | `md/L3/mcp/1797695670312044` |
| Conformal a partir de OOD | falso-act 56/60: permutabilidade não se sustenta no OOD | `docs/QUASI_QI_EXECUCAO_2026-12-16.md` §2 |

**Leitura:** o falso-act não é problema de rejeição OOD (ela é ~1,0); é decisão de
aceitar in-distribution com calibração fraca. O τ vindo de escores OOD mistura os
dois problemas e é sensível a classe invariante. A calibração de Platt no mesmo
banco que decide não tem como garantir controle de erro.

## 2. Ideia nova (única) do pré-registro

**τ conformal só em in-distribution** (split-conformal do aceite), em vez de Platt
+ τ de OOD: com a metade de calibração in-dist congelada, `τ_α` = quantil
`(1−α)` dos escores de calibração; aceita se `score ≥ τ_α`. Sob trocaabilidade,
`P(aceitar | in-dist) ≤ α`; a garantia não depende do OOD nem de modelo de
calibração. O OOD continua medido como rejeição (classes não invariantes), a
classe invariante por norma continua medida e fora da calibração (justificativa
matemática, não conveniência). A curva completa (α × suporte × falso-act × ECE)
é reportada em vez de um τ único.

## 3. Protocolo congelado

- Banco: o do gate E1 (`tests/e1_e3_curriculum_gate.rs`), mesmo fit da borda.
- Partição por índice: par = calibração, ímpar = medição (uma leitura).
- α = 0,05 declarado; τ_α só da metade de calibração in-dist.
- Braços reportados: conformal-in-dist · Platt score (baseline) · cru.
- OOD: manifesto com `amplitude` medida e excluída da calibração.
- 2 execuções bit-a-bit idênticas.

## 4. Critério

**GO:** na metade de medição: `false_act = 0` **e** suporte ≥ 0,95 **e**
ECE (conjunto aceito) ≤ 0,10 **e** OOD rejeitado ≥ 0,95 **e** o conformal não
perde para o cru em nenhuma dessas linhas.
**NO-GO:** qualquer falso-act, suporte < 0,95, ECE > 0,10 ou rejeição OOD < 0,95.
Qualquer outro desfecho fica registrado como número, sem promoção.

## 5. Anti-overfit declarado

- α fixo antes; nenhum τ ajustado na metade de medição.
- Nenhuma classe removida além da invariante por norma (matemática).
- Sem reabertura de P6 v4; sem tocar o piso do E2; sem `main`.
- Artefato-alvo do N6: `data/aether_semantic_edge.json` + `.meta.json` (hash,
  host, head, autoridade 120).
