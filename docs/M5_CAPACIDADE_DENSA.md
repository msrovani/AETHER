# M5 — capacidade densa (alta ordem) vs 2 corpos

> **Status:** probe medido em 2026-12-07 (`examples/oscillator_capacity_probe.rs`,
> artefato `target/aether_m5_capacity.json`). Não altera o M5 de produção.

## 1. Pergunta

O limite medido de ~4 padrões aleatórios / 8 harmônicos em D=160 é um limite
da **família de osciladores** ou apenas do **acoplamento de 2 corpos**?

## 2. Método

- D = 160 fasores unitários; padrões de fase aleatórios.
- 25% das fases ocultas na pista, reaplicadas a cada passo (*clamp*).
- 40 iterações; sucesso = erro angular médio < 0,15 rad nas posições ocultas.
- 10 seeds × 3 pistas = 30 tentativas por P; capacidade = maior P com taxa ≥ 0,9.
- **2 corpos:** `x ← Σ_μ ξ_μ · Re⟨ξ_μ, x⟩` (Hebbiano).
- **densa:** `x ← Σ_μ softmax(λ·sim_μ) · ξ_μ`, `λ = 32` (Modern Hopfield/DenseAM).

## 3. Resultado

| Memória | Capacidade (D=160) |
|---|---:|
| 2 corpos (Hebbiano) | **8** |
| densa (λ=32) | **≥ 1.024** (maior testada) |

Custo por recall (40 iterações, µs):

| P | 2 corpos | densa |
|---:|---:|---:|
| 8 | 104 | 104 |
| 128 | 1.060 | 1.022 |
| 512 | 4.148 | 4.206 |

## 4. Leitura

1. O teto de 4–8 é do **acoplamento quadrático**, não dos osciladores: com
   energia de alta ordem a capacidade deixa de ser o gargalo na faixa testada.
2. O preço é **linear no número de padrões** por iteração (`O(P·D)`): ~4 ms para
   P=512. Cabe nos ~16,5 ms de folga do quadro como mecanismo `T2`, não no hot
   path de 81 µs.
3. A capacidade exponencial é a mesma família teórica de Modern Hopfield /
   DenseAM (`D^(n−1)`, exponencial para log-sum-exp; arXiv:2507.06211) e da
   memória de osciladores de ordem superior (arXiv:2507.21984, 2504.03102).

## 5. Ressalvas

- O probe é um DenseAM de fase simplificado, **não** a topologia honeycomb do
  paper de capacidade exponencial.
- `λ` fixo; a capacidade depende de `λ` e do número de iterações.
- Padrões aleatórios de fase; padrões estruturados podem mudar a curva.
- Capacidade é a maior **testada** que passa; o limite real pode ser maior.
- O custo medido é de um laço escalar em Rust; não foi otimizado.

## 6. Próximos passos

1. Medir o joelho de `λ` e de iterações (capacidade × custo).
2. Testar padrões estruturados/harmônicos e oclusão de 40%.
3. Decidir se o M5 ganha um modo denso opt-in (`T2`) com orçamento declarado.
4. Só integrar ao `T0` se houver forma esparsa que caiba em 81 µs.
