# CORTE do eixo E1 curricular (GO-hunting) — 2026-12-24

> Decisão operacional Cursor + pedido explícito do gestor (“teste o c13 e o
> corte”). Autoridade ≤ 120. **Não** simula `255`. Não apaga código nem
> artefatos.
> nsgdb ACK: `md/L3/mcp/1798120361989083`.

## O que corta

**Suspende** o hunting ativo de `GO_E1` / fatias C-14…C-18 do plano de
refinamento como fila prioritária GI-01.

Proibido daqui em diante **sem novo HITL explícito**:

- novas fatias cujo único objetivo seja fechar GO_E1 curricular;
- afrouxar piso 0,50 / yoked / false_act;
- promover N6 pleno ou gate E1 de produto;
- reabrir C-07…C-13 com retune pós-dado.

## O que NÃO corta

- Código T2 (`n6_ood`, probes) — permanece lab / evidência.
- Spec §5.2 HITL-E1-1/2 (métrica canônica + quórum sonda) — lei escrita.
- Teto medido: **C-12 sonda=GO** (4/5, falha `macros=0`); produto=NOGO.
- Outros eixos GI (E2/E3, GI-02 EmbedPort, GI-03 órgãos) — não misturar com
  este corte.
- Premissa pós-token no T0 — **intacta**; este corte é sobre *library
  learning curricular*, não sobre “desistir de notoken”.

## Evidência que justifica o corte

| Fatia | Veredito |
|---|---|
| C-09…C-11 | NO-GO (rerun estável) |
| C-12 | sonda GO / produto NOGO |
| C-13 | **NO-GO** — conjunto guloso pior que 1-a-1 (3/5) |

O mecanismo extrator+seleção **não** entregou produto 5/5; a última alavanca
planejada (C-13) refutou a hipótese. Continuar C-14+ seria polimento sob
pressão de GO.

## Estado após o corte

```text
E1_CURRICULAR_HUNTING = SUSPENSO
E1_SONDA_TETO         = C-12 (4/5)
E1_PRODUTO            = NOGO
PROXIMO_GI01          = pivot fora de hunting E1 (E2/E3 ou outro eixo) —
                        só com pedido explícito do gestor
```

Sem commit, sem push, sem `.env`, sem `authority 255`.
