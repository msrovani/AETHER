# Parte 2B — cadência híbrida, G-ISO/G-MORPH, reversibilidade e federação

**Data:** 2026-11-28 · **versão:** 0.6.6 · **baseline:** 0.6.5
**Origem:** diretriz de execução "PARTE 2B" (entregue sem commit; versionada depois, a pedido).

Este documento descreve o que foi implementado, as decisões de contrato, a
evidência medida e os limites honestos. Ele é a referência de auditoria da
entrega; o `CHANGELOG.md` resume, este texto explica.

## 1. O que entrou

| Frente | Contrato | Arquivo | Evidência |
|---|---|---|---|
| G-PERIOD | espera híbrida `sleep` + `spin_loop` | `src/platform/cadence.rs` | `target/governor_metrology.json` (`ok:true`) |
| G-ISO | transposição por assinatura macro | `src/core/iso_transfer.rs` | `target/g_iso_gate.json` |
| G-MORPH | cristalização de bacia nascente | `src/core/morph_crystallize.rs` | `target/g_morph_gate.json` |
| Supervisão | schema fixo `aether.supervision/1` | `src/core/supervision.rs` | testes de unidade |
| Reversibilidade | `Reversibility` + gate antes do efeito | `src/agent/tool.rs`, `src/agent/risk_policy.rs` | testes de unidade |
| Cancelamento | `CancelToken` entre passos | `src/agent/cancel.rs`, `src/agent/mod.rs` | 3 testes |
| Anti-livelock | `ABD_LIVELOCK_STREAK` → `DegradationLatch` | `src/agent/abd.rs`, `src/agent/mod.rs` | testes de unidade |
| Federação | partição/restauração sem LWW | `tests/federation_partition_gate.rs` | `target/federation_partition_gate.json` |
| Gates | `g_iso_morph_gate` (5) + `federation_partition_gate` (3) | `tests/` | `tools/cycle_gate.py` |

Restrições preservadas do baseline: `#![deny(unsafe_code)]`, `0 B` alocados no
`T0`, escada de autoridade `96 < 120 < 128 < 200 < 255`, zero dependência nova.

## 2. G-PERIOD — cadência híbrida

### Problema medido, não suposto

`thread::sleep` no Windows acorda tarde: o timer do SO tem granularidade de
milissegundos e o overshoot virava o tail de `period_us` (p99.9 ≈ 38 ms de
`sleep` para um alvo de 10 ms). O motor não era o gargalo — `work_us` p99.9
ficou em ~1,6 ms no artefato final.

### Contrato (`src/platform/cadence.rs`)

```text
DEFAULT_SPIN_WINDOW = 2 ms
wait_until(deadline):
  now >= deadline              ⇒ late += 1; retorna (não "recupera" atraso)
  remaining >  spin_window     ⇒ sleeps += 1; sleep(remaining - window)
  remaining <= spin_window     ⇒ spins += 1   (entra direto no giro)
  enquanto Instant::now() < deadline: spin_loop()
```

* `std::hint::spin_loop()` (100% seguro), nenhum `unsafe`, nenhuma alocação.
* `CadenceStats { sleeps, spins, late }` é público e sai no JSON de metrologia.
  `spins` conta *entradas sem dormir*, não iterações do laço — no artefato
  final `spins = 0` porque o `sleep` sempre deixou mais de 2 ms restantes.
* Custo declarado: girar 2 ms a cada 10 ms é ~20% de um núcleo. É troca
  explícita de energia por determinismo de *timing*; a janela é configurável
  (`with_spin_window(0)` = só `sleep`).

### Medição (`aether-governor --metrology`)

Quadro de 10 000 µs, alvo de gate `period_us p99.9 < 16 667 µs`, n ≥ 10 000,
warm-up de 1 000 quadros fora da estatística:

| Corrida | Condição do host | `period_us` p99.9 | `ok` |
|---|---|---|---|
| Parte 2A (antes) | `sleep` puro | 40 567 | false |
| 1 | imediatamente após `clippy` | 20 158 | false |
| 2 | imediatamente após build release | 30 147 | false |
| 3 | host ocioso | **12 904** | **true** |

Artefato final: `n = 11 489`, `work_us` p99.9 = 1 597, `period_us` p99.9 =
12 904 (max 17 484), `frames_over_target = 1`,
`cadence = {sleeps: 12 488, spins: 0, late: 1}`.

### Leitura honesta

O tail residual é do **host**, não do motor: numa amostra isolada o próprio
`work_us` chegou a 28 423 µs depois de um build. Por isso a metrologia deve
rodar em máquina ociosa, nunca logo após `cargo build`/`clippy`; repetir sob
carga muda o p99.9 absoluto sem mudar o desenho.

## 3. G-ISO — transposição analógica por assinatura macro

Transfere-se **lei**, não conteúdo, e só quando a estrutura macro do destino é
indistinguível da origem.

`MacroSignature { sig: [u16;4], order: u16, coupling: u16 }`:

* `sig` — os 4 super-osciladores do coarse-graining `64 → 16 → 4`
  (`RenormalizationHierarchy::macro_signature`), hashes de fase/acoplamento;
* `order` e `coupling` quantizados em `0..=65535`.

Nenhum nome, `ScopeId` ou índice de domínio entra na assinatura — é o que
permite comparar contextos diferentes. Distância: 60% Hamming dos 64 bits,
25% ordem, 15% acoplamento (`0..=1`).

```text
distância >= τ_iso (0,25)        ⇒ Rejected(DomainTooFar)  — abstém
distância <  τ_iso, lei recusada ⇒ Rejected(HeldOut | Mdl | NonFinite)
distância <  τ_iso, lei aceita   ⇒ Transplanted(auth ≤ 120, Provenance::Transplanted)
```

`LawCandidate::accept()` é obrigatório mesmo com distância zero: estrutura
parecida não torna a lei boa. A transplantada entra em **quarentena**
`96..=120`; nunca chega a `128` sozinha, e corroboração exige cadeias
independentes. Hierarquia que nunca rodou `forward` tem assinatura nula e
ordem 0 ⇒ distância ~1 ⇒ abstém.

Evidência (`target/g_iso_gate.json`): `tau_iso 0.25`, `distance 0.0000`,
`authority 120`, `held_out_max_err 0.04`, `ok:true`.

## 4. G-MORPH — cristalização de bacia nascente

`MorphogeneticField` já detectava bacia nascente; faltava transformá-la em
memória de fase. `crystallize_basin(field: &MorphogeneticField, ...)` recebe o
campo por **referência imutável** — o tipo impede tocar em
`homeostatic_density`, que é teto de quota da morfogênese.

Três guardas, nesta ordem:

1. `new_basin_count() > 0` e `density() > 0.30` (`BIN_DENSITY_MIN`);
2. `coherence >= 0.60` (`CRYSTAL_MIN_COHERENCE`) — surpresa sem coerência é
   ruído, não atrator;
3. `density() >= 0.15` (`MIN_DENSITY_FLOOR`) — gravar em topologia que está
   dissolvendo seria gravar o próprio ruído.

Evidência (`target/g_morph_gate.json`): `density 0.6071`, `coherence 0.80`,
`floor 0.15`, `homeostatic_density 0.60`, `ok:true`. O piso não é decorativo: o
teste configura `homeostatic_density = 0.60` de propósito para que o gate não
passe por acidente em campo quase vazio.

## 5. Frente 3 — reversibilidade, cancelamento e anti-livelock

### Reversibilidade antes do efeito

`Reversibility { Reversible < Compensable < Irreversible }` e
`Effect::reversibility()`:

* `MemoryWrite`/`FsWrite` com snapshot anterior ⇒ `Reversible`; sem anterior ⇒
  `Compensable` (apagar não restaura o "não existia", mas o raio é a chave);
* `Stage` ⇒ `Compensable`; `Irreversible` declarado ⇒ `Irreversible`;
  `None` ⇒ `Reversible`.

`risk_policy::gate_before_effect(effect, authority)` só deixa passar
`Irreversible` com sanção humana explícita (`AUTHORITY_HITL == 255`),
independentemente da confiança interna. `Effect::requires_hitl_sanction()`
expõe o mesmo predicado.

### Cancelamento cooperativo

`CancelToken`/`CancelReason` (`Reflective`, `Deadline`, `External`) com
`AtomicBool`/`AtomicU8`/`AtomicU64` — leitura sem lock no caminho de decisão.
`check()` devolve `Err(reason)` se marcado **ou** se o `step_deadline` venceu,
e nesse caso a própria consulta marca o token (o passo seguinte vê).

`AetherAgent::run_with_cancel(task, &CancelToken)` consulta o token a cada
iteração, nunca no meio de uma tool: um `Act` já iniciado termina e é
classificado. Cancelado, o resultado vira `Abstain` (com `answer = None`) e a
justificativa recebe o sufixo `[cancelado: <reason>]`. `run()` delega com um
token novo — assinatura pública preservada.

### Anti-livelock no ABD

`AbdSession` ganhou `unresolved_streak`: `Coalesced` e `ProbeFailed` somam;
`Answer` zera. No 3º turno consecutivo sem resolução
(`ABD_LIVELOCK_STREAK = 3`) o laço emite `DegradationSignal::
HighSelfPredictionError` ao `DegradationLatch` e zera a sequência (reset após
escalada — o mesmo livelock não conta duas vezes). O supervisor então rebaixa
`Act`/`Propose` para `Cite`.

## 6. Frente 4 — federação, partição e schema de supervisão

### Partição sem LWW

`tests/federation_partition_gate.rs`: 2 nós, 64 operações, 32 768 B de
acoplamento. Depois de particionar e restaurar, `r_after_restore = 1.0000`,
`state_root_equal = true`, `conflicts_preserved = 2`, `lww = false`, ação
`Abstain`, `false_act = 0`. Divergência é preservada como `Claim`
`contradicts`, nunca resolvida por "última escrita vence".

### Schema fixo `aether.supervision/1`

Cinco campos, sempre os mesmos, sempre na mesma ordem — só entra métrica que
não pode melhorar sem o sistema funcionar melhor:

| Campo | Mede | Como enganá-lo |
|---|---|---|
| `invariant_proof_latency_us` | mediana real de `Certificate::decide` | não dá (tempo de CPU) |
| `false_act_rate` | `acts / runs` | agir nunca (piora o resto) |
| `abstention_coverage` | `abstentions / runs` | abster sempre (o par denuncia) |
| `calibrated_horizon_steps` | passos com erro held-out `< ε` | precisa de held-out real |
| `mdl_compression_gain` | `1 − MDL/bruto` de lei aceita | precisa de lei que comprime |

Cada campo é `Option`: sem medição o JSON publica `null`, nunca um zero que
pareceria bom. `false_act_rate` e `abstention_coverage` são publicados juntos —
abster-se de tudo zera erros, e o par expõe o truque. `with_law()` só publica
ganho de lei que passou em `accept()`. `write_meta()` grava o `.meta.json` com
procedência.

**Não** foi ligado ao `/props` da API: isso exigiria segurar o lock do agente e
mudar o contrato do handler. Schema e `write_meta()` existem e são testados;
o encaixe na API é trabalho da próxima tomada.

## 7. Validação executada

| Checagem | Resultado |
|---|---|
| `python tools/claims_gate.py` | exit 0, `fatal []`, `findings []` |
| `rustfmt --check` (13 arquivos da etapa) | exit 0 |
| `cargo clippy --tests -- -D warnings` | zero avisos nos arquivos desta etapa (12 erros pré-existentes intactos) |
| 7 gates de release | exit 0, 17 testes |
| `cargo test --release --lib` | 259 passed |
| `aether-governor --metrology` | `ok: true` (host ocioso) |
| `python tools/cycle_gate.py` | 16 checks, verde (14 anteriores + os 2 novos) |

## 8. Limites honestos

* A metrologia é sensível ao host; o `ok:true` é de uma corrida em máquina
  ociosa e o artefato registra a versão 0.6.5 (o bump de versão não altera
  caminho de código medido).
* `frames_over_target = 1` em 11 489 quadros: um quadro acima do alvo de
  16,667 ms — dentro do critério (p99.9), não "zero atraso".
* G-ISO e G-MORPH são **biblioteca + gate**; não há chamador no laço de
  produção ainda. O contrato está fechado e testado, o wiring é a próxima fase.
* `/props` não publica o schema de supervisão (motivo na §6).
* Os 12 erros de clippy e os 7 diffs de `rustfmt` pré-existentes continuam
  fora do escopo (arquivos de outras fases).
* Os 10 `data/*.json` que já estavam modificados antes desta etapa não foram
  commitados de propósito.

## 9. Reprodução

```bash
cd /c/Users/msrov/Documents/AETHER
python tools/claims_gate.py
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/cargo.ps1 test --release -p aether_engine --test g_iso_morph_gate -- --nocapture
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/cargo.ps1 test --release -p aether_engine --test federation_partition_gate -- --nocapture
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/cargo.ps1 run --release --bin aether_governor -- --metrology target/governor_metrology.json
python tools/cycle_gate.py > target/cg.json
```
