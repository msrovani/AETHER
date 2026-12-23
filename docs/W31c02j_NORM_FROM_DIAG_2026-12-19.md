# C-02j · Compressão normalizada derivada do diag (2026-12-19)

> **Sessão:** OC-2 `ses_d71284bf4ffefJNd9lQFNZISMs` · **IDE:** SubQ · **Missão:** C-02j
> **Worktree:** `subq-p6-ood` · **Sem corrida, sem cargo.**
> Claim: `md/L3/mcp/1797714354055562`
> **Fonte:** `data/n6_seed_fail_diag_2026-12-19_oc2.json` (já gravado)
> **Prereg:** `docs/W31c02h_PREREG_COMPRESSAO_NORM_2026-12-19.md`
> **Regra:** `UNKNOWN ≠ GO`; nenhum GO de currículo declarado aqui.

## 1. Resultado (5 seeds)

| Seed | Certified | M (mediana de `evaluated/espaço`) | compressão_norm | yoked |
|---|---|---|---|---|
| `0x4E360001` | 49 | **1,0** | **0,0** | UNKNOWN (JSON sem braço yoked) |
| `0x4E360002` | 50 | **1,0** | **0,0** | UNKNOWN |
| `0x4E360003` | 48 | **1,0** | **0,0** | UNKNOWN |
| `0x4E360004` | 50 | **1,0** | **0,0** | UNKNOWN |
| `0x4E360005` | 48 | **1,0** | **0,0** | UNKNOWN |

Artefato: `data/n6_c02j_norm_from_diag_2026-12-19.json`. Decisão: **NOGO**
(critério C-02h: `compressao_norm >= 0,50`).

## 2. Por que M = 1 em todas as seeds (mecanismo, não ruído)

`search_n6_with_stop` só interrompe cedo diante de uma **segunda saída distinta**
(ambiguidade). Para **certificar** ele precisa ter varrido o espaço inteiro para
saber que não há outra saída. Logo, em toda tarefa Certified:

```text
evaluated_i == |n6_space(átomos_i, depth)|
```

e `norm_i = 1` por construção. A métrica normalizada, como pré-registrada, é
**degenerada**: ela mede uma coisa que o algoritmo atual não pode evitar.

## 3. Yoked

O JSON de origem é do modo diag de braço único (`extract=true`, `yoked=false`).
Não há braço yoked nele: o critério 2 do C-02h fica **UNKNOWN**, nunca GO.

## 4. Leitura

- C-02h está falsificada pela medição: a candidata "mediana normalizada" dá 0, não ≥ 0,50.
- Não é falha de parser nem de biblioteca: é o certificado exigindo varredura completa.
- N6 continua **NOGO**; nada promovido; τ não retunado.

## 5. Próximo (proposta, não executada)

Para uma métrica que meça busca de verdade seria preciso um **critério de parada em
sucesso** (ex.: ordem MDL e limite superior da massa restante) ou medir
"candidatos até a primeira aparição do vencedor". Qualquer uma exige **novo
pré-registro antes** da corrida; não ajusto a métrica C-02h depois do dado.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
