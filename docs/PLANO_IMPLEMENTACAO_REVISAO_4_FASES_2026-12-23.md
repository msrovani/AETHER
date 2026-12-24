# Plano de implementação — revisão das 4 fases (2026-12-23)

> Fonte: `docs/REVISAO_QUATRO_AGENTES_2026-12-23.md` (inventário + seções 6–8).
> `HEAD` de referência: `92888a3`. Relógio do plano: 2026-12-23 20:02 UTC-3.
> Pedido do gestor: plano sequencial de **todos** os achados de núcleo, bordas, pacote e doadores; tudo o que foi apontado deve ser fechado. Marca `(255)` no pedido = sanção de intenção para fechar o inventário.
> Este arquivo **não** grava `authority 255` no `nsgdb`. O plano fica em autoridade ≤ 120 até cada passo ter artefato.
> Não é gate. `UNKNOWN ≠ GO`. Paper 2025–2026 permanece em quarentena.
> Uma frente por vez. Sem crate nova sem passo HITL explícito. Sem commit/push até o gestor pedir.

## 0. Como ler o fechamento

Cada achado recebe **um** tipo de fechamento. “Corrigir” não significa ligar tudo no T0.

| Tipo | Significado |
|---|---|
| `CORRIGIR` | Defeito de contrato ou de fato. Muda código ou dado. |
| `LIGAR` | Órgão ou porta já existe e não é chamado. Liga com teste e, se órgão contínuo, pré-registro. |
| `MANTER` | O comportamento atual é o lado seguro. Fecha com teste que impede regressão. |
| `ISOLAR` | Laboratório ou sidecar. Sai do caminho default; não some sem lista. |
| `BLOQUEAR` | Licença, NO-GO ou incompatível. Fecha com default/doc/teste que impede uso. |
| `MEDIR` | Ainda `NÃO CONFIRMADO`. Mede antes de alterar. |
| `HITL` | Crate nova, contrato congelado, profile de release, ou promoção 255. |

Invariantes que o plano não atravessa:

- T0 `N=64`, `0 B` alloc no hot-path, sem Mutex/I/O no loop reflexivo.
- Contratos `S0Snapshot` 80 B, `state_bridge` 32 B, `verdict/1`, LAN 72 B, multicast `239.255.42.99:7777`, **sem** `SO_REUSEADDR`.
- Escada 96 / 120 / 128 / 200 / 255. LLM e doador ≤ 120. `Act` com auth 120 no chat é defeito, não meta.
- Fail-closed. Anti-LWW. `panic` de release não se muda neste plano sem passo HITL próprio.
- F4 embedding/rerank permanece NO-GO. Embedding novo não reabre F4.
- NO-GO: P1/X4, P7, cleanup S-Hop single-factor, CEGAR/MIH/DBL, JEPA/LCM/Coconut/BLT no núcleo, p-bits.
- `http.get` default sem rede. `mcp.call` sem feature = `Unsupported`. Shell deny default.
- Sidecar primeiro. GPL/AGPL/NC não entram no binário.

Ordem causal obrigatória: **UB-01 → UD-04 → UD-03**. Nenhum órgão de abdução (`G-ABD`) liga antes de tirar I/O de rede do mutex do agente.

## 1. Ondas em ordem de dependência

```
W0 higiene de licença e defaults NC
 └─ W1 contrato de veredito e memória (chat/HITL/eco)
     └─ W2 pergunta factual (caixa, corpus, sonda, OOV, alias)
         └─ W3 honestidade da API e da CLI
             └─ W4 concorrência, I/O, telemetria, recarga
                 └─ W5 aprendizado EXP3 / política persistida
                     └─ W6 núcleo: latch, S0, um órgão por vez
                         └─ W7 formalização de borda (GLiNER, Duckling) com pré-registro
                             └─ W8 modalidades e doadores sidecar
                                 └─ W9 laboratório, duplicações, GPU, LAN
                                     └─ W10 itens HITL residuais (crate, profile, contratos)
```

W0 não depende de código do agente. W1–W2 fecham o que a medição já mostrou. W4 destrava UB-01. W6 só depois de W4. W7–W8 só depois da pergunta factual estável. W10 não começa no meio das outras ondas.

---

## 2. W0 — Licença e defaults (doadores, bloqueio)

Fecha os achados de licença **antes** de qualquer sidecar. Sem download de peso.

| ID | Achado | Tipo | Ação | Pronto quando |
|---|---|---|---|---|
| W0.1 | `tools/f4_v3_colbert.py:34` default `jinaai/jina-colbert-v2` NC | `BLOQUEAR` | Trocar default para modelo Apache já no repo, ou recusar NC com erro explícito | Script não aponta para NC |
| W0.2 | `tools/f4_v3_splade.py:57` default `naver/splade-v3` NC-SA | `BLOQUEAR` | Idem | Script não aponta para NC-SA |
| W0.3 | Cache/docs jina, SPLADE, mREBEL, GLiREL, F5-TTS, XTTS, xLAM | `BLOQUEAR` | Manifesto de doadores: lista vermelha | Doc + grep sem default vermelho |
| W0.4 | YOLO26 AGPL, piper1-gpl, espeak-ng, E-Stitch GPL-3.0 | `BLOQUEAR` | Proibir link no binário; Piper/espeak só processo isolado se um dia usados | Nenhum `Cargo.toml` puxa GPL/AGPL |
| W0.5 | Qwen2.5-Coder-3B research NC | `BLOQUEAR` | Fora da allowlist; 1.5B/7B Apache ficam candidatos | Allowlist escrita |
| W0.6 | TEN VAD non-compete | `BLOQUEAR` | Silero VAD MIT é o candidato | Allowlist escrita |
| W0.7 | RF-DETR Atto/Femto/Pico/XL/2XL PML | `BLOQUEAR` | Só nano/small/medium/large Apache | Allowlist escrita |
| W0.8 | granite-speech `-nc` | `BLOQUEAR` | Só variantes Apache | Allowlist escrita |
| W0.9 | DINOv3 termos Meta; embeddinggemma-2 política Gemma; Nemotron OpenMDW; LFM $10M; OpenRAIL; Pocket TTS gated | `ISOLAR` | AMARELA: sidecar + aviso; não default | Manifesto |
| W0.10 | spaCy pt, UD Bosque, ConceptNet CC-BY-SA | `ISOLAR` | Pacote separado, atribuição | Manifesto |
| W0.11 | `escriba_gliner.py:21` `gliner2.5-base-v1` inglês | `CORRIGIR` | Default para `gliner2.5-multi-v1` **depois** de W7 pré-registro; em W0 só documentar o default atual | Default documentado; troca em W7 |
| W0.12 | LICENSE não reaberto: RBAMR, RBAMR-News, BARC GitHub, ATOMIC file, LILO file | `MEDIR` | Reabrir LICENSE; se ausente, `BLOQUEAR` | Tabela LICENSE fechada |
| W0.13 | F4 embedding/rerank | `MANTER` | NO-GO. Nenhum embedding novo promove F4 | Teste/doc do gate intacto |
| W0.14 | E-Stitch / Stitch parcial MDL NO-GO | `MANTER` | Não reabrir sem família nova + pré-registro | N6 intocado |

---

## 3. W1 — Contrato de veredito e memória

Depende de W0 só para não gravar doador bloqueado. Independente do casefold.

| ID | Achado | Tipo | Ação | Pronto quando |
|---|---|---|---|---|
| W1.1 | Chat `act` com auth 120 (`tool_agent.rs:442`) | `CORRIGIR` | Chat usa a mesma escada do `/agent`: auth 120 → `propose`, nunca `act` | `qual a capital do Brasil` no chat → `propose`, auth 120 |
| W1.2 | Dois roteadores, dois vereditos (bordas #8) | `CORRIGIR` | Um contrato `Act`/`Propose`/`Cite`/`Abstain` nas duas rotas | Mesma pergunta, mesmo `action` em `/agent`, chat e CLI |
| W1.3 | Chat grava `learn_text` da própria resposta | `CORRIGIR` | Não gravar a utterance como evidência recuperável. Admissão: só fato com proveniência ≠ a resposta do turno | Paráfrase seguinte não cita a resposta anterior como fato |
| W1.4 | Chat enfileira promote 120→255 (`bus.rs:349-357`) | `CORRIGIR` | Fila HITL só com pedido humano explícito. Decisão ausente = recusa. Sem auto-promoção | Fila não cresce só porque o chat respondeu |
| W1.5 | `memory.write` só journal, não SGDB live (bordas #6) | `CORRIGIR` | Contrato explícito: journal = undo; put live só pelo writer único, auth ≤ 120, com undo | Teste: write + undo; SGDB não recebe LWW |
| W1.6 | PolicyMemory vs fato | `MANTER` | Política ≠ fato. 255 só HITL | Teste de leitura PolicyMemory |
| W1.7 | Sonda pode `propose` auth 96 com texto alheio | `CORRIGIR` | Ver W2.3. Aqui só o teto: hit sem sujeito+relação → `Abstain` | Atlântida/Portugal sem corpus → abstain, não smoke |

---

## 4. W2 — Pergunta factual

Depende de W1 (senão o chat continua `act` e regrava eco).

| ID | Achado | Tipo | Ação | Pronto quando |
|---|---|---|---|---|
| W2.1 | `brasil` ≠ `Brasil` (`experts.rs:209`) | `CORRIGIR` | Casefold Unicode no lookup de símbolo; aliases. Teste literal `brasil`/`Brasil` | Chat e `/agent` respondem Brasília nos dois |
| W2.2 | `facts.jsonl` synth sem França/Portugal | `CORRIGIR` | Corpus CC0: P36 com rank preferido e tempo vigente. Q155: Brasília desde 1960-04-22, não Rio. Auth ≤ 120. Não misturar ConceptNet no dump CC0 | `qual a capital da França/Portugal` deixa de abster por ausência |
| W2.3 | Sonda: primeiro hit lexical (`api/mod.rs:2204-2240`) | `CORRIGIR` | Hit só vale se o texto contém sujeito **e** relação do pedido. Sem isso, manter `Abstain` | Portugal/Atlântida com SGDB de smoke → abstain |
| W2.4 | `/agent` não une SGDB ao `Task::Fact` (pacote #5) | `CORRIGIR` | Fato estruturado consulta SGDB **com o mesmo filtro** de W2.3. Sem filtro, não unir | `/agent` Portugal com corpus → propose; sem corpus → abstain |
| W2.5 | Um token OOV zera o goal (`language.rs:921-924`) | `CORRIGIR` | Registrar token OOV; não apagar goal se sujeito+relação fecharam. `2+2` não é `capital` | `2+2` não zera um goal factual já fechado; OOV fica no JSON |
| W2.6 | Paráfrase não cita ledger; FNV (`text_to_phases`) | `CORRIGIR` | Alias de sujeito/relação + hash do **intent** canônico, não do texto cru. FNV permanece hash, não embedding | `me diga a capital do Brasil` cita o fato, não o eco |
| W2.7 | `semantic_match` morto (bordas #9, núcleo tabela) | `LIGAR` | Usar igualdade normalizada (já existe) no caminho de alias. Sem embedding | Teste de alias; F4 intocado |
| W2.8 | `e`/`é` stopword | `MANTER` | Não é a causa da caixa. Não “corrigir” o fold | Teste de regressão do parser |
| W2.9 | P2 / P6 abstenção | `MANTER` | Não afrouxar. P6 v4 NO-GO. `T=0.19` fora do gate E1 | Gates intactos |
| W2.10 | CLI `ask` efêmero | `MANTER` | Contrato da CLI. JSON pode ganhar campos em W3, sem virar servidor | `ask Brasil/capital` continua `propose` 120 |

---

## 5. W3 — Honestidade da API e da CLI

Depende de W1–W2 (os campos novos devem refletir o veredito já corrigido).

| ID | Achado | Tipo | Ação | Pronto quando |
|---|---|---|---|---|
| W3.1 | `requests` duas vezes (`api/mod.rs:783` e `:3753`) | `CORRIGIR` | Um incremento por request | Id do chat bate com o contador |
| W3.2 | Resposta omite `detail`, `cost_us`, `contradiction_details`, `working_hit` | `CORRIGIR` | Expor no JSON do agente. `working_hit` não vaza smoke como claim | Campos presentes; Atlântida não cita smoke |
| W3.3 | CLI `ask` JSON sem digest, probe, `certificates[]`, `contested_groups` | `CORRIGIR` | Alinhar evidência da CLI à da API, sem mudar o exit 1 em abstain | JSON da CLI auditável |
| W3.4 | `/props` T-MOE `enabled: true` sempre | `CORRIGIR` | `enabled` reflete feature/órgão real | `/props` honesto |
| W3.5 | Digest reserializa JSON | `CORRIGIR` | Bytes estáveis para o digest. JCS só se o recibo congelado exigir; senão canonical já existente | Digest reproduzível no mesmo payload |
| W3.6 | Features `embed`, `mmap`, `sandbox`, `language-gemma` sem `cfg` | `CORRIGIR` | Ou `cfg` real, ou feature documentada como alias. `mmap`: `s0_mmap` hoje usa sem a feature | `cargo` feature = código ligado |
| W3.7 | `mcp.call` sem feature → `Unsupported` | `MANTER` | Recusa honesta. Teste de regressão | Sem feature → `Unsupported` |
| W3.8 | CLI StubPort sem `decision-pyo3` + `--vega` | `CORRIGIR` | Stub declara stub. Não finge Vega | CLI default diz `stub` |
| W3.9 | Comentário R9 / chat modelo 404 | `MANTER` | Modelo desconhecido continua 404 | Teste 404 |
| W3.10 | HTTP 400/401/403/413/415/503 | `MANTER` | Já alinhado. Testes de regressão | Fail-closed |
| W3.11 | `panic=abort` e `catch_unwind` | `MEDIR` + `HITL` | Documentar que 500 por panic está inativo no release medido. Mudar profile = HITL | Doc + teste; profile intacto até HITL |
| W3.12 | Poison `into_inner` | `CORRIGIR` | Mutex envenenado → fail-closed, não seguir como são | Teste de poison |
| W3.13 | Segunda validação de `n` SAT/QUBO | `CORRIGIR` | Agente recusa `n>64` mesmo se a API falhar | Teste direto no agente |
| W3.14 | Teto SAT 64 | `MANTER` | Contrato local | Teste `n=65` → 400 |

---

## 6. W4 — Concorrência, I/O, telemetria, recarga

Depende de W3 (contratos estáveis). **Pré-requisito de W6** (UB-01).

| ID | Achado | Tipo | Ação | Pronto quando |
|---|---|---|---|---|
| W4.1 | Mutex global serializa `/agent` (pacote #1) | `CORRIGIR` | Lock curto: snapshot do estado, trabalho, escrita. Sem crate nova (`arc-swap` = W10) | `/agent` não segura lock durante SGDB |
| W4.2 | Dois locks + SGDB na sonda (pacote #7) | `CORRIGIR` | Sonda fora do mutex do agente. Rede nunca sob esse lock | Ordem UB-01 observável em teste |
| W4.3 | SGDB dentro do lock do shard (`2191-2199`) | `CORRIGIR` | Recall/remember: soltar lock antes da rede, ou I/O no worker | Sem rede sob mutex |
| W4.4 | Chat abre SGDB pelo env (pacote #6) | `CORRIGIR` | Reusar o cliente/`SgdbEdge` do servidor | Um writer, um cliente por processo |
| W4.5 | ToolAgent + fatos + ParserPort a cada chat (pacote #2, bordas #13) | `CORRIGIR` | Snapshot de fatos; ToolAgent com estado persistido no processo; invalidar em `/remember` | Chat não relê JSONL inteiro a cada turno |
| W4.6 | `try_publish` com state lockado; governor/daemon não publicam (núcleo #12) | `CORRIGIR` | Publish no fim do quadro, fora do lock. Governor/daemon publicam telemetria | `/props` atualiza sem lock de serving |
| W4.7 | Telemetria + S0 em cada `/agent` (pacote #10) | `CORRIGIR` | Manter S0 fail-closed; telemetria não bloqueia. Sem afrouxar piso | p50 `/agent` não regride em janela ociosa |
| W4.8 | `run` clona `Task` (pacote #9) | `CORRIGIR` | Passar referência se o clone for só custo | Teste SAT/QUBO |
| W4.9 | Phase + Transplant `top_k=2` (pacote #11) | `MEDIR` | Ablação: Phase no fato ajuda ou só custa? Não copiar top-k de LLM | Artefato Antes/Depois; decisão LOCAL |
| W4.10 | `http.get` default sem rede | `MANTER` | Default-deny. Allowlist se um dia ligar | Teste: sem flag → sem socket |
| W4.11 | Shell deny default | `MANTER` | Allowlist; HITL token | Teste deny |
| W4.12 | Research network default off | `MANTER` | `AETHER_RESEARCH_NETWORK=1` opt-in | Teste default off |
| W4.13 | Orçamento de quadro sem efeito na decisão do agente | `LIGAR` | `dropped_frames` entra na postura se o contrato S0/flags de W6.2 estiver pronto; senão só telemetria | Quadro dropado não vira `Act` |

---

## 7. W5 — Aprendizado

Depende de W1 (não aprender com a própria resposta) e W4 (estado persistente).

| ID | Achado | Tipo | Ação | Pronto quando |
|---|---|---|---|---|
| W5.1 | `/agent` nunca chama `learn()` (bordas #1) | `CORRIGIR` | `learn` só com feedback observado (teach/HITL/acerto tipado). Sem recompensa inventada pela LLM | Pesos EXP3 mudam após teach; `/agent` sozinho não inventa recompensa |
| W5.2 | `policy_path` None na API (bordas #2) | `CORRIGIR` | Path default de política da API, auth ≤ 120, sem LWW | Restart preserva EXP3 |
| W5.3 | MoE JSON / Learner JSONL / LinUCB | `LIGAR` | Persistência opt-in já existente, ligada na API com path | Arquivo escrito e relido |
| W5.4 | `learn_text` ≠ `agent.learn` | `CORRIGIR` | Separar: texto no SGDB (W1.3) vs atualização de bandit (W5.1) | Dois caminhos, dois testes |
| W5.5 | CLI `teach` já chama `learn` | `MANTER` | Não quebrar | Teste CLI teach |

---

## 8. W6 — Núcleo, um órgão por vez

Depende de W4 (UB-01). Cada órgão: pré-registro, artefato, `UNKNOWN ≠ GO`. Não ligar dois órgãos no mesmo passo.

| ID | Achado | Tipo | Ação | Pronto quando |
|---|---|---|---|---|
| W6.1 | `LowCertificateGap` fora de `AetherAgent::run` (núcleo #8) | `LIGAR` | Observar gap incoerente no `run`; degradar para Cite/Abstain | Gap baixo não vira `Act` |
| W6.2 | S0 `flags: 0` (núcleo #7) | `CORRIGIR` | Gravar bit de latch ao degradar; veredito lê o bit. Layout 80 B intacto | Produtor ≠ 0 quando degradado; decode lê |
| W6.3 | DegradationLatch reset | `MANTER` | Reset só authority 255 | Teste: 120 não reseta |
| W6.4 | CapGate sem S0 | `MANTER` | Deriva conservadora | Teste sem S0 → sem efeito |
| W6.5 | S0 CRC | `MANTER` | CRC inválido falha fechado | Teste CRC |
| W6.6 | Lyapunov CBF vs SelfField do agente | `MEDIR` | Documentar os dois SelfFields; não substituir um pelo outro | Doc + teste de cada um |
| W6.7 | Koopman `predict_steps` descartado (núcleo #1) | `LIGAR` | Pré-registro: `pred` entra na telemetria primeiro; política só se a telemetria fechar | Artefato; T0 intocado |
| W6.8 | Dreamer só 1ª amostra (núcleo #4) | `LIGAR` | Voto por energia / ensemble. Sem THRML/JAX no T0 | Imprint ≠ `samples.first()` |
| W6.9 | `epistemic_uncertainty` só escala passos (núcleo #15) | `LIGAR` | Incerteza alta → abster ou ponderar imprint. Nunca `Act` | Teste de abstenção |
| W6.10 | `observe_hierarchy` sem chamador (núcleo #5) | `LIGAR` | Chamar após RG no caminho que já calcula RG. Resultado negativo 2604.11011 no pré-registro | Chamador em `src/`; artefato Antes/Depois |
| W6.11 | `ProgressCurriculum` sem uso (núcleo #10) | `LIGAR` | Temperatura no `cycle` do daemon, pré-registro. Não no T0 | Struct deixa de ser órfã |
| W6.12 | Sono / `ascend_guarded` só testes (núcleo #14) | `LIGAR` | CLI `sleep` ou timer do daemon. Sem backprop. Sem SRC com SGD | Ciclo corre fora de `cargo test` |
| W6.13 | CognitiveBackbone só onda3 (núcleo #6) | `ISOLAR` | Feature lab + doc. Ligar no `ask` só com pré-registro próprio | Default `ask` inalterado até o gate |
| W6.14 | `Governor::spawn` não usado no bin (núcleo #2) | `CORRIGIR` | Ou o bin chama `Governor`, ou o spawn fica documentado como API não usada. Sem misturar LAN 72 B no T0 | Comentário = código |
| W6.15 | Comentário Wave/BAM no governor (núcleo #13) | `CORRIGIR` | Alinhar comentário ao que o bin instancia. Não ligar Wave só para o comentário | Comentário verdadeiro |
| W6.16 | Morphogenesis / crystallize só no daemon | `MEDIR` | Medir se a saída alimenta decisão. Se não, telemetria explícita | Artefato; agente não finge uso |
| W6.17 | Active inference no governor | `MANTER` | Já ligado. Não ligar G-ABD no agente antes de W4 | Ordem causal |
| W6.18 | `quasi_qi` laboratório salvo SHopMemory (núcleo #11) | `ISOLAR` | Manter explícito. Não reabrir cleanup single-factor | Doc + feature lab |
| W6.19 | `step_into` alloc / `0 µs` | `MEDIR` | Contar alloc em janela ociosa. Relato `NÃO CONFIRMADO` | Artefato; sem afrouxar piso |

Órgãos já ligados (Kuramoto, wave, Ising, certificado, FHRR, PLH, SHopMemory, S0, verdict): `MANTER` com teste de regressão. Não reescrever.

---

## 9. W7 — Formalização de borda

Depende de W2 (parser e corpus estáveis). Pré-registro obrigatório. `false_act = 0`. Sem reabrir F4.

| ID | Achado | Tipo | Ação | Pronto quando |
|---|---|---|---|---|
| W7.1 | GLiNER scaffold inglês | `LIGAR` | Sidecar `gliner2.5-multi-v1` Apache. Medir F1 pt-BR. Auth ≤ 120. Núcleo valida | Artefato; default do script atualizado só se o probe passar |
| W7.2 | Duckling BSD número/data | `LIGAR` | Sidecar para `2+2` / datas. Não para `capital` | `2+2` deixa de ser OOV cego; capital intacta |
| W7.3 | spaCy pt / UD Bosque | `ISOLAR` | Pacote share-alike separado, se W7.1 não bastar | Manifesto |
| W7.4 | RBAMR / RBAMR-News | `BLOQUEAR` até W0.12 | Sem LICENSE → não entra | LICENSE ou bloqueio |
| W7.5 | granite-4.2-3b / Qwen3.5 / SmolLM3 / Ministral | `LIGAR` | Sidecar formalizador ≤ 120. Gramática llguidance ou XGrammar = forma ≠ verdade. llama.cpp MIT processo separado | Probe: formaliza; núcleo abstém se invariante falhar |
| W7.6 | T-EMB / EmbedPort / FNV (núcleo #3, bordas #5, pacote #15) | `ISOLAR` | EmbedPort permanece opt-in `AETHER_EMBED`. Não default. Não reabre F4. Chat/recall default continuam alias+FHRR | Default sem embed; opt-in com teste `encode_refuse` |
| W7.7 | `text_to_phases` quádruplo | `CORRIGIR` | Um contrato de fase: FNV ledger, `symbol_phases` FHRR, sidecar embed opt-in. Sem quarto caminho silencioso | Doc + teste de cada caminho |
| W7.8 | GI-02 formalize NO-GO (`false_act` 5) | `MANTER` | Não promover | Artefato antigo intacto |
| W7.9 | LLM Qwen2.5 ablação precisão 0,147 | `MANTER` | Não declarar inteligência. Sidecar W7.5 não muda esse baseline sem nova medição | N/A honesto |

---

## 10. W8 — Modalidades e doadores sidecar

Depende de W7 (borda de texto estável) e W0 (licença). Feature já existe; falta chamador de produção. Default continua off.

| ID | Achado | Tipo | Ação | Pronto quando |
|---|---|---|---|---|
| W8.1 | T-OCR sem chamador (bordas #3) | `LIGAR` | Sidecar PP-OCRv6 Apache. Feature `ocr` + env. Off = erro honesto | Chat/CLI com flag: OCR → texto → W2. Sem flag: off |
| W8.2 | T-STT / VAD | `LIGAR` | whisper.cpp MIT + Silero MIT. granite-speech 5.0 Apache como alternativa medida. Parakeet: quarentena EU vs BR | WER em áudio pt-BR, artefato |
| W8.3 | T-TTS | `LIGAR` | Kokoro-82M Apache, vozes pt-BR. espeak-ng/Piper GPL só processo isolado | Áudio pt-BR; binário AETHER sem GPL |
| W8.4 | T-VIS | `LIGAR` | SigLIP2 + DINOv2 + RF-DETR nano Apache. DINOv3 e YOLO26 fora | Labels JSON; auth ≤ 120 |
| W8.5 | graph ingest de visão (bordas #11) | `LIGAR` | GraphEvent só com citação da fonte. Sem KnowledgeClaw NC | Claim visual sem fonte → abstain |
| W8.6 | T-SENSOR / HAPTIC / AR / ROBOT | `ISOLAR` | Manter stub + spawn. Atuação irreversível só 255. Sem hardware = `NOT_CERTIFIED` | Testes `agent_d*` + doc |
| W8.7 | T-CLIP | `MANTER` | Clipboard opt-in; default stdin | Gate clip |
| W8.8 | T-MCP com feature | `LIGAR` | Transporte real só com `mcp` + env. Sem feature = W3.7 | Call com feature |
| W8.9 | T-CODE generate | `ISOLAR` | Default stub. Qwen2.5-Coder-1.5B sidecar ≤ 120. 3B NC bloqueado | Default stub |
| W8.10 | T-Gemma / T-LLM | `ISOLAR` | Opt-in. Gemma terms. Sem T0 | Default template |
| W8.11 | Scripts Python acoplados (bordas #14) | `ISOLAR` | Sidecar de processo. Confirmar `embed_http.py`, `llm_sidecar.py`, ASR (`NÃO CONFIRMADO`) | Inventário de scripts |
| W8.12 | Wikidata `l2_wikidata.py` P27/P30, não P36 | `CORRIGIR` | Pipeline P36 para W2.2. Labels pt | Script gera capitais vigentes |
| W8.13 | OpenWordNet-PT | `LIGAR` | Aliases pt, CC-BY-4.0, atribuição | Alias `sede do governo` sem ConceptNet no CC0 |
| W8.14 | ConceptNet / ATOMIC / AMIE | `ISOLAR` | Share-alike/BY separados. AMIE minera regra ≤ 120 | Pacotes separados |
| W8.15 | CaDiCaL / Kissat / Z3 / cvc5 | `ISOLAR` | Oráculo externo de SAT/UNSAT. Sem crate no T0 | CLI oráculo; `n≤64` interno intacto |
| W8.16 | egg / egglog | `HITL` | Crate nova. Até lá, só spec | Sem mudança em `Cargo.lock` |
| W8.17 | ARC-AGI-2/3, re-arc, arc-dsl | `ISOLAR` | Avaliação N6 fora da biblioteca. Não promove N6 sozinho | Harness; `UNKNOWN ≠ GO` |
| W8.18 | hier_moe | `ISOLAR` | Sem caller api. Gate próprio antes de ligar | Default off |
| W8.19 | dashboard jobs / dec_view | `MANTER` | Hub humano. PolicyMemory para `dec.vega` se ainda `from_env` | Leitura PolicyMemory conferida |
| W8.20 | granite-docling, Qwen3-VL, granite-vision | `ISOLAR` | Quarentena de host 6 GB / pt não confirmado | Não default |
| W8.21 | ocrs, ort RC, candle, tract | `HITL` | Crate nova | Fora até HITL |
| W8.22 | runtimes llama.cpp, ONNX, sherpa-onnx | `LIGAR` | Processo sidecar, não crate | W8.1–W8.4 usam sidecar |

---

## 11. W9 — Laboratório, duplicações, GPU, LAN

Depende de W6 (núcleo honesto) e W8 (bordas). Não apagar laboratório sem lista.

| ID | Achado | Tipo | Ação | Pronto quando |
|---|---|---|---|---|
| W9.1 | Módulos mortos: persistency_search, s0_body, gpu_gate, fhrr_bam, transplant, sanction, sudoku_csp (núcleo #9) | `ISOLAR` | Feature lab ou `examples/`. Não apagar | Produção default não os chama; testes continuam |
| W9.2 | `core::noise` | `MEDIR` | Varrer `tests/` e `examples/`. Depois ISOLAR ou LIGAR | Status deixa de ser `NÃO CONFIRMADO` |
| W9.3 | knowledge_bridge SPSC 32 B morto | `ISOLAR` | Lab | Doc |
| W9.4 | byte_flow / continuous_loop / embodied / p2p / jepa_donor | `ISOLAR` | jepa = NO-GO no eixo. BLT não entra no T0 | Feature off |
| W9.5 | SAT/QUBO duplicado (LogicPipeline vs rota solve) | `CORRIGIR` | Um caminho canônico; o outro delega. Sem misturar `verdict/1` e `decision/1` | Mesma instância, mesmo veredito |
| W9.6 | RNG triplo | `CORRIGIR` | Contrato de stream: ChaCha8 reproduzível nos gates; SplitMix só semente; SiliconEntropy documentado | 5 seeds reproduzem |
| W9.7 | GPU fora de agent/api/bin | `ISOLAR` | Feature `gpu` + fallback CPU. Sem CUDA. Sem `target-cpu=native`. Sem GPU no `step_into`. Crate wgpu já no lock? senão HITL | Status GPU honesto |
| W9.8 | LAN não reauditada | `MEDIR` | Reauditar `platform/lan.rs` linha a linha. Manter porta distinta, sem `SO_REUSEADDR`, frame 72 B | Relatório; contrato intacto |
| W9.9 | `platform::s0_mmap` sem feature `mmap` | `CORRIGIR` | Alinha com W3.6 | Feature = código |
| W9.10 | `affinity` / `--pin-core` | `MANTER` | Opt-in | Doc |
| W9.11 | `core::ct` → risk_policy/shell | `MANTER` | Já na cadeia de risco | Teste |
| W9.12 | Transplante HV 205 átomos | `MANTER` | Não misturar com FHRR do agente | Doc |

---

## 12. W10 — HITL residual

Só depois de W0–W9. Cada item pede sanção pontual, mesmo com o `(255)` de intenção deste pedido.

| ID | Item | Por que HITL |
|---|---|---|
| W10.1 | Crate nova (`arc-swap`, `egg`, `ort`, solvers in-process) | Allowlist / `Cargo.lock` |
| W10.2 | Mudar `panic=abort` no release | Contrato de processo |
| W10.3 | Alterar layout S0 / LAN / verdict | Congelado |
| W10.4 | Reabrir F4, P6, N6, E1 | Gate congelado |
| W10.5 | Promover 120→255 | Só humano |
| W10.6 | Bump `1.0.0` | Só humano |
| W10.7 | Commit/push do pacote | Só quando o gestor pedir |

---

## 13. Matriz de cobertura — núcleo `56cf867d`

| Achado | Passo |
|---|---|
| 15 achados #1–#15 | W6.7, W6.14, W7.6, W6.8, W6.10, W6.13, W6.2, W6.1, W9.1–W9.2, W6.11, W6.18, W4.6, W6.15, W6.12, W6.9 |
| Tabela 1.1 módulos L/P/T/M | W6 manter ligados; W9 isolar T/M; W8 modalidades |
| Disjuntores 1.2 | W6.1–W6.6, W4.13 |
| Mutex/alloc/I/O 1.3 | W4, W6.19 |
| Duplicações 1.4 | W7.7, W9.5, W9.6; autoridade u8 `MANTER` |
| Cadeias 1.6 | Testes de regressão em cada onda |
| `0 µs` / JIT / alloc | W6.19 `MEDIR` |

## 14. Matriz de cobertura — bordas `226f60a7`

| Achado | Passo |
|---|---|
| 15 achados #1–#15 | W5.1, W5.2, W8.1–W8.6, W3.6, W7.6, W1.5, W3.7, W1.2, W2.7, W3.4, W8.5, W3.8, W4.5, W8.11, W4.10 |
| Portas 2.1 | W5 MoE; W4.5 ToolAgent; W2 parser; W7 LLM/GLiNER; W8 modalidades; W4.10–12 rede/shell/research; W1 memória; W9.8 LAN; W8.19 dashboard |
| Especialistas 2.2 | W2 fato; W5 learn; Memory com filtro W2.4 |
| Memória 2.4 | W1.3–W1.6, W2.6, W5.2 |

## 15. Matriz de cobertura — pacote `f10c5600`

| Achado | Passo |
|---|---|
| 15 atritos #1–#15 | W4.1, W4.5, W2.6, W2.5, W2.4, W4.4, W4.2, W2.10+W3.3, W4.8, W4.7, W4.9, W3.1, W3.5, W3.2, W7.6 |
| Rota A | W3.10–W3.14, W2.1, W1.1, W2.3, W6.1 |
| Rota B | W1.1–W1.4, W2, W4.4–W4.5, W2.9 |
| Rota C | W2.10, W3.3 |
| Causas 3.5 + medidas | W2, W1, W3.10, W6.3 |
| Sete verificações 3.6 | W3.2, W4, W5, W3.13 |
| Seção 0 correções 1–8 | W2.2, W2.3, W1.1, W2.1, W1.3–W1.4, W3.6, W3.7, W3.10 |

## 16. Matriz de cobertura — doadores `b8181771`

| Bloco | Passo |
|---|---|
| 4.1 medições NO-GO | W0.13, W7.8, W7.9, W0.14 |
| 4.2–4.3 embed/rerank | W0.13, W7.6; jina `BLOQUEAR` W0.3 |
| 4.4 extração | W7.1–W7.4, W0.11 |
| 4.5–4.7 LLM/coder/MoE | W7.5, W8.9, W0.5; MiniCPM/LFM2/OLMoE sem pt = `ISOLAR` |
| 4.8–4.10 fala/visão | W8.1–W8.4, W0.6–W0.8 |
| 4.11 solvers/ARC | W8.15–W8.17, W0.4 E-Stitch |
| 4.12 conhecimento | W8.12–W8.14, W2.2 |
| 4.13 runtimes | W8.22, W8.21 HITL |
| 4.14 top 8 | Wikidata W8.12; WordNet W8.13; GLiNER W7.1; CaDiCaL W8.15; granite W7.5; ARC W8.17; mLateOn **não** reabre F4; Silero+Whisper+Kokoro W8.2–W8.3 |
| 4.15 cuidados | W0 inteiro |
| Defaults NC dos scripts | W0.1–W0.2 |
| LICENSE não reaberto | W0.12 |

Nenhum achado das seções 0–4 e 8 fica sem passo.

---

## 17. Critério de pronto do ciclo

O ciclo fecha quando:

1. Cada ID W0–W9 tem artefato (teste, JSON em `target/` ou `data/`, ou doc de `MANTER`/`BLOQUEAR`).
2. As perguntas medidas da seção 0 passam: `brasil`/`Brasil`; França/Portugal com corpus; Atlântida abstém; chat e `/agent` com o mesmo `propose` em auth 120; chat não regrava a resposta como fato; `2+2` não é tratado como capital.
3. F4, P6, E1, N6, pisos G1–G7 intactos.
4. Nenhum doador vermelho no default.
5. `cargo` pesado só em fila serial, janela ociosa.

W10 não é necessário para declarar o inventário fechado em código; é a lista do que continua humano.

## 18. Primeiro passo executável

**W0.1 + W0.2** (defaults NC dos scripts F4) e, em seguida, **W1.1** (chat deixa de `act` com auth 120).

A implementação **não** começa neste turno. O gestor pediu o plano. Executar W0 exige ordem explícita de começar.

Sem commit, sem push, sem edição de `.env`, sem gravar `authority 255`.
