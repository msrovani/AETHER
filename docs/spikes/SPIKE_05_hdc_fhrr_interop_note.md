# SPIKE-05 — Interop HDC ↔ FHRR (note / fixtures) — propose-only

- **Data:** 2026-12-30
- **Tipo:** micro-spec de pesquisa. **NÃO implementa** o spike; **sem crate nova**;
  **não altera o T0**; **não entra** no índice canônico de 4 spikes
  (`docs/spikes/README.md`).
- **Contexto:** adequação Symthaea → AETHER
  ([`ADAPTATION_SYMTHAEA_AETHER_2026-12-30.md`](../ADAPTATION_SYMTHAEA_AETHER_2026-12-30.md)).
- **Issue bilateral:** [symthaea#14669](https://github.com/Luminous-Dynamics/symthaea/issues/14669).

## Ponto focal

O AETHER já usa VSA/FHRR (`src/core/fhrr.rs`) para fatos relacionais
(`subject ⊗ relation → value`). O Symthaea usa HDC BinaryHV (16 384D) com
bind / bundle / similarity. Uma **note + fixtures** de interop (sem LLM) testa se
as operações algébricas sobrevivem a um mapeamento lossy fase↔binário — pesquisa
de representação, **não** claim de consciência.

## Fatos de partida

- FHRR nativo AETHER; transplante no agente (`docs/AETHER_AGENT.md`).
- HDC documentado no README / architecture do Symthaea (AGPL) — **não** linkar
  crates AGPL no `aether_engine`.
- Spikes canônicas = 4; este arquivo é **propose-only** / `PROBE` na
  [`EVIDENCE_TABLE.md`](../EVIDENCE_TABLE.md).

## Hipótese falsificável (H)

Existe um mapeamento documentado (dimensão, ruído, perda) tal que, num corpus
toy de fatos relacionais:

1. bind/bundle/similarity FHRR e HDC concordam em ranking top-1 em ≥ P% dos
   casos (P pré-registrado antes da corrida);
2. round-trip lossy documentado não inventa `act` (certificado / abstenção
   AETHER intactos);
3. zero dependência AGPL no tree MIT/Apache do engine.

## Harness lab (F1 — sem cargo no engine)

```bash
python lab/sim/hdc_fhrr_interop.py --out data/lab_hdc_fhrr_interop.json
```

Emite envelope propose-only (`authority<=120`, `promotes_gate=false`). Toy HDC
binário + fases FHRR-like em Python puro (sem AGPL, sem numpy).

## Medida (cargo no engine — só com HITL)

1. Fixture JSONL mínima (N fatos) + harness Rust **local** (sem path-dep Symthaea).
2. Tabela de concordância top-1 / Hamming-vs-fase.
3. Linha Evidence Table: Status `PROBE` até HITL promover (se algum dia).

## Critério pré-registrado GO/NO-GO

- **GO (pesquisa):** concordância ≥ P% **e** zero crate AGPL no engine **e** T0
  intocado.
- **NO-GO:** qualquer path-dep AGPL; mudança em `step_into`; promoção silenciosa
  a gate de produto; uso de LLM como “ponte”.
- Sonda **não promove** gate; cargo só após HITL + `docs/DEPENDENCY_POLICY.md`
  se houver dep nova.

## Explicitamente FORA

- Φ / IIT / Butlin como métrica de sucesso.
- Merge de monorepo Symthaea.
- ZKP/Binius (fase F2 da adequação — HITL separado).

## Próximo passo (humano)

1. Fixar P% e N do corpus **antes** de qualquer corrida.
2. Decidir se o harness vive em `lab/` (fork HITL) vs note só-docs.
3. Não alterar `docs/spikes/README.md` canônico sem arbitragem HITL.
