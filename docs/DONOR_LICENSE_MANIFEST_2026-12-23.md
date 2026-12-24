# Manifesto de licença dos doadores — 2026-12-23

> Fecha W0 do plano das 4 fases. Não é gate. `UNKNOWN ≠ GO`.
> F4 embedding/rerank permanece NO-GO. Sidecar primeiro. Sem crate nova.
> Autoridade ≤ 120. Sem `authority 255`.

## Vermelho — bloqueado

| Id | Licença | Motivo |
|---|---|---|
| `jinaai/jina-colbert-v2` | CC-BY-NC-4.0 | NC |
| `jinaai/jina-embeddings-v5-text-small` | CC-BY-NC-4.0 | NC |
| `jinaai/jina-reranker-v3` | CC-BY-NC-4.0 | NC |
| `naver/splade-v3` | CC-BY-NC-SA-4.0 | NC-SA |
| `naver/splade-cocondenser-ensembledistil` | CC-BY-NC-SA-4.0 | NC-SA |
| `Babelscape/mrebel-large` | CC-BY-NC-SA-4.0 | NC-SA |
| `jackboyla/glirel-large-v0` | CC-BY-NC-SA-4.0 | pesos NC-SA |
| `firstpixel/F5-TTS-pt-br` | CC-BY-NC-4.0 | NC |
| `coqui/XTTS-v2` | CPML | non-commercial |
| `Salesforce/xLAM-2-1b-fc-r` | CC-BY-NC-4.0 | NC |
| `Qwen/Qwen2.5-Coder-3B-Instruct` | Qwen Research | NC |
| `ibm-granite/granite-speech-5.0-470m-turboctc-nc` | CC-BY-NC-SA-4.0 | NC-SA |
| YOLO26 / ultralytics | AGPL-3.0 | copyleft de rede |
| `OHF-Voice/piper1-gpl` | GPL-3.0 | motor; voz CC0 só em processo isolado |
| espeak-ng | GPL-3.0 | isolar processo |
| `mlb2251/egg-stitch` (E-Stitch) | GPL-3.0 | não MIT |
| TEN VAD | Apache + non-compete Agora | restrição extra |
| RF-DETR Atto/Femto/Pico/XL/2XL | PML-1.0 | nano/small/medium/large Apache |

Scripts: `tools/donor_license_guard.py` recusa os ids NC.  
`tools/f4_v3_colbert.py` default `lightonai/mLateOn` (Apache; F4 continua NO-GO).  
`tools/f4_v3_splade.py` sem default NC; `--model` obrigatório.

## Amarelo — isolado, não default

DINOv3 (termos Meta), Gemma / embeddinggemma-2 (Prohibited Use), Nemotron OpenMDW-1.1, LFM Open teto US$ 10M, Supertonic OpenRAIL-M, Pocket TTS gated CC-BY, spaCy pt / UD Bosque / ConceptNet CC-BY-SA (pacote separado + atribuição), parakeet-tdt-0.6b-v3 (CC-BY; treino em português europeu).

## Verde candidato sidecar (qualidade em quarentena)

gliner2.5-multi-v1, Duckling BSD, granite-4.2-3b, Qwen3.5, SmolLM3-3B, Ministral-3-3B, whisper.cpp + Silero, granite-speech 5.0 Apache, Kokoro-82M vozes pt-BR, SigLIP2, DINOv2, RF-DETR nano, PP-OCRv6, Wikidata CC0, OpenWordNet-PT, CaDiCaL, Z3, cvc5, llama.cpp, ONNX Runtime.

## LICENSE não reaberto → bloqueado até arquivo existir

| Repo | Resultado 2026-12-23 20:08 UTC-3 |
|---|---|
| `rafaelanchieta/RBAMR` | LICENSE raw 404; página GitHub sem arquivo LICENSE |
| `rafaelanchieta/RBAMR-News` | LICENSE raw 404 |
| `xu3kev/BARC` | LICENSE raw 404; página GitHub sem arquivo LICENSE |
| `allenai/comet-atomic-2020` | LICENSE raw 404 (README cita CC-BY; arquivo ausente) |
| `mlb2251/lilo` | repositório 404 |

Ausência de LICENSE = `BLOQUEAR` até o arquivo existir.

## GLiNER scaffold

`tools/escriba_gliner.py` ainda default `fastino/gliner2.5-base-v1` (inglês). Candidato W7: `fastino/gliner2.5-multi-v1`. Troca só depois de pré-registro e F1 pt-BR.

## NO-GO mantidos

F4 embedding/rerank. Stitch parcial MDL. E-Stitch GPL. JEPA no núcleo. p-bits.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
