# F2 — Atestação de transição (lab stub) — HITL 2026-12-30

> **Sanção:** dono autorizou implementar a fase F2 *com* autorização explícita
> nesta sessão. Escopo = **lab propose-only**, fora do núcleo.
>
> **Não** adiciona crate ao `aether_engine` (`docs/DEPENDENCY_POLICY.md`).
> **Não** path-dep AGPL Symthaea. **Não** toca T0 / CapGate / porta 1.

## O que é

Harness [`lab/sim/zkp_transition_attest.py`](../lab/sim/zkp_transition_attest.py):

- Serializa `before` / `after` / `claim` / `scope`
- Commitment `SHA-256` canônico (`aether.lab.transition_commit/v1`)
- Verificação local por recomputação + detecção de tamper
- Envelope lab: `action=propose`, `authority<=120`, `effect=null`, `zk_proof=null`

Isto espelha a *ideia* Symthaea de provar transição de estado sem revelar o
estado — mas **só o envelope/commitment**. Prova ZK real = **F2b**.

## O que NÃO é

| Não | Motivo |
|---|---|
| Zero-knowledge proof | Sem prover/circuit |
| Binius / Winterfell / RISC0 | Fora da allowlist; risco AGPL |
| Gate de produto / G1–G7 | `promotes_gate=false` |
| Caminho T0 | I/O e hash só no lab T2 |

## F2b (bloqueado até novo HITL + allowlist)

1. Propor crate MIT/Apache (ou sidecar) com revisão de cadeia.
2. Atualizar `data/dependency_allowlist.json` + `DEPENDENCY_POLICY.md`.
3. Sanção `255` para a crate; feature off by default.
4. Substituir `zk_proof=null` por prova verificável; commitment permanece.

## Comando

```powershell
python lab/sim/zkp_transition_attest.py --out data/lab_zkp_transition_attest.json
```

## Evidência

Ver linha F2 em [`EVIDENCE_TABLE.md`](EVIDENCE_TABLE.md) e fase em
[`ADAPTATION_SYMTHAEA_AETHER_2026-12-30.md`](ADAPTATION_SYMTHAEA_AETHER_2026-12-30.md).
