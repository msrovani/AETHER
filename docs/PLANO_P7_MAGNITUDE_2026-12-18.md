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

---

## 8. Resultado do laboratório (2026-12-18)

`examples/plh_magnitude.rs`: bundle por shard, unbind e cleanup; 65 fatos
indexáveis (o teto `N_ENT=64` limita o n).

| codebook | acertos fase | acertos magnitude | discordantes fase/mag | McNemar exato |
|---|---:|---:|---:|---:|
| fallback por id | 7/65 | 7/65 | 0/0 | 1,000 |
| **semântico** | 44/65 | **48/65** | **0/4** | **0,125** |

Leitura: com o codebook semântico a magnitude ganha **4 acertos**, todos
discordantes a favor e nenhum contra. Com 4 discordantes o menor p possível é
0,125: **não é significativo** a 0,05. O `n` é limitado pela capacidade do PLH
(`N_ENT = 64`); um codebook maior é o que permitiria decidir.

**Decisão:** não promover ao núcleo ainda. Próximo passo é repetir o
laboratório com codebook e capacidade maiores (mais entidades) para um teste
pareado conclusivo; só então o desenho A/B entra com gate de T0.

### Ampliação (decisão aceita, 2026-12-18)

Com `LAB_ENT=640` (452 entidades reais, 478 fatos indexados):

| codebook | fase | magnitude | discordantes fase/mag | McNemar |
|---|---:|---:|---:|---:|
| fallback por id | 1/478 | 2/478 | 0/1 | p=1,000 |
| **semântico** | **38/478** | 28/478 | **13/3** | **p=0,0213** |

O sinal de +4 com n=65 **não se sustentou**: com mais dados a fase pura vence
de forma significativa (p=0,0213, na direção oposta). Interpretação: sob carga,
as magnitudes do bundle são dominadas por crosstalk e a ponderação por
magnitude o amplifica; a fase unitária é robusta.

**Veredito da P7: NO-GO** com número significativo. Não promover ao núcleo.
O caminho que resta com evidência é o cleanup (não a magnitude), e ele já existe
no S-Hop.

