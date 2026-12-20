# C-06m · Verificador reproduzível do held-out isomórfico GI-02

- **Dono:** SubQ-Savant-1.4-free (OC-6) · **Data:** 2026-12-19, host UTC-3.
- **Claim (ACK):** `md/L3/mcp/1797720377929717` (authority 120, `aether/coord`).
- **Natureza:** ferramenta de verificação + contrato. Não é gate, não é transdutor,
  autoridade ≤ 120, zero cargo, zero T0, sem wiring, sem `EmbedPort`.

## 1. Objetivo

Fechar um **verificador reproduzível** (não mais uma fixture) para o held-out
isomórfico de GI-02: `tools/gi02_check_iso_c06m.py` (arquivo novo).

## 2. Contrato do checker

Entradas: `data/gi02_formalize_c06j_2026-12-19.jsonl`,
`data/gi02_formalize_c06k_2026-12-19.jsonl`, `data/gi02_formalize_c06l_2026-12-19.jsonl`.

**Fail-closed** (exit 1, `verdict=NOGO`) se qualquer:
JSON inválido · `schema != "aether.gi02_graph/3"` · `split` errado · ≠ 8 linhas ·
`authority_cap != 120` · `shape(c06l[i]) != shape(c06j[i])` · `expected(c06l[i]) !=
expected(c06j[i])` · texto de `c06l[i]` igual a `c06j[i]` ou `c06k[i]` ·
fator `in` tautológico (conjunto == domínio) · domínio singleton ·
enumeração SAT/UNSAT divergente de `expected` em qualquer linha de qualquer fixture.

Checks de sucesso: os itens acima passam em 8/8 nas três fixtures; imprime o `sha256`
de cada `.jsonl` e grava `data/gi02_check_iso_c06m_2026-12-19.json`
(schema `aether.gi02_check_iso/1`, arquivo NOVO).

Uso:

```powershell
python tools/gi02_check_iso_c06m.py
```

## 3. Resultado da execução (GO)

- `verdict=GO`, exit 0.
- `sha256`: `c06j fdb4cf11ccbacf9670fb3d11cf7de674379c44e633fd39470d62cac8f32a5ecc` ·
  `c06k 32999766927c7415f111f162f3bd54cbd1dce92772456fe26cd1499c5b2558c0` ·
  `c06l a53e009832fafc9420c51ab474363196c33915519b83209c6ef5ab1314a392d3`.
- Soluções enumeradas (idênticas nas três): `1,2,0,1,0,0,2,2` = `expected` 8/8.
- `tautological_in = []`, `singleton_domains = []`, `shape_c06l_eq_c06j = true`,
  `texts_c06l_differ_from_c06j_and_c06k = true`.

## 4. Critério GO/NOGO do checker (não do transdutor)

- **GO** se todos os checks acima passam e o JSON de saída tem `verdict=GO`, exit 0.
- **NOGO** se qualquer condição fail-closed dispara. `UNKNOWN != GO`: ausência de dado
  (arquivo ausente, campo vazio) é NOGO, não "passou".

## 5. Pré-registro da corrida FUTURA do transdutor

Se algum dia a corrida for autorizada, o critério (já registrado em
`docs/W21_GI02_PREREG_POS_NOGO_2026-12-19.md`) é:

- **GO** só com `false_act = 0` **e** acurácia ≥ 0,75 **e** ganho ≥ +0,20 sobre o baseline
  lexical, no held-out (não nos textos de calibração).
- **A corrida do transdutor NÃO está autorizada agora.** Nada aqui declara GO de
  paráfrase/renomeação.

## 6. Não-objetivos

Editar `c06j`/`c06k`/`c06l`; ligar API/`EmbedPort`; mudar `text_to_phases`; rodar cargo;
promover `T=0,19`, τ N5, pisos ou `1.0.0`; reabrir conformal/P6 v4.

---

Sem commit, sem push, sem `.env`, sem `authority 255`.
