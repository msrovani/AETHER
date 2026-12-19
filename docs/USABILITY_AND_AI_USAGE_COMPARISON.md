# Usabilidade e uso real da IA — comparação com a linha de base

**Data:** 2026-12-13 · **Versão:** 0.7.1 · **Gate:** `tests/usability_ai_usage_gate.rs`
**Artefato:** `target/usability_comparison.json`

## 1. Método

- As linhas de base foram lidas dos artefatos do repositório, não digitadas de
  memória: `target/aether_scorecard.json` (regenerado pela auditoria cognitiva),
  `docs/LLM_EDGE_ABLATION.md` (§5, Qwen2.5-1.5B) e `data/aether_e1_abd.json`
  (sonda E1: candidatos `15,5 → 8,1`, acurácia `1,0`, 20 leis).
- A vazão foi reamostrada por 1 s por regime (o bench canônico usa 5 s) no
  próprio gate; os números absolutos variam com a carga da máquina e **não** são
  atribuídos ao código.
- O bloco NixAIOS/JARBAS não existe neste workspace e foi registrado como
  `SKIPPED`, sem inventar resultados.

## 2. Tabela comparativa principal

| Eixo / Métrica | 1º resultado (baseline) | Resultado atual | Δ | Veredito |
|---|---:|---:|---:|---|
| ACQ (quociente cognitivo) | 100,00 | **100,00** | 0 | PARIDADE |
| T12 recall@1 (RAG FHRR) | 1,000 | **1,000** | 0 | PARIDADE |
| T12 latência (µs) | 13,5 | **3,765** | −72,1% | MELHOROU |
| T03 erro pós-ruptura | 0,000155 | **0,000155** | 0 | PARIDADE |
| T08 composto multi-modal | 1,000 | **1,000** | 0 | PARIDADE |
| hot-path bytes (`step_into`) | 0 | **0** | 0 | PARIDADE |
| Vazão Basal p50 (µs) | 146,5 | **67,1** | −54,2% | DENTRO_DO_ORÇAMENTO¹ |
| Vazão Vigilante p50 (µs) | 268,0 | **115,8** | −56,8% | DENTRO_DO_ORÇAMENTO¹ |
| Vazão Crítico p50 (µs) | 508,7 | **212,0** | −58,3% | DENTRO_DO_ORÇAMENTO¹ |
| eq-t/s Basal / Vigilante / Crítico | 804.664 / 462.738 / 240.354 | **1.797.824 / 1.053.956 / 577.449** | +123% / +128% / +140% | DENTRO_DO_ORÇAMENTO¹ |
| Crescimento de memória viva (200 quadros) | 0 B | **0 B** | 0 | SEM VAZAMENTO |
| Pico de memória do processo (MB) | 0,48 (bench) | 74,09 (gate) | — | INCOMPARÁVEL² |
| Candidatos/tarefa no currículo (Q5) | 15,50 | **4,00** | −74,2% | SUPERA BASELINE |
| Redução de busca do currículo | 47,7% | **84,0%** | +36,3 p.p. | SUPERA BASELINE |
| Acurácia do currículo | 1,000 | **1,000** | 0 | PARIDADE |
| Sondas G-ABD por tarefa resolvida | — | **1,5** | — | SEM FALSO ACT |
| OOD bloqueado (20 casos) | 20/20 | **20/20** | 0 | PARIDADE |
| Falso `act` adversarial | 0 | **0** | 0 | SEM FALSO ACT |
| Cobertura / precisão de `act` híbrida | 0,030 / 0,367 | não remedido | — | INCONCLUSIVO³ |
| Bloco NixAIOS/JARBAS | — | — | — | SKIPPED (outro repo) |

¹ A mesma árvore mediu `67 µs` e `176 µs` para o Basal no mesmo dia: a carga da
máquina domina (2,6×). O critério que vale é o orçamento de tempo real
(`p99.9 < 16.667 µs`), que passou em todos os regimes. Ganho de latência **não**
é atribuído ao código.
² O pico de 74 MB é o processo inteiro do harness de teste (threads Kuramoto,
runtime de teste); o baseline de 0,48 MB é o heap do bench isolado. Não são
comparáveis; o que se prova é o não-vazamento (0 B de crescimento).
³ O modelo Qwen da borda não está disponível offline; o artefato mock não é
comparável à ablação real. Não se declara GO nem NO-GO.

## 3. Análise de usabilidade da IA

**Onde a experiência melhorou:**

- **Latência percebida:** com SGDB mock de 300 ms, uma consulta `Fact`
  independente responde em < 200 ms (U08) — o usuário não fica atrás do recall
  de memória de outra sessão.
- **Abstenção acionável:** a resposta de abstenção carrega `probe`,
  `contested_groups`, `rationale` e `digest` SHA-256 de 64 hex (U09) — não é
  silêncio opaco.
- **Governança humana:** mutação `255` fora de loopback é barrada sem segredo
  HITL, aceita com ele e o fato fica citável imediatamente depois (U10).
- **Isolamento:** token de outro organismo recebe `403` e não vaza estado (U11).
- **Aquisição:** o currículo com leis destiladas reduz candidatos em 84% contra
  47,7% da sonda inicial, com acurácia 100% e 0 poda da resposta certa.

**Onde ainda há atrito:**

- **Cobertura híbrida** não foi remedida sem o Qwen; o ganho de cobertura
  atribuído ao núcleo continua não provado.
- **Cauda de latência sob carga** depende da prioridade do processo no SO; não é
  resolvível em user-space puro (p99.9 medido entre 10,1 ms e 29 ms conforme a
  carga).
- **Memória de trabalho de fase** ainda usa a capacidade de 2 corpos no caminho
  de produção; o S-Hop de alta ordem está provado isoladamente.
- **NixAIOS/JARBAS** não vive aqui: voz, anel declarativo e proteção Telepathy
  precisam do repositório de plataforma.

## 4. Ações priorizadas (só o que esta execução respalda)

1. **Manter** o cap de autoridade de memória (120) e o Transplant sem 128 de
   cadeia única: OOD 20/20 e 0 falso `act` adversarial.
2. **Antes de atribuir ganho de vazão**, rodar o bench de 5 s pareado no mesmo
   estado de máquina: a variância de carga (2,6×) é maior que qualquer ganho
   medido.
3. **Remedir a cobertura híbrida** quando o Qwen estiver disponível; até lá o
   item fica INCONCLUSIVO, não GO.
4. **Levar o Bloco D** (voz, `ai-managed.nix`, Telepathy) para o repositório
   NixAIOS/JARBAS, onde os binários existem.
5. **Prioridade de processo** (`SetThreadPriority` / `SCHED_FIFO`) é a única
   alavanca restante para o p99.9 sob carga.

## 5. Reprodutibilidade

```powershell
cargo test --release --features api --test usability_ai_usage_gate -- --nocapture
```

O gate regrava `target/usability_comparison.json` e imprime
`Bloco D: SKIPPED (NixAIOS/JARBAS fora deste repositorio)`.

> **Nota (2026-12-19, W-07):** o campo `generated` do JSON é um literal fixo
> (`2026-12-13`) no template do gate (`tests/usability_ai_usage_gate.rs:144`), e o
> arquivo só é escrito no fim do teste (`:793`), depois dos asserts. Ou seja:
> gate PASS ≠ JSON fresco; se o gate falhar (ex.: p99.9 basal), o JSON não é
> regravado. Não editar o JSON à mão para "parecer fresco" (W-28 retornou
> BLOCKED: regenerar exige editar o teste, fora do escopo de W-28).
