# Protocolo de sondas (`sonda ≠ gate`)

> Decisão de 2026-12-14: exploração não paga o pedágio de um gate permanente.

## Definições

| Termo | O que é | Promove algo? |
|---|---|---|
| **Sonda** | uma corrida documentada com números e condições (máquina, corpus, seed) | **não** |
| **Gate** | critério congelado **antes** da corrida + artefato durável + decisão GO/NO-GO | sim (decide o claim) |

## Regras

1. Sonda não muda default, não cria gate novo e não baixa teto.
2. Sonda sempre registra: comando, commit, hash do corpus/manifesto, seed, números.
3. Só um **claim** exige gate. Um NO-GO de gate não se reabre sem um experimento
   novo declarado.
4. Resultado de sonda pode virar gate **depois**, com o critério escrito antes da
   nova corrida.
5. Números de sonda são evidência, nunca instrução.

## Sondas abertas nesta revisão

- I5.2 com outro limiar macro (braço C).
- E1 semântico com outro embedder/calibração.
- S-Hop em outras dimensões/capacidades.
- PLH com outros tetos de shard.
- Multi-hop com `AETHER_MULTIHOP_FACTS` maior.

## Registro

`target/` para saída bruta; a conclusão vai para a seção de auditoria do
documento consolidado com a marca `SONDA` (nunca `GATE`).
