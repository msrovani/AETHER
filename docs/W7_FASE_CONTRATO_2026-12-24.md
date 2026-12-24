# W7.7 — Contrato texto→fase (2026-12-24)

Três caminhos, sem quarto silencioso:

| Caminho | Onde | Uso |
|---|---|---|
| FNV / ledger | `api::text_to_phases` | recall exato de fases no chat ledger |
| `symbol_phases` FHRR | `agent::experts` | fatos relacionais do transplante |
| EmbedPort opt-in | `agent::embed` + `AETHER_EMBED` | sidecar; auth ≤ 120; **não** reabre F4 |

Default do chat/recall: alias + FHRR. Embedding novo não promove gate F4.

## W7.1 GLiNER

Default `fastino/gliner2.5-base-v1` (inglês) permanece até probe F1 pt-BR.
Candidato: `fastino/gliner2.5-multi-v1`. Sidecar: `tools/escriba_gliner.py`.

## W7.2 Número / data

Conta `2+2` no produto: `arith.eval` (Rust). Sidecar Duckling externo **não
ligado** (evita teatro duplicado). Data ISO fica para doador Duckling real
quando houver serviço — sem fixture.

## W7.5 Formalizador LLM

Doador Apache local: `tools/llm_local_hf.py` + Qwen2.5-1.5B-Instruct.
Auth ≤ 96. Verdict `propose`. Sem Act.

Sem commit, sem push, sem `.env`, sem `authority 255`.
