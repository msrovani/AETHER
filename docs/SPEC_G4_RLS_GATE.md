# Especificação do gate G4-RLS (candidato)

Data: **2026-12-21** · Status: **candidato; NÃO promovido**. A promoção exige HITL.
Base: sonda S2c em `docs/PROGRAMA_NOTOKEN_UNIFICADO.md` §16.

## Claim

Uma regra local online (RLS/Sherman–Morrison) iguala o readout ridge no **mesmo
reservatório congelado**, sem passo para trás global.

## Critério congelado (antes da corrida de confirmação)

- **10 seeds pareadas novas** (`SEED ^ 0xC0FFEE ^ (i+1)·0x9E37_79B9`), nunca as da S2c.
- Tarefas: Mackey-Glass e NARMA-10; `train 1200` / `test 500` / `washout 100`; `D = 100`.
- `λ` e esquecimento escolhidos por **validação interna** (últimos 200 do treino).
- **PASS técnico** se:
  1. `rls/ridge <= 1,2` em **toda** tarefa;
  2. `rls/ridge <= 1,0` em **ao menos uma**;
  3. interferência média `<= 0`.
- **FAIL** se qualquer um falhar.

## O que o PASS não é

- Não é promoção a gate nem autoridade `255`.
- RLS é segunda ordem (usa `P`); “local” aqui = **sem backward global**.
- Não cobre EP não-linear nem redes profundas.
- Não muda default, dependência ou escopo.

## Execução

```powershell
$env:AETHER_G4_REHEARSAL = '1'
.\scripts\cargo.ps1 --% test --release --no-default-features --features m1,m5,m7 --test notoken_unified_probe -- --ignored s2c --nocapture
```

Artefato: `target/notoken/g4_rls_gate.json`.
