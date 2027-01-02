# Design — "Roubo do marrow": caps em CI, arena por liveness, direção GPU

Data: 2027-01-02 · Fonte: análise do repo SyedMuzamilM/marrow (Blood 0.0.30)
Status: formato aprovado pelo dono ("formato certo + item 2" — item 2 promovido
de gate congelado para implementação).

## Intenção

Apropriar três ideias do framework **marrow** sem migrar linha nenhuma para a
linguagem Blood:

1. **`caps: []`** — capacidades declaradas em compile time (zero fs/net/process/FFI
   provado, não convencionado). No AETHER: manifesto de capacidades por módulo +
   gate de CI no estilo `deps_gate.py`.
2. **Planner de arena por liveness** (`marrow_graph`: interval coloring
   `[birth, death]`, buffer aliasing, rematerialização, ArenaPool zero-alloc) —
   implementado em Rust puro sobre o caminho quente `ClosedLoopOrganism`,
   como feature opt-in.
3. **NVRTC em runtime** — o AETHER já tem o equivalente (wgpu compila WGSL em
   runtime). Registro de direção em `docs/GPU_PLAN.md`; sem código.

## Metas

- Prova mecanizada (CI) de que módulos declarados `caps: []` não tocam fs/net/
  process/FFI/unsafe — transformando convenção oral em artefato durável.
- Feature `arena` (opt-in, off por default) que reduz o working set do organismo
  por aliasing de buffers de estágios com vidas disjuntas, mantendo `0 B` em
  `step_into` e o envelope T0 intacto.
- `docs/ARENA_PLANNER_GATE.md` congelando critérios **antes** do código (regra
  do repo: gate congela o critério antes da corrida).

## Não-metas

- Migrar qualquer código para Blood (veredito: não; reabrir só com Blood 1.0
  semver + toolchain Windows oficial + 2–3 projetos de produção).
- Rematerialização (recompute checkpointing): estágios AETHER são arrays baratos,
  diferente de ativações de NN; fica como extensão futura se medição justificar.
- Mudar features default, dependências, ou o perfil do T0.

## Anti-metas (o que seria fracasso)

- Qualquer regressão no envelope T0 (alloc em `step_into`, footprint acima do
  baseline, crescimento vivo em 200 quadros).
- Gate de caps que quebra o CI no primeiro push por violações não triadas.
- Estado cross-frame corrompido silenciosamente por aliasing (janelas deslizantes
  do organismo são sagradas).

## Restrições (do repo)

- **Zero crates novas**; `[dependencies]` intocado. O planner é std puro.
- **`#![deny(unsafe_code)]`** no build padrão: planner e integração 100% safe
  (`ArrayViewMut::from_shape`, slabs tipados por dtype, sem bytemuck).
- T0: 0 alocações em `step_into`; working set ≤ 1.250.000 B (baseline medido
  227.380 B em `docs/T0_ENVELOPE.md`); determinismo bit-a-bit.
- CI: `clippy -D warnings`, `test --release`, Linux + Windows, fmt check.
- Manifesto fail-closed: entrada obsoleta = falha (padrão `deps_gate.py`).
- Sem commit/push sem autorização explícita do dono.
- Docs e comentários em PT-BR; toolchain `cargo +stable-x86_64-pc-windows-gnu`.

## Abordagens consideradas

### Roubo 1 (caps)

- **A. Scanner de tokens por módulo + varredura de imports PE (escolhida).**
  Manifesto JSON declara caps por grupo de módulos; gate em Python (stdlib)
  varre `.rs` (com comentários stripped) e a tabela de imports do binário
  Windows. Barato, fail-closed, sem tocar o build Rust. Contras: textual
  (falso positivo em string literal é possível — triagem resolve).
- **B. Lints rustc / type-state por tipo.** Prova mais forte, mas exige reescrever
  assinaturas em todo o crate (invasivo) ou toolchain custom. Rejeitada: custo
  desproporcional ao valor v1.
- **C. Só varredura de imports PE.** Prova holística forte, mas sem atribuição
  por módulo (não responde "simulation está limpo?"). Rejeitada como única
  camada; adotada como segunda camada.

### Roubo 2 (arena)

- **A. Planner de intervalos + slabs tipados f32/f64 (escolhida).** Em `new()`:
  declarações de buffer com estágio de nascimento/morte; interval coloring
  greedy determinístico; uma slab `Vec<f32>` + uma `Vec<f64>`; views exclusivas
  zeradas na entrega. Sem unsafe, sem crate. Contras: integração exige
  `#[cfg]` nos campos de armazenamento.
- **B. Bump allocator por estágio.** Simples, mas sem aliasing (sem ganho de
  working set) e re-zeroing total por quadro. Rejeitada: não entrega o objetivo.
- **C. Crate externa de arena.** Proibido pela política de dependências sem
  revisão de cadeia de suprimentos + HITL; e o planner é ~200 linhas. Rejeitada.

### Roubo 3

Sem ação de código: um parágrafo em `docs/GPU_PLAN.md`.

## Decisões (chamadas minhas, corrigíveis)

- **caps em duas fases**: manifesto/gate entram em modo `report` (levantamento
  sem quebrar CI); triagem das violações reais; só então `enforce` (fail-closed),
  e a virada de política recebe sanção HITL (255) do dono, conforme
  "Política ≠ fato".
- **Scanner stripa comentários** (`//` e `/* */`) antes do casamento de tokens —
  `sindy_jit.rs` tem `extern "C"` em comentário didático.
- **Cap `unsafe` separada de `ffi`**: `unsafe impl Send/Sync` (`spsc_ring.rs`,
  `s0_mmap.rs`) não é acesso a SO; misturar inflaria exceções.
- **Views de slab zeram a região** antes de entregar: contrato "scratch por
  quadro", mata a classe de bug de dado velho (se um candidato carregar estado
  entre quadros, ele **não** vai para o slab — verificado na integração).
- **Módulo `src/core/arena.rs` compilado incondicionalmente** (inerte, std puro);
  só a integração no organismo é `#[cfg(feature = "arena")]`.
- **Gate de arena é não-regressão**: footprint com arena ≤ 227.380 B, 0 allocs,
  0 B/200 quadros, dois organismos mesma seed bit-a-bit idênticos. Redução é
  objetivo medido (evidência), não condição de gate (§7: latência em runner
  dedicado, p50 pareado; CI não roda bench).

## O que fica para o implementador

- Mapa exato de estágios e `[birth, death]` de `raw`/`u`/`v` lendo `step_impl`
  (`src/simulation/closed_loop_organism.rs`) — registrado em
  `docs/ARENA_PLANNER_GATE.md`.
- Confirmar por leitura que cada candidato é totalmente reescrito por quadro;
  candidato com estado cross-frame permanece owned (anotar no gate doc).
- Estratégia de borrow na integração (views locais por estágio, campo a campo).
- Exceções do manifesto de caps a partir do levantamento real (com justificativa
  em `docs/CAPS.md`).

## Plano

Implementação: `docs/superpowers/plans/2027-01-02-marrow-theft.md`.
