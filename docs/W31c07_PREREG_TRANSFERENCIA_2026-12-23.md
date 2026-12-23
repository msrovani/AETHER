# C-07 · Pré-registro: transferência entre cadeias distintas (2026-12-23)

> Escrito ANTES da implementação e da corrida. `UNKNOWN ≠ GO`. Autoridade ≤ 120.
> Default-off; nenhuma busca de produção muda.

## Pergunta

No C-06 as macros só ajudaram na cadeia em que nasceram. Macros extraídas de
cadeias curtas ajudam em cadeias longas **diferentes** que reusam os mesmos motivos?

## Geração (por seed)

- 11 primitivas para gerar (sem `Identity`); a busca usa as 12.
- 4 motivos distintos de 3 operadores, cada um sem solução em depth ≤ 2.
- **Treino:** 20 cadeias de 4 operadores: 5 por motivo, com um operador
  aleatório antes ou depois. Nenhuma cadeia de treino junta dois motivos.
- **Teste:** os 12 pares ordenados de motivos distintos (6 operadores). Entram só
  os **difíceis**: primitivas em depth 4 param em `Exhausted`.
- Usa-se o primeiro conjunto de motivos com ≥ 8 testes difíceis, em até 200
  tentativas. Tentativas e descartes são reportados.
- 8 pares de treino, 3 de validação e 1 de teste por tarefa.

O filtro garante que nenhum teste equivale a um treino (treino ≤ 4 operadores).
Ele não consulta macros, mas encarece as primitivas por construção.

## Braços (poda C-05, aprofundamento iterativo)

- **P:** primitivas, depth 1 a 6.
- **T:** primitivas + macros extraídas das provas de treino da própria seed, depth 1 a 3.
- **U:** igual a T, com as macros da seed seguinte (circular). Controle negativo.
- **O (descritivo):** primitivas + os 4 motivos verdadeiros, depth 1 a 3.

As provas de treino vêm de primitivas em depth 1 a 4. O extrator não recebe os
motivos. A biblioteca fica congelada antes do teste.

## Critério congelado

Seeds `0x4E360021..2A` (10, novas). Acerto = `Certified` e saída correta em `test.1`.

- **G1 (transferência):** acertos(T) > acertos(U) em ≥ 8/10 seeds.
- **G2 (custo com aprendizado incluído):** (gerados no treino + gerados de T no
  teste) / gerados de P no teste ≤ 0,50 em ≥ 8/10 seeds.
- **G3 (alcance):** acertos totais(T) ≥ acertos totais(P).
- **G4:** falsos-atos de T = 0.
- **GO_C07 = G1 ∧ G2 ∧ G3 ∧ G4.** Menos de 10 seeds válidas ou qualquer estouro do
  teto de 1 GiB lógico por busca = `UNKNOWN`. Caso contrário, NO-GO.

## O que um GO não diz

Os motivos compartilhados são plantados pelo gerador. GO mostra que o extrator os
recupera e que eles servem em composições novas; não mostra que tarefas reais
têm essa estrutura. **Não** promove E1/N6.

Seeds em paralelo com `std::thread::scope`; tempo não é critério. Verificação de
viabilidade só com as seeds `0x52` e `0x53`. Uma corrida, sem ajuste depois do dado.

Artefato: `data/n6_c07_transfer_2026-12-23.json`.
