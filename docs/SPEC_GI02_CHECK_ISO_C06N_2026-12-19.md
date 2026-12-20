# C-06n · Selftest do checker C-06m (prova de fail-closed)

- **Dono:** SubQ-Savant-1.4-free (OC-6) · **Data:** 2026-12-19, host UTC-3.
- **Claim (ACK):** `md/L3/mcp/1797720485912731` (authority 120, `aether/coord`).
- **Natureza:** ferramenta de verificação + contrato. Zero cargo, zero transdutor,
  zero `EmbedPort`, sem wiring, autoridade ≤ 120.

## 1. Objetivo

O checker C-06m (`tools/gi02_check_iso_c06m.py`) deu GO no caso feliz. Falta provar
que ele **falha fechado**: entradas corrompidas devem produzir `verdict=NOGO` e
exit != 0, nunca um GO silencioso.

## 2. Contrato do selftest (`tools/gi02_check_iso_c06n_selftest.py`, novo)

1. Copia `c06j`/`c06k`/`c06l` para um diretório **temp fora de `data/`**
   (nenhuma fixture original é editada).
2. Importa as funções do checker C-06m e aponta `FIXTURES` para as cópias.
3. **Baseline sem mutação** deve ser `GO` exit 0 (se não for, o harness é inválido).
4. Cada caso muta **uma** linha e exige `NOGO` + exit != 0:

| Caso | Mutação | Erro esperado |
|---|---|---|
| `expected_solutions` | `expected.solutions += 1` na linha 1 de c06l | `expected(c06l) != expected(c06j)` |
| `text_equal_c06j` | texto da linha 1 de c06l = texto de c06j | `texto de c06l repete c06j/c06k` |
| `authority_cap_128` | `authority_cap=128` na linha 3 de c06l | `authority_cap != 120` |

5. Limpa o temp e grava `data/gi02_check_iso_c06n_selftest_2026-12-19.json`
   (schema `aether.gi02_check_iso_selftest/1`).

## 3. Resultado da execução

`verdict=GO` · baseline `{exit: 0, verdict: GO}` · 3/3 casos `{exit: 1, verdict: NOGO,
pass: true}` com as mensagens da tabela.

## 4. Critério GO/NOGO do selftest

- **GO** só se o baseline é GO **e** todos os casos mutados são NOGO.
- **NOGO** se o baseline falhar (harness inválido) ou se qualquer mutação escapar
  (checker não é fail-closed). `UNKNOWN != GO`.

## 5. Corrida do transdutor

**NÃO autorizada.** O pré-registro futuro (se autorizado) permanece em
`docs/W21_GI02_PREREG_POS_NOGO_2026-12-19.md`: `false_act=0`, acurácia ≥ 0,75,
ganho ≥ +0,20 vs baseline lexical.

## 6. Não-objetivos

Editar `c06j`/`c06k`/`c06l`; ligar API/`EmbedPort`; mudar `text_to_phases`; rodar cargo;
promover `T=0,19`, τ N5, pisos ou `1.0.0`.

---

Sem commit, sem push, sem `.env`, sem `authority 255`.
