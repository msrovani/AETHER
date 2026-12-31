# Envelope do T0 (T0/T1/T2)

> Decisão de 2026-12-14. Substitui a leitura de que **todo** caminho do núcleo
> precisaria ser zero-alocação. O invariante operacional é o envelope, não o
> número absoluto de 81,3 µs.

## Camadas

| Camada | O que é | Exigência |
|---|---|---|
| **T0** | `ClosedLoopOrganism::step_into` e os passos do laço de 60 Hz | **0 alocações**, working set `<= 1,25 MB`, determinismo bit-a-bit, período de 10 ms |
| **T1** | uma chamada de motor fora do laço: `relax_into`, `forward_into`, ponte F1, `commit_run` | alocação limitada permitida; medir antes de otimizar |
| **T2** | agente, PLH, consolidação, currículo, ZCA, borda HTTP/SGDB | alocação livre; nunca no `T0` |

`81,3 µs` é o **orçamento de referência** do quadro M4. Medições desta máquina
variaram de 67 a 176 µs conforme carga e perfil; comparação de latência exige
p50 pareado.

## Prova

`tests/t0_envelope_gate.rs` (feature `m4`):

- pegada de heap do organismo após warm-up: **225.460 B** (teto 1.250.000);
- alocações em `step_into`: **0**;
- 200 quadros repetidos: **0 B** de crescimento de memória viva;
- pico do processo no gate: **0,22 MB**.

> **Nota 2026-12-21:** o gate passou a medir **227.380 B** de pegada (com e sem a feature
> `rls_edge_readout`; o parser não está no `step_into`). É um drift de **+1.920 B** frente ao
> valor acima, ainda muito abaixo do teto de 1,25 MB. O envelope não muda; a medição foi
> reconciliada com o gate.

`tests/alloc_invariants.rs` continua válido como banco de provas de `T1/T2`
(solver, onda, ponte, codec, multi-batch) — não é mais o contrato do `T0`.

## Falsificabilidade do hot path (checklist)

Inspirado no padrão Symthaea “ciclo cognitivo não requer read de DB”
(`STORAGE_ARCHITECTURE`), sem importar runtime AGPL. Adequação:
[`ADAPTATION_SYMTHAEA_AETHER_2026-12-30.md`](ADAPTATION_SYMTHAEA_AETHER_2026-12-30.md).

| Invariante | Onde prova | Falha se |
|---|---|---|
| `step_into` sem alocação e sem I/O | `tests/t0_envelope_gate.rs` (feature `m4`) | qualquer alloc / socket / disco no T0 |
| Working set ≤ 1,25 MB; 0 B crescimento em 200 quadros | mesmo gate | teto estourado ou drift vivo |
| Persistência fora do quadro (write-behind) | worker SGDB + outbox — [`SGDB_INTEGRATION.md`](SGDB_INTEGRATION.md) (T0 anel → T1 drain → T2 MCP) | `remember`/`recall` no caminho quente |
| T2 nunca decide o núcleo | contrato T0/T1/T2 neste doc + agente/SGDB | hit de memória ou HTTP como ordem de `act` |

Esta checklist **não** altera os números do envelope nem o gate; só torna o contrato
hot vs durable explícito e citável na [`EVIDENCE_TABLE.md`](EVIDENCE_TABLE.md) (G6).

## O que continua proibido

- alocar em `step_into`;
- `Vec`/`String`/I/O no caminho matemático do núcleo;
- `unsafe` fora dos módulos declarados: os do `src/lib.rs` (`core/spsc_ring`,
  `core/silicon_entropy`, `core/core_topology`, `core/gpu`, `core/sindy_jit`,
  `transducer_host`) mais `platform/s0_mmap` (FFI de mmap) e
  `platform/priority` (prioridade de thread), cada um com
  `#![allow(unsafe_code)]` local e invariantes documentadas.

## Seqlock e memória compartilhada (2026-12-16)

O frame v2 publicado em memória compartilhada não copia bytes de forma não
atômica: as palavras são `AtomicU64` alinhados, a sequência fica ímpar durante a
publicação e par ao final (`Acquire`/`Release`), e o escritor é único por nome
(segundo `create` é recusado). A lógica pura vive em `src/platform/seq_lock.rs`
e roda sob Miri/ASan no CI agendado; fora do Windows `create`/`open` devolvem
`Unsupported` explícito, nunca `Ok` silencioso. O arquivo `tmp + rename`
continua para consumidores externos, e a API no Windows consome o frame
compartilhado com fallback para o arquivo. A suíte
`tests/properties_gate.rs` estressa o segmento real no Windows.
