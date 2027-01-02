# "Roubo do marrow" — Plano de Implementação

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Provar capacidades por módulo em CI (caps gate), implementar planner de
arena por liveness como feature opt-in sem regressão no envelope T0, e registrar a
direção GPU (WGSL já cobre NVRTC).

**Architecture:** Fase A — manifesto JSON de caps + scanner Python stdlib
(`tools/caps_gate.py`) com duas camadas (tokens por módulo e imports PE do binário
`aether-organism`), entrando em modo `report` e virando `enforce` após triagem.
Fase B — `src/core/arena.rs` (interval coloring greedy determinístico sobre slabs
tipados f32/f64, views exclusivas zeradas) integrado ao `ClosedLoopOrganism` atrás
da feature `arena`, com gate não-regressão congelado antes do código.

**Tech Stack:** Rust std puro (sem crate nova), Python 3 stdlib, GitHub Actions,
ndarray (existente), criterion (existente).

**Spec:** `docs/superpowers/specs/2027-01-02-marrow-theft-design.md`

## Global Constraints

- Zero crates novas: `[dependencies]` do `Cargo.toml` intocado; feature `arena = []`.
- `#![deny(unsafe_code)]` — planner e integração 100% safe; sem bytemuck; slabs
  tipados por dtype (`Vec<f32>`/`Vec<f64>`), nunca cast de bytes.
- T0: 0 alocações em `step_into`; footprint ≤ 1.250.000 B (baseline 227.380 B,
  `docs/T0_ENVELOPE.md` nota 2026-12-21); 0 B de crescimento em 200 quadros;
  determinismo bit-a-bit.
- Feature `arena` **off** por default; `default` e perfis release/release-checks/
  release-unwind intocados.
- Manifesto de caps fail-closed: entrada obsoleta/desconhecida = falha (padrão
  `deps_gate.py`).
- CI: `cargo fmt --all --check`, `cargo clippy -D warnings`, `test --release`,
  Linux + Windows.
- **Commits só com autorização explícita do dono** (AGENTS.md). Se não autorizado
  no momento da execução, pule o passo de commit e deixe o working tree para
  revisão.
- Docs/comentários em PT-BR. Host Windows: `cargo +stable-x86_64-pc-windows-gnu`.
- Ferramentas Python rodam com stdlib apenas (sem pip install).

## Review Focus

1. **Buffer com estado cross-frame movido para slab** corrompe janelas deslizantes
   silenciosamente → `tests/arena_organism_gate.rs::test_two_organisms_identical`
   (Task 8) + contrato "view zera a região" (Task 7).
2. **Desalinhamento de f64** em view de slab → UB/panic → unit test de alinhamento
   + property de offsets (Task 7).
3. **Falso positivo do scanner** em comentário/string (`sindy_jit.rs` tem
   `extern "C"` em comentário) → selftest de comentário stripped (Task 2) +
   triagem com exceções justificadas (Task 4).
4. **Parser PE sobre binário GNU-ld** (seções não-MSVC) → fixture PE mínima no
   selftest (Task 2).
5. **Early-return perde o slab** (`mem::take` + `?` no caminho de erro de shape) →
   `test_early_return_no_corruption` (Task 8).

---

## Fase A — Caps (Roubo 1)

### Task 1: Manifesto de caps + docs/CAPS.md

**Files:**
- Create: `data/caps_manifest.json`
- Create: `docs/CAPS.md`

**Interfaces:**
- Produces: schema do manifesto consumido por `tools/caps_gate.py` (Task 2):

```json
{
  "version": 1,
  "mode": "report",
  "caps": {
    "fs":      { "tokens": ["std::fs", "OpenOptions", "std::fs::File"] },
    "net":     { "tokens": ["std::net", "TcpStream", "TcpListener", "UdpSocket", "ToSocketAddrs"] },
    "process": { "tokens": ["std::process", "Command::new"] },
    "ffi":     { "tokens": ["extern \"C\"", "extern \"system\"", "#[no_mangle]", "dlopen", "LoadLibrary"] },
    "unsafe":  { "tokens": ["unsafe fn", "unsafe impl", "unsafe {"] },
    "gpu":     { "tokens": ["wgpu"] },
    "jit":     { "tokens": ["cranelift"] }
  },
  "modules": [
    { "path": "src/simulation", "caps": [] },
    { "path": "src/core", "caps": [],
      "except": { "src/core/sindy_jit.rs": ["ffi", "jit", "unsafe"],
                  "src/core/spsc_ring.rs": ["unsafe"] } },
    { "path": "src/platform", "caps": ["fs", "ffi", "unsafe"] },
    { "path": "src/api", "caps": ["net", "fs", "process", "ffi", "unsafe"] },
    { "path": "src/dashboard", "caps": ["fs", "process"] },
    { "path": "src/knowledge", "caps": ["fs", "net", "process"] },
    { "path": "src/agent", "caps": ["net", "fs", "process"] },
    { "path": "src/quasi_qi", "caps": [] },
    { "path": "src/error.rs", "caps": [] },
    { "path": "src/json.rs", "caps": [] },
    { "path": "src/log.rs", "caps": ["fs"] },
    { "path": "src/morphogenesis.rs", "caps": [] },
    { "path": "src/phase_memory.rs", "caps": [] },
    { "path": "src/thermodynamic_dreamer.rs", "caps": [] },
    { "path": "src/transducer_host.rs", "caps": [] },
    { "path": "src/transducer_io.rs", "caps": ["fs"] },
    { "path": "src/test_env.rs", "caps": ["fs", "process"] }
  ],
  "pe": {
    "binary": "aether-organism",
    "allow_dlls": ["kernel32.dll", "ntdll.dll", "ucrtbase.dll"],
    "allow_prefixes": ["api-ms-win-crt-", "ext-ms-"]
  }
}
```

Este mapa é a **hipótese inicial**; a triagem do Task 4 corrige com base no
levantamento real.

- [ ] **Step 1: Escrever `data/caps_manifest.json`** com o conteúdo acima.

- [ ] **Step 2: Escrever `docs/CAPS.md`** com seções: (1) o que é uma capacidade
  (taxonomia das 7 caps, inspiração `caps: []` do marrow citada); (2) regra —
  módulo declara caps, gate prova por tokens + PE, fail-closed, entrada obsoleta
  = falha; (3) fases report → enforce com sanção HITL 255 na virada de política;
  (4) tabela de exceções (preenchida no Task 4).

- [ ] **Step 3: Verificar JSON válido**

Run: `python -c "import json; json.load(open('data/caps_manifest.json', encoding='utf-8')); print('ok')"`
Expected: `ok`

- [ ] **Step 4: Commit** (se autorizado)

```powershell
git add data/caps_manifest.json docs/CAPS.md
git commit -m "caps: manifesto de capacidades por módulo (modo report)"
```

### Task 2: `tools/caps_gate.py` com selftest

**Files:**
- Create: `tools/caps_gate.py`

**Interfaces:**
- Consumes: schema do manifesto (Task 1).
- Produces: CLI `python tools/caps_gate.py --manifest data/caps_manifest.json
  [--pe CAMINHO_DO_EXE] [--json] [--selftest]` → JSON
  `{"ok": bool, "mode": "report"|"enforce", "violations": [{"file", "line",
  "token", "cap"}], "pe_violations": [{"dll"}]}`; exit 0 em report sempre,
  exit 1 em enforce com violações; `--selftest` roda os cenários abaixo e sai
  0/1. Funções que o CI chama: `load_manifest(path)`, `scan_modules(manifest)`,
  `scan_pe_imports(exe_path)`, `check_pe(dlls, manifest_pe)`.

- [ ] **Step 1: Escrever o selftest que falha** — `python tools/caps_gate.py
  --selftest` com 5 cenários em tempdir: (1) arquivo com `std::fs` em módulo
  `caps: []` → 1 violação; (2) mesmo arquivo em `except` → 0 violações; (3)
  token só em comentário (`// std::fs` e `/* std::net */`) → 0 violações
  (comentários stripped); (4) `scan_pe_imports` sobre fixture PE mínima
  (bytes montados com `struct`, import table com `ws2_32.dll`) → dll detectada;
  (5) manifesto com cap/token obsoleto (chave desconhecida) → falha fail-closed.

- [ ] **Step 2: Rodar o selftest para verificar que falha**

Run: `python tools/caps_gate.py --selftest`
Expected: FAIL (funções não definidas / arquivo incompleto)

- [ ] **Step 3: Implementar o gate** — scanner por linha após strip de
  comentários (máquina de estados `//` e `/* */`, ~15 linhas); casamento literal
  de tokens; walker de diretório para `path` de grupo e arquivo único para
  `path` de arquivo; `scan_pe_imports` parseando PE/COFF import directory com
  `struct` (DOS header → PE offset → optional header data directory 1 →
  import descriptors → nomes de DLL); aliases de DLL lowercase. Sem deps além
  de stdlib.

- [ ] **Step 4: Rodar o selftest para verificar que passa**

Run: `python tools/caps_gate.py --selftest`
Expected: PASS (5/5 cenários)

- [ ] **Step 5: Rodar em modo report sobre o repo**

Run: `python tools/caps_gate.py --manifest data/caps_manifest.json --json`
Expected: exit 0; `mode: "report"`; violations listadas (o número em si é
ingredientes do Task 4 — não precisa ser zero ainda)

- [ ] **Step 6: Commit** (se autorizado)

```powershell
git add tools/caps_gate.py
git commit -m "caps: gate de capacidades com selftest (tokens + imports PE)"
```

### Task 3: Job `caps-gate` no CI + varredura PE no job Windows

**Files:**
- Modify: `.github/workflows/ci.yml`

**Interfaces:**
- Consumes: `tools/caps_gate.py` (Task 2), manifesto (Task 1).
- Produces: job `caps-gate` (ubuntu, todo push/PR) e step PE no `gate-default`
  restrito a Windows.

- [ ] **Step 1: Adicionar job após `deps-gate`** (mesmo padrão do vizinho,
  `runs-on: ubuntu-latest`, `timeout-minutes: 10`):

```yaml
  caps-gate:
    name: caps-gate (capacidades por módulo)
    runs-on: ubuntu-latest
    timeout-minutes: 10
    steps:
      - uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262 # v4
      - name: python caps gate (report)
        run: python3 tools/caps_gate.py --manifest data/caps_manifest.json --json
```

- [ ] **Step 2: No job `gate-default`, adicionar step condicionado a Windows**
  (depois do step `test`, com `if: runner.os == 'Windows'`): `cargo build
  --locked --release --bin aether-organism` seguido de
  `python tools/caps_gate.py --manifest data/caps_manifest.json --json --pe
  target/release/aether-organism.exe`.

- [ ] **Step 3: Verificação estrutural local**

Run: `python -c "import re; t=open('.github/workflows/ci.yml', encoding='utf-8').read(); assert 'caps-gate' in t and '--pe' in t; print('ok')"`
Expected: `ok` (validação final é o run do CI após push autorizado)

- [ ] **Step 4: Commit** (se autorizado)

```powershell
git add .github/workflows/ci.yml
git commit -m "ci: job caps-gate (report) + varredura de imports PE no Windows"
```

### Task 4: Levantamento e triagem (report → zero violações)

**Files:**
- Modify: `data/caps_manifest.json` (exceções justificadas)
- Modify: `docs/CAPS.md` (tabela de exceções)
- Modify: arquivos de código onde a correção certa é mover/renomear, não excetuar

**Interfaces:**
- Consumes: gate em modo report (Tasks 1–3).
- Produces: manifesto com `violations: []` em report; exceções com justificativa.

- [ ] **Step 1: Rodar o levantamento** — `python tools/caps_gate.py --manifest
  data/caps_manifest.json --json` e salvar a saída para triagem.

- [ ] **Step 2: Triar cada violação** com a regra: (a) violação real em módulo
  puro → corrigir o código (mover acesso fs/net para `platform`/`api`, ou
  trocar API std); (b) falso positivo (string literal, token em doc) → ajustar
  token no manifesto ou exceção local; (c) módulo que **realmente** usa a
  capacidade → adicionar a cap ao grupo no manifesto. Exceções por arquivo
  ganham linha justificada na tabela de `docs/CAPS.md`.

- [ ] **Step 3: Repetir até limpo**

Run: `python tools/caps_gate.py --manifest data/caps_manifest.json --json`
Expected: `"ok": true` e `"violations": []` (ainda em `mode: "report"`)

- [ ] **Step 4: Commit** (se autorizado)

```powershell
git add -A
git commit -m "caps: triagem do levantamento — módulos puros limpos, exceções justificadas"
```

### Task 5: Virar `enforce` + política + sanção HITL (dono)

**Files:**
- Modify: `data/caps_manifest.json` (`"mode": "enforce"`)
- Modify: `docs/DEPENDENCY_POLICY.md` (cross-ref)
- Modify: `docs/CAPS.md` (seção governança)

**Interfaces:**
- Consumes: repo limpo em report (Task 4).
- Produces: gate fail-closed no CI; política sancionada.

- [ ] **Step 1: Trocar `"mode"` para `"enforce"`** e verificar

Run: `python tools/caps_gate.py --manifest data/caps_manifest.json --json`
Expected: exit 0, `"mode": "enforce"`, `violations: []`

- [ ] **Step 2: Adicionar cross-ref em `docs/DEPENDENCY_POLICY.md`** (uma linha
  na seção Gate: o `caps-gate` complementa o `deps-gate` provando capacidades
  por módulo; ver `docs/CAPS.md`).

- [ ] **Step 3: Registrar a governança em `docs/CAPS.md`** — a virada
  report→enforce é mudança de política e depende de sanção HITL (255) do dono.
  **Pausar aqui e pedir a sanção ao dono**; registrar data/decisão na seção
  governança antes de seguir.

- [ ] **Step 4: Commit** (se autorizado)

```powershell
git add data/caps_manifest.json docs/DEPENDENCY_POLICY.md docs/CAPS.md
git commit -m "caps: gate fail-closed (enforce) — política sancionada por HITL"
```

---

## Fase B — Arena por liveness (Roubo 2)

### Task 6: `docs/ARENA_PLANNER_GATE.md` — congelar critérios ANTES do código

**Files:**
- Create: `docs/ARENA_PLANNER_GATE.md`

**Interfaces:**
- Produces: critérios congelados e tabela de estágios que o Task 8 consome.

- [ ] **Step 1: Ler `step_impl`** (`src/simulation/closed_loop_organism.rs`,
  linhas ~389–660) e mapear os estágios instrumentados (`StageProfile::ns`,
  índices do macro `lap!`) numa tabela `estágio → índice → buffers vivos`.

- [ ] **Step 2: Escrever o doc** com: (1) motivação (marrow_graph ArenaPool,
  interval coloring); (2) **tabela de estágios** do Step 1; (3) candidatos ao
  slab (`raw`, `u`, `v`) com `birth`/`death` e a verificação por leitura de que
  cada candidato é **totalmente reescrito por quadro** — candidato com estado
  cross-frame (ex.: `ring`) fica de fora e isso é registrado; (4) critérios
  congelados: com `--features m4,arena`, `tests/t0_envelope_gate.rs` mantém
  **0 alocações**, **footprint ≤ 227.380 B**, **0 B de crescimento em 200
  quadros**, e dois organismos de mesma seed produzem `energy_trace`/`states`
  **bit-a-bit idênticos**; (5) evidência (não-gate, §7): p50 pareado do bench
  `organism` default vs arena, registrado no fim (Task 9).

- [ ] **Step 3: Commit** (se autorizado)

```powershell
git add docs/ARENA_PLANNER_GATE.md
git commit -m "arena: gate congelado antes da implementação (critérios T0)"
```

### Task 7: `src/core/arena.rs` — planner (TDD)

**Files:**
- Create: `src/core/arena.rs`
- Modify: `src/core/mod.rs` (ou o arquivo que declara os módulos de `core`)
- Create: `tests/arena_planner_gate.rs`

**Interfaces:**
- Produces (assinaturas exatas consumidas pelo Task 8):

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DType { F32, F64 }

pub struct BufferDecl {
    pub id: &'static str,
    pub elems: usize,     // nº de elementos
    pub dtype: DType,
    pub birth: usize,     // índice de estágio, inclusivo
    pub death: usize,     // índice de estágio, inclusivo
}

#[derive(Debug)]
pub enum ArenaError { UnknownBuffer(&'static str), EmptyInput }

pub struct ArenaPlan { /* slots por id: (DType, offset_elems, len_elems) */ }

pub fn plan_arena(decls: &[BufferDecl]) -> Result<ArenaPlan, ArenaError>;

impl ArenaPlan {
    pub fn len_f32(&self) -> usize;   // elementos totais da slab f32
    pub fn len_f64(&self) -> usize;
    pub fn slot(&self, id: &str) -> Option<(DType, usize, usize)>;
    pub fn total_bytes(&self) -> usize;
}

pub struct ArenaSlab { /* f32: Vec<f32>, f64: Vec<f64> */ }

impl ArenaSlab {
    pub fn new(plan: &ArenaPlan) -> Self;
    /// Zera a região antes de entregar (contrato: scratch por quadro).
    pub fn view_f32_mut(&mut self, plan: &ArenaPlan, id: &str) -> &mut [f32];
    pub fn view_f64_mut(&mut self, plan: &ArenaPlan, id: &str) -> &mut [f64];
}
```

Algoritmo (congelado): ordenar decls por `(birth, death, id)`;
first-fit — um buffer entra no offset de um slot liberado cuja `death < birth`
do novo (menor offset que caiba), senão apenda no fim da slab do dtype.
Determinístico: mesma entrada → mesmo plano.

- [ ] **Step 1: Escrever testes que falham** — unit tests em
  `src/core/arena.rs` `#[cfg(test)]`: (1) buffers de vidas disjuntas dividem o
  mesmo offset (aliasing); (2) buffers sobrepostos ficam em offsets disjuntos;
  (3) mesma entrada → offsets idênticos (determinismo); (4) todo offset f64 é
  múltiplo de 8; (5) `slot("x")` desconhecido → `None` e view → `ArenaError`/
  panic com `UnknownBuffer` (escolher e documentar). Property test em
  `tests/arena_planner_gate.rs` (LCG semente fixa, sem crate de rand — 200
  decls): (a) pares com interseção `[birth,death]` → intervalos de bytes
  disjuntos; (b) `len_f32() == fim máximo dos slots f32` (idem f64);
  (c) `total_bytes() <= soma naive`; (d) plano idêntico em duas execuções.

- [ ] **Step 2: Rodar para verificar que falha**

Run: `cargo +stable-x86_64-pc-windows-gnu test --locked --lib core::arena && cargo +stable-x86_64-pc-windows-gnu test --locked --test arena_planner_gate`
Expected: FAIL (módulo/itens não definidos)

- [ ] **Step 3: Implementar o planner e as slabs** conforme algoritmo
  congelado; `view_*_mut` zera a região (`fill(0.0)`) antes do slice; nada de
  `unsafe`.

- [ ] **Step 4: Rodar para verificar que passa**

Run: `cargo +stable-x86_64-pc-windows-gnu test --locked --lib core::arena && cargo +stable-x86_64-pc-windows-gnu test --locked --test arena_planner_gate`
Expected: PASS

- [ ] **Step 5: Lint estrito**

Run: `cargo +stable-x86_64-pc-windows-gnu clippy --locked --all-targets -- -D warnings`
Expected: 0 warnings

- [ ] **Step 6: Commit** (se autorizado)

```powershell
git add src/core/arena.rs src/core/mod.rs tests/arena_planner_gate.rs
git commit -m "arena: planner de intervalos com slabs tipados e views zeradas (safe)"
```

### Task 8: Feature `arena` + integração no `ClosedLoopOrganism`

**Files:**
- Modify: `Cargo.toml` (`[features]`: `arena = []`)
- Modify: `src/simulation/closed_loop_organism.rs`
- Create: `tests/arena_organism_gate.rs`

**Interfaces:**
- Consumes: `plan_arena`/`ArenaSlab` (Task 7); tabela de estágios e candidatos
  do `docs/ARENA_PLANNER_GATE.md` (Task 6).
- Produces: campo `#[cfg(feature = "arena")] slab: ArenaSlab` +
  `#[cfg(feature = "arena")] arena_plan: ArenaPlan`; ramo `#[cfg(feature =
  "arena")]` em `step_impl` usando `ArrayViewMut::from_shape` sobre
  `self.slab.view_*_mut(...)` para os candidatos da tabela.

- [ ] **Step 1: Escrever os testes que falham** em `tests/arena_organism_gate.rs`
  (arquivo com `#![cfg(feature = "arena")]`):
  (1) `test_slab_views_zeroed` — view usada, escrita, dropada; nova view →
  zeros (contrato do Task 7);
  (2) `test_two_organisms_identical` — dois `ClosedLoopOrganism::new` com a
  mesma seed/config, 50 quadros via `step_into` → `energy_trace`/`states`
  idênticos comparando `f64::to_bits`/`i8` (mata bug de dado velho);
  (3) `test_early_return_no_corruption` — 100 chamadas com shape inválido
  (erro esperado) intercaladas, depois 50 quadros válidos → saída idêntica à
  de uma execução limpa (mata bug de slab perdido no early-return).

- [ ] **Step 2: Rodar para verificar que falha**

Run: `cargo +stable-x86_64-pc-windows-gnu test --locked --release --features m4,arena --test arena_organism_gate`
Expected: FAIL (feature/módulo sem integração)

- [ ] **Step 3: Implementar a integração** — feature `arena = []` no
  `Cargo.toml`; campos cfg-gated construídos em `new()` a partir das decls da
  tabela do gate doc; em `step_impl`, ramo arena substitui o armazenamento
  owned dos candidatos por views de slab (candidato com estado cross-frame
  permanece owned, conforme tabela); `ArrayViewMut::from_shape` paraviews
  `Array1/Array2`; **nunca** `mem::take` com `?` antes de devolver o slab —
  no early-return de shape o estado do slab não muda (validação ocorre antes
  de qualquer uso). Caminho default intocado.

- [ ] **Step 4: Rodar para verificar que passa** (o teste do Step 1) e que o
  caminho default não mudou:

Run: `cargo +stable-x86_64-pc-windows-gnu test --locked --release --features m4,arena --test arena_organism_gate && cargo +stable-x86_64-pc-windows-gnu test --locked --release --lib simulation`
Expected: PASS nos dois

- [ ] **Step 5: Lint + features isoladas** — `clippy --all-targets --all-features
  -- -D warnings` e `cargo check --locked --release --no-default-features
  --features arena` (a feature compila sozinha, como m1..m8).

Expected: 0 warnings; check OK

- [ ] **Step 6: Commit** (se autorizado)

```powershell
git add Cargo.toml Cargo.lock src/simulation/closed_loop_organism.rs tests/arena_organism_gate.rs
git commit -m "arena: integração opt-in no organismo com invariantes bit-a-bit"
```

### Task 9: Prova do envelope + registro de evidência

**Files:**
- Modify: `docs/ARENA_PLANNER_GATE.md` (seção "Resultado")

- [ ] **Step 1: Rodar o gate T0 com arena** (critérios congelados do Task 6):

Run: `cargo +stable-x86_64-pc-windows-gnu test --locked --release --features m4,arena --test t0_envelope_gate -- --nocapture`
Expected: PASS com `0 alocações`, footprint ≤ `227.380 B`, `0 B` em 200 quadros.
Se o footprint estourar 227.380 B: o slab **aumentou** o working set → registrar,
investigar (slab duplica buffers owned remanescentes?) e corrigir antes de seguir.

- [ ] **Step 2: Rodar o bench pareado (evidência, não gate)** — `cargo bench
  --bench organism` com e sem `--features arena` (duas corridas, p50 pareado,
  runner dedicado/máquina quieta), registrar os dois p50 e o delta no gate doc.

- [ ] **Step 3: Registrar no gate doc** — seção "Resultado (2027-01-XX)":
  footprint com/sem arena, p50 pareado, conclusão honesta (redução ou não).

- [ ] **Step 4: Commit** (se autorizado)

```powershell
git add docs/ARENA_PLANNER_GATE.md
git commit -m "arena: evidência de envelope T0 e p50 pareado registrada"
```

---

## Fase C — Direção GPU e registro

### Task 10: Nota GPU + CHANGELOG + registro SGDB (condicional)

**Files:**
- Modify: `docs/GPU_PLAN.md`
- Modify: `CHANGELOG.md`

- [ ] **Step 1: Adicionar parágrafo em `docs/GPU_PLAN.md`** — "Direção runtime
  (2027-01-02)": o AETHER já compila WGSL em runtime via wgpu, que cobre o papel
  do NVRTC do marrow (PTX em runtime); direção confirmada, nenhuma ação; nota de
  origem (análise marrow 2027-01-02).

- [ ] **Step 2: Entrada no `CHANGELOG.md`** — caps gate (report→enforce), planner
  de arena (feature opt-in), nota GPU; referência ao design doc.

- [ ] **Step 3: Registro SGDB (condicional ao servidor)** — se
  `aether-sgdb doctor` responder, gravar com autoridade 120: (1) recomendação
  anti-migração Blood/marrow da análise; (2) caps gate adotado; (3) arena gate +
  resultado. Se offline, registrar pendência no final da resposta ao dono.

Run: `aether-sgdb doctor`
Expected: resposta do servidor (ou pendência registrada)

- [ ] **Step 4: Commit** (se autorizado)

```powershell
git add docs/GPU_PLAN.md CHANGELOG.md
git commit -m "docs: direção GPU (WGSL cobre NVRTC) e changelog do roubo do marrow"
```

---

## Self-review executado

- Cobertura do spec: Roubo 1 → Tasks 1–5; Roubo 2 → Tasks 6–9 (implementação
  conforme "formato certo + item 2"); Roubo 3 → Task 10; HITL → Tasks 5/10. ✓
- Cada passo decide exatamente uma coisa; algoritmo do planner e schema do
  manifesto congelados, corpos triviais deixados ao implementador. ✓
- Tipos consistentes entre Tasks 7→8 (assinaturas copiadas). ✓
- Review Focus: 5 modos de falha, cada um com teste dono (Tasks 7/8/2/2/8). ✓
- Proporção: plano ~2× o spec, sem transcrever o programa. ✓
