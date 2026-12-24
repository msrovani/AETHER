# Manifesto de doadores — aether-lab

> Sidecar first ([`docs/DEPENDENCY_POLICY.md`](../../docs/DEPENDENCY_POLICY.md)).
> Path default: só MIT/Apache/BSD. NC/GPL/AGPL **fora** do default.

| Componente | Licença | Status |
|---|---|---|
| PyTorch (sidecar) | BSD-style | OK default |
| Python stdlib | PSF | OK |
| `wgpu` no engine (feature `gpu`) | MIT/Apache | OK leitura; não treino |
| Candle | MIT/Apache | Diferido (HITL crate) |
| wasmi no engine/API | — | **Proibido**; sandbox só em `lab/` |
| E-Stitch GPL | GPL-3.0 | **BLOQUEADO** no default |
| Modelos NC (Jina, etc.) | NC | **BLOQUEADO** no default |

Pesos novos: só Apache/MIT + atribuição; sem download automático sem HITL.
