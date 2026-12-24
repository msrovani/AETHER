# Pré-registro — G-LAW residual conformal (sem bootstrap de linhas) — 2026-12-24

> Autoridade ≤ 120. `promotes_gate: false`. Não toca T0. Sem claim Fast-J→SINDy.

## Hipótese

O NOGO da Cascata C veio do **bootstrap de linhas** (E-SINDy-lite), não do
`fit_law` contínuo (OOB-06). Split conformal com resíduos held-out em janela
**contígua** (cal → quantil → cobertura em test) aceita leis com piso 0,04 e
cobertura ≥ `1−α`, sem resampling.

## Princípio web (quarentena)

- E-SINDy + CP residual ([arxiv 2507.11739](https://arxiv.org/abs/2507.11739)) —
  **só** o eixo residual/quantil; **proibido** bootstrap de treino no caminho GO.

## Protocolo

- Série 100 pts; split train=50 / cal=25 / test=25 (contíguo).
- Fit só em train; resíduos `|dx/dt−rhs|` em cal e test.
- `α=0,10`; `q = Quantile(cal, ceil((n+1)(1−α))/n)`.
- Cobertura test = fração com residual ≤ q.

## Critérios sonda (5 seeds `0x4E36_0D01..05`)

GO se ≥3/5 seeds com:
1. lei não-vazia e `held_out_err` (média em test) &lt; 0,04
2. cobertura conformal em test ≥ 0,90
3. braço diagnóstico bootstrap (opcional) **não** entra no GO

**Stop:** declarar que Fast-J melhora SINDy; promover gate; usar bootstrap como critério GO.

## Artefato

- `data/glaw_residual_cp_2026-12-24.json`
- probe: `examples/glaw_residual_cp_probe.rs` (`--features agent`)
