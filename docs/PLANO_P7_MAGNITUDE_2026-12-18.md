# P7 · Magnitude na memória de fase — desenho e gates

> **Data:** 2026-12-18 · **Baseline:** v0.9.14 · **Origem:** `docs/ANALISE_TRANSDUTOR_SEMANTICO_2026-12-18.md`
> **Regra:** desenho e gate antes do código; laboratório antes do núcleo.

## 1. Hipótese

A memória de fase do PLH compara fasores unitários: `sim = Σ cos(θa − θb)/D`.
Isso descarta a **amplitude** de cada componente, que carrega "quão forte este
conceito está presente". Evidência externa (triagem): HRR real supera FHRR
só-fase em KG com cleanup; memória fase-codificada usa amplitude `|v|` + fase.

**Hipótese falsificável:** ponderar a similaridade pela magnitude recupera
acertos que a fase pura perde, sem aumentar o crosstalk.

## 2. Estado do código (o que já preserva magnitude)

| Caminho | Magnitude? |
|---|---|
| `SemanticEdge::recall` (borda) | **sim**: cosseno sobre o vetor real projetado |
| `PlhIndex::query` → `hot_query` (núcleo) | **não**: `BVec` é fasor unitário |
| `SHopMemory` (T2) | não: opera em fase |
| `SemanticEdge::project_into` | não: vira fase antes da memória S-Hop |

Logo a perda real está no **núcleo** (`phase_language`), não na borda.

## 3. Desenhos candidatos

**A · Escala por vetor (mínimo):** `BVec` ganha `scale: f32`; similaridade
multiplica por `scale_a · scale_b`. Custo: 1 multiplicação por vetor. Captura
magnitude global, não por componente. Risco baixo.

**B · Magnitude por componente quantizada:** `amp: [u8; D]` (1 byte por eixo);
`sim = Σ (amp_a · amp_b / 255²) · cos(Δθ) / Σ …`. Custo: `D` multiplicações
extras e `D` bytes a mais por vetor. Risco de T0 médio.

## 4. Gate de T0 (vale para qualquer desenho aceito)

- `step_into`: **≤ 81,3 µs/quadro**, **0 B alocados**, `N ≤ 512`,
  determinismo bit-a-bit (INV-T5).
- O modo magnitude entra **off por default** (`AETHER_PHASE_MAGNITUDE=1`) e só
  pode ser ligado depois do gate de laboratório.
- Se o modo ligado violar qualquer linha acima, é NO-GO e volta ao default.

## 5. Gate de laboratório (antes do núcleo)

Em `src/quasi_qi/` (T2), sem tocar o T0:

1. Reconstruir a consulta do PLH sobre a fixture de fatos com as duas leituras:
   fase pura (atual) e magnitude-ponderada, usando os vetores reais projetados
   do `SemanticEdge` como fonte de magnitude.
2. Medir acerto e margem em três variantes: fallback por id, codebook
   semântico, codebook + magnitude.
3. **GO** se acertos(magnitude) ≥ acertos(fase) **e** margem mediana sobe.
   **NO-GO** se a margem subir com acerto caindo (o padrão já visto) ou nada
   mudar.

## 6. Ordem

1. Laboratório (acima) com número → decide se há ganho.
2. Só então o desenho A ou B no núcleo, atrás da flag, com gate de T0.
3. Artefato em `data/` e entrada de memória com o número.

## 7. O que este desenho não decide

Não muda `BVec` nem `phase_language` agora, não promove autoridade e não
reabre o I5.0: só define como provar (ou matar) a hipótese de magnitude.
