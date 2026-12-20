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

## Ações necessárias (exigem decisão HITL)

1. Atualizar `ratatui` (dashboard) para uma linha que use `lru >= 0.16.3`.
2. Atualizar `ed25519-dalek` para a linha que usa `curve25519-dalek 5.x`
   (mudança de API na feature `crypto`; exige re-rodar os gates de recibo).
3. Atualizar a cadeia `arboard`/`zbus`/`zbus_xml` quando ela aceitar
   `quick-xml >= 0.41`.

Até lá, os avisos ficam registrados aqui; nenhum deles toca o hot path T0, a
escada de autoridade ou o escopo da memória.
