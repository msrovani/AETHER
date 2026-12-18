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
cargo run --profile release-unwind --features api --bin aether-api -- 127.0.0.1:8787 `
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
`GET /props` → `aether.frontier`: *AETHER: computação pós-token em sinal
contínuo; o núcleo não tokeniza.* Identidade e uso de LLM na borda são decisões
HITL em aberto ([`ADR_POST_TOKEN.md`](ADR_POST_TOKEN.md), rascunho não assinado).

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
| `GET` | `/v1/aether/posture` | propriocepção: uma das 5 posturas + capacidades (`aether.posture/1`) |
| `GET` | `/v1/stream/posture` | a mesma postura em **SSE**, amostras limitadas |
| `POST` | `/v1/aether/verdict` | veredito 2D `Act\|Cite\|Propose\|Abstain` para um efeito (`aether.verdict/1`); `authority >= 255` exige `x-aether-hitl` (`403` sem ele) |
| `POST` | `/v1/chat/completions` | dialeto OpenAI; devolve evidência certificada ou abstenção |
| `POST` | `/completion` | dialeto llama.cpp; mesmo motor |

### 2.1 O que cada resposta **garante** (v0.1)

| Rota | Garantia | Não garante |
|---|---|---|
| `/props` | `frontier` = “AETHER: computação pós-token em sinal contínuo; o núcleo não tokeniza”; `actions` = `act\|cite\|propose\|abstain` | prosa livre |
| `/v1/aether/cue` | hit com `key`+`authority`+escopo **ou** `abstain` + `reason` tipada; escopo alheio → `empty_scope` | paráfrase semântica (hash/fase) |
| `/v1/aether/solve` | `energy`/`gap`/`violations` + decisão tipada | otimalidade global sem bound |
| `/v1/aether/agent` | `action` ∈ {act,cite,propose,abstain}; OOD → abstain; false-act = 0 nos gates | NL open-domain |
| `/v1/aether/decision` | `aether` = `{AetherDecision}`: veredito `act\|cite\|propose\|abstain`, `cert_digest` (SHA-256 canônico), `effective_authority`, `posture`/`cap_mask` do `CapGate` **do servidor**, `rationale`/`missing_evidence` | verdade do mundo; autoridade declarada no corpo (nunca conta); irreversível exige 255 |
| `/v1/aether/posture` | postura derivada dos **dois** contratos (S0 80 B + frame 32 B) e `capabilities` do `CapGate` anônimo; sem S0 → `posture: null`, `source: "none"` | postura sem contrato publicado; query string não troca postura |
| `/v1/aether/verdict` | eixo (`verdict` + `reason` tipada) **e** `effect_allowed` amarrado a ele: efeito só é liberado com `verdict == "Act"`; `255` só com o segredo HITL server-side, senão `403` | permissão de efeito fora do `effect_allowed`; autoridade do corpo compra capacidade; cliente autodeclara sanção humana |
| `/v1/chat/completions` | evidência em `x_aether` + contrato `x_aether.contract` **ou** abstain (`finish_reason:"stop"`; `content_filter` só com `aether.legacy_finish=true`) | chatbot / geração fluente |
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

### decidir (port real)

```bash
curl -s -X POST http://127.0.0.1:8787/v1/aether/decision -d '{
  "q1":{"subject":"Brasil","relation":"capital","intent":"query",
         "authority":200,"cert_digest":"aa…","evidence_chains":2}
}'
```
```json
{"answers":[{"id":"q1","choice":"Cite","answer":"…",
 "aether":{"verdict":"Cite","reason":"citation","intent":"Query",
   "effective_authority":120,"posture":"Normal","posture_code":0,
   "cap_mask":3,"cert_digest":"aae858d8…","latched":false}}]}
```

O **sujeito** nunca concede autoridade: token válido → 120 (`AUTH_TETHERED`),
segredo HITL (`x-aether-hitl`) → 255 (`AUTH_HITL`); a autoridade do corpo vale só
para a evidência. `128` sem ≥2 cadeias cai para `120`; `255` declarado sem HITL
não eleva: `verdict` responde `403/Propose/needs_hitl` e `decision` fica no teto
do sujeito (`120`); irreversível sem 255 nunca é `Act`. `cert_digest` é auditável
do lado de fora: a receita `aether.decision/2` está em
`scripts/jarbas_socket_bridge.py` (JARBAS) e no teste `digest_dourado_da_receita`.

`reset_degradation: true` no corpo do `decision` só reabre o latch com HITL
verificado no servidor; sem o segredo o campo é ignorado (o latch é monotônico).

### como “modelo” para um app de IA

```bash
curl -s -X POST http://127.0.0.1:8787/v1/chat/completions -d '{
  "model":"aether-phase-160",
  "messages":[{"role":"user","content":"qual o fato?"}],
  "aether":{"scope":{"organism":0,"run":0,"app":0}}
}'
```

A resposta é OpenAI-válida (`choices[0].message.content`) e carrega
`x_aether` com `verdict`, `key`, `certificate`, `phases`, `edge` e o contrato
`x_aether.contract`:

```json
{"schema":"aether.contract/1","action":"cite|act|propose|abstain",
 "authority":96,"support":0.93,"certificate":{"source":"t-nl-out/p2","verified":true,"gap":0.07},
 "sources":["transplanted"],"tomadas":["T-NL-IN","T-MOE","T-NL-OUT"],"abstain":false}
```

`model` aceita `aether-phase-160` (id canônico) ou o alias `aether-local`;
`/v1/models` lista os dois. Nome desconhecido → `404 model_not_found`.

Abstenção é resposta calibrada, não bloqueio: `finish_reason` é `"stop"`,
`x_aether.abstain` é `true` e o contrato traz `action:"abstain"`. Clientes
antigos que dependiam do sinal anterior ligam `aether.legacy_finish=true` e
recebem `content_filter` como antes.

O bloco `system`/`developer` e os turnos anteriores alimentam apenas a borda
de linguagem opcional (`AETHER_LLM`); o gatilho do trio continua sendo a
última mensagem `user`, e o contexto nunca entra no parser nem na autoridade.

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

### Autoridade e HITL (server-side)

`authority` no corpo de `remember`/`forget` é mandato **só** nas rotas de
ledger; nas rotas `memory/*` o cliente nunca promove: fato novo entra em
quarentena (`96`) e `>= 200` exige o segredo HITL do servidor
(`x-aether-hitl`, o mesmo `AETHER_HITL_TOKEN`).

`authority >= 200` exige HITL em toda configuração, exceto confiança local
explícita (`ApiConfig::local_trust`, default **false**) nas rotas de ledger em
loopback. Fora de loopback a flag é ignorada; as rotas de memória exposta nunca
usam o atalho.

Em `verdict`/`decision`, a autoridade do **sujeito** é derivada no servidor
(token válido ou borda sem auth → teto `120`; segredo HITL → `255`; anônimo →
`0`). O `authority` do corpo vira apenas `declared_authority`/autoridade da
evidência: nunca concede `Act`, `effective_authority >= 128`, capacidade nem
recibo.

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
* **Observabilidade**: `/health` expõe `observability{auth_failures,
  hitl_denials, receipt_nulls, accept_errors, seqlock_retries}` — contadores
  desde o boot, sem segredo. `seqlock_retries` mede leituras rasgadas do frame
  compartilhado (0 fora do Windows).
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
* **Chave duplicada é `400`**: o parser da borda é único e fail-closed em
  qualquer nível (`remember`, `forget`, `verdict` e `decision`); não há
  "último vence" silencioso.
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
cargo test --release --features "api crypto" --test properties_gate
```

A suíte de propriedades (`tests/properties_gate.rs`) usa geradores
determinísticos próprios (sem crate nova) nas fronteiras: JSON hostil e
duplicatas, autoridade/HITL da matriz de rotas, túmulo, outbox com queda no meio
da troca, sandbox, preview de shell, backend com filho hostil, seqlock do frame
compartilhado e recibo v2 concorrente. Miri/ASan da lógica pura do seqlock rodam
no CI agendado.

O gate HTTP cobre **9** gates: saúde/catálogo, `remember`/`cue` com isolamento
entre organismos, abstenção sem ledger, `solve` com ótimo conhecido
(ferromagneto `n=2`), dialeto OpenAI, dialeto llama.cpp, `404`, **SSE**,
**auth/escopo** (`401`/`403`), **persistência em disco com reinício** e **8
conexões em paralelo**.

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
## 10. Propriocepção: postura e veredito 2D

Duas rotas entregam ao cliente **o que o sistema está medindo de si mesmo** e **o
que ele assinaria** para um efeito proposto. Nenhuma das duas aceita postura,
capacidade ou autoridade vindas do cliente: o sujeito é derivado no servidor
(token → `120`, segredo HITL → `255`); o que chega no corpo é evidência.

### 10.1 Fonte: os dois contratos

| Fonte | Arquivo | Autoridade | O que fornece |
|---|---|---|---|
| `S0Snapshot v1` (80 B) | `<shared_dir>/aether_s0.bin` (override `AETHER_S0_PATH`) | regime, energia, contradições, `cert_digest` | `flow_regime`, `free_energy`, `contradictions`, `flags`, `cert_digest` |
| frame do governador (32 B) | `<shared_dir>/aether_state.bin` (override `AETHER_STATE_PATH`) | identidade | `identity_confidence`, `coherence_r`, cadência |

Ordem de frescor do S0: snapshot do barramento (produção em processo) → arquivo
canônico validado (`magic`/CRC/versão) → `null`. **Sem contrato publicado não há
postura**: a resposta sai com `posture: null` e `source: "none"` — nunca um
`Normal` que pareceria saudável. O frame de 32 B é opcional: sem ele a
identidade é **desconhecida**, e desconhecido não rebaixa para alerta.

### 10.2 As cinco posturas

A precedência é fixa; a primeira condição que casa vence.

| Código | Postura | Condição | Efeito operacional |
|---:|---|---|---|
| 4 | `DegradedLocked` | `flags & FLAG_DEGRADED_LOCKED != 0` **ou** `contradictions >= 3` | só leitura/consulta; nenhum efeito |
| 3 | `IdentityAlert` | `identity_confidence < 0.60` (só com frame de 32 B) | revoga capacidades sensíveis |
| 2 | `HighThermalLoad` | `free_energy > 0.25` **ou** `flow_regime == 3` | reduz carga; **não** muda o veredito |
| 1 | `DeepFocus` | `flow_regime == 1` | não interromper; **não** muda o veredito |
| 0 | `Normal` | caso contrário | regime basal |

`HighThermalLoad` e `DeepFocus` são posturas de **recurso** (fila de inferência,
HUD), não de permissão: quem revoga capacidade por elas é o `CapGate`, não o
eixo do veredito.

### 10.3 `GET /v1/aether/posture`

```bash
curl -s http://127.0.0.1:8787/v1/aether/posture
```
```json
{"schema":"aether.posture/1","posture":"Normal","posture_code":0,
 "source":"<shared_dir>/aether_s0.bin","identity_confidence":0.99,
 "niche_role":0,"degraded":false,
 "capabilities":{"read_s0":true,"oracle_ask":false,"wasm_net":false,
   "wasm_write":false,"nix_write":false,"hitl_reset":false,"irreversible":false},
 "s0":{"schema":"AES0","version":1,"bytes":80,"tick":77,"r_order":0.9,
   "free_energy":0.01,"self_field_err":0.02,"contradictions":0,
   "flow_regime":0,"niche_role":0,"flags":0,"posture":"Normal","posture_code":0,
   "frame_hex":"41455330…","content_digest":"84827288…1c4c"}}
```

| Campo | Regra |
|---|---|
| `posture` / `posture_code` | as cinco da tabela 10.2; `null` sem S0 |
| `source` | caminho do arquivo/bus que forneceu o S0 (`"none"` sem contrato) |
| `identity_confidence` / `niche_role` | `null` quando a fonte não existe |
| `degraded` | `true` só em `DegradedLocked` |
| `capabilities` | `CapGate` resolvido para sujeito **anônimo** + postura (é o piso) |
| `s0` | espelho do `S0Snapshot` decodificado, com `frame_hex`, `content_digest` e `cert_digest` auditáveis (é o valor que o veredito confere) |

`GET /v1/stream/posture?samples=4&interval_ms=100` entrega a mesma estrutura em
**SSE** (`event: posture`, encerrando com `data: [DONE]`). `samples` ≤ 8
(default 4), `interval_ms` ≤ 250 (default 100) e orçamento total de 1,5 s por
resposta: a rota nunca segura o worker além disso.

### 10.4 `POST /v1/aether/verdict` (`aether.verdict/1`)

Entrada (JSON; campo de tipo errado é **400** explícito, nunca default
silencioso):

| Campo | Tipo | Default | Regra |
|---|---|---|---|
| `kind` | `"query"` \| `"action"` | `"query"` | só `action` pode receber `Act` |
| `effect` | `"reversible"` \| `"irreversible"` | `"reversible"` | irreversível exige `255` |
| `authority` | `0..=255` | `0` | autoridade da **evidência**; nunca concede capacidade |
| `cert_digest` | sha256 hex 64 | ausente | ausente ⇒ `Abstain / no_evidence`; digest que a borda nunca observou ⇒ `Abstain / stale_or_unknown_cert` |
| `artifact_digest` | sha256 hex 64 | ausente | digest do artefato submetido; ecoado e coberto pelo `receipt_mac`; formato errado ⇒ `400` |
| `violations` | inteiro ≥ 0 | `0` | `> 0` ⇒ `Abstain / violations` |
| `livelock_streak` | inteiro ≥ 0 | `0` | `>= 3` ⇒ latch |
| `degraded` | booleano | `false` | latch epistêmico declarado |

Saída: `schema`, `verdict`, `verdict_code` (`Act 0`, `Cite 1`, `Propose 2`,
`Abstain 3`), `reason`, `kind`, `authority`, `effect`, `cert_digest` (eco em
minúsculas), `posture`/`posture_code` (`null` sem S0), `effect_allowed`,
`capabilities`, `source`, `tick` (do S0 corrente; `null` sem S0),
`artifact_digest` (eco em minúsculas ou `null`) e `receipt_mac` (HMAC do
recibo, ou `null` — ver §10.5).

Precedência do eixo (a primeira que casa vence):

| # | Condição | `action` | `query` |
|---:|---|---|---|
| 1 | latch (`degraded` ou streak ≥ 3) | `Abstain/latch` (só `255` vira `Propose/needs_hitl`) | `Cite/latch` |
| 2 | postura veta (`IdentityAlert`, `DegradedLocked`) | `Abstain/posture` | `Cite/posture` |
| 3 | `violations > 0` | `Abstain/violations` | `Abstain/violations` |
| 4 | sem `cert_digest` | `Abstain/no_evidence` | `Abstain/no_evidence` |
| 5 | escada de autoridade | `255` → `Act/certified`; `128..=200` → `Act` se reversível, `Propose/needs_hitl` se irreversível; `96/120` → `Propose/quarantined` | `Cite/citation` |

**Regra de `effect_allowed` (invariante da borda):**

```text
effect_allowed = (verdict == Act) && escada(autoridade, efeito, postura)
escada(autoridade, efeito, postura) =
    postura ∈ {IdentityAlert, DegradedLocked} → false
    efeito reversível                           → true
    efeito irreversível                         → autoridade == 255
```

Ou seja: `Abstain`, `Cite` e `Propose` **sempre** saem com
`effect_allowed: false`, mesmo quando a autoridade e a postura permitiriam o
efeito. `verdict` diz o que o motor assinaria; `effect_allowed` diz se esta
autorização permite **executar**; executar exige os dois.

Como efeito irreversível só vira `Act` com `255` (a escada também exige `255`),
a implicação vale nas duas pontas: **`verdict == "Act"` ⇔ `effect_allowed:
true`** para qualquer combinação de autoridade, efeito e postura — coberto por
teste de propriedade em `core::verdict`.

```bash
D=$(printf 'ab%.0s' {1..32})   # sha256 hex de 64 caracteres

# verificado + reversível: age
curl -s -X POST http://127.0.0.1:8787/v1/aether/verdict -d "
  {\"kind\":\"action\",\"authority\":200,\"cert_digest\":\"$D\"}"
```
```json
{"schema":"aether.verdict/1","verdict":"Act","verdict_code":0,
 "reason":"certified","kind":"action","authority":200,"effect":"reversible",
 "cert_digest":"abab…","posture":"Normal","posture_code":0,
 "effect_allowed":true,"capabilities":{"read_s0":true,"oracle_ask":true,
   "wasm_net":true,"wasm_write":true,"nix_write":false,"hitl_reset":false,
   "irreversible":false},"source":"<shared_dir>/aether_s0.bin"}
```

```bash
# sem certificado: abstenção honesta, sem efeito
curl -s -X POST http://127.0.0.1:8787/v1/aether/verdict -d '
  {"kind":"action","authority":200}'
```
```json
{"schema":"aether.verdict/1","verdict":"Abstain","verdict_code":3,
 "reason":"no_evidence","kind":"action","authority":200,"effect":"reversible",
 "cert_digest":null,"posture":"Normal","posture_code":0,
 "effect_allowed":false,"source":"<shared_dir>/aether_s0.bin"}
```

```bash
# irreversível com 200: o eixo já propõe HITL (não um `Act` que a escada desmente)
curl -s -X POST http://127.0.0.1:8787/v1/aether/verdict -d "
  {\"kind\":\"action\",\"authority\":200,\"effect\":\"irreversible\",\"cert_digest\":\"$D\"}"
```
```json
{"verdict":"Propose","verdict_code":2,"reason":"needs_hitl",
 "effect":"irreversible","effect_allowed":false,
 "capabilities":{"nix_write":false,"irreversible":false}}
```

`128` (corroborado) responde igual sob irreversível; o efeito só vira `Act`
com `authority: 255`. Quarentena (`96`/`120`) propõe inspeção humana, nunca
execução:

```json
{"verdict":"Propose","reason":"quarantined","effect_allowed":false}
```

Notas de segurança da rota:

* postura e capacidades vêm **do arquivo/bus**, nunca da query string nem do
  corpo (query hostil é ignorada);
* a `authority` do corpo é da evidência: `200` declarado não compra `nix_write`
  nem libera irreversível; só `255` (HITL, server-side) chega lá;
* **`authority >= 255` exige o segredo HITL do servidor** no cabeçalho
  `x-aether-hitl` (o mesmo `AETHER_HITL_TOKEN`). Sem o cabeçalho — ou sem
  segredo configurado na borda — a resposta é `403` com
  `verdict: "Propose"`, `reason: "needs_hitl"`, `effect_allowed: false` e
  `hitl: "required"`; nunca `200` com `Act`. Escrever `255` no JSON não
  substitui a sanção humana. Abaixo de `255` (`0..=254`) a rota segue
  oráculo sobre o mandato declarado;
* corpo malformado (`kind` inválido, `authority > 255`, `cert_digest` ou
  `artifact_digest` ≠ 64 hex, `degraded` não booleano, JSON array) → `400` com
  `bad_request`.

Exemplo do caso negado (ação irreversível com `255` declarado e sem o
cabeçalho):

```bash
curl -s -o /dev/null -w "%{http_code}\n" -X POST http://127.0.0.1:8787/v1/aether/verdict \
  -d "{\"kind\":\"action\",\"authority\":255,\"effect\":\"irreversible\",\"cert_digest\":\"$D\"}"
# 403
```
```json
{"verdict":"Propose","reason":"needs_hitl","effect_allowed":false,
 "hitl":"required","posture":null,"authority":255}
```

O atuador (`nosd-nix-apply`) só aplica a geração quando recebe `200` com
`verdict == "Act"` **e** `effect_allowed: true`; `403`, `Abstain` ou
`Propose` abortam antes de tocar em `/etc/nixos`.

### 10.5 Frescor do `cert_digest` e recibo (`receipt_mac`)

O governador recalcula o `cert_digest` a cada quadro (`sha256(frame32)`, ~60 Hz).
Validar só o formato deixava a rota aceitar qualquer sha256 inventado; exigir
igualdade estrita com o S0 do instante do POST, por outro lado, geraria falso
negativo sempre que o round-trip entre a leitura do `aether_s0.bin` e a
requisição cruzasse a fronteira de um quadro.

A borda resolve com uma janela curta: cada leitura de postura (bus, arquivo,
`GET /v1/aether/posture` ou o próprio veredito) registra `(tick, cert_digest)`
num anel de 16 quadros. O veredito aceita o certificado do quadro corrente **ou**
de qualquer quadro na janela; qualquer outro valor — forjado ou de quadro que a
borda nunca observou — responde `200` com:

```json
{"verdict":"Abstain","reason":"stale_or_unknown_cert","effect_allowed":false,
 "posture":"Normal","cert_digest":"<eco>","tick":78,"receipt_mac":null}
```

A postura continua sendo medida e ecoada: o que se recusa é a **evidência**, não
a propriocepção. Sem S0 publicado o motivo é `no_evidence` (sem postura); com S0
e certificado desconhecido é `stale_or_unknown_cert`. Digest todo zerado no S0
conta como "sem certificado".

Limite honesto da janela: ela cobre o que a **borda observou**. Um cliente que lê
`aether_s0.bin` direto do disco não tem garantia de que a borda viu aquele quadro
exato; na prática o POST relê o mesmo arquivo e o round-trip é de microssegundos,
e `GET /v1/aether/posture` (campo `s0.cert_digest`) permite pedir à borda o
digest que ela aceita.

#### `receipt_mac`

Quando `verdict == "Act"` e `effect_allowed: true`, e a borda tem segredo
configurado (`AETHER_HITL_TOKEN`), a resposta inclui `receipt_mac`:
HMAC-SHA256, hex minúsculo, sobre a string canônica

```text
aether.receipt/1|<tick>|<posture>|<cert_digest>|<artifact_digest|none>|<verdict>|<effect_allowed>
```

com `tick` e `posture` do S0 corrente, `cert_digest`/`artifact_digest` como
ecoados (minúsculos) e `effect_allowed` como `true`. Qualquer outra saída
(`Abstain`, `Cite`, `Propose`) ou borda sem segredo devolve `receipt_mac: null`;
nunca um HMAC de chave vazia. O cliente confere recomputando o HMAC com o mesmo
segredo — o recibo prova que **aquela** borda, com **aquele** certificado e
**aquele** artefato, emitiu o veredito naquele tick, e não apenas que o JSON
chegou bem formado.

O canônico cobre `(tick, postura, certificado, artefato, veredito, efeito)`, não
`authority`: dois pedidos no mesmo tick e para o mesmo artefato — um com `200`,
outro com `255` — produzem o mesmo `receipt_mac`. O recibo atesta o par
certificado/artefato e a decisão, não a autoridade declarada (essa continua
barrada por `x-aether-hitl` e pela escada).

O que o recibo **não** faz: não é assinatura pública (é segredo compartilhado) e
não substitui o `verdict_digest` que o helper root confere contra
`sha256(/etc/nixos/ai-managed.nix)` — aquele vínculo é do conteúdo, este é do par
(certificado, artefato).

#### `receipt_v2` (Ed25519)

Com a feature `crypto` e `AETHER_HITL_SIGNING_KEY` apontando para um PEM PKCS#8,
a resposta de `Act` com efeito liberado também leva `receipt_schema:
"aether.receipt/2"`, `receipt_canonical` e `receipt_sig` (Ed25519 hex). O
canônico é

```text
aether.receipt/2|<tick>|<posture>|<cert_digest>|<artifact|none>|<verdict>|<effect_allowed>|<authority>|server|<unix_ts>|<nonce>
```

onde `authority` é a autoridade **do sujeito derivada no servidor**, `<nonce>` é
CSPRNG por requisição e a assinatura é verificável pela chave pública
correspondente. O v1 (`receipt_mac`) continua sendo emitido para consumidores
antigos. Sem a feature ou sem a chave, os campos v2 ficam ausentes (nunca uma
assinatura vazia).
