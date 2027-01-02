# CAPS — capacidades por módulo

Data: 2027-01-02 · Fonte: análise do repo SyedMuzamilM/marrow (Blood 0.0.30)
Spec: `docs/superpowers/specs/2027-01-02-marrow-theft-design.md`
Plano: `docs/superpowers/plans/2027-01-02-marrow-theft.md`
Manifesto: `data/caps_manifest.json` · Gate: `tools/caps_gate.py`

## 1. O que é uma capacidade

Inspirado no `caps: []` do marrow — capacidades declaradas em compile time
(zero fs/net/process/FFI provado, não convencionado). No AETHER, uma
**capacidade** é um poder sobre o sistema operacional (ou sobre a própria
linguagem) que um módulo só pode exercer se a declarar no manifesto. Declarar
`caps: []` é a promessa verificável de que o módulo não toca disco, rede,
processos, FFI, unsafe, GPU nem JIT.

Taxonomia (7 caps, tokens definidos no bloco `caps` do manifesto):

| Cap | Significado | Tokens iniciais |
|---|---|---|
| `fs` | Acesso ao sistema de arquivos | `std::fs`, `OpenOptions`, `std::fs::File` |
| `net` | Acesso à rede | `std::net`, `TcpStream`, `TcpListener`, `UdpSocket`, `ToSocketAddrs` |
| `process` | Spawn de processos filhos | `std::process`, `Command::new` |
| `ffi` | Fronteira com código nativo externo | `extern "C"`, `extern "system"`, `#[no_mangle]`, `dlopen`, `LoadLibrary` |
| `unsafe` | Código `unsafe` (separada de `ffi`: `unsafe impl Send/Sync` não é acesso a SO) | `unsafe fn`, `unsafe impl`, `unsafe {` |
| `gpu` | Acesso a GPU/compute | `wgpu` |
| `jit` | Geração de código em runtime (JIT) | `cranelift` |

`unsafe` é cap separada de `ffi` de propósito: misturar `unsafe impl Send/Sync`
com acesso a SO inflaria exceções e esconderia o risco real.

## 2. Regra — declara, o gate prova

- **Módulo declara, gate prova.** Cada grupo em `modules[]` do manifesto
  declara as caps que usa (`path` pode ser diretório — walker `*.rs` — ou
  arquivo único; `caps: []` = módulo puro). O gate `tools/caps_gate.py`
  prova a declaração por duas camadas:
  1. **Tokens por módulo:** scanner por linha sobre os `.rs` do grupo, com
     comentários (`//` e `/* */`) stripped por máquina de estados que preserva
     a contagem de linhas e respeita strings, char literals (`'x'`, `'"'`) e
     raw strings (`r#"..."#`). Violação = token de uma cap presente no arquivo
     e a cap fora de `modules[].caps` e fora do `except` daquele arquivo.
     Módulos aninhados são uma **partição**: cada arquivo é governado pelo
     módulo de prefixo mais longo (ex.: `src/core/gpu` dentro de `src/core`),
     sem scan duplicado. **Cobertura fail-closed:** todo `.rs` sob `src/` tem
     de pertencer a um módulo; arquivo sem dono entra em `errors` e o gate sai
     com código 1 (inclusive em `report`) — inclui `src/lib.rs` e `src/bin/`.
  2. **Imports PE:** parser PE/COFF (somente stdlib) da tabela de imports do
     binário `aether-organism`; DLL fora de `pe.allow_dlls` (lowercase) e sem
     prefixo em `pe.allow_prefixes` é violação.
- **Fail-closed.** O manifesto é validado estritamente em `load_manifest`:
  chave top-level desconhecida, `mode` inválido, cap fora da taxonomia
  `{fs,net,process,ffi,unsafe,gpu,jit}`, cap desconhecida em `modules[].caps`
  ou em `except`, path de módulo inexistente no disco e arquivo de `except`
  inexistente são erro de schema (`ValueError`) e o gate sai com código 1.
- **Entrada obsoleta = falha.** Exceção (`except`) cuja cap nunca casou nenhum
  token naquele arquivo entra em `stale_excepts` — em `enforce`, falha o gate.
  Exceção obsoleta é declaração sem prova: removê-la é parte da triagem.

Caminhos do manifesto são relativos à raiz do repo (rode a partir dela) e
normalizados com `/`.

## 3. Fases report → enforce

| Fase | `mode` | Comportamento |
|---|---|---|
| Levantamento | `report` | Violações são listadas no JSON; exit 0 mesmo com violações (exceto erro de schema = 1). Serve para triar sem quebrar o CI. |
| Triagem | `report` | Cada violação é corrigida no código, ajustada no token/manifesto, ou excetada com justificativa (§4) até `violations: []`. |
| Enforcement | `enforce` | Exit 1 se houver `violations`, `pe_violations`, `stale_excepts` ou erros. Gate fail-closed no CI. |

A virada `report → enforce` é **mudança de política** (não fato de código) e
depende de **sanção HITL (autoridade 255) do dono** antes de acontecer —
regra "Política ≠ fato" do repo (`docs/ADR_POST_TOKEN.md`; ver também o
registro de revisão em `docs/AI_RULES_REVISION_2026-12-14.md`).

**Virada executada (2027-01-02):** o dono aprovou o plano completo que contém
este item ("implemente o plano") com o report já limpo (`violations: []`,
`stale_excepts: []`); o `mode` virou `enforce` com essa sanção registrada no
ledger da sessão. Isto sanciona a política de CI do manifesto — não é
`Authority::hitl` de memória SGDB nem gravação de fato com autoridade 255.

## 4. Exceções

Exceções são por arquivo (`except` dentro do grupo em `modules[]`) e precisam
de linha justificada nesta tabela. As abaixo já estavam no manifesto inicial
da Task 1; a triagem da Task 4 pode adicionar linhas justificadas.

| Arquivo | Caps excetadas | Justificativa |
|---|---|---|
| `src/core/sindy_jit.rs` | `ffi`, `jit`, `unsafe` | Módulo JIT: `extern "C"`, `cranelift` e blocos `unsafe` são o objeto do módulo, não vazamento de módulo puro. Nota: `extern "C"` em comentário didático é stripped pelo scanner e não conta como uso. |
| `src/core/spsc_ring.rs` | `unsafe` | Ring SPSC com `unsafe impl` (Sync/Send) sobre buffer compartilhado; sem acesso a SO — por isso `unsafe` sem `ffi`. |
| `src/core/core_topology.rs` | `ffi`, `unsafe`, `fs` | Afinidade/topologia de CPU via FFI Win32 (`extern "system"`, `GetLogicalProcessorInformationEx`) e leitura de `/proc/cpuinfo` no Linux (`std::fs::read_to_string`). Exceção auditada já listada no cabeçalho de `src/lib.rs`. |
| `src/core/silicon_entropy.rs` | `unsafe` | `_rdtsc()` em bloco `unsafe` para entropia de silício. Auditado no `src/lib.rs`. |
| `src/core/kuramoto_field.rs` | `net` | Nós do campo de Kuramoto são `UdpSocket` loopback (o mesmo transporte que `src/simulation` usa). |
| `src/core/multi_agent.rs` | `net` | `UdpSocket` do transporte multiagente. |
| `src/core/s0_body.rs` | `fs`, `net`, `process` | Probe S0: arquivo temporário (`std::fs::File`) + bind UDP loopback. `process` casa só `std::process::id()` (montagem do nome do temp) — sem spawn; exceção documenta o token, não um poder novo. |
| `src/core/supervision.rs` | `fs` | Persistência via `std::fs::write` (estado/relatório do supervisor). |
| `src/core/hv.rs` | `fs` | Uso de `std::fs` no módulo HV. |
| `src/core/fhrr_bam.rs` | `gpu` | **Só o nome**: `wgpu_roofline_table()` é função CPU pura (tabela de roofline); o token `wgpu` casa por substring do identificador. Renomear quebraria API pública — exceção é o registro honesto. |
| `src/core/gpu_gate.rs` | `gpu` | **Só o nome**: teste `reflexo_sub_200us_nao_justifica_wgpu`. Sem uso do crate `wgpu`. |
| `src/core/gpu/mod.rs` | `unsafe` | Chamadas `unsafe` do `wgpu` dentro do módulo GPU declarado (`caps: ["gpu"]` em `src/core/gpu`). |

Caps declaradas em nível de módulo na triagem (não são exceções): `src/simulation`
+ `net` (nós UDP localhost de `ClosedLoopOrganism`), `src/core/gpu` como módulo
próprio `caps: ["gpu"]` (partição por prefixo mais longo), `src/platform`
+ `net`/`process` (fronteira de SO por definição: `Command::new` do job object,
`std::process::id()` dos bridges), `src/dashboard` + `net` (`TcpStream` do console),
`src/quasi_qi` + `fs` (leitura DIMACS/artefatos), `src/transducer_host.rs`
`caps: ["ffi", "unsafe"]` (QPC/`GetSystemTimes` via `extern "system"` — a
hipótese inicial `caps: []` estava errada e foi corrigida pela evidência).

**PE (triagem 2027-01-02, binário local `aether-organism.exe`):** o allowlist
inicial só tinha kernel32/ntdll/ucrtbase e reprovou 3 DLLs do próprio SO:
`ws2_32.dll` (Winsock — os nós UDP são `net` declarado), `bcryptprimitives.dll`
(primitiva criptográfica do SO usada pelo `std`) e o prefixo `api-ms-win-core-`
(API-set forwarders, mesma família de `api-ms-win-crt-`). Acrescidas ao
manifesto; nenhuma DLL de terceiro entra no binário.
