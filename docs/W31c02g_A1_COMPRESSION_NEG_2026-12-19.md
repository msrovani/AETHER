# C-02g · Por que `a1_compression` é negativa em 4/5 seeds do r4 (2026-12-19)

> **Sessão:** OC-2 `ses_d71284bf4ffefJNd9lQFNZISMs` · **IDE:** SubQ · **Missão:** C-02g
> **Worktree:** `subq-p6-ood` · **Sem corrida, sem cargo** · Claim: `md/L3/mcp/1797713521275516`
> **Fontes (só artefatos gravados):** `data/n6_oof_probe_2026-12-19_subq_r4.json`,
> `data/n6_seed_fail_diag_2026-12-19_oc2.json`, `src/quasi_qi/n6_ood.rs`
> (`compression = 1 - last/first`). **Regra:** `UNKNOWN ≠ GO`; N6 NOGO; τ não retunado.

## 1. Hipotese

> Compressão negativa = `last > first` (a busca cresce ao longo do currículo),
> **não** falha de parser.

**Resultado: CONFIRMADA.** O cálculo a partir do diag reproduz o `a1_compression`
gravado no r4 em **5/5** seeds (sem divergência de parser).

## 2. Tabela por seed

| Seed | first evaluated | last evaluated | Certified | Ambiguous | macros finais | `1 − last/first` | r4 gravado |
|---|---|---|---|---|---|---|---|
| `0x4E360001` | 1884 | 5219 | 49 | 1 | 5 | −1,770170 | −1,770170 |
| `0x4E360002` | 1884 | 2954 | 50 | 0 | 2 | −0,567941 | −0,567941 |
| `0x4E360003` | 1884 | 1091 | 48 | 2 | 5 | **+0,420913** | +0,420913 |
| `0x4E360004` | 1884 | 3615 | 50 | 0 | 3 | −0,918790 | −0,918790 |
| `0x4E360005` | 1884 | 7239 | 48 | 2 | 7 | −2,842357 | −2,842357 |

`first = 1884` em todas: é exatamente o espaço completo de profundidade 3 com 12 átomos
(`12 + 12² + 12³ = 1884`) — a tarefa 1 (cadeia de 2) avaliou o espaço inteiro.

## 3. Por que `last` cresce (mecanismo)

O espaço de busca é `n6_space(atoms, 3)` com `atoms = 12 primitivas + m macros`.
O tamanho total é `(12+m) + (12+m)² + (12+m)³`. Para 4/5 seeds, `last` é **exatamente**
esse total:

| Seed | macros | (12+m)+(12+m)²+(12+m)³ | last |
|---|---|---|---|
| 01 | 5 | 17+289+4913 = **5219** | 5219 |
| 02 | 2 | 14+196+2744 = **2954** | 2954 |
| 04 | 3 | 15+225+3375 = **3615** | 3615 |
| 05 | 7 | 19+361+6859 = **7239** | 7239 |

Ou seja: na tarefa 50 dessas seeds a busca percorreu o espaço inteiro (sem certificado
antecipado: ambíguo ou único só no fim). Como **aprender macros aumenta o espaço**, a
métrica `1 − last/first` pune justamente o aprendizado. A seed 03 foi a única que
certificou cedo (1091 < 5219) e por isso tem compressão positiva.

## 4. Leitura

- Não há falha de parser: o cálculo bate com o artefato nas 5 seeds.
- A compressão negativa é uma combinação de (a) a rampa aumentar a dificuldade ao longo
  do currículo (cadeias 2→6) e (b) a biblioteca maior aumentar o espaço enumerado.
- Isso é a limitação A4 do W-30: a métrica mede certificado antecipado, não aprendizado.
  N6 continua **NOGO**; nada promovido.

## 5. Próximo

Se o Cursor quiser uma métrica útil, o pré-registro precisa ser escrito **antes** da
corrida (ex.: mediana de `evaluated` só nas tarefas certificadas, normalizada pelo
tamanho do espaço vigente). Isto é proposta; não foi executado.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
