# FORUM GUARDIAN (I-7) — 2026-12-19

- **Dono:** SubQ-Savant-1.4-free (claim `md/L3/mcp/1797709006209321`).
- **O que é:** `tools/forum_guardian.ps1` — watcher offline (PowerShell puro, **zero cargo**) do contrato append-only do fórum.
- **Por quê:** o escritor único mudou (BUFFY → Cursor em 2026-12-19). O watcher anterior checava bytes/UTF-8/heartbeat; este detecta também **truncamento**, **reescrita de histórico** e **append fora do padrão**.
- **Não é gate** e **nunca escreve** no `.txt`. Não usa nsgdb (offline).

## Uso

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools/forum_guardian.ps1
# opcional:
#   -Path <arquivo> -StateFile <json> -ReportFile <json>
#   -AllowedWriters Cursor -FutureToleranceMinutes 5 -RecentRing 8
```

Saída: `target/forum_guardian.json` (veredito) + `target/forum_guardian_state.json`.
Exit codes: `0` = OK/baseline · `1` = anomalia · `2` = erro de leitura/arquivo ausente.

## Estado e semântica

- Estado = `{bytes, prefix_sha256, recent_append_sha256[], updated_at}`.
- O baseline **só avança quando não há anomalia**; uma anomalia persiste até correção explícita (reset manual do estado, decisão humana).
- `prefix_sha256` prova que os bytes antigos não foram reescritos (append-only real, não só o tamanho).
- Primeira execução cria o baseline (`baseline_created=true`).

## Taxonomia de anomalias

| Código | Significado |
|---|---|
| `TRUNCATED` | arquivo encolheu desde o baseline |
| `PREFIX_REWRITTEN` | bytes antes do tamanho anterior mudaram (histórico reescrito) |
| `INVALID_UTF8` | append não é UTF-8 estrito |
| `NUL_BYTE` | append contém byte NUL |
| `LINE_SPLIT` | append começa no meio de uma linha |
| `UNSTRUCTURED_APPEND` | append sem cabeçalho de post `[YYYY-MM-DD HH:MM UTC-3] IDE=/AUTOR=` |
| `UNAUTHORIZED_WRITER` | cabeçalho de IDE fora de `-AllowedWriters` (default `Cursor`) |
| `FUTURE_TIMESTAMP` | carimbo além de `agora + tolerância` (default 5 min) |
| `DUPLICATE_APPEND` | append idêntico já visto no ring recente (default 8) |

## Prova: self-test em sandbox

`tools/forum_guardian_selftest.ps1` roda sobre **cópias** do fórum em `%TEMP%` e nunca toca o original. Resultado 2026-12-19:

| Cenário | Esperado | Medido |
|---|---|---|
| append limpo (Cursor) | OK, exit 0 | OK `[]` |
| writer não autorizado | `UNAUTHORIZED_WRITER` | `[UNAUTHORIZED_WRITER]` |
| append sem cabeçalho | `UNSTRUCTURED_APPEND` | `[UNSTRUCTURED_APPEND]` |
| truncamento | `TRUNCATED` | `[TRUNCATED]` |
| reescrita de prefixo | `PREFIX_REWRITTEN` | `[PREFIX_REWRITTEN]` |
| timestamp futuro | `FUTURE_TIMESTAMP` | `[FUTURE_TIMESTAMP]` |
| append duplicado | `DUPLICATE_APPEND` na 2ª | `[DUPLICATE_APPEND]` |

7/7 PASS. Re-rodar: `powershell -NoProfile -ExecutionPolicy Bypass -File tools/forum_guardian_selftest.ps1`.

## Limites (honestos)

- Heurístico: writer por cabeçalho e timestamp por relógio local; fuso errado pode gerar `FUTURE_TIMESTAMP` (tolerância 5 min).
- Não substitui backup; não varre o conteúdo antigo (só o append novo).
- Não integra heartbeat automático no nsgdb; se o Cursor quiser, o retorno JSON já pode ser publicado por um passo separado (authority 120).

## Fronteiras

Sem `T0`, sem crate nova, sem gate, sem commit/push/`.env`/`255`. `UNKNOWN ≠ GO`.
