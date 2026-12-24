# Sanção HITL E1-1…E1-4 — 2026-12-24

> Gestor (chat): `e1-1 sim` · `e1-2 sim` · `e1-3 sim` · `e1-4 sim`.  
> Registro ≤ 120 (evidência da sanção; **não** grava `authority 255` sem
> token do servidor). Anti-lista da auditoria **não** foi liberada.
> nsgdb ACK: `md/L3/mcp/1798119304872078`.

| ID | Decisão | Aplicação neste turno |
|---|---|---|
| **E1-1** | SIM | Spec N6 §5.2 emendada (norm+bloco K=10, yoked cross-seed) |
| **E1-2** | SIM | Quórum sonda ≥4/5 + falha classificada; produto/CI = 5/5 |
| **E1-3** | SIM (princípio) | Allowlist de **1** crate MDL MIT/Apache opt-in **só após** C-13 nativo falhar; **nunca** E-Stitch GPL no default. Crate concreta = pedido HITL #2 |
| **E1-4** | SIM | [`ADR_E1_CERT_EARLY_STOP_2026-12-24.md`](ADR_E1_CERT_EARLY_STOP_2026-12-24.md) — path T2 default-off autorizado; default de produção intocado até fatia |

## Classificação retrospectiva C-12 (não reescreve o JSON)

Artefato congelado: `data/n6_c12_norm_block_yoked_cross_2026-12-24.json`  
Pré-reg original: GO = 5/5 → campo `decisao=NOGO` **permanece**.

Sob **HITL-E1-2** + métrica **E1-1**: números do mesmo artefato satisfazem
`GO_sonda` (4/5, falha `0x72` classificada `macros=0`, `a0_high=0`,
`a1_eq_a2=0`, `false_act=0`). Isso é **classificação de sonda**, não
promoção de gate de produto nem N6 pleno.

## Próximo passo operacional

1. C-13 nativo (seleção de conjunto / robustez macros=0).  
2. Só se C-13 falhar: nomear crate MIT e segundo HITL de allowlist (E1-3).  
3. Early-stop de busca: fatia pré-reg sob ADR E1-4 (não flip silencioso).

Sem commit/push/.env/`255` simulado até pedido explícito de commit.
