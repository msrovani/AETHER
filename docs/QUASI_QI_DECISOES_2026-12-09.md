# QUASI-QI — Ledger de decisões (11 issues)

> Sessão de 2026-12-09 · baseline v0.6.20 (`e9cf58e`) · escopo `AETHER` / `org:1/run:0`
> Regra: uma issue por vez; a decisão fica registrada aqui e não é reaberta sem ideia nova + número novo.
> Estados: `pendente` · `decidido` · `bloqueado-HITL`.
> Ordem: 7 parciais na ordem do plano, depois 4 bloqueadas.

| # | Item | Tipo | Estado | Decisão |
|---|---|---|---|---|
| 1 | I1.4 — benchmark externo declarado | parcial | decidido | B (DIMACS/SATLIB externo); fallback C (L2 Wikidata local) sem rede; A (ARC) só após I5.4; D rejeitado |
| 2 | I2.1 — RG no laço M4 | parcial | decidido | B: laço-sombra T2 a cada N quadros; A (T0 direto) só se B mostrar valor; C mantém 0 µs; D rejeitado |
| 3 | I2.4 — G-ISO/G-MORPH em produção | parcial | decidido | B: fiar G-ISO primeiro (0 falso-act, ≤120); G-MORPH só com gate próprio; A rejeitado (atribuição), C rejeitado (menos maduro), D rejeitado |
| 4 | I3.4 — currículo comprimido | parcial | decidido | R: A agora (curva por episódio + yoked em `data/`); B como follow-up (candidatos distintos sob poda) |
| 5 | I4.1 — kernel WGSL de Langevin | parcial | decidido | B → A: completar oráculo (block-Gibbs + energia) e depois kernel WGSL; NO-GO ambiental se não houver adaptador |
| 6 | I5.0 — parser e mapa semântico | parcial | decidido | B: ampliar corpus ≥768 e depois ZCA + re-medir AUC vs doador 0,6909; GO condicionado |
| 7 | I5.4 — arena ARC-like tipada | parcial | decidido | B: transdutor grade→restrições + núcleo + reconstrução, recorte de restrição exata; GO condicionado |
| 8 | I4.2 — PID de temperatura | bloqueado → executável | decidido | A: PID no oráculo CPU agora, portar ao kernel depois; GO condicionado |
| 9 | I4.3 — GPU → verificador | bloqueado → executável (lado verificador) | decidido | A: pipeline candidato→verificador no oráculo CPU agora; fonte GPU depois; GO condicionado |
| 10 | I6.1 — F4 v3 com sanção 255 | bloqueado-HITL | decidido | A: preparar pacote v3 sem medir; execução só com token HITL; GO condicionado à sanção |
| 11 | I6.2 — flip A5/M5 | bloqueado-HITL | decidido | C: integrar M5 denso em T2 opt-in e medir; A5 fica off (flip é decisão de produto/HITL) |

## Registro

### 1 · I1.4 — benchmark externo declarado (2026-12-09) · DECIDIDO
**Caminho aprovado:** B (DIMACS/SATLIB externo) com fallback C (`data/l2_wikidata.jsonl`) se a rede não for autorizada. A (ARC público) só depois de I5.4; D (gerador local congelado) rejeitado por auto-referência.
**Por quê:** o núcleo é solver CNF e E1/E2 medem compressão de busca; instâncias externas testam a alegação sem acoplar ao transdutor inacabado.
**Próximo passo de implementação:** adaptador DIMACS → `Vec<Clause3>` + split held-out com hash e `run_id`; medir E1/E2 no corpus externo; artefato em `data/`.

### 2 · I2.1 — RG no laço M4 (2026-12-09) · DECIDIDO
**Caminho aprovado:** B — laço-sombra T2 a cada N quadros, publicando `macro_order`/`macro_signature` para a decisão e para o G-ISO, com o T0 intocado. A (fiar no T0 direto) só depois que B mostrar valor e orçamento; C é o estado atual (0 µs); D rejeitado.
**Por quê:** mede contribuição sem apostar o contrato de 81,3 µs/0 alloc.
**GO de B:** `macro_order > 0,8`, CBF = 0, ≥1 decisão alterada com 0 falso-act, p99 do T0 inalterado, custo amortizado declarado; autoridade ≤120 (128 só com 2 cadeias).

### 3 · I2.4 — G-ISO/G-MORPH em produção (2026-12-09) · DECIDIDO
**Caminho aprovado:** B — fiar G-ISO primeiro, consumindo a assinatura macro do I2.1-B; G-MORPH permanece em biblioteca até gate próprio. A rejeitado (junta dois riscos sem atribuição); C rejeitado (bacia de alvo arbitrário ainda aberta); D rejeitado (não muda nada).
**GO de G-ISO em produção:** domínio distante ⇒ `Abstain`; domínio próximo + lei aceita ⇒ transferência com autoridade ≤120; **0 falso-act**; p99 T2 dentro do orçamento; 128 só com duas cadeias independentes.
**Gate posterior de G-MORPH:** densidade >0,30, coerência ≥0,60, piso 0,15, sem runaway em N quadros, bacia reutilizável (não só evento).

### 4 · I3.4 — currículo comprimido (2026-12-09) · DECIDIDO
**Caminho aprovado:** R — A agora (emitir por episódio: com lei, sem lei, yoked e tamanho da biblioteca; artefato `data/aether_curriculum_curve.json` com `run_id`/host/seed), e B como follow-up (contagem de atribuições candidatas distintas sob poda vs sem poda).
**Por quê:** A usa séries que já existem; B só vale quando a biblioteca de macros voltar a comprimir (hoje NO-GO por MDL).
**GO de A:** curva decrescente na segunda metade; cauda com lei ≤0,7× sem lei; yoked não melhor; 0 inversões; artefato em `data/`.
**NO-GO de A:** curva plana, yoked empata/supera, inversões >0, artefato só em `target/`.

### 5 · I4.1 — kernel WGSL de Langevin (2026-12-09) · DECIDIDO
**Caminho aprovado:** B → A — completar o oráculo (block-Gibbs por grafo de fatores + traço de energia) e depois implementar o kernel WGSL contra ele. Sem adaptador GPU nesta máquina, o resultado é NO-GO ambiental e o oráculo fica.
**Por quê:** kernel sem referência certificável não é verificável; o oráculo atual cobre Langevin em Ising, não block-Gibbs em fator.
**GO de A:** estado/energia por partícula dentro da tolerância vs oráculo; determinismo por semente; ≥2× qualidade/ms vs Dreamer sequencial; VRAM ≤4,5 GB; fallback CPU; p99 T2.
**NO-GO de A:** referência no T0, não-determinismo, qualidade pior, sem adaptador (ambiental).

### 6 · I5.0 — parser e mapa semântico (2026-12-09) · DECIDIDO
**Caminho aprovado:** B — ampliar o corpus para ≥768 fatos (idealmente referência de 100k) e depois ZCA + re-medição.
**Por quê:** com corpus < dimensão o ZCA é rank-deficiente por construção; binding de triplas não cria vizinhança semântica; adiar deixa o gargalo.
**GO de B:** AUC ≥0,73 com IC bootstrap não sobreposto ao doador 0,6909; `gato`/`gata` resolve; recall@1 ≥0,90 na fixture; typo de 1 caractere não pior; autoridade ≤120.
**NO-GO de B:** instrução de consulta, whitening diagonal, hash edge sozinho, AUC abaixo do doador ou regressão no typo.

### 7 · I5.4 — arena ARC-like tipada (2026-12-09) · DECIDIDO
**Caminho aprovado:** B — transdutor grade→restrições + núcleo (`VerticalSession`/DPLL/Ising) + reconstrução do testemunho, começando por tarefas de restrição exata; abstenção calibrada.
**Por quê:** A mede o harness, C é o estado atual, D perde o teste do núcleo como motor de raciocínio sobre grade.
**GO de B:** precisão de `act` = 1,0, 0 falso-act, abstenção sem testemunho único, ECE ≤0,10, candidatos/tarefa caindo com a biblioteca.
**NO-GO de B:** pixel no T0, resposta sem testemunho único, cobertura 0, ou indução direta vencer o núcleo nas mesmas tarefas (gargalo do transdutor registrado).

### 8 · I4.2 — PID de temperatura (2026-12-09) · DECIDIDO
**Caminho aprovado:** A — implementar o PID no oráculo CPU agora e portar ao kernel depois. O bloqueio técnico caiu com a decisão de priorizar o oráculo.
**Por quê:** lei de controle é independente de GPU e mensurável deterministicamente; B desperdiça o oráculo; C muda passos em vez de temperatura; D mantém bloqueio inexistente.
**GO de A:** variância de energia em faixa, sucesso ou tempo-até-alvo melhor que temperatura fixa com o mesmo número de partículas, sem oscilação sustentada, determinístico, T0 intocado.
**NO-GO de A:** oscila, perde para temperatura fixa, muda o T0 ou ganho dentro do ruído.

### 9 · I4.3 — GPU → verificador (2026-12-09) · DECIDIDO
**Caminho aprovado:** A — construir o pipeline candidato→verificador com o oráculo CPU como fonte e trocar para GPU quando o kernel existir.
**Por quê:** o contrato é agnóstico à fonte; B fica bloqueado por dois itens; C é subconjunto; D perde a linha.
**GO de A:** todo candidato aceito certificado (`violations == 0`), 0 unsound, taxa certificada/ms ≥ base sequencial, desempate determinístico, autoridade ≤120, nunca `act` automático.
**NO-GO de A:** aceitar sem certificado, unsound >0, taxa pior ou efeito no T0.

### 10 · I6.1 — F4 v3 com sanção 255 (2026-12-09) · DECIDIDO
**Caminho aprovado:** A — preparar o pacote v3 (dataset file-level gold, hash antes de medir, script, gate inalterado) sem medir; a corrida só ocorre com token HITL.
**Por quê:** respeita o invariante de 255, transforma bloqueio em comando único e não baixa o teto. B só se o humano decidir agora; C abandona o desenho; D perde a preparação.
**GO (após sanção):** `hit@5 ≥ 0,974` no mesmo gate e protocolo congelado.
**NO-GO:** re-tunar após medir, reusar v1, misturar eras/dims, baixar teto ou 255 automático.

### 11 · I6.2 — flip A5/M5 (2026-12-09) · DECIDIDO
**Caminho aprovado:** C — integrar o M5 denso num caminho T2 opt-in e medir; A5 permanece off até decisão humana de produto.
**Por quê:** o flip do A5 muda o caminho de produção e exige o humano; o M5 é o item com potencial de tese e T2 não exige 255.
**GO de C:** T2 opt-in, D=160, ≥1.024 padrões, P=128 no orçamento declarado, bacia medida com honestidade, default off, T0 intocado.
**NO-GO de C:** T0, default ligado, bacia "resolvida" sem número, mudança no T0.

---

## Consolidação (11/11 decididas)

| # | Item | Caminho aprovado |
|---|---|---|
| 1 | I1.4 | B DIMACS/SATLIB; fallback C L2 Wikidata; A ARC após I5.4 |
| 2 | I2.1 | B laço-sombra T2 do RG |
| 3 | I2.4 | B G-ISO primeiro; G-MORPH com gate próprio |
| 4 | I3.4 | A curva por episódio; B follow-up |
| 5 | I4.1 | B oráculo block-Gibbs → A kernel WGSL |
| 6 | I5.0 | B corpus ≥768 → ZCA |
| 7 | I5.4 | B transdutor tipado grade→restrições |
| 8 | I4.2 | A PID no oráculo CPU |
| 9 | I4.3 | A pipeline candidato→verificador no oráculo |
| 10 | I6.1 | A pacote F4 v3; corrida só com token HITL |
| 11 | I6.2 | C M5 denso T2 opt-in; A5 off |

Nenhuma decisão autoriza 255 automático. Itens 10 mantêm a dependência HITL; itens 2, 3, 5, 7, 8, 9 e 11 são executáveis em T2 sem tocar o T0.
