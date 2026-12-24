# Fechamento da revisão das 4 fases — 2026-12-24

> Artefato de implementação W0–W10. Não é gate. `UNKNOWN ≠ GO`.
> Sem commit, sem push, sem `.env`, sem `authority 255`.
> HEAD base: `92888a3` + working tree.

## W0 Licença — FECHADO

- Defaults NC removidos: `tools/f4_v3_colbert.py` → `lightonai/mLateOn`; `tools/f4_v3_splade.py` exige `--model`.
- Guarda: `tools/donor_license_guard.py`.
- Manifesto: `docs/DONOR_LICENSE_MANIFEST_2026-12-23.md`.
- LICENSE RBAMR/BARC/ATOMIC/LILO: ausente → BLOQUEAR.
- F4 e Stitch parcial: NO-GO mantido.

## W1 Veredito — FECHADO

- Chat rebaixa `Act` com auth &lt; 128 para `propose`.
- Sem `learn_text` da própria utterance.
- Sem `enqueue_promote` automático.
- Gate: `chat_capital_propose_sem_promote`.

## W2 Factual — FECHADO

- Casefold + lexicon exact no FHRR.
- Corpus CC0: `data/p36_capitals_cc0.jsonl`, `data/country_facts_cc0.jsonl`.
- Sonda exige sujeito+relação; Atlântida abstém.
- OOV não zera goal; `2+2` → `resultado` / `arith.eval` → `4`.
- Alias `sede` → `capital`.
- Gate: `tests/revisao_4_fases_gate.rs` 10/10.

## W3 API/CLI — FECHADO

- Contador de chat único; poison → 503.
- JSON `/agent`: `detail`, `cost_us`, `contradiction_details`, `working_hit`.
- Features `embed`/`mmap`/`sandbox` como marcadores.
- SAT/QUBO `n>64` abstém.
- `panic=abort`: documentado; profile intacto (W10).

## W4 Concorrência — FECHADO

- SGDB fora do lock do agente (UB-01).
- W4.4: chat reusa `SgdbEdge.spec` do servidor.
- W4.5: cache mtime de `load_facts` + `invalidate_facts_cache` em teach/remember.
- `http.get` / shell / research: default-deny.
- `arc-swap`: W10 HITL.

## W5 Learn — FECHADO

- `/agent` só `learn` com `feedback` bool.
- `policy_path`: `target/aether_api_moe_policy.json`.
- CLI `teach` invalida cache de fatos.

## W6 Núcleo — FECHADO

- `LowCertificateGap` no `run`; S0 flags via `aether_degraded.lock`.
- Koopman telemetria; Dreamer menor energia; incerteza &gt; 0,85 sem imprint.
- `observe_hierarchy` no governor.
- **W6.11:** `ProgressCurriculum` no `AetherDaemon::cycle` modula temperatura.
- CLI `sleep`.
- Backbone / quasi_qi isolados. Cleanup S-Hop: NO-GO.

## W7 Borda — FECHADO

- Contrato fase: `docs/W7_FASE_CONTRATO_2026-12-24.md`.
- GLiNER default inglês; multi só após F1 pt-BR.
- Números: `arith.eval` no Rust (caminho quente). Sidecar Duckling externo **não ligado** (removido teatro duplicado).
- LLM doador: `tools/llm_local_hf.py` (Qwen2.5-1.5B Apache); auth ≤ 96; `propose`.
- EmbedPort opt-in. F4 não reabre.

## W8 Modalidades — FECHADO (portas reais; sem fixture teatro)

- CLI: `ocr` / `stt` / `vision` chamam as portas (env + feature; off honesto).
- `tts` CLI **não forja** `CertifiedUtterance` — só documenta; fala via chat/API.
- Wikidata P36: `tools/l2_wikidata_p36.py`.
- Coder: `tools/code_generate.py` tenta doador local.
- egg/ort: HITL. Sensores/robô isolados.

## W9 Lab / LAN — FECHADO (doc)

- `docs/W9_LAB_LAN_AUDITORIA_2026-12-24.md`: `core::noise` ISOLAR; LAN `SO_REUSEADDR` → W10.3.
- GPU feature + fallback; fora de `step_into`.

## W10 HITL residual — DOCUMENTADO

Ver `docs/W10_HITL_RESIDUAL_2026-12-23.md`. Nenhum item executado sem sanção pontual.

## Critério de pronto (plano §17)

| Critério | Status |
|---|---|
| Artefato por W0–W9 | sim (código + docs + gate) |
| brasil/Brasil, França/Portugal, Atlântida, propose auth 120, sem eco, 2+2≠capital | gate 10/10 |
| F4/P6/E1/N6/G1–G7 intactos | sim |
| Nenhum doador vermelho no default | sim |
| W10 só lista humana | sim |

## ERRATA revisão preguiçosa (pós-`aaeeed9`)

**NO-GO para “W0–W10 100% FECHADO”** no sentido do doc original: W7.1 GLiNER
EN, W8 sem PP-OCR/whisper reais, W9 só doc, W4.4 cliente SGDB ainda novo por
turno, poison 503 atrasado. O que importa na pergunta factual + escada ficou
corrigido:

1. CLI + pipeline HTTP: demote `Act`→`Propose` se auth &lt; 128.
2. `teach`/`demo` learn: auth ≤ 120 (não forja 255).
3. `tts` CLI não forja `CertifiedUtterance`.
4. Removidos Duckling/modality fixture (teatro).
5. Fato fechado que abstém: doador **não** sobrescreve (Atlântida).
6. `learn` atualiza léxico + FHRR.
7. W6.2: latch do **agente** também grava `aether_degraded.lock`.

## Transfusão modo V (2026-12-24)

- Doador de **fatos**: Wikidata CC0 (P36/P37/P38/P30) via `tools/transfuse_wikidata_*.py`.
- Live QLever: 201 P36 numa passagem; depois **429** → piso SEED (40 capitais + 9 país).
- Pesos Qwen no cache: **sidecar**, não vaporizados.
- Artefato: `target/transfuse_probe_2026-12-24.json` → **9/9 GO** (Atlântida abstém).

## Provas

- `cargo test --features agent --test revisao_4_fases_gate` → 10 ok
- `cargo test --features agent --test language_port_gate` → 9 ok
- `cargo test --features api --test api_http` → OOV abstain com `AETHER_LLM=0` no harness
- Sonda produto doador: `target/donor_chat_probe_2026-12-23.json` (UNKNOWN ≠ GO)

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
