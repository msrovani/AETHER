# C-06 · Resultado: macros vs primitivas mais profundas (2026-12-23)

> Pré-registro: `docs/W31c06_PREREG_MACROS_VS_PROFUNDIDADE_2026-12-23.md`
> (`md/L3/mcp/1798062480955014`). Uma corrida, critério inalterado.
> Artefato: `data/n6_c06_macros_vs_depth_2026-12-23.json`
> (SHA-256 `E16B13291833D4F9762A23BE739B4A874D3B94AB9A8539E7099327E060A8B26E`).
> Autoridade ≤ 120.

## Veredito: GO_C06 pelo critério. E1/N6 segue NO-GO.

GO_C06 não promove E1/N6 nem prova transferência. Na rampa, as tarefas de uma
seed são prefixos da mesma cadeia; o que se mediu foi reuso dentro da própria
cadeia, não generalização entre cadeias.

## Números (250 tarefas, seeds `0x4E360011..15`)

| Braço | Acertos | Falsos-atos |
|---|---|---|
| M (macros aprendidas, depth 3) | **238** | 0 |
| P3 / P4 / P5 / P6 (só primitivas) | 193 / 219 / 227 / 234 | 0 |
| Y (macros da seed seguinte, descritivo) | 193 | 0 |

- Nenhum Pd alcançou M: **d\* = 6** por regra do pré-registro.
- `OverBudget` = 0 em todas as buscas (teto lógico de 1,5 GiB nunca atingido).
- Paradas: M3 = 238 `Certified` + 12 `Ambiguous`; P6 = 234 + 16.

## Critérios

- **G1 PASS (5/5):** gerados M / gerados(P6) entre 0,0076 e 0,0140 por seed.
  Inflado por d\* = 6; vale como leitura, não como manchete.
- **G2 PASS (5/5):** aprofundamento iterativo gerou 79.098 candidatos (M)
  contra 1.744.699 (P): **22×**, razões 0,038–0,267 por seed, acertos 248 vs 246.
  Ressalva: 91% do custo de P está na seed 15; mesmo assim M vence nas 5.
- **G3 PASS:** falso-ato de M = 0 em depth fixo e em iterativo.
- **G4 PASS (5/5):** tempo de M ≤ tempo de P6 em todas as seeds.

Totais de gerados: M3 = 319.109; P3..P6 = 218.291 / 1.180.263 / 6.045.188 /
30.937.457. Pico lógico: M ≤ 1,7 MB por seed; P6 ≈ 83–96 MB por seed.

## Tempo de parede e a sonda a ~6% de CPU

A corrida durou 233 s usando **uma thread** (decisão deliberada: tempo era
critério e não se queria disputa de cache). Num host de 16 threads lógicas,
uma thread cheia ≈ 6% — o que o Gerenciador de Tarefas mostrou, junto com
~70 MB de RAM, coerente com o pico lógico medido.

- P6 isolado: **198 s (85%)**; P5: 20,6 s; M3: 5,2 s; Y: 5,2 s.
- O ganho de M (22× em candidatos no iterativo) vem acompanhado de tempo:
  tempo iterativo de M ≤ P nas 5 seeds.

## Limites (o que o GO não diz)

1. **Sem transferência:** Y (macros de outra seed) acerta 193 = P3. O ganho
   depende da própria cadeia; macros de outra cadeia não ajudam.
2. **Custo de aprender fora da conta do G2:** o iterativo de M não inclui a
   busca depth 3 que gerou as provas. Em depth fixo, M3 custa mais que o
   iterativo de P em 3/5 seeds (razões 1,60 / 6,06 / 3,75).
3. **Rampa de prefixos:** nenhuma tarefa mede transferência entre cadeias
   distintas que compartilham subestruturas.
4. Memória é pico **lógico** (células + assinaturas), não RSS medido.

## Lição operacional registrada

Sondas com buscas independentes por tarefa devem paralelizar com
`std::thread::scope` (rayon foi removido do repo de propósito, por
determinismo — `Cargo.toml`). Suspeito não medido de desperdício: alocação de
`Vec` por célula visitada em `keep_largest`/`fill_enclosed` (`arena.rs`).
