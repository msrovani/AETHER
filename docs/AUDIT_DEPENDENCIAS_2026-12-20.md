# Auditoria de dependências (A15) — 2026-12-20

Consulta de vulnerabilidades conhecidas contra o `Cargo.lock` deste repositório.

- **Método:** API pública do OSV (`POST https://api.osv.dev/v1/querybatch`) com as
  507 crates de origem `crates.io` do lockfile (pacotes do workspace ficam de
  fora), seguida de `GET /v1/vulns/{id}` para faixa afetada. `cargo audit` não
  está instalado nesta máquina; o OSV cobre as mesmas bases (RustSec + GHSA).
- **Data:** 2026-12-20. Repetir quando o lockfile mudar.

## Vulnerabilidades encontradas

| Advisory | Crate@versão | Corrigido em | Caminho reverso | Alcance real |
|---|---|---|---|---|
| RUSTSEC-2026-0620 (AVX-512) | `curve25519-dalek@4.1.3` | 5.1.0 (major) | `ed25519-dalek` (feature `crypto`) | O backend AVX-512 **não** é compilado: a árvore habilita só `alloc`, `digest`, `precomputed-tables`. Não alcançável nesta configuração. |
| RUSTSEC-2026-0002 (Stacked Borrows) | `lru@0.12.5` | 0.16.3 | `ratatui` (dashboard TUI) | UI opcional; fora do T0 e da escada de autoridade. |
| RUSTSEC-2026-0253 (UAF em `pop()`) | `lru@0.12.5` | 0.18.2 | `ratatui` (dashboard TUI) | Idem. |
| RUSTSEC-2026-0195 (DoS de namespace) | `quick-xml@0.30.0` | 0.41.0 | `zbus_xml` → zbus/arboard (clipboard/dbus, opcional) | Só no caminho de XML do zbus; não é o parser JSON/DIMACS do núcleo. |
| RUSTSEC-2026-0194 (tempo quadrático) | `quick-xml@0.30.0` | 0.41.0 | idem | idem. |

## Avisos de manutenção (sem vulnerabilidade)

`paste@1.0.15`, `ttf-parser@0.25.1`, `zbus_names@3.0.0`, `zvariant@4.2.0`,
`zvariant_derive@4.2.0` — unmaintained, sem CVE associado. Nenhuma ação sem
revisão de supply chain.

## Triage

- `cargo update -p lru` e `cargo update -p curve25519-dalek`: **0 pacotes
  atualizados** (nenhuma versão compatível corrigida na faixa exigida pelos
  pais).
- `quick-xml@0.30.0`: preso pelo `zbus_xml 4.0` (`^0.30`); o fix é 0.41.0.
  (Histórico: resolvido pelo upgrade do `eframe` na seção seguinte.)

## Resolução (2026-12-20, HITL aprovado)

| Item | Ação | Resultado |
|---|---|---|
| 1 | `ratatui 0.29 → 0.30.2` | `ratatui 0.30` não usa mais `lru`; o grafo passou a `lru 0.18.5` (≥ 0.18.2) → **RUSTSEC-2026-0002 e -0253 fechados**. `cargo check` verde sem mudança de código do dashboard. |
| 2 | `ed25519-dalek 2 → 3.0.0` (+ feature `alloc`, exigida pelo `pkcs8` no v3) | `curve25519-dalek 5.1.0` no lockfile → **RUSTSEC-2026-0620 fechado**. Gate `receipt_signing_gate` 2/2 verde. |
| 3 | `quick-xml 0.30.0` | **RESOLVIDO por `eframe 0.29 → 0.38.1`** (backend glow; o default 0.38 é wgpu, que não compila neste host por erro upstream do `wgpu-hal 30`). A cadeia subiu para `zbus 5`/`zbus_xml 5` e o `quick-xml 0.30` **saiu do lockfile**; resta `quick-xml 0.41.0` (via `wayland-scanner`), acima do fix. `cargo check --features dashboard` verde após migrar a API do dashboard (`App::update`→`ui`, `Panel` unificado, `Margin` i8, `Frame::NONE`/`corner_radius`, `StrokeKind`). |

