# Lições do marrow → AETHER (2027-01-02, v0.9.20)

Análise do repositório `SyedMuzamilM/marrow` (framework ML em Blood) e o
"roubo" de ideias aplicado ao AETHER **sem migração** de linguagem.

## Veredito sobre migrar para Blood

**Não migrar.** Blood é pré-alpha com breaking changes frequentes (o próprio
marrow lista quebras 0.0.20→0.0.30 em ~20 dias), toolchain Windows não
comprovada e ecossistema a reimplementar. O AETHER 0.9.x (Rust, ~112k linhas,
9 binários) depende de determinismo bit-a-bit, T0 10 ms / working set
≤ 1,25 MB, gates congelados e sanção HITL. Reabrir só com: Blood 1.0 com
semver estável + toolchain Windows oficial + 2–3 projetos de produção +
gate congelado + sanção HITL.

## O que foi roubado (com evidência)

### 1. Gate de capacidades `caps` (do `caps: []` do marrow)

- `data/caps_manifest.json` — cada módulo declara `{fs, net, process, ffi,
  unsafe, gpu, jit}`; exceções por arquivo justificadas em `docs/CAPS.md` §4.
- `tools/caps_gate.py` — stdlib: scanner por linha com partição por prefixo
  mais longo, strip de comentários ciente de strings/char literals/raw
  strings, validação fail-closed do manifesto, **cobertura fail-closed de
  todo `.rs` sob `src/`** (arquivo sem dono → `errors`, exit 1), parser
  PE/COFF próprio para a import table, selftest 9/9.
- `.github/workflows/ci.yml` — job `caps-gate` (Linux) + check PE de
  `aether-organism.exe` (Windows).
- Modo `enforce` ativo: `ok=True violations=0 pe_violations=0
  stale_excepts=0 errors=0`.

### 2. Planner de arena por liveness (do `marrow_graph`)

- `src/core/arena.rs` — 100% safe, `std` puro: interval coloring por
  `[birth, death]`, aliasing de buffers disjuntos no tempo, `ArenaSlab` com
  views que zeram a região, helpers para views simultâneas (`raw`+`h`).
- `src/simulation/closed_loop_organism.rs` — feature `arena` (off por
  default): `u`/`raw`/`h` em slab; sem a feature o caminho owned original
  fica bit-idêntico (golden FNV `0x6385894703ce0f36`).
- `docs/ARENA_PLANNER_GATE.md` — critérios congelados **antes** do código;
  resultado: PASS 1–4, 5º por ruling. T0 arena 227.460 B / 0 allocs
  (default 227.340 B); bench `organism` +2,9% (não-gate). Aliasing zero nesta
  configuração (esperado); o valor v1 é o mecanismo provado.

### 3. GPU: NVRTC → WGSL

- `docs/GPU_PLAN.md` (nota 2027-01-02): o AETHER já compila WGSL em runtime
  via wgpu, cobrindo o caso "compilar kernel sem SDK" do NVRTC; nenhuma
  condição de admissão mudou.

## Lições de processo

- Scanner de gate precisa ser fail-closed em **cobertura** (arquivo fora do
  manifesto não pode sumir) e no **strip** (char literal `'"'`, raw strings
  `r#"..."#`).
- Testes de determinismo bit-a-bit do organismo: unitários com handles de
  rede esvaziados (UDP tempo-real é flaky); golden capturado ANTES da
  integração para comparar caminhos default vs feature em builds distintos.
- Crítica de gate = sonda ≠ gate: critérios congelados antes da corrida;
  baseline documentado vira evidência, não condição (invariante é o envelope
  T0 de 1.250.000 B).

## Reproduzir

```powershell
python tools/caps_gate.py --selftest
python tools/caps_gate.py --manifest data/caps_manifest.json --pe target/release/aether-organism.exe
cargo +stable-x86_64-pc-windows-gnu test --locked --features arena --lib arena
cargo +stable-x86_64-pc-windows-gnu test --locked --features m4,agent --lib closed_loop_organism
cargo +stable-x86_64-pc-windows-gnu test --locked --features m4,arena --test arena_organism_gate
```

## Deferred minors (revisão final, não corrigidos na v1)

- Match de token por substring por linha (perde `unsafe{`, `use std::{fs, ...}`).
- Parser PE sem delay-import (directory 13); `pe.binary` validado mas não usado.
- `par_f64` panica com buffer de tamanho zero dentro de outro range.
- `active` retém blocos mortos de outro dtype indefinidamente.
- Comentários do `ci.yml` ainda falam em "modo report"; job `caps-gate` não roda `--selftest`.
