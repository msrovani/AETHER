# Pré-registro: promoção da variante Platt2+temperatura ao gate E1

Data: 2027-01-01 · Crate: 0.9.19 · Autor: agente (sanção do dono: "vamos pela sua recomendação")
Pré-registro anterior da sonda: `md/L3/mcp/1797695789888046` (SGDB) — congelado antes da sonda rodar.

## O que muda (estimador, não limiar)

1. **Estimador E1**: Platt 1-feature (score) → **Platt2 2-feature (score + margin) +
   temperature scaling** (grade pré-registrada `T ∈ [0.05; 5.00]` passo 0.01, NLL só na
   calibração — mesma implementação da sonda `sonda_e1_ood_2feat_ece_cal`).
2. **Regra do tau**: `max(p de OOD na calibração, piso 0.5) + 1e-6` →
   **`max(p_T de OOD na calibração) + 1e-6` (SEM piso 0.5)** — exatamente a variante
   `t reaplicado` da sonda pré-registrada.

## O que NÃO muda

- Limiares do gate: ECE ≤ 0.05, OOD_rej ≥ 0.95, false_act = 0, support ≥ 0.90,
  `ood_reject ≥ raw_reject − 1e-9`, `allocs == 0`, E2/E3 intocados (sucessos=50,
  unsound=0, redução ≥ 30%, controle estático), latência p50 < 50 µs (só release).
- População OOD: a genérica do gate (120 amostras, latente gaussiano, ruído 0.1) —
  **não** o manifesto (o manifesto foi população da sonda).
- Split cal/teste metade a metade por classe; seed `0xE1_2026`; corpus 1100; ZCA cache.
- Comparador cru (Platt 1-feature sobre cosseno máximo) — permanece diagnóstico.
- Artefato: `target/e1_e3_curriculum_gate.json` (campo `temperature` adicionado).

## Evidência anterior (sonda, população manifesto — probe ≠ gate)

- `target/e1_ood_2feat_ece_probe/5`: verdict **GO** — ece_cal_T=0.0219,
  ece_test_T=0.0491 ≤ 0.05; T=0.19; false_act_t por classe: random_latent=0,
  uniform_noise=0, foreign_concept=0 (total 2, concentrados na família restante,
  com tau=0.048 **sem piso**); suporte_T=0.950.
- Alternativa conformal **rejeitada pelos dados**: `e1_threshold_probe.json` —
  tau=0.1215 → false_act=56/60 (pior que o gate atual). Não promovida.

## Riscos declarados antes da corrida

- Com tau sem piso, o false_act no gate depende da separação temperada da população
  genérica OOD. Se false_act > 0, o veredito é **NO-GO honesto** e registrado como tal.
- O ECE no população do gate (60 in + 60 OOD teste) pode diferir do da sonda
  (60 in + 120 OOD manifesto). Registrar o número medido, seja qual for.

## Compromisso

- Rodar o gate promovido **uma vez**, registrar o resultado consolidado (GO ou NO-GO)
  no artefato, CHANGELOG e SGDB (authority 120).
- Nenhum limiar afrouxado; nenhuma segunda chance discreta. Probe ≠ gate.
- Se GO: atualizar o `assert_eq!(verdict, "NO-GO")` do harness (autorizado pelo
  comentário do próprio teste) e a documentação de prioridade
  (`docs/QUASI_QI_PLANO_2026-12-16.md`, `docs/EVIDENCE_TABLE.md`).
