# AETHER — borda externa HTTP/JSON (T2)

> **O que é:** o adaptador que deixa um app de IA (llama.cpp, Ollama, SDK da
> OpenAI, agente próprio) consumir o AETHER pela rede.
> **O que não é:** um gerador de texto. O motor não tokeniza, não prevê o
> próximo token e não faz backprop. Ele **recupera fase**, **resolve lógica** e
> devolve **certificado** — ou se **abstém**.

```text
app (llama/agent) ──HTTP/JSON──► aether-api ──► ScopeLedger (F1, T1/T2)
                                      └────────► roof_dual + solver + Certificate
```

## 1. Subir

```powershell
cargo run --release --features api --bin aether-api -- 127.0.0.1:8787 `
  --ledger target/aether_ledger.jsonl `
  --token s3cr3t --organism 1 --threads 4
```

| flag | efeito |
|---|---|
| `--addr IP:PORTA` (ou posicional) | endereço de escuta (padrão `127.0.0.1:8787`) |
| `--ledger arquivo.jsonl` | persiste o ledger em disco (append-only) e recarrega no boot |
| `--ledger-max-bytes N` | compacta o arquivo quando passa de `N` bytes (`0` = sem teto) |
| `--token T` | exige `Authorization: Bearer T` (ou `X-Aether-Token`) nas rotas com estado |
| `--organism N` | amarra o token ao organismo `N`; escopo diferente recebe `403` |
| `--threads N` | workers de conexão (padrão 4) |

Sem dependência nova: HTTP/1.1 mínimo sobre `std::net`, `Connection: close`.

Rotas de liveness (`/health`, `/props`, `/v1/models`) são **públicas**; as demais
exigem token quando `--token` é usado.

### Contrato freeze v0.1 (não-chatbot)

Plano: [`V01_DELIVERY_PLAN.md`](V01_DELIVERY_PLAN.md). Frase em
`GET /props` → `aether.frontier`: *LLM gera; AETHER cita, certifica ou abstem.*

| Campo estável | Valores / regra |
|---|---|
| `action` / `verdict` | `act` · `cite` · `propose` · `abstain` |
| `answer` | só quando a ação autoriza; **nunca** inventar em `abstain` |
| `authority` | 96→128→200→255; ≥200 exige certificado ou HITL |
| `reason` (abstain) | `empty_scope`, `low_similarity`, `contradiction`, `ood`, … |

Smoke F7: `.\scripts\v01_freeze_smoke.ps1` → `target/v01_smoke.json`
(conhecido→hit; OOD→abstain; `frontier` presente).

## 2. Rotas

| Método | Rota | Para quê |
|---|---|---|
| `GET` | `/health` | prontidão + invariantes (`tokens=0`, `backprop=0`, `t0_ledger_calls=0`) |
| `GET` | `/props` | metadados + **`aether.frontier`** / `actions` (freeze v0.1) |
| `GET` | `/v1/models` | catálogo OpenAI |
| `POST` | `/v1/aether/remember` | grava um fato de fase no ledger (T2) |
| `POST` | `/v1/aether/cue` | recall por fase, **dentro de um escopo** |
| `POST` | `/v1/aether/forget` | apaga um fato (exige `authority ≥ 128`) e grava túmulo |
| `POST` | `/v1/aether/solve` | QUBO/Ising → estado + certificado (`energy`, `gap`, `violations`) |
| `POST` | `/v1/aether/agent` | Goal estruturado → `action` + `answer` + autoridade/certificado |
| `POST` | `/v1/aether/decision` | `DecisionRequest` → `DecisionResponse` do híbrido (port é evidência, não veredito) |
| `POST` | `/v1/chat/completions` | dialeto OpenAI; devolve evidência certificada ou abstenção |
| `POST` | `/completion` | dialeto llama.cpp; mesmo motor |

### 2.1 O que cada resposta **garante** (v0.1)

| Rota | Garantia | Não garante |
|---|---|---|
| `/props` | `frontier` = “LLM gera; AETHER cita, certifica ou abstem”; `actions` = `act\|cite\|propose\|abstain` | prosa livre |
| `/v1/aether/cue` | hit com `key`+`authority`+escopo **ou** `abstain` + `reason` tipada; escopo alheio → `empty_scope` | paráfrase semântica (hash/fase) |
| `/v1/aether/solve` | `energy`/`gap`/`violations` + decisão tipada | otimalidade global sem bound |
| `/v1/aether/agent` | `action` ∈ {act,cite,propose,abstain}; OOD → abstain; false-act = 0 nos gates | NL open-domain |
| `/v1/aether/decision` | schema `decision/1` do crate; default `StubPort` → `engine_unavailable`, `degraded=true`; `state` ≤320 tokens | veredito do port (é evidência); chamada externa por default |
| `/v1/chat/completions` | evidência em `x_aether` **ou** abstain (`content_filter`) | chatbot / geração fluente |
| `/v1/aether/forget` | authority gate + túmulo; 255 sem store → erro | purge cego |

Contrato completo e gates: [`V01_DELIVERY_PLAN.md`](V01_DELIVERY_PLAN.md). Smoke: `scripts/v01_smoke.ps1`.

## 3. Exemplos

### saúde

```bash
curl -s http://127.0.0.1:8787/health
```
```json
{"status":"ok","engine":"aether","version":"0.0.104",
 "invariants":{"tokens":0,"backprop":0,"t0_ledger_calls":0},
 "requests":0,"ledger_entries":0}
```

### gravar e recuperar (com escopo)

```bash
curl -s -X POST http://127.0.0.1:8787/v1/aether/remember -d '{
  "key":"42",
  "phases":[0.1,0.2,0.3,0.4],
  "scope":{"organism":1,"run":1,"app":1},
  "certificate":{"energy":-1.5,"gap":0.25,"violations":0},
  "authority":255
}'

curl -s -X POST http://127.0.0.1:8787/v1/aether/cue -d '{
  "scope":{"organism":1,"run":1,"app":1},
  "query":[0.1,0.2,0.3,0.4]
}'
```
```json
{"abstain":false,"hits":1,"key":"42","authority":255,"score":1.0,
 "phases":[...],"isolation":{"cross_scope_hits":0,"cross_scope_skipped":0}}
```

`score` é a correlação complexa (`0..1`) com o melhor fato do escopo. Abaixo de
`0,5` a resposta **abstém** com `reason: "low_similarity"` — parecido com o
`argmax` sem limiar, que transformaria toda pergunta em resposta errada.

Consulta em **outro** organismo devolve `{"abstain":true,"reason":"empty_scope"}`
— nunca o fato de outro escopo (R8).

### resolver lógica

```bash
curl -s -X POST http://127.0.0.1:8787/v1/aether/solve -d '{
  "n":2,"j":[[0,1],[1,0]],"h":[0,0],"steps":80,"restarts":4,"seed":7
}'
```
```json
{"energy":-1,"gap":2,"violations":0,"consensus":1,"coherent":true,
 "decision":"propose","states":[-1,-1],"provenance":"inferred",
 "persistency":{"fixed":2,"residual":0,"rounds":2}}
```

### como “modelo” para um app de IA

```bash
curl -s -X POST http://127.0.0.1:8787/v1/chat/completions -d '{
  "model":"aether-phase-160",
  "messages":[{"role":"user","content":"qual o fato?"}],
  "aether":{"scope":{"organism":0,"run":0,"app":0}}
}'
```

A resposta é OpenAI-válida (`choices[0].message.content`) e carrega
`x_aether` com `verdict`, `key`, `certificate`, `phases` e `edge`.
Sem fato no escopo, `finish_reason` é `content_filter` e o conteúdo é
`{"abstain":true,"reason":"empty_scope"}`.

### streaming (SSE)

```bash
curl -N -X POST http://127.0.0.1:8787/v1/chat/completions \
  -H "Authorization: Bearer s3cr3t" \
  -d '{"model":"aether-phase-160","stream":true,
       "messages":[{"role":"user","content":"qual o fato?"}]}'
```

```text
data: {"id":"chatcmpl-aether-2","object":"chat.completion.chunk",...,"delta":{"role":"assistant"},...}
data: {"...","delta":{"content":"{\"abstain\":false,\"verdict\":\"act\",...}"},...}
data: {"...","delta":{},"finish_reason":"stop"}
data: [DONE]
```

São 4 eventos: papel, conteúdo, `finish_reason` e `[DONE]`. A abstenção vira
`finish_reason: "content_filter"`.

### apontar um cliente OpenAI / llama.cpp

```bash
# SDK Python da OpenAI
export OPENAI_BASE_URL=http://127.0.0.1:8787/v1
export OPENAI_API_KEY=local
```

```python
from openai import OpenAI
c = OpenAI(base_url="http://127.0.0.1:8787/v1", api_key="local")
r = c.chat.completions.create(
    model="aether-phase-160",
    messages=[{"role": "user", "content": "qual o fato?"}],
)
print(r.choices[0].message.content)     # evidência certificada ou abstenção
print(r.model_extra["x_aether"])        # verdict, key, certificate
```

Para o llama.cpp, aponte o cliente para `/completion`; o payload é
`{"prompt": "...", "content": "...", "stop": true}`.

## 4. Semântica (o que honestamente se promete)

* **Abstenção é resposta.** Não há geração livre: sem evidência no escopo, a
  resposta é `abstain` — não um texto inventado.
* **`verdict` vem da matriz 2D** (`authority × gap`): `act` · `cite` · `propose`
  · `abstain`. Sem autoridade (0), o teto é `propose`.
* **A borda texto→fase é um hash determinístico e lossy** (`X-Aether-Edge:
  text-phase-hash-lossy`). Não é embedding semântico: dois textos parecidos
  **não** caem perto. Quem precisa de semântica usa `/v1/aether/remember` com as
  fases de um transdutor real.
* **Escopo é obrigatório em `cue`.** `cross_scope_hits` tem de permanecer 0;
  `cross_scope_skipped` prova que o filtro rodou.
* **Certificado é de factibilidade, não de verdade** (`energy`, `gap`,
  `violations`). `gap = 0` invalida o selo.

## 5. Limites

| Limite | Valor |
|---|---|
| corpo da requisição | 1 MiB (`413` acima) |
| dimensão de fase | 160 **fasores** = 320 `f32` (1280 B) |
| score mínimo para responder | `0,5` (abaixo disso: `abstain` / `low_similarity`) |
| `n` em `solve` | 1..=256 |
| passos / reinícios | 1..=4096 / 1..=32 |
| conexões | `--threads` workers (padrão 4), `Connection: close` |
| ledger em disco | uma linha JSON por fato, append-only |
| dependências novas | **zero** |

## 5.1 Persistência (T2)

`--ledger arquivo.jsonl` grava cada `remember` como **uma linha JSON** e recarrega
o arquivo no boot. Linhas inválidas são ignoradas e contadas em
`/health` → `bad_lines`. O formato é legível e append-only:

```json
{"key":"777","layer":4,"certificate":{"energy":-2.5,"gap":0.4,"violations":0},
 "authority":255,"scope":{"organism":7,"run":1,"app":1},
 "tick":0,"wall_ms":1763...,"phases":[0.123,...]}
```

O arquivo é a **memória de longo prazo do escopo**, não o motor: apagar o
arquivo não altera a física, só o que o app consegue citar.

### 5.1.1 Esquecer (e por que o fato não ressuscita)

```bash
curl -s -X POST http://127.0.0.1:8787/v1/aether/forget -d '{
  "key":"42",
  "scope":{"organism":1,"run":1,"app":1},
  "authority":255,
  "reason":"fato incorreto"
}'
# {"forgot":true,"tombstoned":true,"key":"42","remaining":41,...}
```

* Exige `authority ≥ 128`: apagar memória é ato com **mandato** (`403` sem ele).
* O disco recebe uma **linha túmulo** (`op=forget`) além de remover da memória;
  no reinício os túmulos são reaplicados em ordem, então o fato **não volta**.
* `authority = 255` **exige store** (`ledger_path`): sem disco para o túmulo a
  API devolve `500 ledger_io` e **não** purga (ledger e memory — MSG 0413).
* Rota `memory/forget` com 255 ainda exige o segredo HITL do servidor.
* É **idempotente**: esquecer o que não existe devolve `forgot:false`, sem erro.
* Escopo errado não alcança o fato de outro organismo (`forgot:false`).

### 5.1.2 Compactação

Com `--ledger-max-bytes N`, quando o arquivo passa de `N` ele é reescrito
**só com os vivos** (tmp + rename atômico): túmulos e fatos apagados somem do
disco. O teto é do arquivo, não do conjunto vivo — se os vivos sozinhos passarem
de `N`, o arquivo fica do tamanho dos vivos (e isso é correto).

> Um registro de 160 fasores ocupa ~6 KB. Use um teto de pelo menos ~24 KB;
> abaixo disso a compactação roda a cada escrita (o binário avisa no boot).

### 5.1.3 Índice por escopo

`cue` e `scoped` usam um índice `ScopeId → posições`, então consultar um escopo
**não varre** os fatos dos outros. Medido: 2.000 fatos em 20 escopos, `cue`
p50 abaixo de 5 ms (com varredura global, o custo cresceria com o ledger
inteiro). Esquecer reconstrói o índice (`O(n)`), o que é aceitável porque
esquecer é raro.

## 5.2 Auth e escopo (R8)

Com `--token`, toda rota com estado exige o token; sem ele, `401`. Com
`--organism N`, qualquer escopo cujo `organism != N` recebe `403
forbidden_scope` — o token de um organismo **não** cita fatos de outro.

```bash
curl -s -o /dev/null -w "%{http_code}\n" -X POST http://127.0.0.1:8787/v1/aether/remember -d '{}'
# 401
curl -s -X POST http://127.0.0.1:8787/v1/aether/remember \
  -H "Authorization: Bearer s3cr3t" -d '{"scope":{"organism":2,...}}'
# 403
```

## 5.3 Concorrência

`--threads N` sobe N workers sobre uma fila de conexões. O estado (ledger) é
protegido por `Mutex`: o **I/O** roda em paralelo; a consulta ao ledger é
serializada. Para 60 Hz de telemetria isso sobra; para carga de LLM, suba o
`--threads` e lembre que a serialização é do estado, não da rede.

## 5.4 Backpressure e caps (R2/R9/T5)

* **Fila limitada** (`queue_limit`, default 128) + **teto de conexões**
  (`max_conns`, default 256): acima disso o accept responde **503**
  `overload` e fecha (com drain — sem RST do Windows).
* **Deadline total de request**: 30 s (todas as leituras); read/write timeout
  de 10 s por segmento. Header: linha ≤ 8 KiB, ≤ 64 headers → conexão fechada.
* Corpo ≤ 1 MiB (`413` acima, com drain de 4×).
* **Shards**: estado (ledger/contadores), SGDB (`SgdbEdge`, rede **fora** do
  lock do estado) e agente (solve serializa só consigo). `/health`/`/props`
  usam `try_lock` — probes nunca esperam I/O. Chamadas SGDB
  (`remember`/`cue`) serializam **entre si** (mutex do shard; timeout do
  transporte 1500 ms é o teto de cada uma) — o resto da borda não espera.
* **Chat/completion citam o ledger local** quando o trio abstém (T1): fases
  idênticas ao texto lembrado → `verdict:"cite"` + `key`; variação → abstém.
* **CORS**: sem wildcard (`*` removido) — same-origin por padrão.

## 5.5 Resiliência a panic (perfil `release-unwind`)


`catch_unwind` só captura panics que fazem *unwind*; com `panic = "abort"` o
runtime mata o processo. Por isso a borda tem um perfil dedicado:

```powershell
cargo build --profile release-unwind --features api --bin aether-api
```

* **`--profile release-unwind`**: um panic num request devolve `500` e a borda
  continua atendendo (gate `tests/api_panic_guard_gate.rs`).
* **`--release` (abort)**: um panic encerra o processo — política dos demais
  binários; scripts de empacotamento (`package-daemon.ps1`,
  `produto-c-smoke.ps1`, `two-instances.ps1`) já usam `release-unwind`.

## 6. Notas de interoperabilidade

* **BOM UTF-8** no início do corpo é aceito e removido (clientes Windows
  escrevem BOM com `Set-Content`).
* **Locale**: gere números JSON com cultura invariante (`1.5`, não `1,5`) —
  vírgula decimal quebra o parser, como quebraria em qualquer API.
* `key` viaja como **string decimal** (u128 não cabe em `f64`); aceita número
  na entrada por conveniência.

## 7. Invariantes preservados

* Nenhum `String` entra no sinal do núcleo: `String` só existe nesta borda (T2).
* `t0_ledger_calls` continua `0` — a borda **lê** o ledger, não é chamada pelo
  hot path.
* `0` alocação no caminho quente: o servidor está fora do ciclo de 60 Hz.

## 8. Testes

```powershell
cargo test --release --features api --test api_http
```

Cobre **9** gates: saúde/catálogo, `remember`/`cue` com isolamento entre
organismos, abstenção sem ledger, `solve` com ótimo conhecido (ferromagneto
`n=2`), dialeto OpenAI, dialeto llama.cpp, `404`, **SSE**, **auth/escopo**
(`401`/`403`), **persistência em disco com reinício** e **8 conexões em
paralelo**.

## 9. Contrato binário `S0Snapshot v1`

Contrato **estável** do estado S0 para consumidores externos (barramento de
sistema, NIXAIOS, outro processo AETHER). Implementação: `src/core/s0_snapshot.rs`;
gate: `tests/s0_snapshot_gate.rs`.

Diferente do frame operacional de 32 bytes em `%TEMP%/aether_state.bin`
(`src/platform/state_bridge.rs`, telemetria da máquina local), este contrato é
versionado, congelado e auditável.

### 9.1 Layout (little-endian, 80 bytes)

| Offset | Bytes | Campo | Tipo |
|---:|---:|---|---|
| 0 | 4 | `magic` = `AES0` | `[u8;4]` |
| 4 | 2 | `version` = 1 | u16 |
| 6 | 2 | `bytes` = 80 | u16 |
| 8 | 8 | `tick` (monotônico) | u64 |
| 16 | 4 | `r_order` | f32 |
| 20 | 4 | `free_energy` | f32 |
| 24 | 4 | `self_field_err` | f32 |
| 28 | 4 | `contradictions` | u32 |
| 32 | 1 | `flow_regime` (`0..=3`) | u8 |
| 33 | 4 | `auth_tiers` = `[96,120,128,200]` | `[u8;4]` |
| 37 | 3 | reservado (zeros) | — |
| 40 | 32 | `cert_digest` (SHA-256) | `[u8;32]` |
| 72 | 4 | reservado (zeros) | — |
| 76 | 4 | `crc32` de `[0..76]` | u32 |

Os bytes dourados de `S0Snapshot::at(1)` (campos zerados, digest zero) estão
fixados no gate: mudar o layout quebra o teste antes de quebrar um consumidor.

### 9.2 Autoridade publicada

`auth_tiers` é a escada real do motor, não uma sugestão:

| Valor | Constante | Significado |
|---:|---|---|
| 96 | `AUTHORITY_QUARANTINE` | piso representável |
| 120 | `LEARN_AUTH_CAP` / `PREDICT_AUTH_CAP` | teto que o sistema se auto-atribui |
| 128 | `AUTHORITY_CORROBORATED` | corroboração independente |
| 200 | `AUTHORITY_VERIFIED` | certificado (`violations == 0`, `gap > 0`) |

`255` (`AUTHORITY_HITL`) não viaja no frame: só sanção humana explícita.

### 9.3 Reconciliação: sem LWW

`S0Snapshot::reconcile(prev)` nunca escolhe vencedor por tempo:

| Caso | Resultado |
|---|---|
| `tick` maior | `None` (aceitar) |
| `tick` menor | `Some(OlderTick)` — rejeitar, **não** sobrescrever |
| mesmo `tick`, digest diferente | `Some(SameTickDifferentDigest)` — contradição tipada |

No terceiro caso o consumidor registra um `Claim` com relação `contradicts` e
`coherence.rs` decide `Cite` ou `Abstain`. Divergência é evidência; não existe
"o mais novo ganha".

### 9.4 Garantias

* `#![deny(unsafe_code)]`; zero alocação em `encode`, `decode` e
  `content_digest` (medido no gate com allocator contador);
* `decode` valida magic, versão, tamanho, CRC e finitude dos `f32`;
* `crc32_ieee` usa o mesmo vetor canônico do `state_bridge`
  (`"123456789"` ⇒ `0xCBF43926`).

```powershell
cargo test --release --test s0_snapshot_gate
```