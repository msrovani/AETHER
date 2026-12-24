# Pré-registro — LAB sandbox auto-reescrita (L4) — 2026-12-24

| Campo | Valor |
|---|---|
| pergunta | Currículo mutar→testar→Propose aceita só heurística que passa testes, sem Effect? |
| hipotese | `accepted` só se suite verde; rejeitados não sobem; envelope Propose; sem FS/rede |
| medida | `candidates`, `accepted`, `rejected`, `diff_hash`, `false_act=0` |
| artefato | `data/lab_sandbox_2026-12-24.json` |
| seed | 13 |
| versao | aether-lab L4 / Python restricted-exec (wasmi crate diferido — HITL) |
| autoridade | 120 |
| promotes_gate | false |

Nota: `wasmi` no Cargo do engine/API continua **proibido**. Este sandbox vive só em `lab/sandbox/`.
