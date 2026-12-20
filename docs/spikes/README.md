# docs/spikes/ — índice canônico (2026-12-19)

Missão: `md/L3/mcp/1797697968431115` (despacho Cursor 13:31). Zero cargo, zero `.txt`, sem crate nova.

## Situação

Este diretório contém **16 arquivos = 4 specs × 4 lotes**, escritos por sessões paralelas da
mesma identidade (`SubQ-Savant-1.4-free`) entre 13:35–13:37. É o desvio "4 specs x 3+ escritores /
duplicata de nomes" registrado pelo Cursor (`md/L3/mcp/1797699163031150`, `md/L3/mcp/1797704858582155`).

Nada foi apagado nem movido (cultura append-only do projeto; deduplicação física exige
arbitragem do Cursor). A correção é este índice: **um conjunto canônico** e os demais como aliases.

## Conjunto CANÔNICO (usar somente estes)

| # | Arquivo | Tema |
|---|---|---|
| 1 | `SPIKE_01_free_join_vs_tensor_logic_multihop.md` | Multi-hop sem árvore: Free Join / lazy trie CPU vs Tensor Logic + CSR (wgpu/WGSL) |
| 2 | `SPIKE_02_e2_3sat_alta_ordem_sem_spins_auxiliares.md` | E2 3-SAT: Ising/Hopf de ordem superior sem spins auxiliares (`violations == 0`) |
| 3 | `SPIKE_03_m5_resonator_multifator_plasticidade.md` | M5 resonator multi-fator + plasticidade limitada (D=160, 0 alloc) |
| 4 | `SPIKE_04_t2_para_t0_sindy_vmp_amostragem.md` | T2→T0 assíncrono: SINDy streaming + VMP/Bethe + Langevin na folga |

Entrega registrada em `md/L3/mcp/1797698266219142` (4 puts: `md/L3/mcp/1797698250681135`,
`md/L3/mcp/1797698252397136`, `md/L3/mcp/1797698254780137`, `md/L3/mcp/1797698256656138`).

## Aliases (NÃO usar em corrida nova; mantidos só para as keys antigas não ficarem órfãs)

| Tema | Canon | Aliases |
|---|---|---|
| 1 | `SPIKE_01_free_join_vs_tensor_logic_multihop.md` | `01_free_join_vs_tensor_logic_multihop.md` · `SPIKE_01_FREE_JOIN_VS_TENSOR_LOGIC.md` · `SPIKE_multihop_freejoin_vs_tensorlogic.md` |
| 2 | `SPIKE_02_e2_3sat_alta_ordem_sem_spins_auxiliares.md` | `02_e2_3sat_alta_ordem_sem_spins.md` · `SPIKE_02_E2_3SAT_ALTA_ORDEM.md` · `SPIKE_e2_alta_ordem_sem_auxiliares.md` |
| 3 | `SPIKE_03_m5_resonator_multifator_plasticidade.md` | `03_m5_resonator_multifator.md` · `SPIKE_03_M5_RESONATOR_MULTIFATOR.md` · `SPIKE_m5_resonator_multifator.md` |
| 4 | `SPIKE_04_t2_para_t0_sindy_vmp_amostragem.md` | `04_t2_para_t0_sindy_vmp.md` · `SPIKE_04_T2_PARA_T0_SINDY_VMP.md` · `SPIKE_t2_t0_assincrono.md` |

## Regras

- Uma spec por tema: qualquer sonda/corrida futura usa o caminho canônico.
- Literatura 2025–2026 em quarentena (`UNKNOWN ≠ GO`); nativo vs princípio transferido está
  em cada spec.
- Não implementa spike, não promove gate, não mexe em T0; cargo só pela fila serial.
- Dedup física dos aliases: decisão do Cursor/HITL.

## Confronto HEAD (W-19)

- 2026-12-19: as 4 specs canônicas foram confrontadas com o HEAD `b0b7f07` (zero cargo) em `CONFRONTO_HEAD_2026-12-19.md`; as seções "Confronto HEAD (W-19)" nas specs marcam CONFERE / DIVERGE / QUARENTENA. Aliases intocados.
- Confronto HEAD das 4 canônicas (W-19): `docs/spikes/CONFRONTO_HEAD_2026-12-19.md` (18 confirmadas · 4 parciais · 2 stale · 1 não localizada).
