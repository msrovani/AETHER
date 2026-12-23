# Fast-J (registry) — pré-registro e resultado do experimento (2026-12-23)

> **Pré-registro:** `md/L3/mcp/1798061331094007` (gravado no nsgdb **antes** da
> implementação/corrida). **Eixo:** GI-03 (religar órgão dormente, 1 por vez).
> **Estado:** consumo *opt-in* (`set_fast_j_enabled`, default `false`) —
> comportamento de produção inalterado até decisão explícita.

## Desenho congelado

O ganho `fast_j_gain_into` (`src/agent/vertical.rs:224`; `SPECIALIST_DIM = 64`,
mesma dimensão de `law_phase_vector`) passa a ser consumido no
`ConsolidationWorker` quando habilitado: a fase da lei é multiplicada elemento a
elemento pelo ganho do especialista ativo (1,5 no bloco ativo de 4 unidades,
0,5 nos demais, 1,0 sem ativo) antes de `ascend_guarded` em `run_once`
(`src/agent/consolidation.rs`, antigo `:259`).

| Critério | Definição | Resultado |
|---|---|---|
| **F1 — fiação** | Seam com identidade OFF/sem-ativo e blocos 1,5/0,5 ON (unitário) + efeito observável na stream (assinatura/padrão/contagem diferem) | **PASS** — seam verde; na stream de 3 episódios, ON cristalizou 2 especialistas × OFF 1 (assinatura alterada pelo ganho) |
| **F2 — guardrail** | `accepted`/`contradicts` inalterados ON vs OFF na mesma stream | **PASS** — accepted 3=3, contradicts 0=0 |
| **F3 — utilidade** | Ganho em stream real (causal/held-out) | **UNKNOWN** — não medido; este experimento NÃO promove o default |

## Evidência

- Testes: `cargo test --lib agent::consolidation` → **3 passed** (`fast_j_gain_identidade_quando_off_ou_sem_ativo`, `fast_j_on_off_mesma_stream_guardrail_e_efeito`, pré-existente).
- Regressão: `cargo test --test consolidation_worker_gate --features agent,m1` → **PASS** (default-off não quebra o gate `G-LAW → G-ISO → G-MORPH`).
- `rustfmt --check src/agent/consolidation.rs` → limpo.

## Nota de honestidade (transparência de método)

A primeira versão do teste de fiação asseverava igualdade de contagem de
especialistas ON vs OFF — critério **mais forte** que o pré-registro (F2 cobre
apenas `accepted`/`contradicts`). A assertiva falhou (ON=2, OFF=1) e foi corrigida
**para o texto congelado do pré-registro**, tratando contagem de especialistas
como evidência de efeito (F1), não como guardrail. Nenhum número foi ajustado
depois dos dados além dessa correção de leitura, registrada aqui.

## Próximo passo (só com decisão explícita)

Experimento de utilidade em stream real (F3): mesma carga de episódios reais,
ON vs OFF, medindo identificação de lei *held-out* ou transferência — em janela
ociosa e com fila única de `cargo`. Até lá, default permanece `false`.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
