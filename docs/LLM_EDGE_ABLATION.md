# Ablação da borda LLM × núcleo AETHER

> **Status:** plano + harness (2026-12-08). O modelo da borda ainda não foi baixado.
> Objetivo: decidir se o núcleo **contribui para inteligência** ou só para
> **segurança**, e quando a dependência do LLM pode expirar.

## 1. Modelo da borda (venv CUDA)

| Item | Escolha |
|---|---|
| Modelo | **Qwen2.5-1.5B-Instruct** (Apache-2.0) |
| Runtime | `target/py-cuda` (torch 2.14.1+cu126 + site-packages do sistema) |
| Device | RTX 3050 6 GB, fp16, batch pequeno |
| Download | `hf download Qwen/Qwen2.5-1.5B-Instruct --local-dir ~/.cache/aether-donor/qwen2.5-1.5b-instruct` |
| VRAM | ~3 GB do modelo + ~0,5 GB de contexto; **não** co-residente com o doador de embedding em lote grande |
| Fallback | CPU (lento) ou `--mock` no harness |

O `LlmPort` (`src/agent/llm.rs`) já define o contrato de sidecar: JSON em stdin
(`system`, `messages`, `max_tokens`, `style`) e texto em stdout. O
`tools/llm_edge_server.py` implementa esse contrato; o harness de ablação fala
com o modelo direto (em lote) para não recarregar pesos por chamada.

## 2. Harness

`tools/hybrid_ablation.py` sobre o L2 Wikidata (CC0):

1. **Split determinístico** dos fatos: 70% na memória do núcleo, 30% held-out.
2. **Perguntas abertas**: as cuja cadeia `(S,R1,M)`/`(M,R2,O)` usa fato held-out
   (o núcleo não pode derivar a resposta).
3. Gerador: `--generator mock` (oráculo ruidoso, testável agora) ou `qwen`.
4. Braços:
   - **LLM-only**: top-1 dos `k` candidatos;
   - **AETHER-only**: resposta só se a cadeia estiver na memória, senão abstém;
   - **LLM+AETHER**: filtra candidatos por verificação parcial (tipo da relação +
     consistência com fatos vizinhos na memória); se nada verifica, abstém.
5. Métricas por braço: **precisão**, **cobertura**, **F1**, `false_act`,
   candidatos consumidos; artefato em `target/aether_hybrid_ablation.json`.

## 3. Critério de expiração da dependência do LLM

A dependência expira quando **as três** condições abaixo valem em família
held-out, com ablação (sem o mecanismo, a curva não cai):

| ID | Linha de pesquisa | Métrica | Expira se |
|---|---|---|---|
| E1 | **G-ABD** (abdução ativa) | candidatos do gerador por tarefa resolvida ao longo de N episódios | cai ≥ 30% com acerto igual |
| E2 | **Analogia por binding** (G-ISO) | candidatos por tarefa após transferir estrutura A→B | cai ≥ 30% em B, 0 falso-act |
| E3 | **Self-model** | ECE e arrependimento da política gerar/perguntar/abster | ECE ≤ 0,1 e arrependimento < política fixa |

Expiração = E1 ∧ E2 ∧ E3. Enquanto uma falhar, o LLM (ou outro gerador) segue
necessário em domínio aberto; o que se publica é a **curva**, não a promessa.

## 4. Ordem

```text
1. rodar o harness com --generator mock (valida a lógica hoje)
2. baixar o Qwen2.5-1.5B e rodar --generator qwen no L2 Wikidata
3. separar as 3 linhas (E1/E2/E3) com seus gates
4. decidir: núcleo contribui para QI (curvas caem) ou só para segurança (precisão sobe, cobertura não)
```

## 5. Resultado medido (Qwen2.5-1.5B-Instruct, 2026-12-08)

200 perguntas abertas × 5 seeds × k=5, RTX 3050:

| Braço | cobertura `act` | precisão `act` | precisão da resposta | falsos `act` |
|---|---:|---:|---:|---:|
| LLM-only | 1,000 | 0,150 | 0,150 | 850 |
| AETHER-only | 0,025 | **1,000** | 1,000 | **0** |
| LLM+AETHER | 0,030 | **0,367** | 0,147 | **19** |

Leitura: o núcleo **corta falsos `act` de 850 para 19** (−98%) e **2,4× a
precisão de `act`**, mas **não melhora a precisão da resposta** (0,147 vs 0,150):
quando não verifica, ele propõe a resposta da borda. É o papel de
**segurança/confiança**, não de inteligência. O AETHER-only é preciso e quase
nunca cobre (2,5%). O Qwen de 1,5B é fraco no domínio (15%): modelo maior ou
prompt melhor mudaria o braço da borda, não a conclusão estrutural.

## 6. Riscos

- A tarefa de mundo fechado não separa os braços (o núcleo já resolve); por isso
  o split held-out é obrigatório.
- O Qwen no CPU/GPU é ruidoso; 5 seeds e IC95, ou declarar.
- Se o híbrido só aumenta precisão às custas da cobertura, é **segurança**, não
  inteligência — e isso deve ser dito assim.
