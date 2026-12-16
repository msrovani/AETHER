# Relatório de Auditoria Completa — AETHER

**Data da auditoria:** 2026-12-15/16  
**Modo:** somente leitura (nenhum código, teste, build ou arquivo existente foi alterado durante a auditoria)  
**Escopo:** auditoria estática, adversarial e finalística do repositório `C:\Users\msrov\Documents\AETHER`  
**Estado do working tree na auditoria:** alterações não versionadas do usuário em `docs/BACKLOG_2026-12-15.md`, `src/agent/mod.rs`, `src/api/mod.rs`, `src/bin/aether_governor.rs`, `src/platform/mod.rs`, `src/platform/s0_mmap.rs`, `tests/s0_mmap_spsc_gate.rs`, `tools/embed_server.py`, além de novos `src/platform/priority.rs` e `tools/embed_probe.py`. Nenhum desses arquivos foi modificado por esta auditoria.

> **Nota de modo:** este documento foi criado a pedido explícito do usuário para registrar o relatório e o plano. A auditoria em si foi somente leitura: nenhum `cargo build/test/run` foi executado, `target/` não foi tocado e `.env` não foi lido. O ritual obrigatório do `neural-sgdb` (`aether-sgdb context`) não pôde ser executado porque não havia binário pré-compilado e `cargo run` escreveria artefatos; também não houve `put` de decisões no SGDB. Onde há comportamento dinâmico, ele é inferido estaticamente e está marcado como tal.

---

# 1. Bússola Finalística & Premissas Mandatórias

## 1.1 Leis desta auditoria

1. **O núcleo não decide.** O AETHER devolve fase, energia, evidência, postura e veredito derivado; o host decide o que entra no prompt e o que executa.
2. **Memória é dado, nunca instrução.** Texto de memória, tool ou peer não pode virar ordem de sistema.
3. **Escopo não vaza.** `(organism, run, app)` é fronteira dura.
4. **Autoridade é server-authored.** Corpo, texto ou peer podem **baixar** autoridade; nunca **conceder** `200/255`. `255` só com segredo HITL verificado pelo servidor (`x-aether-hitl`).
5. **Sem evidência, abstenha-se.** `Abstain` é resposta correta; inventar `Act` é falha finalística.
6. **Probe exploratório não é gate.** Só promove claim o que passou por critério congelado e artefato durável.
7. **Política ≠ fato.** `PolicyMemory` guarda regras de comportamento; `Fact` guarda fatos objetivos.
8. **T0 é envelope, não benchmark universal.** `0 B` em `step_into`, working set `<= 1,25 MB`, período de 10 ms são restrições de contrato.
9. **Dependência nova exige allowlist auditada + sanção HITL.** Os buckets `crypto`, `embed`, `mmap` e `sandbox` estão vazios no allowlist atual.
10. **Versão `1.0.0` só com sanção HITL.** A linha permanece `0.9.x` sem liberação humana explícita.

## 1.2 Respostas finalísticas

**Qual é o fim do AETHER?** Ser um **coprocessador epistêmico confiável** — “pós-token”, contínuo e verificável — que oferece propriocepção (`S0`/postura), decisão disciplinada (`Abstain/Cite/Propose/Act`), evidência certificada e recusas honestas para uma borda LLM/agente. Não é um chatbot, nem um LLM, nem um oráculo que assina o que o cliente afirmou sobre si mesmo.

**O que faz o sistema falhar finalisticamente?** Não é a ausência de features; é **conceder confiança que o servidor não verificou**:
- emitir `Act`/recibo assinado a partir de autoridade declarada no corpo;
- transformar certificado público de quadro em prova de evidência do cliente;
- deixar o cliente contornar HITL;
- ter memória/execução insegura ou não determinística;
- declarar “feito” um gate que não roda na plataforma de CI;
- depender de crate vulnerável no lock enquanto o CI de auditoria está verde.

**Quem consome?** A borda `aether-api` (LLM/app/agente), o `aether-agent` (planner/executor/tools), o governador `aether-governor` (produtor dos contratos `S0`/frame) e consumidores externos que confiam nos recibos `receipt_mac`/`receipt_v2`.

**Critério de sucesso finalístico:** para todo caminho alcançável, `Act` e efeito liberado implicam autoridade **derivada no servidor**, certificado fresco **observado pelo servidor**, evidência ligada à pergunta/artefato e HITL quando irreversível; qualquer desvio deve virar `Abstain`/`Propose`/erro explícito, nunca recibo assinado.

## 1.3 Foco declarado

Priorizei os caminhos que atravessam a fronteira de confiança: `verdict_route`, `decision_route`, `remember/forget`, `SharedFrame`, receipts, ferramentas de execução (`shell`, `code`, `mcp`), paralelismo do listener e o gate de dependências/CI. Os módulos de pesquisa/GPU/dashboard e a maior parte dos testes não foram lidos integralmente; não emito veredito sobre eles.

---

# 2. Manifesto de Cobertura Real

Inventário inicial do repositório: **211 arquivos-fonte (`~95.150` linhas), 161 arquivos de teste (`~35.007` linhas), 11 benches, 183 documentos, 116 arquivos em `tools/`**. A leitura foi **dirigida e parcial**, não exaustiva.

## 2.1 Lidos integralmente ou quase integralmente

- **Documentos/contratos:** `Cargo.toml`, `README.md`, `docs/DEPENDENCY_POLICY.md`, `docs/AI_RULES_REVISION_2026-12-14.md`, `docs/BACKLOG_2026-12-15.md`, `docs/ADR_AGENT.md`, `docs/T0_ENVELOPE.md`, `docs/PESQUISA_VERIFY200_LIT.md`, `.github/workflows/ci.yml`, `data/dependency_allowlist.json`, `tools/deps_gate.py`, `.gitignore`.
- **Fonte:** `src/lib.rs`, `src/platform/s0_mmap.rs`, `src/core/spsc_ring.rs`, `src/json.rs`, `src/agent/tools/shell.rs`, `src/platform/priority.rs`, `src/core/verdict.rs`, `src/agent/executor.rs`, `src/agent/backend.rs`, `src/agent/tools/fs.rs`, `src/agent/tools/http.rs`, `src/platform/mod.rs`, `src/agent/planner.rs`, `src/agent/registry.rs`, `src/agent/risk_policy.rs`, `src/agent/tools/mcp.rs` (até ~300), `src/core/authority.rs`, `src/bin/aether_api.rs`, `tests/s0_mmap_spsc_gate.rs`.
- **Leitura quase integral:** `src/api/decision_port.rs` (1–876, com pequena lacuna intermediária 420–479) e `src/knowledge/sgdb/transport.rs` (trechos extensos 780–1247), `src/knowledge/sgdb/wire.rs` (1–220).

## 2.2 Lidos parcialmente / por amostragem dirigida

- `src/api/mod.rs` (**4.103 linhas**): li extensivamente rotas, autenticação/HITL, `remember/forget`, `verdict_route`, `decision_route`, receipts, listener, `posture_view`, `s0_json_fields`, parsers e helpers de teste; **não li o arquivo inteiro**.
- `src/agent/mod.rs` (600–799 + diff não versionado), `src/agent/tools/mod.rs` (505–556), `src/agent/mcp_client.rs` (100–379), `src/agent/tool.rs` (1–120, 750–795), `src/core/capgate.rs` (1–164, 255–334), `src/bin/aether_governor.rs` (235–409 + diff), `src/agent/tools/code/small_lm.rs` (40–169), `src/agent/tools/code/generate.rs` (70–209), `src/agent/provisional/*` (parcial), helpers de streaming/testes em `src/api/mod.rs`.
- `ARCHITECTURE.md` (1–260), `docs/EXTERNAL_API.md` (trechos 530–727 e buscas por `authority`/`forget`), `Cargo.lock` (versões relevantes extraídas por script, não linha a linha).
- Arquivos não versionados do usuário foram apenas identificados/inspecionados, nunca alterados: `src/platform/priority.rs`, `tools/embed_probe.py`, `tools/embed_server.py`, além dos diffs em `src/agent/mod.rs`, `src/api/mod.rs`, `src/bin/aether_governor.rs`, `src/platform/mod.rs`, `src/platform/s0_mmap.rs`, `tests/s0_mmap_spsc_gate.rs`, `docs/BACKLOG_2026-12-15.md`.

## 2.3 Não lidos / fora de escopo declarado

- Restante dos ~211 fontes e ~161 testes, incluindo GPU (`wgpu`), dashboard (`eframe/egui`), maioria de `core/*` numérico/físico, `quasi_qi`, módulos de pesquisa/OCR/speech/vision, benches, a maior parte dos 116 arquivos de `tools/` e documentação histórica.
- `.env` **não foi lido de propósito** (pode conter segredos).
- Nenhum teste, build, benchmark, Miri, ASan/TSan, `cargo-audit` ou `aether-sgdb context` foi executado.
- `tools/embed_probe.py` e o restante de `tools/embed_server.py` não foram auditados linha a linha; o diff foi reconhecido apenas como trabalho não versionado do usuário.

## 2.4 Estado do working tree observado

`git status --short` mostrou alterações não versionadas em:
`docs/BACKLOG_2026-12-15.md`, `src/agent/mod.rs`, `src/api/mod.rs`, `src/bin/aether_governor.rs`, `src/platform/mod.rs`, `src/platform/s0_mmap.rs`, `tests/s0_mmap_spsc_gate.rs`, `tools/embed_server.py`, e arquivos novos `src/platform/priority.rs`, `tools/embed_probe.py`. **Nenhuma foi modificada por esta auditoria.**

---

# 3. Dúvidas, Premissas Inferidas e Pontos de Baixa Confiança

1. **Ritual SGDB bloqueado.** Não encontrei binário pré-compilado de `aether-sgdb` em `target/release`/`target/debug`; `cargo run --bin aether-sgdb -- context ...` escreveria artefatos. Portanto a consulta obrigatória de memória durável **não foi feita** e não há citação de `key` do SGDB neste relatório. A CLI `--mock` não substituiria memória real.
2. **Premissa finalística inferida.** O “fim” descrito na seção 1 foi reconstruído de `README`, `docs/ADR_AGENT.md`, `docs/AI_RULES_REVISION_2026-12-14.md`, `docs/T0_ENVELOPE.md`, `docs/EXTERNAL_API.md` e contratos do código; não houve confirmação oral do dono do projeto.
3. **Inferência estática de CI.** A falha do teste `s0_mmap_spsc_gate` no Ubuntu é inferida pela combinação `cfg(all(feature="m2", feature="m5"))` + stubs `#[cfg(not(windows))]` + `assert_eq!(reader.read(), Some(frame1))`. Não executei `cargo test` para confirmar.
4. **UB de `SharedFrame`.** Em termos da máquina abstrata Rust, cópia `ptr::copy_nonoverlapping` concorrente com leitura/escrita não atômica em memória compartilhada é data race/UB, independentemente do hardware Windows. A corrupção observável depende do escalonamento; a existência da UB não depende.
5. **Intenção do `verdict_route`.** Os comentários dizem que “abaixo de 255 a rota continua oráculo sobre o mandato declarado”. Isso pode ter sido intencional para consulta local. Ainda assim, o código emite **recibo assinado** e `effect_allowed:true` para autoridade declarada `128/200` usando `cert_digest` público; se algum consumidor trata o recibo como atestação do servidor, há quebra crítica de confiança. Se o recibo é explicitamente “declarado pelo cliente”, falta separar semanticamente isso no contrato e na assinatura. Mantenho a classificação crítica com essa ressalva.
6. **`serde_json` no lock.** Confirmei on-line em 2026-12-15 que `1.0.154` está nas faixas afetadas de RUSTSEC-2026-0650, -0649 e -0659. A exploração do stack overflow via `DecisionRequest.questions: serde_json::Value` é plausível, mas não foi reproduzida dinamicamente; depende de stack da thread/forma do payload. Os avisos -0649/-0659 dependem de usos específicos (`RawValue` e `Map<bool, ...>`) cuja presença no código alcançável não foi confirmada.
7. **Cobertura.** Não concluo nada sobre módulos não lidos; em particular, não afirmo que o núcleo físico/algorítmico esteja correto ou incorreto além do que citei.
8. **Baixa confiança / não verificado:** comportamento exato de `aether_api` com `.env`; se algum teste existente cobre `receipt_v2` concorrente; se `AETHER_MCP`/`AETHER_CODE_GENERATE` estão ligados em alguma implantação real; se `src/platform/priority.rs` será commitado com revisão de unsafe.

---

# 4. Panorama Executivo — Scorecard

| # | Área | Status | Principal risco alcançável | Maior ganho |
|---|---|---|---|---|
| 1 | Arquitetura, topologia, convergência finalística e código morto | **ATENÇÃO** | Autoridade interpretada em vários pontos com regras divergentes; `SharedFrame`/B7 anunciado como “feito” mas a API ainda lê arquivo; ferramenta MCP stub pode fingir sucesso | Um único resolvedor server-side de autoridade/evidência e remoção de caminhos “proxy” que retornam sucesso |
| 2 | Algoritmo central, correção, determinismo e invariantes | **ATENÇÃO** | `effective_authority` aceita `declared_authority` do corpo até 200 quando há certificado; cadeias “independentes” são identidades fornecidas pelo cliente | Regra explícita: autoridade efetiva só sobe por prova server-side; entradas do corpo são teto, nunca fonte |
| 3 | Performance, memória e hot paths | **ATENÇÃO** | `fs.read` lê arquivo inteiro antes de truncar; spawns Python sem timeout/cap; `receipt_v2` gera processo/file por request; busy-loop de `accept` | Limites duros de memória/tempo e reutilização/remoção de trabalho síncrono desnecessário |
| 4 | Concorrência, sincronização e ciclo de vida | **CRÍTICO** | `SharedFrame` com data race/UB e reset de sequência; `receipt_v2` corre em arquivo temporário compartilhado e falha no Unix após o primeiro pedido | Seqlock com acessos atômicos + arquivo/signature por request ou remoção da corrida |
| 5 | Isolamento, fluxo de taint e `unsafe` | **CRÍTICO** | Corpo declara `authority=200/128` + cert público e obtém `Act`/recibo assinado; `remember/forget` sem HITL quando auth desligada; lista de exceções `unsafe` divergente | Fechar a fronteira de autoridade e tornar HITL fail-closed; alinhar allowlist de `unsafe` |
| 6 | Resiliência, erros e observabilidade | **ATENÇÃO** | `Err(_) => continue` em `accept`; erro de `undo_backend.recover()` descartado; `spawn_and_wait` pode bloquear no `stdin` antes do timeout; outbox Windows com janela de perda | Falha explícita, logada e com recuperação atômica; timeouts que cobrem também escrita de stdin |
| 7 | Testes, property-based e verificabilidade | **CRÍTICO** | Gate novo falha no Linux por falta de `cfg(windows)`; lock com `serde_json 1.0.154` vulnerável; `deps_gate.py` só olha dependências diretas; sem Miri/ASan/fuzz no CI | Gate multiplataforma correto + lock atualizado + auditoria transitiva + suíte de propriedades/fuzz |

---

# 5. Achados por Área

Formato: severidade, local, citação literal representativa, alcançabilidade, causa raiz, impacto no fim do projeto e correção mínima aderente às premissas.

## 5.1 Área 1 — Arquitetura, topologia, convergência finalística e código morto

**A1-1 [ALTO] Fragmentação da regra de autoridade em quatro lugares.**
- **Arquivo/linha:** `src/api/mod.rs:3049`, `src/api/mod.rs:3246-3257`, `src/api/decision_port.rs:259-263`, `src/api/mod.rs:1608-1624`, `src/api/mod.rs:1775-1779`.
- **Trechos:** `let authority = req.authority.unwrap_or(0);` (`mod.rs:3049`); `let mut effective = if has_cert { spec.declared_authority.min(AUTH_VERIFIED) } else { spec.declared_authority.min(AUTH_TETHERED) };` (`decision_port.rs:259-263`).
- **Alcançabilidade:** todas as rotas HTTP são alcançáveis; com auth desligada (`ApiConfig::default` tem `token: None`) ou com qualquer token válido, o corpo chega a essas funções.
- **Causa raiz:** a mesma escada `96/120/128/200/255` é interpretada localmente por rota, com regras distintas; não há uma função única “derive authority from server evidence”.
- **Impacto finalístico:** contradiz a lei “autoridade é server-authored”; um cliente consegue estados de confiança que o servidor não verificou, e cada rota testa um subconjunto diferente da lei.
- **Correção mínima:** centralizar um `ServerAuthority`/`EvidenceResolver` que receba sujeito autenticado, certificado observado e evidência **server-side**, devolvendo autoridade efetiva e capacidades; nenhuma rota deve ler `authority` do corpo para conceder `Act`, `effective_authority >= 128` ou recibo liberado. Testes de tabela para todas as rotas.

**A1-2 [DÍVIDA TÉCNICA] `SharedFrame`/B7 está pela metade: escritor novo, consumidor ausente, stub silencioso no não-Windows.**
- **Arquivo/linha:** `src/platform/s0_mmap.rs:206-287`, `src/platform/s0_mmap.rs:315-370`, `src/api/mod.rs:1265-1278`, `docs/BACKLOG_2026-12-15.md` (linha B7, “FEITO (writer) ... Consumo pela API ainda lê o arquivo (follow-up)”).
- **Trechos:** `let frame = crate::platform::state_bridge::read_shared(&state_path)...` (`mod.rs:1265`); `#[cfg(not(windows))] { let _ = name; Ok(Self {}) }` (`s0_mmap.rs:257-260`).
- **Alcançabilidade:** `aether_governor` cria `SharedFrameWriter` em `src/bin/aether_governor.rs:258`; `posture_view` continua lendo arquivo.
- **Causa raiz:** entrega incremental do B7 sem plugar o leitor na borda; o stub não-Windows devolve sucesso falso para não falhar compilação.
- **Impacto finalístico:** o ganho prometido de publicação sem syscall no hot path não chega ao consumidor; nas plataformas não-Windows o contrato “Ok” mascara ausência de implementação e gera falso verde.
- **Correção mínima:** ou plugar `SharedFrameReader` no `posture_view` para o frame v2, ou remover o caminho não consumido e manter explicitamente o arquivo como fonte; no não-Windows retornar `Err(ErrorKind::Unsupported)` em vez de `Ok` vazio e gatear o teste por `cfg(windows)`. Não apagar código sem decisão explícita — o relatório registra o débito.

**A1-3 [ALTO] `mcp.call` retorna sucesso “proxy” sem transporte no build padrão.**
- **Arquivo/linha:** `src/agent/tools/mcp.rs:132-169`, `Cargo.toml:60`, `Cargo.toml:118`.
- **Trecho:** `other => format!("mcp.ok name={other} mode=typed_stub"),` (`mcp.rs:150`) e retorno `Ok(ToolOutcome { claims: vec![Claim::new(name, "mcp.call", "authorized", 1.0, ...` (`mcp.rs:152-161`).
- **Alcançabilidade:** `McpCallTool` está sempre no registro padrão (`tools/mod.rs:533`); a feature `mcp` não está em `default = [...]` (`Cargo.toml:60`) e `mcp = []` (`Cargo.toml:118`). Sem `mcp`/`AETHER_MCP`, `call_real` nem é compilado ou retorna `None`.
- **Causa raiz:** stub de autorização foi tratado como resultado de tool bem-sucedida, com claim `authorized` e confiança `1.0`, sem distinguir “política permitiu” de “operação executada”.
- **Impacto finalístico:** anti-placebo: o agente pode considerar `mcp.call`/`memory.write` executado quando nada foi escrito/lido; `SuccessCriteria` que olha claim pode dar tarefa por concluída. A autoridade 96 limita promoção, mas não impede o falso estado observado.
- **Correção mínima:** se o transporte não existe, devolver `ToolError::Unsupported`/`Abstain` sem claim de sucesso; se for apenas proxy de política, renomear relação para `mcp.policy_checked` e nunca produzir `mcp.call=authorized`.

## 5.2 Área 2 — Algoritmo central, correção, determinismo e invariantes

**A2-1 [ALTO] `decision_port` eleva autoridade pelo corpo e aceita “cadeias independentes” declaradas pelo cliente.**
- **Arquivo/linha:** `src/api/decision_port.rs:169-173`, `src/api/decision_port.rs:248-269`, `src/api/decision_port.rs:533-553`, `src/api/decision_port.rs:555-623`.
- **Trechos:** `let has_cert = spec.cert_digest.as_deref().is_some_and(|d| self.fresh_certs.contains(d));` (`169-172`); `let mut effective = if has_cert { spec.declared_authority.min(AUTH_VERIFIED) } else { ... };` (`259-263`); `let chains = if has_cert { spec.independent_chains().max(1) } else { 0 };` (`254-258`).
- **Alcançabilidade:** `POST /v1/aether/decision`; o body `questions` é `serde_json::Value` e `QuestionSpec::parse` lê `authority`, `cert_digest` e `evidence_chains` diretamente do JSON (`555-623`). O digest público de `/v1/aether/s0-snapshot` é incluído em `fresh_certs` (`api/mod.rs:3254-3257`, `1018`, `1313`, `1333`).
- **Causa raiz:** com certificado fresco, o teto `spec.declared_authority.min(AUTH_VERIFIED)` usa a autoridade declarada como se fosse prova; o único crivo extra para `128` usa identidades `{root, source}` também fornecidas pelo corpo. `200` pula até esse crivo (`if effective == AUTH_CORROBORATED` só trata 128).
- **Impacto finalístico:** um pedido com `cert_digest` público e `authority:200` obtém `effective_authority:200` e `verdict=Act` para efeito reversível; a resposta ainda mostra `cap_mask` limitada pelo sujeito `120`, criando estado dividido (“Act” epistêmico com sujeito não verificado).
- **Correção mínima:** não ler autoridade/cadeias do corpo para subir acima de `AUTH_TETHERED`; derivar `128/200` apenas de registro/proveniência server-side (ex.: certificado + evidência persistida e assinada pelo servidor). `declared_authority` deve ser apenas diagnóstico. Adicionar teste que rejeita `authority:200` + cert público.

**A2-2 [MÉDIO] Dois parsers JSON com semânticas divergentes em chaves duplicadas e reparse do mesmo corpo.**
- **Arquivo/linha:** `src/json.rs:104`, `src/api/mod.rs:3212-3214`, `src/api/mod.rs:3309-3314`.
- **Trechos:** o parser caseiro `Json::get` retorna a **primeira** ocorrência (`json.rs:104` — busca linear e retorna `Some` no primeiro par); `decision_route` usa `serde_json::from_slice::<DecisionRequest>(body)` (`3214`) e depois `reset_degradation_requested(body)` reparseia com `parse_json` caseiro (`3310`). Para chaves duplicadas, `serde_json` normalmente resolve pela última ocorrência em mapa/struct, enquanto o parser caseiro resolve pela primeira.
- **Alcançabilidade:** rota `/v1/aether/decision`; o efeito de `reset_degradation` só ocorre com HITL (`3266-3268`), mas validações/leituras de campos em outras rotas que usam `Json` podem divergir de rotas `serde`.
- **Causa raiz:** convivência de dois contratos JSON sem normalização/rejeição de duplicatas; reparse desnecessário cria dois pontos de verdade.
- **Impacto finalístico:** determinismo/contrato: dois consumidores ou duas rotas interpretam o mesmo corpo de forma diferente; superfície para bypass de validação e custo extra de parse no hot path.
- **Correção mínima:** um único parser de entrada por requisição (serde para rotas com contrato, ou parser único com rejeição de chaves duplicadas); incorporar `reset_degradation` ao struct de request com `#[serde(default)]` e eliminar o segundo parse.

## 5.3 Área 3 — Performance, memória e hot paths

**A3-1 [ALTO] `fs.read` carrega arquivo inteiro sem teto antes de truncar; spawns Python de código sem timeout/cap e com dado em `argv`.**
- **Arquivo/linha:** `src/agent/tools/fs.rs:142-145`, `src/agent/tools/code/small_lm.rs:66-71`, `src/agent/tools/code/generate.rs:106-110`, `src/agent/backend.rs:4-6` (contrato “dado do chamador nunca em argv”).
- **Trechos:** `let bytes = std::fs::read(&path)...` seguido de `let preview: String = text.chars().take(2_048).collect();` (`fs.rs:143-145`); `Command::new("python").arg(&script).arg(brief)...output()` (`small_lm.rs:66-71`); `Command::new("python").arg(&script).arg(raw).output()` (`generate.rs:106-110`).
- **Alcançabilidade:** `FsReadTool` está no registro padrão (`tools/mod.rs:530`), com sandbox default `target/aether_sandbox`; `CodeLmTool`/`CodeGenerateTool` também são registradas (`tools/mod.rs:549-554`), dependendo de env/modo para live/small_lm.
- **Causa raiz:** truncamento aplicado depois da leitura integral (`fs.read`); invocação direta de `std::process::Command::output()` sem usar o backend seguro (`run_backend_full`), sem timeout, sem cap de stdout e passando query/brief como argumento.
- **Impacto finalístico:** OOM/DoS por arquivo grande na sandbox; processo Python travado bloqueia worker/executor sem timeout; segredo/consulta aparece em linha de comando/process listing; viola a política de backend e reduz previsibilidade do agente.
- **Correção mínima:** em `fs.read`, abrir arquivo e usar `take(MAX_READ + 1)` com rejeição/truncamento explícito; em `small_lm`/`generate`, migrar para `BackendRun` com `stdin_data` (ou arquivo temporário), `timeout_ms`, `max_stdout`, `env_allow` e cwd sandbox; rejeitar saída acima do cap.

**A3-2 [MÉDIO] `receipt_v2` cria arquivo e processo `openssl` síncrono por veredito, com caminho fixo por PID.**
- **Arquivo/linha:** `src/api/mod.rs:2864-2912`.
- **Trecho:** `let dir = std::env::temp_dir().join(format!("aether-hitl-{}", std::process::id()));` (`2884`) e `std::fs::write(&data_path, canonical.as_bytes()).ok()?;` (`2893`).
- **Alcançabilidade:** qualquer `verdict_route` com `effect_ok` e `AETHER_HITL_SIGNING_KEY` configurado; concorrência de requests multiplica custo e disputa o mesmo arquivo.
- **Causa raiz:** assinatura síncrona via CLI externa, usando um único arquivo canônico por processo; não há cache de chave/processo nem nome único.
- **Impacto finalístico:** latência e falha de assinatura sob carga; além da correção (A4-2), o caminho quente do veredito depende de filesystem temporário e de `openssl` externo.
- **Correção mínima:** diretório 0700 criado uma vez; arquivo único por requisição (`create_new`/contador atômico) e cleanup garantido; idealmente assinatura em processo com biblioteca já allowlisted, se houver, ou documentar o custo e limitar concorrência.

## 5.4 Área 4 — Concorrência, sincronização e ciclo de vida

**A4-1 [CRÍTICO] `SharedFrame` tem data race/UB, reset de seqlock em reabertura e invariante de escritor único não aplicada.**
- **Arquivo/linha:** `src/platform/s0_mmap.rs:225-255`, `265-285`, `341-364`, `219-221`, `309-311`.
- **Trechos:** `std::ptr::copy_nonoverlapping(frame.as_ptr(), self.ptr.add(SHARED_FRAME_OFFSET), frame.len())` (`274-278`); `std::ptr::copy_nonoverlapping(self.ptr.add(SHARED_FRAME_OFFSET), out.as_mut_ptr(), out.len())` (`354-358`); `seq.store(0, Ordering::Release)` em `create` (`251-253`); `unsafe impl Send for SharedFrameWriter {}` (`221`); `unsafe impl Send/Sync for SharedFrameReader`.
- **Alcançabilidade:** `aether_governor` chama `SharedFrameWriter::create(SHARED_FRAME_NAME)` (`governor.rs:258`) a cada processo/execução; o teste cria writer/reader; não há token/`CreateFileMappingW` exclusivo para impedir segundo criador. Leitor pode ser aberto por qualquer processo com `OpenFileMappingW`.
- **Causa raiz:** seqlock implementado com `AtomicU64` apenas na sequência, mas os 112 bytes de dados são copiados com operações não atômicas; em Rust, acesso concorrente não sincronizado é data race. `create` sempre zera a sequência mesmo quando o segmento já existe e há leitores; nada impede dois escritores.
- **Impacto finalístico:** corrupção de frame/postura ou UB; quebra o contrato de propriocepção confiável e pode gerar decisões sobre `S0` rasgado. Falha de segurança de memória no único módulo `unsafe` de plataforma.
- **Correção mínima:** representar dados como átomos (ex.: `[AtomicU8; 112]`/`AtomicU64` alinhados) e publicar/ler com `Relaxed`/`Acquire`/`Release` conforme receita de seqlock; ou proteger com lock do SO; não resetar `seq` em `create` se já existe; impor escritor único via handle exclusivo/nome por sessão; remover `Send/Sync` inseguros ou justificar com sincronização real.

**A4-2 [ALTO] `receipt_v2` falha no Unix após a primeira assinatura e corre em arquivo compartilhado entre requests concorrentes.**
- **Arquivo/linha:** `src/api/mod.rs:2884-2912`.
- **Trecho:** `std::fs::DirBuilder::new().mode(0o700).create(&dir).ok()?;` (`2888`, Unix) e `let _ = std::fs::remove_file(&data_path);` (`2912`, remove só `canonical.bin`, nunca `dir`).
- **Alcançabilidade:** `receipt_v2` chamado em `verdict_route` quando `effect_ok` e `AETHER_HITL_SIGNING_KEY` definido (`3161-3172`). No Unix, na segunda requisição do mesmo PID, `create(&dir)` falha com `AlreadyExists`, `.ok()?` retorna `None`: `receipt_sig` passa a ser `null` para sempre. Em qualquer plataforma, dois requests concorrentes escrevem/lêem/apagam o mesmo `canonical.bin`: a assinatura pode cobrir o canônico do outro request ou a leitura pode falhar.
- **Causa raiz:** diretório fixo por PID e arquivo fixo, ciclo de vida incorreto.
- **Impacto finalístico:** recibos v2 ausentes/inválidos justamente no caminho de sanção; sob concorrência, assinatura não corresponde ao veredito, quebrando auditabilidade.
- **Correção mínima:** criar diretório com `create_dir_all` e ajustar permissões (ou criar 0700 apenas se não existir), arquivo único por chamada (`canonical-<atomic>.bin` com `create_new`), cleanup no fim; teste concorrente que valida assinatura de cada resposta contra seu canônico.

**A4-3 [MÉDIO] Listener pode entrar em busy-loop e `conns` usa `Relaxed` em check-then-inc.**
- **Arquivo/linha:** `src/api/mod.rs:652-680`.
- **Trecho:** `Err(_) => continue,` (`678`); `let cur = conns.load(Relaxed); ... conns.fetch_add(1, Relaxed);` (`655-663`).
- **Alcançabilidade:** erro persistente de `accept` (ex.: `EMFILE`, descritor esgotado, erro de socket) faz o loop girar sem sleep/log; carga concorrente pode ultrapassar levemente `max_conns`.
- **Causa raiz:** tratamento de erro de `accept` como transitório sem backoff; contador atômico sem CAS para reservar vaga.
- **Impacto finalístico:** CPU 100% e ausência de observabilidade sob falha de recurso; pressão de conexões acima do teto.
- **Correção mínima:** logar/contar erro e aplicar backoff curto; usar `fetch_update`/CAS para reservar `max_conns` (ou `compare_exchange`) e decremento garantido em todos os caminhos.

## 5.5 Área 5 — Isolamento, fluxo de taint e `unsafe`

**A5-1 [CRÍTICO] `verdict_route` assina autoridade/efeito declarados pelo cliente usando `cert_digest` público.**
- **Arquivo/linha:** `src/api/mod.rs:1018`, `1305-1334` (`cert_digest` em `s0_json_fields`), `3049`, `3054`, `3102-3105`, `3137-3142`, `3145-3172`; `src/core/verdict.rs:225-235`, `244-254`.
- **Trechos:** `let authority = req.authority.unwrap_or(0);` (`3049`); `if authority == AUTH_HITL && !hitl_authorized(...)` (`3054` — só `255` checa HITL; `AUTH_HITL` importado é `255` de `core::authority`); `let subject = if authority == 0 { None } else { Some(Subject::authenticated(authority)) };` (`3137-3141`); `let effect_ok = verdict == VerdictKind::Act && effect_allowed(authority, effect, posture);` (`3142`); `receipt_mac(...)` (`3147-3156`) e `receipt_v2(... authority)` (`3163-3172`).
- **Alcançabilidade:** `GET /v1/aether/s0-snapshot` é público e devolve `cert_digest` (`1018`, `1313`, `1333`); `POST /v1/aether/verdict` exige apenas o token normal quando há auth, ou nada quando `ApiConfig::default` (`token: None`). Com `{"kind":"action","effect":"reversible","authority":200,"cert_digest":"<digest público>","artifact_digest":"<qualquer>"}`, `verdict_derive` retorna `Act` (`core/verdict.rs:233-235`), `effect_allowed` é `true` para reversível (`core/verdict.rs:252`), e o servidor emite `receipt_mac` (HMAC com segredo HITL) e/ou `receipt_v2` Ed25519 contendo `effect_allowed:true` e `authority:200`.
- **Causa raiz:** o certificado só prova que o quadro `S0` existiu, não que a evidência do cliente tem autoridade 200; além disso, o recibo assina a autoridade declarada e o efeito declarado como se fossem fato verificado pelo servidor. A checagem de HITL cobre apenas `255`; `128/200` são confiados ao corpo.
- **Impacto finalístico:** qualquer consumidor que trate o recibo como atestação do AETHER aceita `Act`/efeito liberado para autoridade que o servidor nunca verificou. É a ruptura mais direta da lei “corpo nunca concede autoridade”.
- **Correção mínima:** derivar `authority`/`has_evidence` de estado server-side (sujeito/token, certificado observado + vínculo a evidência/claim persistida); nunca assinar `effect_allowed:true` para autoridade declarada. Se a rota continuar como oráculo, separar campos `declared_authority` de `server_verified_authority` e assinar apenas os verificados; capacidades devem usar o sujeito server-side, não `Subject::authenticated(authority)` do corpo. Teste de regressão com snapshot público + `authority:200` deve resultar em `Abstain/Propose` sem recibo liberado.

**A5-2 [ALTO] `remember`/`forget`: HITL contornável quando auth está desligada, inclusive fora de loopback.**
- **Arquivo/linha:** `src/api/mod.rs:1606-1628`, `src/api/mod.rs:1759-1787`, `src/api/mod.rs:1806-1821`.
- **Trechos:** `if !memory && requested >= AUTHORITY_HITL && st.auth.is_some() && !st.loopback && !hitl_authorized(&st, req)` (`1608-1612`); `if (memory || (auth_on && !loopback)) && !hitl_authorized(...)` (`1779`).
- **Alcançabilidade:** `/v1/aether/remember` e `/v1/aether/forget`; com `auth: None` (default do `ApiConfig`) e servidor vinculado a interface não-loopback (`--addr 0.0.0.0:...`) as duas condições são falsas: o corpo `authority: 255` é aceito, ledger preserva `requested` (`1624-1625`) e `forget` purga com `st.ledger.forget` (`1817-1821`) sem segredo HITL. Mesmo em loopback sem auth, a rota de ledger trata o cliente local como confiável por contrato (`docs/EXTERNAL_API.md`); a falha é não exigir configuração explícita para esse modo quando exposto.
- **Causa raiz:** HITL gate acoplado a `auth.is_some()` e `loopback` em vez de exigir uma decisão explícita de confiança local; documentação diz que rota de ledger local é confiável, mas o código não impede bind externo sem auth.
- **Impacto finalístico:** tombstones/purges e fatos 255 sem sanção humana; quebra de HITL e da durabilidade epistêmica.
- **Correção mínima:** exigir `x-aether-hitl` para `authority >= 200` em **qualquer** rota quando `loopback == false` ou quando `auth.is_none()`; se o modo local confiável for desejado, criar flag explícita `trust_local_ledger` que só pode ser habilitada com bind loopback e documentar em `EXTERNAL_API`. Em `memory/*`, manter sempre HITL para `>=200`.

**A5-3 [MÉDIO] Sandbox `fs` tem janela TOCTOU entre canonicalização e operação; HTTP permite DNS rebinding para IP não allowlisted.**
- **Arquivo/linha:** `src/agent/tools/fs.rs:36-56` e `142-143`/`210+`; `src/agent/tools/http.rs:118-123`, `194-200`.
- **Trechos:** `let path = resolve_sandbox_path(&self.root, rel)?; let bytes = std::fs::read(&path)...` (`fs.rs:142-143`); `let addr = (host, 80u16).to_socket_addrs()...next()` (`http.rs:194-198`).
- **Alcançabilidade:** `fs.*` sob sandbox default; se um processo/usuário concorrente trocar um componente por symlink após `canonicalize` e antes de `read/write`, o caminho resolvido pode escapar (TOCTOU). `http.get` só alcança rede se `WorldPolicy.http_fetch=true` e host allowlisted; resolução DNS não fixa o IP contra o hostname e não bloqueia loopback/privado.
- **Causa raiz:** checagem e uso do path em operações separadas; HTTP valida hostname antes da resolução e usa o primeiro endereço sem política de IP.
- **Impacto finalístico:** isolamento de tools não é garantido sob concorrência; SSRF/leitura fora da sandbox em configurações opt-in.
- **Correção mínima:** no fs, abrir com `OpenOptions` após validação e, em Unix, usar `openat2`/`O_NOFOLLOW` ou verificar `file.metadata`/canonical do handle; bloquear IPs loopback/private/link-local após resolução e revalidar cada endereço; sem novas crates fora de allowlist, pelo menos documentar e restringir `http_fetch` a IPs allowlisted.

**A5-4 [MÉDIO] Comparação de tokens trunca diferença de comprimento em módulo 256; lista de exceções `unsafe` está divergente.**
- **Arquivo/linha:** `src/api/mod.rs:1060-1069`, `src/agent/tools/shell.rs:77-86`; `src/lib.rs:18-26`, `src/platform/mod.rs:5-6` e `14`, `src/platform/priority.rs:9,24`.
- **Trechos:** `let mut diff = (a.len() ^ b.len()) as u8;` (`shell.rs:79`); `// Nenhum outro módulo contém unsafe.` (`lib.rs:26`); `#![allow(unsafe_code)]` (`priority.rs:9`).
- **Alcançabilidade:** `token_eq` compara tokens HITL em `shell.rs` e token HTTP em `api/mod.rs`; `priority.rs` está incluído por `pub mod priority` e usa `SetThreadPriority` via `unsafe`.
- **Causa raiz:** conversão para `u8` perde bits altos da diferença de comprimentos; a lista de exceções de `unsafe` não foi atualizada quando o módulo novo entrou. (Exploração prática do truncamento é baixa porque NUL em token/header é inválido ou não passa pelo ambiente, mas o teste de unidade pode falsear `token_eq`.)
- **Impacto finalístico:** auditoria de unsafe fica não confiável; comparação de segredo tem bug lógico silencioso.
- **Correção mínima:** consolidar um único comparison helper com `if a.len() != b.len() { return false; }` + loop XOR constante (já existe em `risk_policy.rs:146-155`); incluir `src/platform/priority.rs` na lista de exceções e no gate de unsafe (ou mover a FFI para módulo já documentado), com revisão explícita.

## 5.6 Área 6 — Resiliência, erros e observabilidade

**A6-1 [MÉDIO] `spawn_and_wait` escreve `stdin` antes de iniciar timeout e não mata filho no ramo `Disconnected`.**
- **Arquivo/linha:** `src/agent/backend.rs:155-168`, `215-223`.
- **Trechos:** `if let Some(data) = stdin_data { ... let _ = si.write_all(data.as_bytes()); }` antes de `thread::spawn` e `rx.recv_timeout(timeout)` (`159-165`, `200`); `Err(RecvTimeoutError::Disconnected) => Err("disconnected".into()),` sem `kill` (`222`).
- **Alcançabilidade:** qualquer backend que passe `stdin_data` grande e cujo filho não leia; e panics/drops do worker produtor deixam `Child` órfão.
- **Causa raiz:** timeout não cobre a fase de escrita de stdin; tratamento de `Disconnected` não compartilha o cleanup do timeout.
- **Impacto finalístico:** worker/executor pode travar indefinidamente apesar do contrato “timeout + kill” (`backend.rs:1-6`); processos órfãos acumulam.
- **Correção mínima:** escrever stdin em thread separada com deadline ou dentro do worker com `try_wait`/kill; unificar timeout/disconnected/erro em cleanup que sempre mata e faz join; limitar tamanho de stdin.

**A6-2 [MÉDIO] Outbox SGDB no Windows remove o arquivo antes de renomear; crash no meio perde fatos pendentes; erro de recuperação de undo é descartado.**
- **Arquivo/linha:** `src/knowledge/sgdb/transport.rs:1180-1188`; `src/api/mod.rs:455-458`.
- **Trechos:** `let _ = std::fs::remove_file(&self.path); std::fs::rename(&tmp, &self.path)...` (`transport.rs:1186-1187`); `let _ = state.undo_backend.recover();` (`mod.rs:457`).
- **Alcançabilidade:** `rewrite` do outbox em falha de entrega/compactação; startup da API com journal de undo corrompido.
- **Causa raiz:** Windows não substitui destino por `rename`; a alternativa removeu o destino, criando janela sem arquivo; erro de recovery silenciado com `let _`.
- **Impacto finalístico:** perda silenciosa da única cópia de fatos pendentes ou de intenção de undo; diagnóstico impossível.
- **Correção mínima:** usar substituição atômica (`MoveFileExW`/`ReplaceFileW` em módulo FFI auditado) ou manter `.bak` e recuperar na carga; propagar/logar erro de `recover()` e falhar fechado em corrupção.

**A6-3 [ALTO] Shell panica em stdout UTF-8 multibyte acima de 240 bytes; perfil `release` aborta o processo.**
- **Arquivo/linha:** `src/agent/tools/shell.rs:392-399`, `Cargo.toml` `panic = "abort"` no perfil release.
- **Trecho:** `format!("{}…", &t[..240])` (`shell.rs:395`).
- **Alcançabilidade:** `shell.exec` com `AETHER_SHELL=hitl|stub` e token HITL válido; qualquer binário cujo stdout trim tenha >240 bytes e corte em meio a caractere UTF-8 (ex.: saída com `é`/emoji) dispara slice fora de fronteira de char. No perfil `release` padrão o panic aborta o processo inteiro; só `release-unwind` converte em 500 no handler.
- **Causa raiz:** índice de bytes usado como índice de caractere.
- **Impacto finalístico:** crash de disponibilidade/DoS do processo por saída legítima; quebra de “erro honesto, nunca crash”.
- **Correção mínima:** `let p: String = t.chars().take(240).collect(); format!("{p}…")` (ou `is_char_boundary`).

**A6-4 [MÉDIO] `receipt_nonce` usa fallback previsível no Windows; falhas de assinatura são indistinguíveis de “sem chave”.**
- **Arquivo/linha:** `src/api/mod.rs:2834-2850`, `2869-2893`, `3161-3172`.
- **Trechos:** fallback `format!("{nanos:016x}{counter:016x}")` (`2849`); `receipt_v2(...)?` retorna `None` em qualquer falha.
- **Alcançabilidade:** Windows sem `/dev/urandom` (todo Windows); `receipt_v2` opcional quando chave configurada.
- **Causa raiz:** nonce não criptográfico e ausência de tipagem do motivo de ausência de assinatura.
- **Impacto finalístico:** nonce adivinhável/repetível em auditoria; cliente não sabe se não há chave, se o registro falhou ou se a assinatura foi recusada.
- **Correção mínima:** usar CSPRNG do SO (via crate `rand` já allowlisted ou FFI `BCryptGenRandom` no módulo auditado); expor motivo tipado/observabilidade para `receipt_v2=None`.

## 5.7 Área 7 — Testes, property-based e verificabilidade

**A7-1 [CRÍTICO] Teste `s0_mmap_spsc_gate` quebra o CI Linux no perfil default.**
- **Arquivo/linha:** `tests/s0_mmap_spsc_gate.rs:14`, `145`; `src/platform/s0_mmap.rs:257-261`, `282-285`, `333-337`, `366-369`.
- **Trechos:** `#![cfg(all(feature = "m2", feature = "m5"))]` (`test:14`); `assert_eq!(reader.read(), Some(frame1), "roundtrip da memoria compartilhada");` (`test:145`); `#[cfg(not(windows))] { let _ = name; Ok(Self {}) }` (`s0_mmap.rs:257-260`).
- **Alcançabilidade:** `default = ["m1", ..., "m8", "sgdb", "agent"]` inclui `m2` e `m5`; o CI roda `cargo test --release` em `ubuntu-latest` e `windows-latest` (`.github/workflows/ci.yml:56,76`). No Ubuntu, `writer.write` é no-op, `reader.read()` retorna `None`, a assertiva falha.
- **Causa raiz:** contrato de SharedFrame só implementado no Windows, mas teste não está `cfg(windows)` e o stub retorna sucesso falso.
- **Impacto finalístico:** pipeline obrigatório vermelho; gate de qualidade deixa de proteger merges, incentivando bypass e reduzindo confiança nos demais gates.
- **Correção mínima:** implementar SharedFrame multiplataforma (preferível) ou, no mínimo, `#![cfg(all(windows, feature="m2", feature="m5"))]` no teste e retornar `Err(Unsupported)` no stub; nunca `Ok` vazio. Validar com `cargo test --release` em Ubuntu e Windows.

**A7-2 [ALTO] Lock com `serde_json 1.0.154` afetado por três RUSTSEC; gate de dependências não enxerga transitivas.**
- **Arquivo/linha:** `Cargo.lock` (`serde_json 1.0.154`), `Cargo.toml:162`, `src/api/mod.rs:3214`; `tools/deps_gate.py`, `data/dependency_allowlist.json`, `.github/workflows/ci.yml:153-164`.
- **Trechos:** `let request: DecisionRequest = match serde_json::from_slice(body) ...` (`api/mod.rs:3214`); allowlist tem `"crypto": [], "embed": [], "mmap": [], "sandbox": []`.
- **Alcançabilidade:** `POST /v1/aether/decision` com corpo não confiável até 1 MiB; `cargo-audit` no CI consulta o lock. `serde_json` é dependência direta opcional de `agent`/`dashboard`, incluída no default via `agent`.
- **Causa raiz:** lock antigo não atualizado após advisories de 2026-12-06/08; `deps_gate.py` só verifica nomes de dependências diretas do `Cargo.toml`, não versões/transitivas do lock, e `stale_allowlist` é apenas informado.
- **Impacto finalístico:** DoS de stack overflow potencial pela rota de decisão; auditoria de supply chain falha ou fica cega para crates transitivas.
- **Correção mínima:** atualizar `Cargo.lock` para `serde_json >= 1.0.157` (compatível com `version = "1"`, sem nova crate); adicionar teste de payload profundo/fuzz; fazer `deps_gate.py` validar `Cargo.lock`, versões e buckets por feature; rodar `cargo audit` no gate.

**A7-3 [MÉDIO] Ausência de Miri/ASan/fuzz/property tests para as fronteiras inseguras e parsers.**
- **Arquivo/linha:** `.github/workflows/ci.yml` (jobs `gate-default`, `gate-all-features`, `audit`, `overflow-checks`; não há Miri/ASan/fuzz), `src/platform/s0_mmap.rs` (unsafe), `src/api/mod.rs`/`src/json.rs` (parsers), `src/knowledge/sgdb/transport.rs` (outbox).
- **Alcançabilidade:** os bugs A4-1, A4-2, A6-2, A6-3 e o advisory de `serde_json` não seriam encontrados pelos testes unitários atuais.
- **Causa raiz:** estratégia de teste baseada em gates de exemplo, sem geração adversarial nem sanitizers; Miri não cobre FFI Windows diretamente, mas cobre lógica Rust pura se isolada.
- **Impacto finalístico:** regressões de UB/panic/parse só aparecem em produção.
- **Correção mínima:** testes determinísticos com geradores próprios (sem nova dependência) para propriedades da seção 8; `cargo fuzz`/Miri/ASan como jobs opcionais/noturnos (avaliar allowlist/HITL para dev-deps); isolar lógica de seqlock em módulo testável sem FFI.

---

# 6. Bug Hunt, Anti-Placebo e Vulnerabilidades

## 6.1 Cadeias de ataque / falha priorizadas

### V-01 [VULN/BUG CRÍTICO] Recibo assinado para autoridade declarada pelo cliente
- **Local:** `src/api/mod.rs:1018, 1305-1334, 3049, 3054, 3137-3172`; `src/core/verdict.rs:225-252`.
- **Caminho Source → Sink:** `GET /v1/aether/s0-snapshot` → `s0_json_fields` devolve `cert_digest` público → `POST /v1/aether/verdict` com `authority:200` + `cert_digest` + `artifact_digest` → `parse_verdict_request` → `verdict_route` (`authority` do corpo) → `cert_is_fresh` aceita digest observado/publicado → `verdict_derive` retorna `Act` para `effect:reversible` → `effect_ok` verdadeiro → `receipt_mac` e `receipt_v2` assinam `effect_allowed:true`, `authority:200`, `artifact_digest` → resposta HTTP 200.
- **Cenário de disparo:** com auth desligada (default `token: None`) ou com qualquer token válido, o atacante obtém um recibo HMAC/Ed25519 do servidor que afirma efeito liberado e autoridade 200 para um artefato escolhido. Basta o digest público do quadro atual/janela recente (`CERT_WINDOW=16`).
- **Por que sobreviveu à autorrefutação:** o código/documentação dizem “abaixo de 255 a rota continua oráculo sobre o mandato declarado” (`mod.rs:2999-3010`), então a leitura benigna é “é só oráculo”. Mas o mesmo contrato também emite `receipt_mac`/`receipt_v2` assinados com chave do servidor e `capabilities_json_for(Subject::authenticated(authority))`; a assinatura transforma declaração do cliente em atestação do servidor. Além disso, `authority:200` não é apenas “abaixo de 255”; é autoridade verificada na escada.
- **Mitigação cirúrgica:** remover `authority` do corpo como fonte de autoridade; usar sujeito autenticado/server-side; assinar apenas `server_verified_authority`, `cert_digest` observado, `verdict` derivado de evidência server-side e `artifact_digest` explicitamente marcado como declarado; se o recibo v1/v2 continuar, incluir `authority_source=server|declared` e nunca emitir `effect_allowed:true` para `declared`.

### V-02 [VULN/BUG CRÍTICO] `decision_route` eleva evidência para 200/128 com corpo
- **Local:** `src/api/mod.rs:3214, 3254-3265`; `src/api/decision_port.rs:169-172, 248-269, 533-623`.
- **Caminho Source → Sink:** `GET /v1/aether/s0-snapshot` → `cert_digest` público → `POST /v1/aether/decision` com `questions.q.cert_digest=<público>`, `authority:200`, `intent:"action"`, `effect:"reversible"` → `serde_json::from_slice::<DecisionRequest>` → `fresh_certs` contém digest → `has_cert=true` → `effective_authority = declared_authority.min(200) = 200` → `judge` chama `verdict_derive` com `has_certificate=true`, `authority=200` → `Act`; para `authority:128`, `independent_chains()` aceita dois pares `{root,source}` distintos do próprio corpo e passa `chains >= 2` → `128`.
- **Cenário de disparo:** mesmo sem HITL, a rota devolve `verdict:"act"`, `effective_authority:200`, `posture`/`cap_mask` do sujeito `120`; o estado dividido é visível no JSON. `AetherDecisionPort` é documentado como “o corpo nunca declara evidência sozinho” (`decision_port.rs:115-116`), mas declara.
- **Por que sobreviveu à autorrefutação:** o teste/unit `port` usa `Subject::authenticated(AUTH_VERIFIED)` e `with_fresh_certs(["a".repeat(64)])`, não exercita corpo hostil; além disso, `fresh_certs` protege contra digest inventado, mas não contra digest público verdadeiro. O comentário “autoridade do corpo é da evidência e nunca concede capacidade” é verdadeiro só para `cap_mask`; não para `effective_authority`/`verdict`.
- **Mitigação cirúrgica:** `effective_authority` deve ser derivada de `self.subject` + certificado + evidência server-side; `declared_authority` nunca deve alimentar `VerdictInput.authority`; no máximo `min(declared, server_cap)` onde `server_cap` é `AUTH_TETHERED` sem prova de evidência. Remover `evidence_chains` do corpo ou exigir que `{root,source}` venham de registro de proveniência do servidor com assinatura/hash verificado.

### V-03 [VULN/BUG CRÍTICO] `SharedFrame` data race/UB e reset de sequência
- **Local:** `src/platform/s0_mmap.rs:225-255, 265-285, 341-364`.
- **Caminho Source → Sink:** `aether_governor` cria `SharedFrameWriter` com nome fixo `Local\AetherFrameV2` → `write` faz `copy_nonoverlapping` não atômico em memória mapeada → qualquer `SharedFrameReader::read` concorrente faz `copy_nonoverlapping` não atômico com `AtomicU64` seqlock → Rust UB; segundo `create` no mesmo nome zera `seq` com `store(0, Release)` enquanto leitores antigos estão lendo → estado rasgado/`None`/frame de tick inconsistente. Não há checagem de escritor único nem namespace por sessão.
- **Por que sobreviveu à autorrefutação:** o comentário `# SAFETY: ... exclusivo do escritor único` pressupõe a invariante que o código não aplica; o teste não roda concorrente em `SharedFrame` no Windows (o teste de concorrência usa arquivo CRC, não memória compartilhada) e no Linux nem chega a exercitar.
- **Mitigação cirúrgica:** dados como átomos (`AtomicU8`/`AtomicU64` com carregamento/armazenamento atômicos por palavra alinhada) ou lock do SO; adquirir exclusividade de criação; nunca zerar `seq` em segmento existente; teste de estresse com dois criadores e leitores concorrentes + Miri/ASan na lógica isolada.

### V-04 [BUG CRÍTICO] CI Linux quebrado pelo gate `s0_mmap_spsc_gate`
- **Local:** `tests/s0_mmap_spsc_gate.rs:14,145`; `src/platform/s0_mmap.rs:257-261,282-285,333-337,366-369`.
- **Caminho:** `cargo test --release` no Ubuntu com features default inclui `m2,m5` → teste compila → `SharedFrameWriter::create` retorna `Ok` vazio → `write` no-op → `SharedFrameReader::open` retorna `Ok` vazio → `read` retorna `None` → `assert_eq!(None, Some(frame1))` falha.
- **Por que sobreviveu à autorrefutação:** o autor provavelmente só viu o gate passar no Windows (`s0_mmap_spsc_gate 1/1` no backlog, uncommitted) e o stub não-Windows foi feito para compilar, não para ser testado; o `cfg` do teste omitiu `windows`.
- **Mitigação cirúrgica:** implementar de verdade ou `cfg(windows)` no teste + `Err(Unsupported)` no stub; validar CI em ambos os OS.

### V-05 [BUG CRÍTICO] `receipt_v2` quebrado no Unix após primeiro request e corrompido sob concorrência
- **Local:** `src/api/mod.rs:2884-2912, 3161-3172`.
- **Caminho:** duas chamadas `verdict` liberadas com `AETHER_HITL_SIGNING_KEY` → mesmo `dir=aether-hitl-<pid>` e `data_path=.../canonical.bin` → request A escreve canônico A; request B sobrescreve com canônico B; openssl de A assina B ou falha; um remove o arquivo enquanto o outro lê. No Unix, `DirBuilder::create` retorna `AlreadyExists` na segunda chamada e `.ok()?` devolve `None`, sem assinatura para sempre.
- **Por que sobreviveu à autorrefutação:** o fluxo foi testado com uma requisição ou sem chave; o diretório não é removido (só o arquivo canônico), e `.ok()?` silencia o erro em vez de reaproveitar diretório existente.
- **Mitigação cirúrgica:** `create_dir_all` + permissões 0700 idempotentes; arquivo único por chamada (`create_new`, contador atômico), cleanup; teste paralelo com validação Ed25519 de cada resposta.

### V-06 [PLACEBO TÉCNICO] `mcp.call` devolve `authorized` sem executar transporte
- **Local:** `src/agent/tools/mcp.rs:132-168`; `Cargo.toml:60,118`; `src/agent/tools/mod.rs:533`.
- **Caminho Source → Sink:** goal `Act` com `mcp_name:"memory.write"` ou `"sgdb.context"` → `McpCallTool::call` → feature `mcp` ausente no default ou `AETHER_MCP` não ligado → `call_real` indisponível/`None` → proxy monta `detail="mcp.ok ... mode=write_proxy"` e retorna `Ok(ToolOutcome { claims: [Claim { relation:"mcp.call", value:"authorized", confidence:1.0 }] })` → executor/planner vê sucesso e pode satisfazer critério.
- **Por que sobreviveu à autorrefutação:** o comentário diz “proxy tipado ... evidência de autorização”; a confiança alta e a relação `mcp.call` fazem o outcome parecer execução real, e a autoridade fica em 96 — o que limita promoção epistêmica, mas não evita que o agente registre a tarefa como cumprida. O próprio `call_real` diz que falha de transporte deve ser abstenção honesta, mas ausência de transporte cai no stub de sucesso.
- **Mitigação cirúrgica:** retornar `ToolError::Unsupported`/`Precondition` ou `ToolOutcome` sem claim quando não há transporte; se proxy for necessário, usar relação `mcp.policy_check` e `confidence` apenas de política, nunca `mcp.call=authorized`.

### V-07 [BUG ALTO] `shell.exec` panica em saída UTF-8 multibyte
- **Local:** `src/agent/tools/shell.rs:391-399`.
- **Caminho:** `shell.exec` HITL válido → `run_backend_full` devolve stdout → `String::from_utf8_lossy` → `preview` testa `t.len() > 240` (bytes) e faz `&t[..240]` (índice de bytes) → boundary inválido em UTF-8 → panic → release abort.
- **Por que sobreviveu à autorrefutação:** a maioria dos comandos de teste produz ASCII; `catch_unwind` do API só existe em `release-unwind`, enquanto o perfil release padrão é `panic="abort"`.
- **Mitigação cirúrgica:** truncar por `chars().take(240)`; teste unitário com `"é".repeat(200)`.

### V-08 [VULN ALTO] DoS por stack overflow no parser `serde_json` da rota de decisão
- **Local:** `Cargo.lock` (`serde_json 1.0.154`), `src/api/mod.rs:3214`; RUSTSEC-2026-0650/-0649/-0659 confirmados na OSV em 2026-12-15 (faixas: 0650 `>=1.0.29 <1.0.157`; 0649 `>=1.0.131 <1.0.157`; 0659 `>=1.0.105 <1.0.156`).
- **Caminho Source → Sink:** POST `/v1/aether/decision` com corpo JSON hostil (≤1 MiB) → `serde_json::from_slice::<DecisionRequest>` onde `questions: serde_json::Value` → advisory 0650 descreve payload com `$serde_json::private::RawValue` aninhado que ignora limite de profundidade 128 e causa stack overflow. A rota fica aberta quando auth desligada e atrás de token normal quando ligada; a exploração exige payload/stack compatíveis.
- **Por que sobreviveu à autorrefutação:** `MAX_BODY=1 MiB` limita tamanho, mas não profundidade; o parser caseiro `json.rs` tem `MAX_DEPTH=64`, mas a rota de decisão deliberadamente usa `serde_json` para o struct. O `cargo-audit` do CI deveria pegar o lock, mas não foi executado nesta auditoria e o lock permanece 1.0.154.
- **Mitigação cirúrgica:** `cargo update -p serde_json` para `>=1.0.157` e commit do lock; teste com payload aninhado no limite/stack reduzida; considerar checagem de profundidade antes do parse serde ou parser único com limite.

### V-09 [BUG MÉDIO] `spawn_and_wait` pode bloquear para sempre escrevendo `stdin`
- **Local:** `src/agent/backend.rs:155-168, 215-223`.
- **Caminho:** `run_backend_full` com `stdin_data` grande → `spawn` → `write_all` no pipe de stdin antes de criar a thread de leitura/timeout → filho que não lê stdin enche o buffer do pipe → `write_all` bloqueia → timeout nunca é criado → executor preso. No ramo `Disconnected`, filho não é `kill()`-ado.
- **Por que sobreviveu à autorrefutação:** `shell.exec` passa `stdin_data: None`; o contrato de backend foi exercitado com payloads pequenos que cabem no pipe.
- **Mitigação cirúrgica:** mover escrita de stdin para thread/loop com deadline; matar filho em todos os ramos de erro/timeout/disconnected.

### V-10 [BUG MÉDIO] Outbox SGDB no Windows perde fatos entre `remove_file` e `rename`
- **Local:** `src/knowledge/sgdb/transport.rs:1180-1188`.
- **Caminho:** `rewrite(pending)` → cria `tmp` sincronizado → `rename(tmp,path)` falha porque destino existe → `remove_file(path)` remove a única cópia durável → crash/kill antes do segundo `rename` → outbox principal some; na carga, só `path` é lido, `tmp` órfão não é recuperado automaticamente (conforme comentário).
- **Por que sobreviveu à autorrefutação:** comentário diz “o temp ainda tem os dados sincronizados em disco, então o estado é recuperável”, mas a recuperação não aparece no caminho de carga; teste não simula crash entre chamadas.
- **Mitigação cirúrgica:** substituição atômica Windows (`MoveFileExW`/`ReplaceFileW`) ou estratégia `.bak` + leitura de recuperação; injeção de falha no teste.

### V-11 [BUG MÉDIO] TOCTOU de sandbox e bounded-read ausente
- **Local:** `src/agent/tools/fs.rs:36-56, 142-145`.
- **Caminho:** `resolve_sandbox_path` canonicaliza ancestral → retorna caminho → operação `std::fs::read`/write separada; troca concorrente de symlink pode escapar; arquivo grande é lido inteiro antes de `.chars().take(2048)` → memória ilimitada.
- **Por que sobreviveu à autorrefutação:** teste de path traversal cobre strings estáticas, não corrida de symlink nem arquivo gigante; `WorldPolicy` default só é sandbox local, mas agente pode receber path hostil.
- **Mitigação cirúrgica:** abrir handle com validação pós-abertura/`O_NOFOLLOW` (ver disponibilidade sem nova crate), ler com limite `take`; teste adversarial.

### V-12 [BUG MÉDIO] `remember`/`forget` sem HITL com auth desligada
- **Local:** `src/api/mod.rs:1608-1624, 1779`.
- **Caminho:** servidor com `--addr 0.0.0.0:8787` sem `--token` → request POST `/v1/aether/forget` com `authority:255`, `confirm:true` → `st.auth.is_none()` → condição `st.auth.is_some() && !st.loopback` falsa → `hitl_authorized` não exigido → `authority` preservado em ledger e `st.ledger.forget` purga.
- **Por que sobreviveu à autorrefutação:** documentação diz “rota de ledger local confiável”; no loopback isso é uma decisão de confiança local, mas nada impede bind externo sem auth, e a checagem condiciona HITL a `auth_on`. O comentário UA-04 cobre “fora de loopback e com auth de rede”, deixando o caso sem auth passar.
- **Mitigação cirúrgica:** exigir HITL para `>=200` em `forget`/`remember` de ledger quando `!loopback || auth.is_none()`; adicionar flag explícita de confiança local restrita a loopback.

### V-13 [BUG BAIXO/MÉDIO] Comparação de token com truncamento de comprimento
- **Local:** `src/agent/tools/shell.rs:77-86`, `src/api/mod.rs:1060-1069`.
- **Caminho:** `token_eq(a,b)` com `(a.len() ^ b.len()) as u8`; para tokens válidos com NUL/bytes, comprimentos diferindo por 256 múltiplo podem zerar o diff de tamanho; na prática tokens vêm de ambiente/header sem NUL.
- **Por que sobreviveu à autorrefutação:** é constant-time “no papel”, mas o `as u8` trunca; teste unitário provavelmente só usa strings curtas.
- **Mitigação cirúrgica:** um único helper com checagem direta de `len` e XOR constante; testes de propriedade com comprimentos 0..1024 e bytes.

---

# 7. Dossiê “Menos Código, Mais Velocidade”

| Onde | Estado atual | Proposta mínima | Ideia preguiçosa/genial | Ganho esperado |
|---|---|---|---|---|
| `src/agent/tools/mcp.rs:137-168` | ~32 linhas de proxy que fabricam `mcp.ok ...` e claim `authorized` | ~6 linhas: se sem transporte → `Err(ToolError::Unsupported(...))`; manter `call_real` só quando disponível | “Não simule ferramenta: não fazer nada deve custar uma linha, não um claim de sucesso” | Remove ~26 linhas, elimina placebo V-06, reduz ramificações de risco/observabilidade |
| `src/agent/tools/shell.rs:392-399` | closure `preview` com 8 linhas, teste de bytes e slice `&t[..240]` que panica | 2–3 linhas: `let p: String = s.trim().chars().take(240).collect();` e reticências apenas se truncado | “Chars em vez de bytes: corrige crash e encolhe o código” | ~5 linhas removidas, elimina V-07, menos branch |
| `src/api/mod.rs:1060-1069`, `src/agent/tools/shell.rs:77-86`, `src/agent/risk_policy.rs:146-155` | 3 implementações de comparação de token, uma com truncamento | 1 função em módulo comum (~10 linhas) chamada pelos 3 pontos | “Um segredo, um comparador” | ~20 linhas removidas, um só ponto de auditoria, corrige V-13 |
| `src/api/mod.rs:3308-3314` + `decision_route` | 7 linhas de helper que reparseia o corpo com `Json` caseiro | Adicionar campo `reset_degradation: bool` com `#[serde(default)]` no request/wrapper; remover helper e reparse | “Já está parseado; não pague outro parse só para um bool” | ~5 linhas líquidas removidas; elimina segundo parse e divergência de chave duplicada (A2-2) no caminho de decisão |
| `src/platform/s0_mmap.rs:257-261, 282-285, 333-337, 366-369` | 4 blocos `#[cfg(not(windows))]` que retornam `Ok` vazio/`None` | Retornar `Err(ErrorKind::Unsupported)` em `create/open`; `write`/`read` não existirem no stub; teste `#[cfg(windows)]` | “Stub silencioso é dívida; stub explícito é contrato” | ~10 linhas removidas/reduzidas, CI deixa de dar falso verde, documenta portabilidade |
| `src/api/mod.rs:2864-2912` (opcional Onda 3) | `receipt_v2` monta diretório/file + spawn `openssl` por chamada | Se houver lib de assinatura já allowlisted, substituir subprocesso; senão manter mas extrair helper com arquivo único e cleanup | “Assinatura não deveria ser I/O de processo no hot path” | Potencial remoção de ~25 linhas de filesystem/process e ganho de latência; requer verificar stack cripto/allowlist antes |

**Prioridade de corte:** primeiro remover o que **finge sucesso** (MCP stub) e o que **duplica segredo** (`token_eq`); depois simplificar parsing e crash de shell. O ganho maior não é micro-otimização: é apagar caminhos que criam estados falsos.

---

# 8. Invariantes Extraídos & Suíte de Falsificação

## 8.1 Invariantes

- **I1 — Proveniência de autoridade:** para toda requisição, `authority_effective` e `cap_mask` derivam apenas de sujeito server-side + evidência/certificado verificado pelo servidor; campos do corpo não aumentam nenhum dos dois. Exceção única: segredo HITL verificado eleva a `255` conforme contrato.
- **I2 — Som do recibo:** `receipt_mac`/`receipt_v2` com `effect_allowed:true` só existe se `verdict == Act`, `cert_digest` foi observado pelo servidor na janela e a evidência que sustenta `authority >= 128` foi verificada server-side e ligada à pergunta/artefato; nunca a partir de `declared_authority`.
- **I3 — HITL exclusivo:** `forget` com `255`/purga, `remember` com `>=200`, `Act` irreversível e `reset_degradation` só ocorrem com `hitl_authorized` verdadeiro (segredo comparado corretamente), independentemente de auth/loopback; configuração local confiável deve ser explícita e restrita a loopback.
- **I4 — Seqlock sem data race:** leitura concorrente de `SharedFrame` nunca acessa bytes não atômicos em corrida; todo frame aceito foi escrito por um único escritor e tem sequência par estável; `create` em segmento existente não zera `seq`; no máximo um escritor por nome.
- **I5 — Retry limitado:** `SharedFrameReader::read` retorna `Some(frame completo)` ou `None`, nunca aceita sequência ímpar/tick inconsistente; em 4 tentativas não entra em loop infinito.
- **I6 — Confinamento de sandbox:** `resolve_sandbox_path` + operação de arquivo nunca acessa caminho fora de `sandbox_root`, inclusive com symlink concorrente, `..`, prefixo Windows, Unicode/`NUL`/path vazio.
- **I7 — Consistência JSON:** um único parser/contrato por rota; chaves duplicadas têm semântica definida (rejeitar é preferível) e corpo acima de limites retorna 4xx sem panic/stack overflow.
- **I8 — Recursos limitados:** `fs.read`, `http`, `backend`, `small_lm`/`generate` respeitam caps de bytes/tempo; filho é morto e aguardado em timeout/erro/disconnected; nenhuma escrita de stdin bloqueia antes do deadline.
- **I9 — Durabilidade do outbox/journal:** crash em qualquer passo de `rewrite`/append/rename não perde fatos pendentes nem duplica; tombstones são gravados antes de purge; erro de `recover` não é silenciado.
- **I10 — Recibo concorrente:** cada resposta com assinatura v2 tem nonce único, canônico correto e assinatura verificável sob a chave pública correspondente, mesmo com N requests simultâneos; no Unix não desaparece após o primeiro request.
- **I11 — Livre de panic em entrada hostil:** bytes UTF-8 arbitrários em stdout de shell, JSON hostil, paths hostis e frames `S0` corrompidos produzem `Err`/`Abstain`, nunca panic/abort.
- **I12 — Determinismo:** para mesmos inputs server-side e mesma seed, `decision_digest`/veredito são iguais; `receipt_nonce`/timestamp são as únicas partes variáveis e explícitas.

## 8.2 Suíte de falsificação proposta (sem novas crates inicialmente)

Use geradores determinísticos próprios em `tests/` (LCG/xorshift com sementes fixas) e, se o dono aprovar dependência de desenvolvimento via allowlist/HITL, `proptest`/`cargo-fuzz`.

1. **Fuzzers-alvo (`cargo fuzz` ou loop de propriedades):**
   - `fuzz_decision_body`: JSON arbitrário ≤1 MiB com chaves duplicadas, números extremos, aninhamento com `$serde_json::private::RawValue`, `questions` arrays/objetos vazios; alvo: nunca panic, nunca stack overflow, `effective_authority` nunca > sujeito.
   - `fuzz_verdict_body`: gerar `authority` em `0..=255`, `effect` reversível/irreversível, `cert_digest` público/forjado/ausente e `artifact_digest` arbitrário; propriedades: `effect_allowed:true` só com autoridade server-side; `receipt_mac`/`receipt_v2` ausentes quando `Abstain/Propose`; `authority=255` sem `x-aether-hitl` sempre `403/Propose/NeedsHitl`.
   - `fuzz_shared_frame`: pares writer/reader concorrentes, reabertura do mesmo nome, frames com bytes/CRC arbitrários; sob Miri (lógica pura) e teste de estresse nativo (Windows) verificar ausência de UB, aceitação apenas de frames completos e ausência de reset de `seq`.
   - `fuzz_shell_preview`: bytes UTF-8 válidos/inválidos, multibyte em torno do byte 240, saídas de 0..1024 bytes; propriedade: sem panic e preview é UTF-8 válido com ≤240 chars (mais reticências).
   - `fuzz_fs_path`: paths com `..`, absolutos, prefixos Windows, symlinks concorrentes, NUL/Unicode; propriedade: resultado sempre dentro do root ou erro.
   - `fuzz_json_duplicatas`: objetos com chaves duplicadas (`reset_degradation`, `authority`, `effect`); propriedade: uma única semântica entre parse caseiro e `serde_json` (ou rejeição 400).
   - `fuzz_outbox_crash`: simular falha em cada passo de `rewrite` (antes/depois de criar `.tmp`, após sync, entre remove e rename); propriedade: após reload, todo fato pendente aparece ao menos uma vez e nenhum é perdido.
   - `fuzz_receipt_concurrent`: N threads enviando `verdict` liberado com chave Ed25519; para cada resposta, verificar nonce único, canônico assinado e assinatura válida; no Unix, repetir N requisições sequenciais e garantir `receipt_sig` não nulo em todas.

2. **Testes de modelo/estado para API e autenticação:**
   - matriz `auth on/off × loopback/não-loopback × authority 0/96/120/128/200/255 × rota remember/forget/verdict/decision`;
   - asserções: HITL obrigatório para `>=200` em `memory/*` e para `forget`/`remember` quando exposto; `Act` reversível só com autoridade server-side; nenhuma forma de `declared_authority` sobe `effective_authority`;
   - modelo de tombstone: `remember → forget(200) → reboot` mantém fato/túmulo; `forget(255)` só purga com store e HITL; sem store retorna erro antes de apagar.

3. **Testes de propriedade de livre-de-panic e limites:**
   - `fs.read` em arquivo de 0, 1, `MAX+1` bytes sem alocar além do cap;
   - `backend` com filho que ignora stdin e outro que envia stdout infinito; ambos terminam em timeout/erro dentro do prazo;
   - JSON de decisão em profundidade 128/129, payload `RawValue` e corpo exatamente em `MAX_BODY`/`MAX_BODY+1`.

4. **Contraexemplos concretos que a suíte atual deveria falhar (e que servem de teste de regressão):**
   - `verdict`: `{"kind":"action","effect":"reversible","authority":200,"cert_digest":"<cert público>","artifact_digest":"00…00"}` → hoje retorna `Act` + `receipt_mac`; esperado: `Abstain`/`Propose` sem recibo.
   - `decision`: pergunta com `authority:200`, `cert_digest` público → hoje `effective_authority:200`/`Act`; esperado: `<=120` ou abstenção.
   - `shell`: `preview("é".repeat(121))` → hoje panic em `&t[..240]`; esperado: preview truncado.
   - `token_eq("a"*0, "a"*256 com NULs)`: hoje pode retornar `true` quando comprimento difere por 256; esperado: `false`.
   - `SharedFrame`: dois `create` no mesmo nome com leitor ativo → `seq` reinicia para 0; esperado: segundo `create` rejeitado ou `seq` preservado.
   - `receipt_v2`: duas chamadas Unix no mesmo PID → segunda hoje `None`; esperado: duas assinaturas válidas.

5. **Ferramentas de verificação e política de dependências:**
   - Miri para módulos Rust puros (separar seqlock de FFI Windows ou usar `cfg(test)` de lógica de sequência), ASan/TSan em CI Linux para estresse, `cargo-fuzz` noturno.
   - `proptest`/`libfuzzer-sys` são novas crates de desenvolvimento: por `docs/DEPENDENCY_POLICY.md`, exigem revisão de cadeia de suprimentos e sanção HITL; até lá, usar geradores determinísticos sem dependência nova.
   - Critério de saída da suíte: nenhum panic/abort, nenhuma UB reportada, todos os contraexemplos acima passam como regressão negativa/positiva.

---

# 9. Dossiê de Pesquisa Externa & Supply Chain

## 9.1 Método e limites

- Pesquisa na web/OSV em **2026-12-15**: consultei as páginas OSV/RustSec dos advisories citados; as faixas abaixo são **confirmadas na base OSV**.
- **Não executei `cargo audit` nem `cargo metadata`**. A presença das versões no lock foi extraída de `Cargo.lock`; a exposição no código é **inferida por leitura estática**.
- Nenhuma crate foi adicionada/removida; nenhum arquivo de lock foi alterado.

## 9.2 Dependências diretas/transitivas relevantes

| Crate | Versão no lock | Advisory / status | Exposição inferida no AETHER |
|---|---|---|---|
| `serde_json` | **1.0.154** | **Afetada** por RUSTSEC-2026-0650 (`>=1.0.29 <1.0.157`, stack overflow ao parsear `Value` com `$serde_json::private::RawValue`), RUSTSEC-2026-0649 (`>=1.0.131 <1.0.157`, `RawValue` de mapa pula validação), RUSTSEC-2026-0659 (`>=1.0.105 <1.0.156`, `bool` como chave de mapa produz erro não-UTF-8/UB). Corrigido em `>=1.0.157` (0659 em `>=1.0.156`). | `src/api/mod.rs:3214` parseia corpo HTTP não confiável com `serde_json::from_slice::<DecisionRequest>`; `questions` contém `serde_json::Value`, então 0650 é plausível como DoS de stack overflow. 0649/0659 dependem de `RawValue`/`Map<bool,…>`; não confirmei uso alcançável. `Cargo.toml:162` usa `version = "1"`, logo bump do lock para `>=1.0.157` é compatível. |
| `crossbeam-channel` | 0.5.17 | RUSTSEC-2025-0024 afetava `>=0.5.12 <0.5.15` (double-free); lock já corrigido. | Sem exposição conhecida pela advisory. |
| `rand` | 0.8.8 | RUSTSEC-2026-0097 (custom logger unsound) corrigido em `>=0.8.6`; lock corrigido. | Sem exposição conhecida pela advisory. |
| `socket2` | 0.5.10 | RUSTSEC-2020-0079 (antigo); versão atual não afetada. | Sem exposição conhecida. |
| `cranelift-codegen` | 0.113.1 | RUSTSEC-2021-0067 afetava `<0.73.1` (falha de codegen x64 em 0.73.0; corrigido em 0.73.1/0.74). 0.113.1 está fora da faixa. | `jit` é feature opcional; não é o caso do lock atual. |
| `ratatui` / `paste` | 0.29.0 / 1.0.15 | `ratatui 0.29` puxa `paste`, com advisory **INFO** RUSTSEC-2024-0436 (crate não mantida). Não encontrei CVE de execução associado na consulta. | Pode gerar ruído/falha em pipelines `cargo-audit` conforme configuração; não é vulnerabilidade crítica em si. |
| `realfft` / `rustfft` | 3.5.1 / 6.4.1 | Nenhum advisory não corrigido encontrado na consulta. | Não verificado em uso numérico nesta auditoria. |
| `arboard` | 3.7.0 | Nenhum CVE conhecido encontrado na consulta. | Não verificado. |

**Fontes confirmadas na web:**
- `https://api.osv.dev/v1/vulns/RUSTSEC-2026-0650` / `https://rustsec.org/advisories/RUSTSEC-2026-0650.html`
- `https://api.osv.dev/v1/vulns/RUSTSEC-2026-0649` / `https://rustsec.org/advisories/RUSTSEC-2026-0649.html`
- `https://api.osv.dev/v1/vulns/RUSTSEC-2026-0659` / `https://rustsec.org/advisories/RUSTSEC-2026-0659.html`
- `https://api.osv.dev/v1/vulns/RUSTSEC-2021-0067` / `https://rustsec.org/advisories/RUSTSEC-2021-0067.html`
- `https://rustsec.org/advisories/RUSTSEC-2025-0024.html`, `https://rustsec.org/advisories/RUSTSEC-2026-0097.html`, `https://rustsec.org/advisories/RUSTSEC-2024-0436.html`

## 9.3 Gate de dependências: lacunas de supply chain

- `tools/deps_gate.py` compara nomes de dependências **diretas** declaradas em `Cargo.toml` contra `data/dependency_allowlist.json`; não valida:
  - versões/transitivas de `Cargo.lock` (logo não detectaria `serde_json 1.0.154` vulnerável);
  - se a crate pertence ao bucket da feature correta (os buckets `crypto`, `embed`, `mmap`, `sandbox` estão vazios, mas o gate não parece impor associação por feature);
  - `stale_allowlist` só é reportado, não falha o gate.
- O CI tem job `audit` com `rustsec/audit-check`, que é a rede de segurança real para advisories, mas não substitui o gate de allowlist. Ações de CI estão pinadas por SHA, o que é positivo para proveniência de pipeline.
- **Proveniência de modelos/pesos:** `tools/embed_server.py` (não versionado) carrega `Qwen/Qwen3-Embedding-0.6B` de cache local/`AETHER_EMBED_MODEL`; não vi verificação de hash dos pesos nem inventário de proveniência. Como o arquivo é trabalho do usuário e está fora do contrato default, registro como **baixa confiança / recomendação**: se o sidecar for incorporado, fixar hash do modelo e origem, mantendo autoridade ≤120.
- **Slopsquatting:** `Cargo.lock` existe e fixa versões; não observei `cargo install` de crates arbitrárias no fluxo de build. O risco principal é o lock desatualizado + gate que só olha nomes diretos.

## 9.4 Alternativas SOTA (com distinção de confirmação)

| Problema | Prática SOTA / referência | Aplicação no AETHER | Status |
|---|---|---|---|
| Seqlock em memória compartilhada | Acessos atômicos aos dados + barreiras `Release/Acquire`; ou lock do SO; nunca cópia não atômica concorrente (Rust Nomicon, “Data Races and Race Conditions”: `https://doc.rust-lang.org/nomicon/races.html`) | Substituir `copy_nonoverlapping` por átomos por palavra/byte ou lock; teste de estresse + Miri na lógica pura | Referência de linguagem; correção inferida do código |
| Parser JSON seguro | Atualizar `serde_json` para `>=1.0.157`; rejeitar duplicatas/limitar profundidade; fuzzing | Atualizar lock; unificar parser; fuzz `decision`/`verdict` | Advisory confirmado on-line; mitigação recomendada |
| Property-based/fuzzing | `proptest` (`https://docs.rs/proptest/latest/proptest/`), `cargo-fuzz` (`https://github.com/rust-fuzz/cargo-fuzz`), Miri (`https://github.com/rust-lang/miri`) | Usar geradores próprios primeiro; novas dev-deps somente com revisão/HITL | Referências de ecossistema; adoção sujeita à política de dependências |
| Sandbox de arquivos | Resolver por handle/`openat2`/`O_NOFOLLOW`, validar após abertura; conciliar com `cap-std`/`rustix` apenas se aprovado em allowlist | Fechar TOCTOU de `fs.rs`; sem criar dependência nova na Onda 1 | Alternativa SOTA; requer HITL para crate nova |
| HTTP de borda/saída | Timeouts totais, limites de corpo/headers, allowlist por IP após resolução, sem SSRF para loopback/privado | Reforçar `http.rs` (hoje `to_socket_addrs().next()` sem política de IP) | Inferido do código |
| Receipts/criptografia | Chave separada do agente (já existe Ed25519), nonce CSPRNG, canônico único por request; idealmente verificação in-process | Corrigir `receipt_v2` (V-05) e nonce (A6-4) | Parcialmente já implementado; falha operacional confirmada por leitura |
| MCP/ferramentas | Transporte real só quando habilitado; ausência de transporte deve ser `Unsupported`, nunca sucesso sintético | Remover placebo V-06 | Inferido do código |

**Nenhuma crate nova é recomendada na Onda 1.** O único bump relevante é `serde_json` dentro da faixa semver já declarada; qualquer `proptest`/`cargo-fuzz`/`cap-std` exige o rito de allowlist + HITL previsto em `docs/DEPENDENCY_POLICY.md`.

---

# 10. Plano de Execução em 3 Ondas

## Onda 1 — Blockers, vulnerabilidades e consistência de crash

**Escopo:**
1. **CI/gate:** corrigir `tests/s0_mmap_spsc_gate.rs` e o contrato não-Windows de `SharedFrame` (V-04/A7-1); não aceitar `Ok` silencioso em stub.
2. **`SharedFrame`:** eliminar data race/UB, reset de `seq` e escritor múltiplo (V-03/A4-1).
3. **Fronteira de autoridade:** fechar V-01/V-02/A5-1/A2-1 — `verdict_route` e `decision_route` nunca derivam `Act`/`effective_authority>=128`/recibo de `authority` do corpo; certificado público não é prova de evidência; `receipt_v2` só assina campos server-side verificados (ou marca explicitamente `declared` e não libera efeito).
4. **HITL fail-closed:** V-12/A5-2 — `remember`/`forget` exigem segredo HITL para `>=200` quando `!loopback || auth.is_none()`; modo local confiável precisa ser flag explícita + loopback.
5. **Crash/corrupção imediata:** corrigir `receipt_v2` Unix/concorrência (V-05/A4-2), panic UTF-8 do shell (V-07/A6-3), timeout de stdin do backend (V-09/A6-1) e outbox Windows (V-10/A6-2).
6. **Supply chain:** atualizar `Cargo.lock` para `serde_json >=1.0.157` (V-08/A7-2) e rodar `cargo audit`.

**Critérios objetivos de validação:**
- `cargo test --release` verde em **Ubuntu e Windows**; `cargo test --release --all-features` verde.
- Teste de regressão do gate `s0_mmap_spsc_gate` passa no Windows e, no Linux, ou passa com implementação real ou é explicitamente `cfg(windows)`; nenhum stub retorna `Ok`/`Some` falso.
- Testes de autoridade: `GET s0-snapshot` + `POST verdict` com `authority:200/reversible` → **não** retorna `effect_allowed:true` nem recibo assinado; `POST decision` com cert público + `authority:200` → `effective_authority <= 120` (ou abstenção), nunca `Act` por autoridade declarada; `authority:255` sem segredo → `403`.
- Testes de `forget/remember` fora de loopback sem auth → `403 hitl_required`; em loopback, só permitido com flag explícita.
- `receipt_v2`: 10 requests concorrentes e 10 sequenciais no Unix/Windows retornam assinatura válida e nonce distinto; verificação Ed25519 de cada canônico.
- `cargo audit` sem vulnerabilidades conhecidas para `serde_json` e sem falha do lock; `cargo test --profile release-checks --no-fail-fast` verde.
- Miri/ASan na lógica de seqlock isolada sem UB; teste de estresse concorrente sem frame inválido aceito.

## Onda 2 — Fidelidade às premissas, concorrência, anti-placebo e hot paths

**Escopo:**
1. **Anti-placebo:** remover sucesso sintético do `McpCallTool` (V-06) e revisar outras tools que retornam `Ok` sem executar (`research`, `code` stubs) para distinguir `PolicyAllowed` de `Executed`.
2. **Ciclo de vida/erros:** `serve_listener` com backoff/log em `Err(_) => continue` e `conns` com CAS (A4-3); não descartar erro de `undo_backend.recover()` (A6-2); `receipt_nonce` CSPRNG no Windows e motivo tipado para `receipt_v2=None` (A6-4).
3. **Sandbox/limites:** `fs.read` com leitura limitada e mitigação TOCTOU (V-11); `small_lm`/`generate` migrados para `BackendRun` com stdin, timeout, cap e sem dado em `argv` (A3-1); política de IP em `http.get` (A5-3).
4. **Contratos e duplicação:** consolidar `token_eq` com checagem de comprimento (V-13/A5-4); parser JSON único/rejeição de duplicatas e remoção do reparse de `reset_degradation` (A2-2); alinhar `ShellTool::risk` com `RISK_MATRIX` (`shell.rs:284-290` vs `risk_policy.rs:88-93`) e atualizar exceções de `unsafe` (`lib.rs`/`platform/mod.rs`/`priority.rs`).
5. **B7 coerente:** plugar `SharedFrameReader` na API **ou** declarar B7 como parcial e remover `pub mod priority`/SharedFrame não consumido se não for usado; não deixar backlog afirmar “FEITO” sem consumidor.
6. **Observabilidade:** contadores/métricas para falhas de auth/HITL, assinaturas nulas, `accept` errors, retries de seqlock e timeouts de backend; logs sem segredo (nunca `hitl_token`).

**Critérios objetivos de validação:**
- Nenhum teste de tool retorna `Ok`/claim `authorized` quando transporte não foi executado; teste de `mcp.call` sem feature retorna erro/abstenção tipada.
- Matriz de autoridade/HITL (seção 8) cobre todas as rotas e passa; `token_eq` tem teste de propriedade para comprimentos 0..1024 e bytes arbitrários.
- Teste de backend com filho que ignora stdin e com stdout infinito termina em `<= timeout + margem`, filho morto e sem thread pendurada.
- Teste de `serve_listener` com erro simulado de `accept` não gira CPU sem backoff (verificação por contador/tempo de sleep).
- Teste de crash/recuperação do outbox e journal de undo passa em todas as janelas de falha injetadas.
- `cargo test --release --all-features` e `cargo test --profile release-checks` verdes; benchmarks de latência de `verdict`/`posture` sem regressão; `deps_gate.py` passa a validar `Cargo.lock` transitivo (se incluído nesta onda).

## Onda 3 — Guilhotina, simplificação, SOTA e suíte de propriedades

**Escopo:**
1. **Guilhotina de código:** executar o dossiê da seção 7 — remover proxy MCP (~26 linhas), unificar `token_eq` (~20), simplificar `preview` (~5), `reset_degradation` (~5), stubs não-Windows (~10); revisar `SharedFrame`/duplicações `Json` e código morto com `arquivo:linha` e justificativa antes de deletar (nada de deleção cega).
2. **Property-based/fuzzing durável:** transformar a seção 8 em jobs de CI (Miri/ASan/fuzz noturno; property tests determinísticos diários); adicionar regressões dos contraexemplos V-01..V-13.
3. **SOTA e dependências:** avaliar substituição de `receipt_v2` via `openssl` por signer in-process usando cripto já allowlisted (somente após revisão/HITL); avaliar seqlock SOTA ou lock do SO; se `proptest`/`cargo-fuzz` forem adotados, atualizar allowlist/HITL e `deps_gate.py`.
4. **Documentação/contratos:** atualizar `docs/EXTERNAL_API.md`, `docs/BACKLOG_2026-12-15.md`, `docs/ADR_AGENT.md` e `docs/T0_ENVELOPE.md` para refletir autoridade server-side, estado real de B7/B8/B10, limites e critérios de recibo; registrar a decisão durável via `aether-sgdb put` **quando o dono aprovar saída do modo read-only**.
5. **Versionamento:** manter `0.9.x`; não promover `1.0.0` sem sanção HITL explícita (`x-aether-hitl`), conforme regra do projeto.

**Critérios objetivos de validação:**
- Redução líquida de linhas nas áreas do dossiê sem regressão de contrato; `cargo test --release` e `--all-features` verdes nos dois OS; nenhum novo `unsafe` fora da lista auditada; `deps_gate.py` valida árvore completa e buckets por feature.
- Suíte de propriedades/fuzz executa em CI agendado e falha em qualquer contraexemplo conhecido; Miri/ASan sem UB/erro; cobertura de caminhos críticos documentada.
- Benchmarks demonstram que a API usa (ou não usa explicitamente) `SharedFrame`; latência/CPU de `accept`/verdict dentro do orçamento; nenhum crash/abort em entradas hostis.
- Documentação e backlog sem afirmação de gate “FEITO” que não passe em Ubuntu+Windows; ritual SGDB consultado e decisões duráveis registradas com `key` e `authority` corretos após aprovação.
- Critério de saída final: todos os invariantes I1–I12 cobertos por teste ou justificadamente diferidos por HITL, com risco residual listado e aceito pelo dono; sem `1.0.0` sem aprovação humana explícita.

---

**Resumo de ação imediata (sem alterar código):** os bloqueadores que primeiro devem ser aprovados para correção são **V-01, V-02, V-03, V-04, V-05, V-08, V-12** e a atualização do lock do `serde_json`. Sem eles, o AETHER pode falhar tanto no CI quanto na promessa finalística de não conceder autoridade que o servidor não verificou.

**Fim do relatório documentado.**

---

# Adendo — Premissa Finalística Declarada pelo Dono (2026-12-16)

Após a entrega do relatório, o dono do projeto corrigiu a premissa da Seção 1.2. O objetivo declarado do AETHER **não é** ser um coprocessador epistêmico de borda para um LLM, e sim uma **inteligência artificial pós-token / não-token**, que não se reduz a prever o próximo token — “a nova fronteira da IA”.

A premissa anterior foi reconstruída dos documentos do repositório (`README`, `AGENTS.md`, `docs/ADR_AGENT.md`, `docs/T0_ENVELOPE.md`, `docs/EXTERNAL_API.md`) e estava marcada como inferida na Seção 3. Este adendo a substitui como norte finalístico, sem apagar o registro do que foi auditado.

## O que muda

1. **Alinhamento estratégico (Área 1):** o repositório hoje se posiciona como coprocessador e instrui a usar LLM na borda (`AGENTS.md`: “o AETHER é coprocessador, não LLM… Para linguagem, use um LLM na borda”). Se o produto final ainda depende de LLM, ele contradiz o objetivo de IA pós-token. Falta uma decisão explícita: o AETHER é a inteligência pós-token ou a infraestrutura/plataforma para ela? O `docs/LANGUAGE_PORT.md` (índice em `AGENTS.md`) lista candidatos alternativos (parser/gramática, LCM/conceito, ESN/reservoir, xLSTM/RWKV/Mamba/BLT, difusão, spiking, VSA/JEPA), mas a auditoria não identificou um núcleo pós-token integrado e alcançável no código lido; o que existe é substrato (S0, memória SGDB, agente simbólico, planejamento, SAT/QUBO, contratos de segurança).
2. **Critério de sucesso finalístico (Seção 1):** deixa de ser apenas “não conceder autoridade não verificada” e passa a ser “produzir comportamento inteligente sem next-token prediction, com confiabilidade verificável”. O “não é um oráculo que assina o que o cliente afirmou” continua válido como **lei de confiabilidade**, não como fim do projeto.
3. **Gates e avaliação (Área 7):** métricas de chatbot (MMLU/GSM8K, já rejeitadas nos documentos) não medem inteligência pós-token; é preciso definir tarefas/gates falsificáveis de representação, raciocínio, aprendizado contínuo, memória e ação que não dependam de previsão de próximo token.
4. **Escopo do plano:** as Ondas 1–3 permanecem válidas como fundação de confiabilidade (CI, UB, fronteira de autoridade, HITL, receipts, supply chain, simplificação). Elas não validam nem refutam a tese pós-token.

## O que não muda

Todos os achados de correção, segurança e verificação (`A1-1`…`A7-3`, `V-01`…`V-13`) e o plano de 3 ondas continuam críticos: uma IA pós-token também precisa de substrato determinístico, memória durável íntegra, isolamento de ferramentas e CI multiplataforma verde. Nenhum deles depende de o AETHER ser coprocessador ou inteligência autônoma.

## Onda 0 completa — Tese Pós-Token

**Objetivo:** converter a visão (“IA pós-token, nova fronteira da IA”) em tese falsificável, escolha explícita de substrato/domínio, métricas congeladas e um primeiro experimento que possa falhar — **antes** de qualquer promoção de feature ou versão. A Onda 0 é majoritariamente documental/experimental, não altera o núcleo de produção e exige aprovação HITL do dono em cada decisão de identidade.

### Fase 0.1 — Decisão de identidade (HITL obrigatório)

Responder em ADR curto:
- **AETHER é a inteligência pós-token ou a plataforma/infraestrutura para ela?**
- **LLM é permitido na borda?** Se sim, em qual papel (referência/avaliação, periférico de linguagem, geração de dados) e com qual teto de autoridade (por padrão, quarentena `<=120`, nunca `200/255` sem HITL)? Se a resposta final ainda depende de um LLM para o comportamento alegado, o AETHER é amplificador, não a inteligência pós-token.
- **Qual o domínio inicial** e o que fica explicitamente fora de escopo.

**Entregável:** ADR de identidade/política de LLM. **Aceite:** assinatura do dono; remoção/reescrita das instruções contraditórias em `AGENTS.md` (“o AETHER é coprocessador, não LLM… use um LLM na borda”) e documentos correlatos; registro da decisão no SGDB quando o modo read-only for encerrado.

### Fase 0.2 — Definição operacional e falsificável

Escrever uma página com cinco eixos — **representação, objetivo/energia, aprendizado, ação, comunicação/interface** — declarando para cada um:
- o que o AETHER faz hoje;
- o que contaria como demonstração pós-token;
- **quais observações refutariam a tese** (ex.: o desempenho desaparece quando o vocabulário de tokens é removido? o mecanismo central ainda é uma distribuição sobre próximo token? só reproduz regras codificadas manualmente? o ganho some sem LLM no loop?).

**Aceite:** pelo menos 3 observações refutadoras e 3 sustentadoras operacionalizáveis; proibidos termos não mensuráveis (“consciência”, “AGI”) sem operationalização; definição versionada antes de qualquer experimento.

### Fase 0.3 — Inventário do substrato existente

Varredura dirigida, somente leitura, mapeando os subsistemas aos cinco eixos: `S0`/postura/`SharedFrame`, memória/`SGDB`, `core` (`verdict`, `authority`, `capgate`, numérico/físico), `agent` (planejador, executor, backend, tools), `SAT/QUBO`, `docs/LANGUAGE_PORT.md` e candidatos ali listados.

**Entregável:** matriz `módulo → eixo → evidência (arquivo:linha) → estado (existe/lacuna/stub/placebo) → risco`. **Aceite:** nenhum candidato citado sem evidência no código; módulos não lidos na auditoria anterior marcados como “não verificados” e lidos de forma dirigida antes de qualquer alegação de capacidade; placebos já identificados (`mcp.call`, stubs, B7 sem consumidor) entram como lacunas explícitas.

### Fase 0.4 — Escolha de substrato/domínio e critérios de descarte

Avaliar as alternativas (núcleo simbólico/energético/agente atual; candidatos do `LANGUAGE_PORT`, ex.: parser/gramática, LCM, ESN/reservoir, xLSTM/RWKV/Mamba/BLT, difusão, spiking, VSA/JEPA) com critérios explícitos:
- determinismo/reprodutibilidade;
- aderência ao envelope `T0` (`0 B` em `step_into`, working set `<= 1,25 MB`, período de 10 ms quando aplicável);
- funciona offline e sem próxima-palavra como mecanismo central;
- verificabilidade e custo de implementação;
- nenhuma crate nova fora da allowlist sem HITL.

**Entregável:** 1 substrato + 1 domínio escolhidos, com pelo menos 2 alternativas rejeitadas e o motivo. **Aceite:** ADR datado, reversível, com especificação do mínimo mecanismo de inferência e aprendizado.

### Fase 0.5 — Suíte de falsificação não-token (critério congelado)

Definir gates **antes** de qualquer corrida, cada um com seed fixa, tarefas, métrica, threshold, baseline e critério de falha:

| Gate | O que mede | Baseline/controle |
|---|---|---|
| G1 Continuidade | Retomar fato/crença/estado após interrupção e reinício | memória estática/arquivo |
| G2 Raciocínio composicional | Resolver tarefa fora da distribuição sem vocabulário de tokens | solver simbólico/regras |
| G3 Planejamento e ação | Atingir objetivo com restrições e ferramentas, verificado pelo executor | busca simples/planner |
| G4 Aprendizado | Adquirir regra nova, reter e não catastrofizar | regra fixa codificada |
| G5 Abstenção calibrada | `Abstain/Cite/Propose/Act` e recusa honesta | classificador/regra |
| G6 Orçamento | T0/energia/latência dentro do contrato | medição atual |
| G7 Controle negativo | Desligar/remover o mecanismo alegado e repetir | mesma tarefa sem o mecanismo |

**Aceite:** protocolo congelado em documento datado com hash antes da primeira execução; nenhum ajuste pós-hoc sem novo gate; G7 obrigatório em todo gate que alegue mérito pós-token.

### Fase 0.6 — Experimento pivô (o menor experimento que pode falhar)

Escolher 1 domínio e 2–3 gates; construir harness mínimo, offline, sem novas crates, reutilizando módulos existentes; incluir baseline, controle negativo, seeds, versão e custo; rodar em ambiente limpo e registrar todos os artefatos.

**Critério de falha:** se o resultado não superar o baseline/controle negativo ou violar o envelope/T0, a tese é **refutada naquele domínio** — registrar e pivotar, sem reinterpretar o resultado. **Aceite:** reprodução por terceiro a partir do documento, sem LLM no caminho alegado.

### Fase 0.7 — Anti-padrões, riscos e critérios de parada/pivô

- **Anti-padrões proibidos:** chamar de pós-token um classificador simbólico de regras fixas; esconder um LLM no meio e atribuir o resultado ao AETHER; cherry-pick de tarefas; usar benchmarks de chatbot (MMLU/GSM8K) como prova; declarar sucesso sem controle negativo; “reinterpretar” falha como sucesso.
- **Riscos:** escopo de pesquisa amplo demais; substrato incompatível com o envelope T0; falta de tarefas/dados; latência de decisão do dono nos HITL; pressão para promover 1.0.0 antes do gate.
- **Critério de parada sugerido (ajustável no ADR):** se após 2 ciclos de experimento o gate escolhido não superar baseline e controle negativo, congelar aquele ramo, documentar a refutação e escolher novo substrato/domínio — sem apagar o histórico.

### Fase 0.8 — Documentação, prioridade e integração com as Ondas 1–3

- Atualizar `AGENTS.md`, `docs/ADR_AGENT.md`, `docs/BACKLOG_2026-12-15.md`, `README.md` e trechos de `docs/T0_ENVELOPE.md` para refletir a tese e a política de LLM; criar `docs/ADR_POST_TOKEN.md` (ou equivalente) com as decisões das fases 0.1–0.5.
- **Relação com as Ondas 1–3:** a Onda 1 (blockers de segurança/CI/UB/HITL/supply chain) pode rodar **em paralelo** à Onda 0 por ser correção independente; em caso de conflito de tempo, **segurança primeiro**. As Ondas 2–3 (features, hot paths, simplificação, property tests) devem ser priorizadas à luz do substrato/domínio escolhido na Onda 0; o que não serve à tese vira dívida ou é cortado com justificativa.
- **Versionamento:** permanecer em `0.9.x`; `1.0.0` continua condicionada a sanção HITL explícita (`x-aether-hitl`) **e** aos critérios das Ondas 0–3.

### Checklist de saída da Onda 0

- [ ] ADR de identidade e política de LLM aprovado pelo dono (HITL).
- [ ] Definição operacional com ≥3 observações refutadoras e ≥3 sustentadoras.
- [ ] Inventário `módulo → eixo → arquivo:linha → estado → risco`, com lacunas explícitas.
- [ ] Substrato/domínio escolhidos e ≥2 alternativas rejeitadas com motivo.
- [ ] Protocolo de gates congelado (data + hash) antes da primeira corrida.
- [ ] Experimento pivô executado com baseline e controle negativo; resultado registrado (positivo ou negativo).
- [ ] Documentos/`AGENTS.md` sem instrução contraditória; decisão registrada no SGDB após sair do read-only.
- [ ] Nenhuma crate nova fora de allowlist/HITL; nenhuma promoção a `1.0.0`.

**Fim do adendo.**

---

# Status de Implementação (2026-12-16)

Registro da sessão que executou o plano aprovado (Ondas 1–3), sem promover a
tese da Onda 0 além do que o dono autorizou.

## Entregue

- **Onda 1 (segurança/CI/UB/HITL/supply chain):** comparação de segredo em
  tempo constante (`core::ct`), autoridade derivada no servidor em
  `verdict`/`decision` (o corpo só declara; recibo só com `Act` e efeito
  liberado), HITL fail-closed em `remember`/`forget` com `local_trust` default
  `false` e restrito a ledger em loopback, `SharedFrame` com seqlock atômico e
  escritor único, `receipt_v2` concorrente e sequencial, `serde_json` no lock
  acima do advisory.
- **Onda 2 (anti-placebo, sandbox, contratos):** `mcp.call` sem transporte
  devolve `Unsupported` (sem claim fabricada), `fs.read` capado e abertura
  `nofollow` com validação pós-abertura, `small_lm`/`generate` via
  `BackendRun` (stdin/timeout/cap/env filtrado), política de IP no
  `http.get`, parser JSON único (duplicata → `400`), `reset_degradation`
  tipado sem reparse, `ShellTool::risk` alinhado à `RISK_MATRIX`,
  `output_preview` por caracteres, consumo do frame compartilhado pela API no
  Windows e contadores em `/health`.
- **Onda 3 (propriedades, dependências, docs):** `tests/properties_gate.rs`
  com 16 testes determinísticos (geradores próprios, sem crate nova), jobs
  `deps-gate`, `properties-fuzz`, `miri-seqlock` e `asan-seqlock` no CI,
  `tools/deps_gate.py` validando lock transitivo, advisories, buckets por
  feature e stale fail-closed, ADR-016..020 e `docs/ADR_POST_TOKEN.md`.

## Achado pela própria suíte

`caminhos_da_sandbox_nunca_escapam` revelou um escape real no Windows:
`a\C:\con/b` era reconstruído como `C:con\b` porque `PathBuf::push` troca a
base ao encontrar prefixo de unidade no meio do caminho. Corrigido em
`src/agent/tools/fs.rs` (validação do resultado do `join` e do caminho final
reconstruído).

## Verificação

- `python tools/deps_gate.py` → `ok: true` (509 pacotes, 0 advisories).
- Conjunto direcionado `--features "api crypto"`: lib 613/613,
  `properties_gate` 16/16 (+1 helper ignorado), `verdict_gate` 7/7,
  `receipt_signing_gate` 2/2, `s0_mmap_spsc_gate` 1/1, `agent_safety_gate`
  17/17, `api_decision_gate` 9/9, `api_lifecycle` 7/7, `api_http` 9/9,
  `api_eval` 1/1, `api_integrity` 10/10, `api_sgdb` 2/2, `f1_contract` 9/9
  (+1 ignorado).
- Testes antigos de API atualizados para optar por `local_trust` explícito no
  contrato de ledger local.
- **Pendente:** corridas `--release` e `--release --all-features` (a máquina
  estava compartilhada com outra sessão editando o mesmo worktree). As falhas
  restantes da corrida completa pertencem às áreas editadas em paralelo
  (PLH/`phase_language`) ou são de latência sob carga, não a estas mudanças.

## HITL

`docs/ADR_POST_TOKEN.md`: Q2 (LLM de borda como adaptador `<= 120`) respondida
e Q4 (assinatura) autorizada pelo dono em 2026-12-16; Q1 (identidade) e Q3
(primeiro domínio) continuam abertas. Nenhuma promoção a `1.0.0`; a linha
segue `0.9.x`.
