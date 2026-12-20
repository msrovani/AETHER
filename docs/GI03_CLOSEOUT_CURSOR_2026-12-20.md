# GI-03 · Closeout Cursor apos OC-8 (2026-12-20)

> Read-only no HEAD `cc77846`. Sem ablação. GI-03 continua **UNKNOWN**.

## Ancoras reconferidas

| Fato | Arquivo:linha |
|---|---|
| Fast-J daemon | `src/bin/aether_daemon.rs:642` `fast_g_from_wave` |
| Dreamer daemon | `src/bin/aether_daemon.rs:678` `imagine_futures_into` |
| J_eff comentario | `src/morphogenesis.rs:550` |
| UD-03 fora do lock | `src/api/mod.rs:2203` |
| preload depois lock do agente | `src/api/mod.rs:2360` / `run_owned` `:2371` |
| tool memory `preloaded: None` | `src/agent/tools/mod.rs:322` |
| UD-04 budget de sessao | `src/agent/abd.rs:114` |

Wiring ≠ mediacao. Sem hook de perturbacao de fase e sem ablação 1 vs N,
nao ha GO de religamento.

C-05o F1–F6 do checker GI-02 (`tools/gi02_check_iso_c06m.py:66-75`, `:112`,
`:145`) permanecem abertos. Nao endureci o checker neste closeout: mudar
`shape()` para incluir `params` pode alterar o GO 8/8 e exige pre-registro.
