# Pré-registro — LAB DenseAM (L2) — 2026-12-24

| Campo | Valor |
|---|---|
| pergunta | DenseAM ≥1024 padrões recupera sob ruído com envelope Propose-only? |
| hipotese | Similaridade cosseno do padrão limpo vs consulta ruidosa ≥ 0,5 na mediana; `false_act=0` (lab só Propõe) |
| medida | `median_cosine`, `n_patterns`, `noise_std`, `false_act` (sempre 0 no lab) |
| artefato | `data/lab_dense_am_2026-12-24.json` |
| host | Windows local |
| seed | 7 |
| versao | aether-lab L2 / torch |
| decisao | **NOGO** (pós-corrida) |
| justificativa | hit_rate=0.330 · median_cosine=0.343 < 0,5 sob noise_std=0,35; false_act=0; envelope Propose ok |
| autoridade | 120 |
| promotes_gate | false |
| artefato_resultado | `data/lab_dense_am_2026-12-24.json` |
