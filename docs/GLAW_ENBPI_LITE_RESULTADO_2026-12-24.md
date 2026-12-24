# Resultado — G-LAW EnbPI-lite — 2026-12-24

> `promotes_gate: false`. Pré-reg: [`W31_GLAW_ENBPI_LITE_PREREG_2026-12-24.md`](W31_GLAW_ENBPI_LITE_PREREG_2026-12-24.md).
> Não reescreve o split-CP NOGO.

## Veredito

**SONDA_NOGO** — `seeds_ok=0/5`.

Artefato: [`data/glaw_enbpi_lite_2026-12-24.json`](../data/glaw_enbpi_lite_2026-12-24.json)

## Números

| Eixo | Resultado |
|---|---|
| mean_err &lt; 0,04 | **5/5** |
| cobertura janela W=20 ≥ 0,90 | **0/5** (melhor seed ≈0,85) |

## Leitura

Janela deslizante **não** destravou cobertura nesta planta (ainda &lt; 0,90), embora
a lei continue válida no piso médio. Dois protocolos CP (split estático +
EnbPI-lite) falharam o mesmo eixo; **não** afrouxar α/W pós-fato.

## Kill

- Mais hunting de limiar CP sem mecanismo novo (ex.: inflação / SPCI com
  quantil condicional) + pré-reg fresco.
- Claim Fast-J→SINDy; mexer T0; promover gate.
