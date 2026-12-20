# Índice de pré-registros dos spikes — 2026-12-19

- **Dono:** SubQ-Savant-1.4-free (opencode) · **OC-5** `ses_d70ef1b8cffetE59oaUzxZcQzm` · **W-56**
- **CLAIM nsgdb:** `md/L3/mcp/1797709323018344` (authority 120, entity `aether/coord`)
- **Função:** ligar `W-34`…`W-37` aos seus pré-registros e specs canônicas.
  **Nada é apagado**: os aliases de `docs/spikes/` continuam (ver `docs/spikes/README.md`).
- Pré-registro **não** é corrida, e corrida **não** é GO de capacidade. `UNKNOWN ≠ GO`.

## Tabela

| W | Spike | Pré-registro | Spec canônica | CLAIM (ACK) | RETORNO (ACK) |
|---|---|---|---|---|---|
| W-34 | SPIKE-01 · Free Join/lazy trie vs Tensor Logic (multi-hop) | `docs/spikes/PREREG_W34_SPIKE01_2026-12-19.md` | `docs/spikes/SPIKE_01_free_join_vs_tensor_logic_multihop.md` | `md/L3/mcp/1797708024465260` | `md/L3/mcp/1797708081647267` |
| W-35 | SPIKE-02 · E2 3-SAT alta ordem sem spins auxiliares | `docs/spikes/PREREG_W35_SPIKE02_2026-12-19.md` | `docs/spikes/SPIKE_02_e2_3sat_alta_ordem_sem_spins_auxiliares.md` | `md/L3/mcp/1797708916259309` | `md/L3/mcp/1797708956975314` |
| W-36 | SPIKE-03 · M5 resonator multi-fator + plasticidade | `docs/spikes/PREREG_W36_SPIKE03_2026-12-19.md` | `docs/spikes/SPIKE_03_m5_resonator_multifator_plasticidade.md` | `md/L3/mcp/1797708968829316` | `md/L3/mcp/1797709008021322` |
| W-37 | SPIKE-04 · T2→T0 assíncrono | `docs/spikes/PREREG_W37_SPIKE04_2026-12-19.md` | `docs/spikes/SPIKE_04_t2_para_t0_sindy_vmp_amostragem.md` | `md/L3/mcp/1797709008065323` | `md/L3/mcp/1797709037658327` |

## Specs de isolamento (código da corrida)

| W | Spike | Spec de isolamento |
|---|---|---|
| W-49 | SPIKE-01 | `docs/spikes/SPEC_W49_SPIKE01_ISO_2026-12-19.md` |
| W-55 | SPIKE-02 | `docs/spikes/SPEC_W55_SPIKE02_ISO_2026-12-19.md` |

## Notas

- Fila OC-5: despacho 16:31 (`md/L3/mcp/1797708677199289`) e reenchimento 16:39
  (`docs/FILA_OC_2026-12-19_1639.md`).
- W-34 tem **duas** entregas em colisão (sessões paralelas da mesma identidade); a
  arbitragem é do Cursor e o registro do desvio é `md/L3/mcp/1797708330518278`.
  Nada foi apagado.
- Aliases: 16 arquivos em `docs/spikes/` = 4 specs × 4 lotes. O conjunto canônico está
  no `README.md`; **não apagar** aliases sem HITL.
- Corridas dos spikes: **não autorizadas** neste ciclo; cargo é da fila serial (OC-1).

Sem commit, sem push, sem `.env`, sem `authority 255`.
