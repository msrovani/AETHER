# C-07 · Resultado: transferência entre cadeias distintas (2026-12-23)

> Pré-registro: `docs/W31c07_PREREG_TRANSFERENCIA_2026-12-23.md`
> (`md/L3/mcp/1798063774519019`). Uma corrida, critério inalterado.
> Artefato: `data/n6_c07_transfer_2026-12-23.json` (SHA-256 `85CCEEF2...`).
> Autoridade ≤ 120.

## Veredito: NO-GO (G3 falhou). E1/N6 segue NO-GO.

96 tarefas de teste em 10 seeds válidas; 200 tarefas de treino.

| Braço | Acertos | Falsos-atos | Gerados no teste |
|---|---|---|---|
| P: primitivas, depth ≤ 6 | 93 | 3 | 10.529.604 |
| T: macros da própria seed | 73 | 0 | 174.816 |
| U: macros de outra seed | 0 | 0 | 392.700 |
| O: motivos verdadeiros | 96 | 0 | 26.192 |

- **G1 PASS (10/10):** T > U em todas as seeds.
- **G2 PASS (10/10):** razão 0,063 a 0,260 com o treino incluído. No total,
  (899.761 + 174.816) / 10.529.604 = 0,102.
- **G3 FAIL:** 73 < 93.
- **G4 PASS:** nenhum falso-ato de T.

Recontagem independente das linhas brutas: mesmos números.

## Leitura

- Há transferência neste gerador: macros aprendidas em cadeias de 4 operadores
  resolveram 73 de 96 composições inéditas de 6, e macros alheias nenhuma.
- A biblioteca é incompleta: 15 dos 40 motivos foram extraídos literalmente. Com
  os 4 motivos verdadeiros, a mesma busca acerta 96/96. O limite está no que foi
  extraído, não na busca com macros.
- Causa provável, **não medida**: a prova encontrada pode ser um programa
  equivalente ao motivo, e o extrator conta sequências literais.
- T perdeu 21 tarefas que P acertou, todas por `Exhausted` (abstenção), e acertou
  uma que P errou.

## Exploratório, posterior ao dado (não é resultado)

Recalculado das linhas: usar T e recorrer a P só quando T esgota daria 94/96
acertos, 0 falsos-atos e 0,308 do custo de P com o treino incluído. Precisa de
pré-registro e seeds novas para valer.

## Limites

1. Os motivos comuns são plantados pelo gerador; nada aqui diz que tarefas reais
   têm essa estrutura.
2. O filtro de testes difíceis encarece P por construção.
3. U acertar 0 é esperado quando as macros alheias não servem: os testes exigem
   ao menos 5 primitivas e U tem 3 átomos.
