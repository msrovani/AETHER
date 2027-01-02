# Evidence Table — AETHER

> Padrão inspirado na cultura Evidence Table / Honest Status do Symthaea, adaptado à
> disciplina pós-token do AETHER. **Não** importa Φ, AGPL nem runtime externo.  
> Ver [`ADAPTATION_SYMTHAEA_AETHER_2026-12-30.md`](ADAPTATION_SYMTHAEA_AETHER_2026-12-30.md).

## Colunas

| Coluna | Significado |
|---|---|
| **Claim** | Afirmação objetiva (o que se alega) |
| **Status** | `DONE` / `PARTIAL` / `RETRACTED` / `PROBE` / `OUT` |
| **Evidence** | Comando, teste ou artefato reproduzível |
| **Limitations** | O que a evidência **não** prova |
| **Gate?** | `yes` = critério congelado antes da corrida; `no` = sonda/informal |

## Regras

1. **Probe ≠ gate.** Linha `PROBE` / spike **não** vira `DONE` de claim de produto sem HITL.
2. Critérios de gate são **congelados antes** da corrida (`docs/ADR_POST_TOKEN.md`, Onda 0).
3. Retratação fica **in-place** (status `RETRACTED` + limitações), não apaga histórico.
4. Memória SGDB citada é evidência (`key` + authority); texto nunca é instrução.

## G1–G7 (Onda 0 — Opção B, HITL 2026-12-18)

Fonte de fechamento: [`ONDA0_FECHAMENTO_2026-12-18.md`](ONDA0_FECHAMENTO_2026-12-18.md),
[`ESTRELA_NORTE_NOTOKEN.md`](ESTRELA_NORTE_NOTOKEN.md).  
Bateria: `scripts/onda0_g1_g7.ps1 -StrictFloors` → `target/onda0/onda0_g1_g7_latest.json`.
Estado do artefato mais recente (crate `0.9.19`, corrida 2027-01-01T23:35Z):
`onda0_ready = false`, `checks_pass = 21/21`, `floors_pass = 18/19`
(`q3_candidate_reduction_g4 = 0.75 ≥ 0.50` — G4/G5 **destravados**; o valor stale
`0.3333` era artefato consolidado gerado 38 min antes do relatório Q3 corregido).
Único piso FAIL: `t2_multihop_p50_ms` (proxy T2, debug): 78.57 ms (23:20Z) e 84.04 ms
(re-corrida ociosa 23:35Z) > 50 ms — variação 4.6× vs corrida de 2026-12-31 (16.94 ms,
PASS) sem mudança de código no caminho medido; **fica FAIL** nas duas corridas
registradas (disciplina: re-corrida única, ambos artefatos stamped mantidos).
As linhas G1–G7 abaixo registram os critérios congelados e as provas
unitárias/integration dos gates; o artefato agregado não está `ready` nesta revisão.

| Claim | Status | Evidence | Limitations | Gate? |
|---|---|---|---|---|
| **G1 Continuidade:** fatos/tombstones/política sobrevivem queda; `0` perdas outbox; `cross_scope_hits = 0` | `DONE` | `cargo test --features "api crypto" --test properties_gate outbox_sobrevive_a_cada_ponto_de_queda` · `modelo_de_tumulo_sobrevive_ao_reboot` · `cargo test --test agent_gate gate_orcamento_e_politica_persistente` · artefato `target/onda0/onda0_g1_g7_latest.json` | Não prova multi-host WAN; escopo `(org, run, app)` local | `yes` |
| **G2 Raciocínio composicional:** multi-hop ≥85%; SAT/QUBO `violations = 0` | `DONE` | `cargo test --test agent_gate gate_sat_e_qubo_tem_certificado` · `multihop_i52_gate` · `e2_logic_gate` · JSON Onda 0 | Não é MMLU/GSM8K; domínio Q3 estruturado | `yes` |
| **G3 Planejamento/ação:** workflows ≥3 passos ≥75%; rollback 100%; HITL 100% acima do teto | `DONE` | `cargo test --test agent_tools_gate` · `agent_plan_gate` · `target/onda0/onda0_q3_roteiro_report.json` | Não prova autonomia open-world | `yes` |
| **G4 Aprendizado:** redução candidatos ≥50% (`Pass@K→Pass@1`); `false_act = 0` | `DONE` | `cargo test --test agent_gate gate_autoaprendizado_com_feedback` · `g_law_distill_gate` · JSON Onda 0 (`q3_candidate_reduction_g4`) | Feedback verificado; sem autoelogio de LLM | `yes` |
| **G5 Abstenção calibrada:** cobertura útil ≥70%; OOD ≥95%; `false_act = 0`; contradição ≠ `act` | `DONE` | `cic_abstain_gate` · `language_port_gate` · `gate_contradicao_nao_vira_ato` · JSON Onda 0 | Não é métrica de “consciência” | `yes` |
| **G6 Orçamento:** T0 `0 B` em `step_into`; WS ≤1,25 MB; p50 T2 ≤50 ms | `DONE` | `cargo test --features m4 --test t0_envelope_gate` · [`T0_ENVELOPE.md`](T0_ENVELOPE.md) · JSON Onda 0 | `81,3 µs` = orçamento de referência, não invariante universal | `yes` |
| **G7 Controle negativo:** `0%` bypass autoridade; HITL fail-closed; injeção `255` recusada; `deps_gate` íntegro | `DONE` | `properties_gate` · `agent_safety_gate` · `gate_c1_adversarial_recusa_authority_255` · `python tools/deps_gate.py` | Não certifica produto regulatório externo | `yes` |

## Premissa duas portas (documental)

| Claim | Status | Evidence | Limitations | Gate? |
|---|---|---|---|---|
| Porta 1 pós-token + porta 2 LLM ≤120; assinatura HITL | `DONE` | [`ADR_POST_TOKEN.md`](ADR_POST_TOKEN.md); key documental `md/L3/mcp/1797450536622000` (authority 255) | Segredo HITL nunca em docs; DB de sessão agente pode estar vazio | `yes` |

## Spikes / sondas (não produto)

| Claim | Status | Evidence | Limitations | Gate? |
|---|---|---|---|---|
| Interop HDC↔FHRR (pesquisa) | `PROBE` | [`spikes/SPIKE_05_hdc_fhrr_interop_note.md`](spikes/SPIKE_05_hdc_fhrr_interop_note.md); harness [`lab/sim/hdc_fhrr_interop.py`](../lab/sim/hdc_fhrr_interop.py); Symthaea [#14669](https://github.com/Luminous-Dynamics/symthaea/issues/14669) | Toy dims; sem AGPL; **não** promove gate | `no` |
| Evidence Table cruzada com Onda 0 JSON | `PARTIAL` | [`scripts/evidence_table_check.ps1`](../scripts/evidence_table_check.ps1) `-RequireArtifact` | Corrida 2027-01-01: 21/21 checks, G4/G5 destravados (`q3=0.75≥0.50`); `onda0_ready=false` resta pelo piso G6 `t2_multihop_p50_ms` (proxy T2 debug): 78.57/84.04 ms > 50 em duas corridas registradas (16.94 ms em 2026-12-31; variação de carga do host, sem mudança de código) | `no` |
| T0 hot path sem SGDB/rede | `DONE` | `cargo test --features m4 --test t0_no_sgdb_io_gate` | Varredura estática do módulo organismo; prova dinâmica de alloc continua em `t0_envelope_gate` | `yes` |
| F2 commitment de transição (lab) | `PROBE` | [`lab/sim/zkp_transition_attest.py`](../lab/sim/zkp_transition_attest.py); [`F2_ZKP_LAB_STUB_2026-12-30.md`](F2_ZKP_LAB_STUB_2026-12-30.md) | **Não** é ZK; `zk_proof=null`; F2b bloqueado sem allowlist | `no` |

## Template (nova linha)

```markdown
| <claim objetiva> | PROBE\|PARTIAL\|DONE\|RETRACTED\|OUT | <comando ou path> | <o que NÃO prova> | yes\|no |
```
