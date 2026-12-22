# Registro final da auditoria adversarial (A01–A23) — 2026-12-20

Consolida o registro de achados da auditoria adversarial com o estado final de
cada item, a evidência e o commit. Complementa
`docs/AUDIT_RECONCILIACAO_2026-12-20.md` (reconciliação de uma sessão) e
`docs/AUDIT_DEPENDENCIAS_2026-12-20.md` (supply chain).

## 1. Registro

| ID | Sev. | Achado | Estado final | Evidência |
|---|---|---|---|---|
| A01 | ALTO | Asserção placebo (`\|\| true`) no gate do daemon | **FECHADO** (`9f5c10d`, endurecido em `aa3a40a`) | gate 2/2; porta duplicada agora exige os dois daemons vivos |
| A02 | ALTO | Métrica tautológica `int(ans == ans)` na ablação | **FECHADO** (`9f5c10d` + `aa3a40a`) | braço AETHER deriva da memória: `act_prec` 1,000 → 0,385 no mock |
| A03 | ALTO | Gate dependia de artefato de `target/` de outro binário | **FECHADO** (`aa3a40a`) | U01 movido para `cognitive_audit::assert_cognitive_parity`; audit 12/12 |
| A04 | MÉDIO | Gates de latência em debug (ADR-011) | **FECHADO** | asserts condicionados a release; release verde |
| A05 | MÉDIO | Capacidade do PLH (64 × 452 entidades) | **FECHADO por HITL** (`76d429c`) com margem ampliada (`7a7a7b0`) | `N_ENT=464` sob teto 1.250.000 B: working set 920 KB (era 1215; `clean_q` derivado), folga 307.024 B, recall 0,9950 |
| A06 | MÉDIO | Classe in-distribution no manifesto OOD | **FECHADO** (`9f5c10d`) | `amplitude_x2` (AUC 0,486) removida; suporte 0,000 → 0,833 |
| A07 | BAIXO | `semantic_match` com nome de semântica | **FECHADO por contrato** (`aa3a40a`) | doc declara igualdade normalizada; testes fixam o contrato |
| A08 | ALTO | Verificação circular no G-ISO | **FECHADO** | `observe()` abstém sem CNF; episódio verificado em `F ∧ ¬lei` |
| A09 | DÍVIDA | Tipos homônimos com semânticas distintas | **NÃO-APLICÁVEL** | NO-GO de unificação documentado; contrato tipado é o valor |
| A10 | MÉDIO | 578 sítios de família `panic` sem classificação | **FECHADO** (`1159f68`, `aa3a40a`) | `hv.rs` sem unwrap; 8 sites do agente viram erro tipado; ratchet com baseline 78 |
| A11 | MÉDIO | Canais/threads sem timeout | **FECHADO por inventário** | HTTP com connect/read/write timeout, stdio com deadline, seeds 2 s, laço por polling com flag |
| A12 | DÍVIDA | Código morto não provado | **PROCEDIMENTO** | ratchet de panic-sites (`scripts/panic_sites.ps1`); nada deletado sem prova |
| A13 | MÉDIO | Energia recalculada 3× por máscara | **FECHADO** (`1159f68` CPU, `bb5128a` GPU) | GPU 1280,7 → 387,7 ms (3,3×), speedup 3,8× → 12,6× na RTX 3050; resultado bit-idêntico |
| A14 | MÉDIO | Property tests ausentes | **FECHADO (Q1–Q9 parcial documentado)** (`1458b9f`, `aa3a40a`, `1159f68`) | fuzz DIMACS, fuzz do header HvBank, DPLL×enumeração n≤12, energia local bit-a-bit |
| A15 | MÉDIO | CVE do lockfile não executado | **FECHADO (3/3)** (`8ee0ec8`, `4de51b8`, `b31fd0a`) | OSV: `lru`, `curve25519-dalek` e `quick-xml 0.30` fechados; resta `quick-xml 0.41.0` (acima do fix) |
| A16 | ALTO | Suíte debug > 1 h | **FECHADO** (`f1d8a48`) | `cargo test --release --no-fail-fast` termina < 1 h com 0 alvos vermelhos |
| A17 | MÉDIO | Bench do organismo (188 µs) × envelope T0 (81,3 µs) | **FECHADO sem violação** | `t0_envelope_gate`: footprint 227.380 B, 0 allocs; escopos diferentes |
| A18 | PROCESSO | Sessões concorrentes no mesmo tree | **GESTÃO CONTÍNUA** | coordenação por commits/reconciliação; nenhum trabalho alheio commitado por engano |
| A19 | HITL | F4 v3 / flip A5 | **ABERTO EM TESTES** (HITL 2026-12-21) | v3 congelada e medida: nenhuma família cruzou 0,974 (ver `docs/F4_EM_TESTES_2026-12-21.md`); F4 segue congelada e o 255 não foi revogado |
| A20 | MÉDIO | Ranking temporal na memória | **FECHADO no lado AETHER** (`f1d8a48`) | supersede dirigido por `key_in_scope`; teste novo prova o valor novo vencendo; servidor segue no outro repositório |
| A21 | MÉDIO | Suporte do `SemanticEdge` = 0 | **FECHADO** (`9f5c10d`) | mesma correção da A06 |
| A22 | ALTO | 9 testes pré-existentes falhando | **FECHADO** | todos verdes em release |
| A23 | BAIXO | `m8_cli` sensível a carga | **FECHADO** (`1458b9f`) | orçamento de terminação com tolerância; `m8_cli` 4/4 |

## 2. Decisões HITL tomadas

- Estimador afim do Tema 4 (autoridade 200 do dono).
- `N_ENT=464` com orçamento do PLH elevado a 1.250.000 B (`76d429c`).
- Atualização de `ratatui 0.30.2` e `ed25519-dalek 3.0.0` (`4de51b8`).
- Autorização dos GO medidos: A20, A13(c) e commit de formatação.
- Migração `eframe/egui 0.38` com backend glow (`b31fd0a`).
- Commit dedicado de formatação (`79772cd`).
- Margem de empate do state-first: opção (a) escolhida, mas a sonda mediu `delta_u32=1104`, então **não** elevar a margem (mascararia conteúdo) — `1fa6cbe` no nsgdb.

## 3. Pendente

- **A19 / 1.0.0 / classes GPU amd**: HITL, dataset v3 (spec em
  `docs/F4_V3_DATASET_SPEC.md`), hardware.
- **A05 margem**: 464 cabe com 307.024 B de folga; crescer o corpus exige nova
  decisão.
- **F4**: congelada; onda 1 em testes sem quebra da barreira (ver
  `docs/F4_EM_TESTES_2026-12-21.md`).
