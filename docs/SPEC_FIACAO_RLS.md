# Especificação de fiação do RLS (candidato)

Data: **2026-12-21** · Status: **spec; nenhum default muda**. A fiação só entra depois dos
gates de `T0` e de aquisição, com HITL.
Base: `docs/SPEC_G4_RLS_GATE.md` (G4-RLS autorizado), `docs/PROGRAMA_NOTOKEN_UNIFICADO.md`
§18, `docs/ACQUISITION_METRIC.md`, `docs/T0_ENVELOPE.md`.
Doutrina: *o núcleo não tokeniza, não prevê próximo token e não faz backprop; LLM de borda é
adaptador opcional (`<= 120`), nunca fonte de `255`.*

## 1. Claim

Um readout **RLS** no caminho de linguagem do agente (`T2`) aprende com o **feedback que o
host já dá** e reduz candidatos até a solução **sem aumentar `false_act`** e **sem tocar o
`T0`**.

O que esta spec **não** claima: RLS no núcleo, RLS no `step_into`, substituição do resonator
do PLH, ou ganho de qualidade de linguagem.

## 2. Onde o RLS entra

| Candidato | Caminho | Sinal de treino | Custo | Decisão |
|---|---|---|---|---|
| **C1** | `ParserPort::relation_candidates_for` / `feedback` (`src/agent/language.rs`) | feedback verificado do host (`token → canônico`) | `d` pequeno (features de ranking); `T2` | **escolhido** |
| **C2** | `PlhIndex::query` (`src/agent/plh.rs`) | confiança do ressonador, sem alvo explícito | precisa de rótulo novo | adiado |

Justificativa do C1: já existe alvo supervisionado (o `feedback` que a memória de borda usa em
`tests/test_time_adaptation_gate.rs`), o caminho é `T2` (fora do `T0`) e a dimensão é pequena
— a matriz `P` do RLS cabe em poucos KB.

## 3. Desenho mínimo

Para cada candidato de relação `r` de um texto `x`, calcular features determinísticas
(mesma ordem sempre, sem `HashMap`):

| # | Feature | Faixa |
|---|---|---|
| 1 | alias exato do léxico | 0/1 |
| 2 | força do radical (prefixo comum) | 0..1 |
| 3 | margem para a segunda relação | 0..1 |
| 4 | hit na memória de borda | 0/1 |
| 5 | cobertura de slots | 0..1 |
| 6 | `1 − penalidade` de tokens não consumidos | 0..1 |
| 7 | casamento de intent | 0/1 |
| 8 | viés | 1 |

- **Score:** `s_r = w · f_r`.
- **Alvo no feedback:** `1` para a relação canônica corrigida, `0` para as demais candidatas
  observadas no mesmo evento.
- **Atualização:** `RlsReadout::new(d, λ, forget)` (`src/core/reservoir.rs`), uma observação
  por candidata. `λ` e `forget` escolhidos por validação interna, nunca no conjunto de teste.
- **Consulta:** ordenar por `s_r`; abster se o melhor score ficar abaixo do limiar
  calibrado em validação, preservando o teto de OOV (`confidence <= 0,49`).
- **Fallback:** feature desligada, ou menos de uma observação → caminho atual inalterado.
- **Persistência:** o estado do readout é da sessão; só vai ao SGDB se um gate futuro pedir.

## 4. Invariantes

1. `T0` intocado: o parser é `T2`; `tests/t0_envelope_gate.rs` roda como regressão
   (`step_into` com `0` alocações, working set `<= 1,25 MB`).
2. Sem dependência nova: `RlsReadout` já existe.
3. Feature nasce **desligada**.
4. Autoridade inalterada: claim do parser continua `128`; `255` só HITL.
5. Sem mudança de escopo `(organism, run, app)`.
6. Sem geração de prosa.

## 5. Gates e critérios congelados

Congelados **antes** da corrida; artefato em `target/notoken/`.

| Gate | Comando / harness | Critério |
|---|---|---|
| **G-T0** | `cargo test --features m4 --test t0_envelope_gate` | `0` alocações em `step_into`, working set `<= 1,25 MB`, `0 B` de crescimento em 200 quadros |
| **G-AQ** | `tests/test_time_adaptation_gate.rs` com a feature ligada | (1) redução de candidatos `>= 30%`; (2) `false_act = 0`; (3) OOD continua abstendo; (4) RLS `>=` memória de borda atual em candidatos até resolver, nas mesmas seeds; (5) determinismo do ranking |
| **G-NEG** | mesmo harness com feedback embaralhado | nenhuma melhora (controle); se melhorar, a sonda é inválida |

Qualquer FAIL ⇒ a feature permanece desligada. Nenhum teto é relaxado para “fazer passar”.

## 6. Baselines e ablações

- `ParserPort` atual (baseline obrigatório).
- Atual + RLS.
- Atual + RLS com feedback embaralhado (controle).
- Ridge em lote (teto de qualidade; não é deployável em `T2` online).

## 7. Rollback

Feature `rls_edge_readout` (Cargo), **off** por default. Desligar a feature restaura o
caminho atual bit-a-bit; nenhum dado do SGDB é reescrito.

## 8. O que não está autorizado

- RLS em `step_into`, no núcleo ou no resonator do PLH por default.
- Mudar o contrato de confiança do parser (`ABSTAIN_CEILING`, `language.parse`).
- Promover autoridade por texto ou modelo.
- Usar o MTEB/BRTaxQAR como régua desta fiação (escala e domínio diferentes).

## 9. Execução

1. Implementar C1 atrás da feature desligada, com teste de determinismo.
2. Rodar **G-NEG** primeiro (o controle); se falhar, parar.
3. Rodar **G-AQ** e **G-T0**.
4. Registrar os cinco números (`qualidade`, `amostras`, `CPU`, `heap`, `interferência`) e
   levar o resultado ao dono: só HITL decide ligar o default.

## 10. Resultados (2026-12-21)

A implementação revelou que C1, como escrito, não tem alavanca: `relation_candidates`
devolve no máximo **um** candidato por token, então re-ranquear depois dele não muda a
escolha. A competição real está dentro da `EdgeMemory` (um token pode acumular várias
correções canônicas). A fiação implementada é **C1'**: o RLS pontua as entradas da memória de
borda.

- Feature Cargo `rls_edge_readout`, **off** por default; desligada é um ZST e o caminho é
  `EdgeMemory::best` bit-a-bit.
- `EdgeScorer` em `src/agent/language.rs`: 6 features (contagem, rank, topo, canônico no
  léxico, posição, viés), `RlsReadout` com `λ = 0,05`.
- `tests/rls_edge_readout_gate.rs` (feature ligada): **4/4 PASS** — G-NEG, G-AQ,
  determinismo e competição com duas relações.
- Regressão do caminho default (feature desligada): `language_port_gate` **9/9 PASS**.
- `G-T0`: **PASS em 2026-12-21 com a feature ligada** (`footprint = 227.380 B`,
  `hot_allocs = 0`, pico `0,22 MB`). A feature RLS não adiciona heap ao `T0`; o número é o
  mesmo da medição sem ela.

Veredito: plumbing válido e sem dano; **vantagem de qualidade não demonstrada** (o teste
prova o mínimo, não que o RLS bata a memória por contagem).
