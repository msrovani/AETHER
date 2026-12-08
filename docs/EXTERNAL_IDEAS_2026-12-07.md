# Ideias externas (arXiv/GitHub) — triagem e go/no-go · 2026-12-07

> Cada ideia foi confrontada com o regime **medido** do AETHER. Regra: só entra
> o que é viável **e** aderente; resultado negativo é registrado, não escondido.
> Evidência de regime no round PAWS (D=10.240): 1º vizinho ~**977 bits**,
> 10º ~**3.635 bits** (9,5% e 35,5% de D).

| # | Ideia | Fonte | Resultado | Evidência |
|---|---|---|---|---|
| 1 | Warm-start do BSB | arXiv:2503.23966, 2510.12407 | **NO-GO (velocidade)**; leve ganho de qualidade | 600 quadros: custo 183,1 → 188,6 µs (ganho −3,0%); energia média −28,73 → −28,88 (0,5% melhor); final −29,52 → −30,13; 0 drops. Com `steps` fixos, warm-start não economiza passos. Controle `OrganismConfig::reset_each_frame` fica (default false). |
| 2 | Whitening do doador no B-G0 | arXiv:2608.06908, 2511.11041 | **NO-GO** com o whitening diagonal existente | Margens (correta − melhor outra): gato +0,1365 → +0,1264; gata +0,1270 → +0,1223; felino +0,2227 → +0,2179; gat −0,0623 → −0,0634. O `whitening.bin` é diagonal; ZCA completo exigiria corpus maior (205 fatos, 768 dims = covariância rank-deficiente). |
| 3 | Cleanup não linear no ressonador | Frontiers AI 2026 / arXiv:2501.11896 | **ADIADO** | `cleanup_complex` é argmax: uma não-linearidade monotônica não muda a seleção; só muda o laço via re-encode, o que mexe na quantização Q15 e exige revalidar todo o E1. É pesquisa, não patch. |
| 4 | Koopman/OpInf em streaming | arXiv:2407.13940, 2601.12161 | **JÁ EXISTE** | `OnlineKoopmanOperator::observe` = RLS com Sherman-Morrison, fator de esquecimento, anti-windup e **0 alloc**; gates `koopman_lifted_preve_sistema_linear_6d` e `rls_aprende_ar_e_sindy_recupera_equacoes`. Nada a implementar. |
| 5 | Capacidade exponencial de osciladores | arXiv:2504.03102, 2604.01469 | **GO no probe (2026-12-07)** | `examples/oscillator_capacity_probe.rs`: densa (DenseAM, λ=32) ≥ **1.024** padrões vs **8** do Hebbiano de 2 corpos, D=160, 25% oculto, erro < 0,15 rad. Custo `O(P·D)`: ~4 ms/recall em P=512 → mecanismo `T2`, não `T0`. Detalhe e ressalvas em `docs/M5_CAPACIDADE_DENSA.md`. |
| 6 | Multi-index hashing p/ dedup | arXiv:1307.2982 | **NO-GO (memória/regime)** | Dedup exato a r=64 com m=80 substrings de 128 bits: cada entrada (chave 128 bits + id) ≈ 20 B ⇒ 80 × 100k × 20 B ≈ **160 MB**, e os offsets por substring não são endereçáveis (2^128 buckets). Para caber em 8 MB, m ≤ ~10 ⇒ raio garantido < 10 bits. O MIH do paper assume códigos de 64–256 bits; D=10.240 é 40–160× maior. |

## O que isso ensina

1. **Ideias de códigos curtos não transplantam para D=10.240.** MIH e LSH clássico assumem D pequeno; no nosso caso o índice útil é shard + tabelas esparsas (o B2 agora mede 100k com p99 481 µs e RSS 137 MB).
2. **O ganho do solver não está em warm-start com passos fixos**; se houver, é em reduzir passos de forma adaptativa (elastic compute), que é uma decisão de arquitetura com gate de qualidade.
3. **A borda semântica precisa de ZCA com corpus grande**, não do whitening diagonal atual; o doador local já permite a rodada quando houver corpus.
4. **A memória de fase (M5) é o único item com potencial de mudar a tese**; merece um experimento dedicado, não uma integração apressada.

## Arquivos/artefatos

- `examples/warm_start_probe.rs` → `target/aether_warm_start_probe.json`
- `tools/bg0_probe.py` (flag `--whiten` + margens)
- `data/bg0_pairs.tsv`, `examples/bg0_edge_probe.rs`
- `tests/b2_100k_gate` FULL: n=100.000 · recall@10 1,000 · p99 481 µs · RSS 137 MB
