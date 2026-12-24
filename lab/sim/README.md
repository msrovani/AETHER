# lab/sim — simulação estocástica (L3)

Langevin/Gibbs **fora** do `step_into`. Backend atual: torch CPU.
`wgpu` (feature `gpu` do engine) pode servir de oráculo depois; não entra no hot-path.

```bash
python lab/sim/langevin_smoke.py --out data/lab_gibbs_2026-12-24.json
```
