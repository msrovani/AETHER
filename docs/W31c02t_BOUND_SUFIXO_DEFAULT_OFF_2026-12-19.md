# C-02t · Teto por sufixo de massa, default-off (2026-12-19)

> **Sessão:** OC-2 `ses_d71284bf4ffefJNd9lQFNZISMs` · **IDE:** SubQ · **Missão:** C-02t
> **Worktree:** `subq-p6-ood` · **Sem corrida de 5 seeds** · Claim: `md/L3/mcp:1797720478835729`
> **Regra:** `UNKNOWN ≠ GO`; N6 NOGO; nada promovido.

## 1. O que foi implementado (`src/quasi_qi/n6_ood.rs`)

| Item | Linha | Descrição |
|---|---|---|
| `BoundKind` | `:308` | `CountTimesMin` (default histórico) \| `SuffixMass` (C-02s, **default-off**) |
| `test_free_positions` | `:311` | delega para `CountTimesMin` — **default inalterado** |
| `test_free_positions_with` | `:321` | aceita a estratégia explícita |
| massa de sufixo | `:332-336` | `suffix[k] = Σ_{j≥k} 2^{−custo(p_j)}`, calculada em O(n) |
| teto | `:362-365` | `CountTimesMin` → `remaining·2^{−c_min}`; `SuffixMass` → `suffix[k+1]` |

Nada lê `task.test`/`test.0`/`test.1`. O certificado de produção (`run_e1`,
`search_n6_with_stop`) não foi alterado.

## 2. Testes (`cargo test --lib quasi_qi::n6_ood::tests::bound_sufixo`)

| Teste | Linha | Resultado |
|---|---|---|
| `bound_sufixo_default_off_e_dispara_antes` | `:1340` | **PASS** |
| `bound_sufixo_nao_le_o_teste` | `:1367` | **PASS** |

Cobertura do critério da missão:

- **(a)** nos 16 espaços variados, o default continua `first_bound == space_size`;
- **(b)** caso sintético com custos distintos (`[verdade] + 10 programas de 10 ops`):
  o default é inerte (`first_bound == space_size`) e o `SuffixMass` dispara na
  **1ª posição**;
- **(c)** permutar `test.0 ↔ test.1` (ou trocar o teste por grades arbitrárias)
  não muda o resultado do `SuffixMass`.

Comando completo: `cargo +nightly-x86_64-pc-windows-gnu test --lib quasi_qi::n6_ood::tests::bound_sufixo`
(target do **worktree**) → **2 passed; 0 failed**. `rustfmt --check` → exit 0.

## 3. Não declarado

- **Nenhum GO** da corrida de 5 seeds: o pré-registro C-02s continua congelado e a
  corrida não foi feita.
- `τ`, N5, pisos e N6 não foram promovidos.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
