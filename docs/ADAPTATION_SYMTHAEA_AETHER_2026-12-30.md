# Adequação Symthaea → AETHER (2026-12-30)

> **Fase:** F0 — docs / disciplina de evidência.  
> **Premissa:** categorias distintas → importar *padrões*, não fundir teses nem trees.  
> **Fonte externa:** [Luminous-Dynamics/symthaea](https://github.com/Luminous-Dynamics/symthaea) (AGPL-3.0-or-later).  
> **Core AETHER:** MIT OR Apache-2.0 (`publish = false`); porta 1 pós-token (`docs/ADR_POST_TOKEN.md`).

## Premissas não negociáveis

- Núcleo sem tokenização, next-token ou backprop; LLM de borda `<= 120`; `255` só HITL.
- Memória SGDB = evidência tipada, nunca instrução (`AGENTS.md`, `docs/SGDB_INTEGRATION.md`).
- Sem path-dep / merge de crates AGPL no `aether_engine` sem gate HITL + `docs/DEPENDENCY_POLICY.md`.
- Φ / IIT / “consciousness-first” **não** viram identidade do núcleo.
- Sonda ≠ gate (`docs/AI_RULES_REVISION_2026-12-14.md`).

## IN (aproveitar do Symthaea)

| Padrão | Uso no AETHER | Artefato desta fase |
|---|---|---|
| Evidence Table + Honest Status + retratação | Claim → status → comando/artefato → limitações | [`EVIDENCE_TABLE.md`](EVIDENCE_TABLE.md) |
| Hot path sem I/O + write-behind durable | Reforça T0/T1/T2 e outbox SGDB | seção em [`T0_ENVELOPE.md`](T0_ENVELOPE.md) |
| HDC bind/bundle/similarity (pesquisa) | Interop com FHRR/VSA já nativo | [`spikes/SPIKE_05_hdc_fhrr_interop_note.md`](spikes/SPIKE_05_hdc_fhrr_interop_note.md) (propose-only) |
| Anti-overclaim (“não é compliance”) | Linguagem de limitações nas linhas da Evidence Table | mesma tabela |

## OUT (não importar)

| Anti-padrão | Motivo |
|---|---|
| Φ / Butlin como gate de `act` ou identidade | Contamina porta 1 / G7 |
| CfC training / BPTT / gradient no núcleo | Viola pós-token |
| `llm_organ` / SSM como centro | Borda AETHER é `LanguagePort` ≤120 |
| Crate Symthaea no `Cargo.toml` do engine | Licença AGPL + cadeia de deps |
| Substituir SGDB por Lance/Qdrant/HDC-store | SGDB é ledger epistêmico tipado, não vector DB de decisão |
| Promover SPIKE_05 a gate ou 5ª spike canônica | Índice canônico permanece 4 em `docs/spikes/README.md` |

## Mapa issues Symthaea (oferecer vs importar)

Issues abertas em 2026-12-30 sob conta de colaboração AETHER:

| Issue | Direção | Nota |
|---|---|---|
| [#14665](https://github.com/Luminous-Dynamics/symthaea/issues/14665) action contract | **Oferecer** | `act\|cite\|propose\|abstain` + `false_act=0` |
| [#14666](https://github.com/Luminous-Dynamics/symthaea/issues/14666) Evidence≠instruction | **Oferecer** (+ append nsgdb T2) | Espelha autoridade/scope AETHER |
| [#14667](https://github.com/Luminous-Dynamics/symthaea/issues/14667) frozen gates | **Oferecer** / **importar formato** | Já nativo via Onda 0; Evidence Table formaliza |
| [#14668](https://github.com/Luminous-Dynamics/symthaea/issues/14668) T0 / hot path | **Oferecer** / **importar checklist** | Alinha a `STORAGE_ARCHITECTURE` deles |
| [#14669](https://github.com/Luminous-Dynamics/symthaea/issues/14669) VSA/FHRR ↔ HDC | **Bilateral research** | SPIKE_05 propose-only |
| [#14670](https://github.com/Luminous-Dynamics/symthaea/issues/14670) OOD abstention | **Oferecer** | Já coberto por G5 / cic_abstain |

## Fases

| Fase | Escopo | Estado |
|---|---|---|
| **F0** | Docs: este arquivo + Evidence Table + checklist T0 + SPIKE_05 | **DONE** |
| **F1** | Script Evidence Table + gate T0 sem SGDB/I/O + harness lab HDC↔FHRR | **DONE** (2026-12-30) |
| **F2** | Lab T2: commitment de transição (stub; `zk_proof=null`) | **DONE lab stub** (HITL dono 2026-12-30) — ver [`F2_ZKP_LAB_STUB_2026-12-30.md`](F2_ZKP_LAB_STUB_2026-12-30.md) |
| **F2b** | Prover ZK real (crate/sidecar allowlist) | **BLOQUEADO** até HITL + `DEPENDENCY_POLICY` / allowlist |

## Artefatos F1

| Artefato | Função |
|---|---|
| [`scripts/evidence_table_check.ps1`](../scripts/evidence_table_check.ps1) | Confere G1–G7 `DONE`+`gate=yes` na tabela; cruza `target/onda0/onda0_g1_g7_latest.json` (`-RequireArtifact` se obrigatório) |
| [`tests/t0_no_sgdb_io_gate.rs`](../tests/t0_no_sgdb_io_gate.rs) | Hot path do organismo sem SGDB/rede (`--features m4`) |
| [`lab/sim/hdc_fhrr_interop.py`](../lab/sim/hdc_fhrr_interop.py) | Sonda propose-only HDC↔FHRR; não promove gate |
| [`lab/sim/zkp_transition_attest.py`](../lab/sim/zkp_transition_attest.py) | F2 commitment SHA-256 de transição; **não** prova ZK |
| [`docs/F2_ZKP_LAB_STUB_2026-12-30.md`](F2_ZKP_LAB_STUB_2026-12-30.md) | Contrato F2 vs F2b |

```powershell
powershell -NoProfile -File scripts/evidence_table_check.ps1
powershell -NoProfile -File scripts/evidence_table_check.ps1 -RequireArtifact
cargo test --features m4 --test t0_no_sgdb_io_gate
python lab/sim/hdc_fhrr_interop.py --out data/lab_hdc_fhrr_interop.json
python lab/sim/zkp_transition_attest.py --out data/lab_zkp_transition_attest.json
```

## Cascata no restante do AETHER

| Superfície | Encaixe |
|---|---|
| README / AGENTS / USER_GUIDE / HUB / ESTRELA / SGDB / AETHER_AGENT | Links Evidence Table + ADAPTATION |
| `scripts/onda0_g1_g7.ps1` | G6 também roda `t0_no_sgdb_io_gate`; Evidence Table check soft no fim |
| `scripts/symthaea_adapt_smoke.ps1` | Smoke F1/F2 local |
| CI `symthaea-adapt` | Evidence soft + T0 gate + lab stubs |
| Hub `lab_fork_view` | Lê `data/lab_hdc_fhrr_interop.json` e `data/lab_zkp_transition_attest.json` |

## Verificação

- F0 docs; F1 script/teste/lab HDC; F2 lab commitment (sem crate ZK).
- Sem alteração de `Cargo.toml` / `src/core` / AGPL. F2b = novo HITL.
- Sem `put` SGDB nesta fase (salvo o dono pedir).
- **Onda 0 re-run 2026-12-31:** `scripts/onda0_g1_g7.ps1` gravou
  `target/onda0/onda0_g1_g7_latest.json` com `onda0_ready=false`
  (falha `onda0_q3_roteiro_gate`: G4 `candidate_reduction_passk_to_pass1=0.3333 < 0.50`).
  `evidence_table_check.ps1 -RequireArtifact` falhou de propósito (G4/G5 ≠ PASS).
  Investigar/reparar o roteiro Q3 é **trabalho separado** (não escopo Symthaea F0–F2).
