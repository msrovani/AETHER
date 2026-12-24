# W10 — HITL residual (2026-12-23)

Cada item abaixo continua humano, mesmo com a sanção de intenção `(255)` do pedido de plano. Este arquivo não grava `authority 255`.

| ID | Item | Estado |
|---|---|---|
| W10.1 | Crate nova (`arc-swap`, `egg`, `ort`, solvers in-process) | Não feito. `Cargo.lock` intacto. |
| W10.2 | Mudar `panic=abort` no release | Não feito. `release-unwind` já existe para a API. |
| W10.3 | Layout S0 / LAN / verdict | Intactos. LAN `SO_REUSEADDR` documentado em W9, sem mudança. |
| W10.4 | Reabrir F4, P6, N6, E1 | NO-GO / gates intactos. |
| W10.5 | Promover 120→255 | Recusado. Chat não enfileira promote. |
| W10.6 | Bump `1.0.0` | Linha permanece `0.9.x`. |
| W10.7 | Commit/push | Só quando o gestor pedir. |

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
