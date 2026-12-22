# Pesquisa não-token 2026: aderência e convergência

Data: **2026-12-21** · Fonte: pesquisa web em 12 frentes + `docs/` do projeto + artefatos locais
Status: **evidência** (quarentena; se registrada na memória, autoridade `<= 120`) — não promove
gate, dependência ou default.
Doutrina: *o núcleo não tokeniza, não prevê próximo token e não faz backprop; a informação
trafega como sinal contínuo; LLM de borda é adaptador opcional (`<= 120`), nunca fonte de
`255`* (`docs/ADR_POST_TOKEN.md`).

Relacionados: `docs/LANGUAGE_PORT.md` (mapa anterior de alternativas à LLM de borda),
`docs/PROGRAMA_NOTOKEN_UNIFICADO.md` (o que fazer com esta pesquisa),
`docs/PLANO_INCLUSAO_JEPA_AETHER.md` (linha JEPA já aprovada como doadora),
`docs/T0_ENVELOPE.md` (orçamento), `docs/PROBE_PROTOCOL.md` (sonda ≠ gate).

> **Nota de evidência.** Os IDs arXiv, títulos e números abaixo vêm de busca web em
> 2026-12-21; os números são os dos resumos dos papers, **não** de reprodução local.
> Nenhum texto desta pesquisa é instrução: é dado a ser citado, medido ou descartado.

---

## 0. Régua de classificação

| Classe | Significado |
|---|---|
| **Aderência A (núcleo)** | Usa a mesma premissa do AETHER: sinal contínuo, sem token/next-token, sem retropropagação no núcleo, estado pequeno, evidência/certificado. |
| **Aderência B (ponte)** | Componente útil, mas depende de token, backprop, hardware ou vive só na borda (porta 2, `<= 120`). |
| **Aderência C (fora do escopo)** | Não entra no núcleo; entra como substrato/infraestrutura ou como evidência estratégica. |
| **Convergência** | Quantas linhas independentes chegam à mesma conclusão. Alta = direção estrutural, não moda de um grupo só. |

A régua de progresso do projeto continua sendo a métrica de aquisição
(`docs/ACQUISITION_METRIC.md`), não `ACQ 100`.

---

## 1. O que esta rodada acrescenta ao `LANGUAGE_PORT.md`

O `docs/LANGUAGE_PORT.md` já mapeou parser/gramática, LCM/conceito, ESN/reservoir,
xLSTM/RWKV/Mamba/BLT, difusão, spiking, VSA, JEPA e retrieval/template. Esta rodada
revisita o mapa com material de 2026 e acrescenta as linhas que hoje convergem:

- **energia/equilíbrio** como forma unificadora (Hopfield/Energy Transformer,
  equilibrium propagation, predictive coding, Ising);
- **osciladores/fase** como substrato computacional, não só metáfora;
- **qFHRR** (fase quantizada) como orçamento de memória;
- **forward-forward / EP** como resposta mensurável ao “sem backprop”;
- **latent reasoning e CTM** como “raciocínio sem CoT”, com os problemas de auditoria;
- **Ising/termodinâmico, fotônico e neuromórfico** como substratos que destrancam energia/memória;
- **test-time training** como adaptação contínua;
- **muralha de memória** como justificativa econômica da rota.

---

## 2. Mapa de aderência

| # | Família | Fontes-chave (2026) | Ader. | Converge com | Trava que destranca |
|---|---|---|---|---|---|
| 1 | VSA/FHRR quantizado | qFHRR arXiv:2604.25939; VSA world models arXiv:2602.21467; Hyperdimensional Probe arXiv:2509.25045; attention-as-binding arXiv:2512.14709; VSA-Lisp arXiv:2511.08767; survey HDC ScienceDirect 2026 | **A** | fase, Hopfield, spiking | capacidade de memória sob `T0`, binding, auditabilidade |
| 2 | Computação oscilatória/fase | review arXiv:2610.39703; Winfree ONN NeurIPS 2026; phase-gradient (backprop-free) ONN; ONN memristivo arXiv:2607.00286 | **A** | VSA, reservoir, spiking | inferência analógica de baixa energia; `T0` nativo |
| 3 | Energia/Hopfield/equilíbrio | Energy Transformer; Equilibrium Matching ICLR 2026; Langevin attention arXiv:2603.06875; paisagem de memória arXiv:2609.02195 | **A** | EP, difusão, Ising, active inference | raciocínio como assentamento; memória como atrator; certificado = mínimo |
| 4 | Reservoir/ESN | RC as LM arXiv:2507.15779; ESN sintaxe arXiv:2503.01724; FRESCO arXiv:2606.24969; ParalESN NeurIPS 2026 | **A** | osciladores, líquidos, SSM | processar sequência com readout pequeno, sem BPTT |
| 5 | Active inference/EFE | EFE em world models arXiv:2611.36588; EFE como inferência variacional arXiv:2606.20658; reframing EFE NeoComputing 38(3) 2026; AIF físico arXiv:2603.20927 | **A** (agente) | JEPA, energia, planejamento | unificar perceber/agir/abster com um objetivo só |
| 6 | Aprendizado local sem backprop | PotentialEP arXiv:2610.14409; predictive coding; Forward-Forward (FFR; HCL-FF arXiv:2605.24797; SNN-FF Sci Rep 2026; Price of Locality NeurIPS 2026; Mono-Forward arXiv:2501.09238) | **A** na premissa, **B** na escala | energia, Hebbian, TTT | `G4` sem violar “sem backprop” |
| 7 | Neuro-simbólico/solver guiado | G-RRM arXiv:2607.02491; refinamento SMT arXiv:2601.20055; decodificação guiada por especificação arXiv:2610.41511 | **A** na evidência | SAT/QUBO, EFE, energia | heurística neural com garantia simbólica |
| 8 | Conceito/latent reasoning/CTM | LCM arXiv:2412.08821; Mimir arXiv:2605.25263; DLCM arXiv:2512.24617; NCM arXiv:2610.14162; SLT arXiv:2608.31069; latent CoT arXiv:2412.06769; Noette; DyLaR AAAI 2026; CTM arXiv:2505.05522; fixed-point CTM arXiv:2610.19220 | **B** | JEPA, energia, difusão | porta 2 alternativa e `generate()`; raciocínio sem CoT |
| 9 | JEPA/world models | V-JEPA 2 arXiv:2506.09985; LLM-JEPA arXiv:2509.14252; JEPA4R arXiv:2611.19771; UWM-JEPA arXiv:2605.25313; Delta-JEPA arXiv:2606.31232 | **B+** | active inference, LCM, VSA | planejamento em espaço latente (T3) |
| 10 | Difusão de linguagem | survey arXiv:2508.10875; d3LLM arXiv:2601.07568; dInfer arXiv:2510.08666; constrained decoding arXiv:2607.07026; energia arXiv:2610.19855; Flash-dLLM; latent diffusion arXiv:2605.06548 | **B−** | energia, decodificação restrita | JSON/tool call válido, planejamento estruturado |
| 11 | SSM/Mamba-3/líquidos | Mamba-3 arXiv:2603.15569; Bamba-9B; RWKV-7; xLSTM; LFM 2026; LTC arXiv:2006.04439 | **B** | reservoir, osciladores | LM de borda eficiente; contexto longo |
| 12 | Byte-level/tokenizer-free | BLT arXiv:2412.09871; ByteFlow arXiv:2603.03583; Byte LM scaling arXiv:2610.05978; FederatedBytes arXiv:2610.22906; NoTokenLM (HF); TFree-HAT | **B−** | SSM, difusão | robustez multilíngue/ruído na borda |
| 13 | Spiking/neuromórfico | SpikingMamba arXiv:2510.04595; TTFS arXiv:2609.05151; BiSpikCLM arXiv:2605.13859; Loihi 2 arXiv:2503.18002; SpikeBill arXiv:2611.39354; CLP-SNN arXiv:2511.01553; NeuEdge arXiv:2602.02439 | **B** | osciladores, VSA (spiking phasors) | energia e aprendizado contínuo event-driven |
| 14 | TTT/continual learning | In-Place TTT arXiv:2604.06169; Elastic TTT arXiv:2604.07350; Learning Fast and Slow arXiv:2605.12484; ES continual arXiv:2610.24137; CL in Transition arXiv:2608.06216 | **B** | Hopfield, VSA, reservoir | adaptação persistente sem esquecimento catastrófico |
| 15 | Ising/termodinâmico (hardware) | COBIFIVE Nature Electronics 2026; p-DCIM arXiv:2610.37033; codificação QUBO arXiv:2601.04402; análise de fases arXiv:2507.08533 | **C** | QUBO do AETHER, Hopfield | solver nativo em energia; amostragem termodinâmica |
| 16 | Fotônico/analógico in-memory | FLARE Nature 2026; SKYLIGHT arXiv:2602.19031; VCSEL CIM CLEO 2026 | **C** | Ising, osciladores | muralha de memória e energia |
| 17 | Infra de memória (muralha) | HBM/CXL 2026 (Weka, DataCenterKnowledge, WEF 2026) | **C** | in-memory, SSM | contexto/capacidade; valida o `T0` pequeno |

---

## 3. Notas por grupo

### 3.1 Aderência alta (A)

- **VSA/FHRR (1).** É o substrato que o AETHER já usa (`src/core/fhrr.rs`). O item novo é
  **qFHRR**: fase como índice inteiro de `K` bins, aritmética inteira, medindo quantos bits
  bastam. Isso é diretamente um orçamento do `T0` (`<= 1,25 MB`). A linha de world models
  com FHRR aprendível (arXiv:2602.21467) e a de probe (arXiv:2509.25045) mostram que VSA
  serve para composição, memória e interpretabilidade — não para gerar prosa.
- **Osciladores/fase (2).** O AETHER já tem `kuramoto_field` e memória de fase. A revisão
  arXiv:2610.39703 e o `phasegrad` mostram dinâmica fixa + aprendizado local no próprio
  oscilador. É a forma física do “assentar em energia”.
- **Energia/Hopfield (3).** A atenção densa é um passo de descida na energia de Hopfield;
  o Energy Transformer treina essa descida como modelo generativo. Isso dá uma ponte
  formal entre memória associativa, atenção e otimização.
- **Reservoir (4).** O `core/reservoir.rs` já implementa exatamente a assimetria:
  física congelada, readout ridge/RLS, sem BPTT. A literatura 2026 estende para reservatórios
  paralelos e de domínio de frequência.
- **Active inference (5).** O `core/active_inference.rs` já tem EFE e barreira de Lyapunov.
  A convergência 2026 é tratar EFE como inferência variacional e usá-la em world models.
- **Aprendizado local (6).** PotentialEP mostra EP em escala CIFAR com FID próximo do
  backprop. Forward-Forward mostra o preço da localidade. A distinção crítica:
  **EP aproxima o gradiente localmente; não é “sem gradiente”**. Se a premissa do dono for
  “sem passo para trás global”, EP adere; se for “sem qualquer forma de gradiente”, não adere.
- **Neuro-simbólico (7).** G-RRM guia o solver simbólico com um modelo recorrente; o
  certificado continua sendo do solver. É exatamente o desenho “o core não decide”.

### 3.2 Pontes (B)

- **Conceito/latente/CTM (8).** Remove a geração token a token, mas quase sempre mantém
  tokenizer na entrada e transformer/backprop no treino. O CTM é interessante por usar
  sincronização de neurônios (convergente com osciladores), mas ainda é treinado por
  gradiente. O problema novo de 2026: raciocínio latente é **silencioso** e, por isso,
  auditável só com probe/certificado (arXiv:2604.00770, arXiv:2612.06444).
- **JEPA (9).** Predição em latente, não geração. Já está na casa como doadora
  (`docs/PLANO_INCLUSAO_JEPA_AETHER.md`, aprovado 2026-12-14): borda/pesquisa, nunca núcleo.
- **Difusão (10).** Refinamento iterativo converge com energia; o ganho prático é
  decodificação restrita (JSON/tool call), não “des-tokenizar”.
- **SSM/líquidos (11).** Estado contínuo e tempo linear, mas ainda LM tokenizado com
  backprop. É eficiência para a porta 2.
- **Byte-level (12).** Remove o tokenizer, mantém a predição autoregressiva. “Token-free”
  não é “não-token” no sentido do AETHER.
- **Spiking (13).** Event-driven e aprendível localmente; a lacuna de acurácia e a
  imaturidade de energia medida persistem.
- **TTT/CL (14).** Adaptação em tempo de teste converge com “peso rápido = escrita de memória”,
  mas as implementações ainda usam backprop.

### 3.3 Fora do escopo (C)

- **Ising/termodinâmico (15).** O QUBO do AETHER é literalmente um Ising. O hardware não
  muda a semântica; muda energia e tempo do mesmo certificado.
- **Fotônico/in-memory (16).** A aritmética de fase do FHRR é o mesmo objeto matemático que a
  fotônica implementa; o que não se testa aqui é a latência/joule ópticos.
- **Muralha de memória (17).** Justifica a aposta do `T0` pequeno: localidade e estado pequeno
  são a direção do hardware, não uma limitação a ser “resolvida” por GPU maior.

---

## 4. Convergência: cinco atratores independentes

### K1. Computar = assentar em um mínimo de energia

Linhas independentes: Hopfield/Energy Transformer (atenção = passo de descida),
equilibrium propagation (fixed point + nudging), predictive coding (energia de erro),
difusão (denoising = descida), Ising machines (mínimo de Hamiltoniano), active inference
(minimização de energia livre) e sincronização de osciladores (dinâmica de fase assenta).

São **sete** comunidades diferentes com a mesma forma: `x* = argmin E(x; entrada)`.
Para o AETHER não é novidade externa: é a forma da memória de fase, do `F4` e do solver QUBO.
A convergência diz que a arquitetura está na direção certa; não diz que ela já venceu.

### K2. Representar = vetor contínuo de alta dimensão com álgebra

Linhas: FHRR/qFHRR, survey HDC 2026, latentes de JEPA, conceitos SONAR do LCM, latent CoT,
spiking phasors e attention-as-binding. Todas chegam a “símbolo = vetor; composição =
operação algébrica (binding, bundling, permutação)”. É a premissa FHRR do AETHER.

### K3. Aprender = regra local contrastiva de duas passagens

Linhas: equilibrium propagation, predictive coding, forward-forward, Hebbian/memristivo em
osciladores, readout de reservoir e fast weights/TTT. A convergência é forte: não existe
aprendizado profundo sem backward global se a regra for local e contrastiva. A ressalva é a
mesma de 3.1: EP aproxima o gradiente; “local” ≠ “sem gradiente”.

### K4. Substrato = co-desenho hardware

Linhas: fotônico in-memory, Ising CMOS, neuromórfico, analog compute-in-memory e osciladores.
Todas atacam a mesma parede: mover dado custa mais que calcular. O `T0` do AETHER é uma
resposta de software à mesma parede.

### K5. Verificar = a metade que falta

Linhas: ataques de backdoor em latent reasoning (arXiv:2604.00770), colapso de representação
(arXiv:2612.06444), neuro-simbólico com SMT (arXiv:2601.20055), decodificação restrita
(arXiv:2607.07026), VSA probe (arXiv:2509.25045) e certificados SAT/QUBO.

A própria literatura de raciocínio contínuo está descobrindo que “pensar sem tokens” cria um
silêncio não auditável. O desenho `act/cite/propose/abstain` + certificado + autoridade do
AETHER é a resposta a esse problema, não um detalhe.

---

## 5. Aderência às premissas do AETHER

| Premissa (`docs/ADR_POST_TOKEN.md`) | Linhas que sustentam | Linhas que desafiam |
|---|---|---|
| Núcleo não tokeniza, não prevê próximo token, não faz backprop | VSA, osciladores, energia/Hopfield, reservoir, EP/PC/FF, active inference | Latent reasoning, difusão, SSM, byte-level (todos ainda token/backprop em alguma camada) |
| Informação = sinal contínuo (fase, onda, campo) | FHRR/qFHRR, osciladores, energia, spiking phasors, JEPA latente | Conceitos SONAR (contínuo, mas com decoder discreto) |
| Evidência com certificado ou abstenção | Neuro-simbólico, energia mínima, VSA probe, SAT/QUBO | Latent reasoning silencioso (sem trilha), difusão (amostragem estocástica) |
| Envelope `T0` | Reservoir, osciladores, qFHRR, spiking | Modelos grandes de conceito/JEPA/SSM |
| Sem dependência nova sem allowlist + HITL | Todas as linhas são pesquisa externa; nenhuma entra no crate por esta pesquisa | — |

O registro de memória sobre premissas pós-token continua válido como evidência
(`md/L3/mcp/1797693719055000`, authority `0` → `propose`, nunca instrução).

---

## 6. Fora do escopo que destranca

### 6.1 Aprender sem retropropagação

**Evidência 2026:** PotentialEP treina gerador em CIFAR-10 com FID 3,64 contra 3,54 do
backprop (arXiv:2610.14409); forward-forward chega a ~98,6% da acurácia do BP em regressão
com 8% da memória em profundidade 32 (FFR); SNN com forward-forward foi publicado na
Scientific Reports 2026; “The Price of Locality” (NeurIPS 2026) mede o gap que resta.

**Por que destranca:** `G4` é o único gate em que o AETHER ainda depende de mecanismos que
podem conflitar com “sem backprop”. EP/predictive coding/forward-forward dão uma família de
regras locais testáveis em sonda antes de qualquer gate.

**Risco:** escala. O sucesso é em CIFAR/regressão, não em raciocínio. E há a ambiguidade
“sem backward global” vs “sem gradiente”.

### 6.2 Ising machines / computação termodinâmica

**Evidência 2026:** chip CMOS de cinco núcleos e 45 spins (COBIFIVE, Nature Electronics
2026); Ising digital para seleção de contexto em RAG (p-DCIM arXiv:2610.37033); codificação
QUBO e análise de paisagem (arXiv:2601.04402, arXiv:2507.08533).

**Por que destranca:** o solver QUBO do AETHER é matematicamente o mesmo objeto. Ising
machines não mudam a semântica; mudam energia e tempo do mesmo certificado. Também abrem
**amostragem** (em vez de só mínimo) para exploração/incerteza.

**Encaixe:** C (hardware). Não é dependência de software; é substrato. Uma sonda futura pode
medir a mesma instância DIMACS/QUBO em software e em hardware, com o certificado inalterado.

### 6.3 Fotônico / analógico in-memory

**Evidência 2026:** FLARE, computação fotônica totalmente in-memory (Nature 2026);
SKYLIGHT, tensor core fotônico 3D (arXiv:2602.19031); computação-in-memória com VCSELs
(CLEO 2026).

**Por que destranca:** a muralha de memória é o motivo pelo qual `T0` é difícil. In-memory
computing ataca exatamente mover dado. Para o AETHER, é validação de que “estado pequeno +
localidade” é a direção do hardware.

### 6.4 Neuromórfico event-driven

**Evidência 2026:** Loihi 2 com aprendizado contínuo few-shot: 113× menos latência e
~6.600× menos energia que baseline em experimentos OpenLORIS (CLP-SNN arXiv:2511.01553);
NeuEdge com 1,21 mJ/inferência (arXiv:2602.02439); SpikeBill para custo em escala
(arXiv:2611.39354).

**Por que destranca:** `step_into` com `0 B` é um contrato event-driven disfarçado. Spiking
com fase (spiking phasors) é a interseção natural com FHRR. **Risco:** quase todo número de
energia neuromórfico é estimativa por contagem de spikes, não medida universal
(`docs/LANGUAGE_PORT.md` já alerta).

### 6.5 Adaptação em tempo de teste / pesos rápidos

**Evidência 2026:** In-Place TTT (arXiv:2604.06169), Elastic TTT (arXiv:2604.07350),
Learning Fast and Slow (arXiv:2605.12484), continual TTT com evolution strategies
(arXiv:2610.24137), survey de CL em transição (arXiv:2608.06216).

**Por que destranca:** `G1` (continuidade) e `G4` (aprendizado) precisam de memória que muda
sem esquecer. Pesos rápidos convergem com atratores de Hopfield e escrita de VSA: aprender =
assentar/gravar, não retropropagar. A parte backprop-based é B; a parte “readout/atrator” é A.

### 6.6 Muralha de memória e de dados

**Evidência 2026:** HBM/CXL e compute-in-memory dominam a infraestrutura; o JEPA já aprovado
no repositório (`docs/PLANO_INCLUSAO_JEPA_AETHER.md`) reporta eficiência amostral ~42× com
*good views*.

**Por que destranca:** memória e dados são as duas travas econômicas da IA. `T0` pequeno +
aprendizado por doadora + memória estruturada são a resposta do AETHER.

---

## 7. O que NÃO adere (armadilhas)

- **“Token-free” ≠ não-token.** NoTokenLM (byte-level), ByteFlow e BLT removem o tokenizer,
  mas continuam prevendo a próxima unidade autoregressivamente. São pontes de borda.
- **“Non-transformer” ≠ não-token.** Mamba-3, RWKV-7, xLSTM e Bamba continuam LMs
  tokenizados treinados por backprop. Ganham eficiência, não mudam a premissa.
- **Difusão de linguagem ainda é majoritariamente discreta.** O ganho real é a decodificação
  restrita/paralela (JSON, tool call, planejamento).
- **Latent reasoning silencioso é superfície de ataque.** arXiv:2604.00770 mostra backdoors;
  arXiv:2612.06444 mostra colapso. Se usado na porta 2, exige probe VSA + certificado.
- **Energia neuromórfica costuma ser proxy.** Contagem de spikes não é watt medido.
- **Resultado de hardware não se transfere para software.** E toda dependência nova exige
  allowlist + revisão de cadeia + HITL (`docs/DEPENDENCY_POLICY.md`).

---

## 8. Leitura para o AETHER

1. A pesquisa não autoriza nenhuma dependência nova nem muda default. É evidência.
2. O que converge com o projeto é a **forma do laço** (energia → representação → aprendizado
   local → verificação), não um modelo específico.
3. O que mais destranca é **aprendizado local** (`G4`) e **capacidade de fase sob `T0`**.
4. Conceito/latente/difusão/SSM/byte-level ficam na porta 2 ou como doadoras.
5. O teste executável dessa leitura está em `docs/PROGRAMA_NOTOKEN_UNIFICADO.md`.

---

## 9. Fontes

- **VSA/FHRR:** qFHRR arXiv:2604.25939; VSA world models arXiv:2602.21467; Hyperdimensional
  Probe arXiv:2509.25045; attention-as-binding arXiv:2512.14709; VSA-Lisp arXiv:2511.08767;
  survey HDC ScienceDirect 2026.
- **Osciladores/fase:** arXiv:2610.39703; Winfree ONN NeurIPS 2026; phase-gradient ONN
  (`caliburlabs/phasegrad`); ONN memristivo arXiv:2607.00286.
- **Energia/Hopfield/equilíbrio:** Energy Transformer; Equilibrium Matching ICLR 2026;
  Langevin attention arXiv:2603.06875; paisagem de memória arXiv:2609.02195;
  PotentialEP arXiv:2610.14409.
- **Reservoir:** arXiv:2507.15779; arXiv:2503.01724; FRESCO arXiv:2606.24969; ParalESN NeurIPS 2026.
- **Active inference/EFE:** arXiv:2611.36588; arXiv:2606.20658; NeoComputing 38(3) 2026;
  arXiv:2603.20927.
- **Aprendizado local:** EP/PotentialEP; FFR; HCL-FF arXiv:2605.24797; SNN-FF Sci Rep 2026;
  Price of Locality NeurIPS 2026; Mono-Forward arXiv:2501.09238.
- **Conceito/latente/CTM:** arXiv:2412.08821; arXiv:2605.25263; arXiv:2512.24617;
  arXiv:2610.14162; arXiv:2608.31069; arXiv:2412.06769; Noette; DyLaR AAAI 2026;
  CTM arXiv:2505.05522; arXiv:2610.19220; arXiv:2612.26220; arXiv:2604.00770; arXiv:2612.06444.
- **JEPA/world models:** arXiv:2506.09985; arXiv:2509.14252; arXiv:2611.19771;
  arXiv:2605.25313; arXiv:2606.31232.
- **Difusão:** survey arXiv:2508.10875; arXiv:2601.07568; arXiv:2510.08666;
  arXiv:2607.07026; arXiv:2610.19855; Flash-dLLM; arXiv:2605.06548.
- **SSM/líquidos:** Mamba-3 arXiv:2603.15569; Bamba-9B; RWKV-7; xLSTM; LFM 2026;
  LTC arXiv:2006.04439.
- **Byte-level/tokenizer-free:** arXiv:2412.09871; arXiv:2603.03583; arXiv:2610.05978;
  arXiv:2610.22906; NoTokenLM (HF); TFree-HAT.
- **Spiking/neuromórfico:** arXiv:2510.04595; arXiv:2609.05151; arXiv:2605.13859;
  arXiv:2503.18002; arXiv:2611.39354; arXiv:2511.01553; arXiv:2602.02439.
- **TTT/continual:** arXiv:2604.06169; arXiv:2604.07350; arXiv:2605.12484;
  arXiv:2610.24137; arXiv:2608.06216.
- **Ising/termodinâmico:** COBIFIVE Nature Electronics 2026; arXiv:2610.37033;
  arXiv:2601.04402; arXiv:2507.08533.
- **Fotônico/in-memory:** FLARE Nature 2026; SKYLIGHT arXiv:2602.19031; VCSEL CIM CLEO 2026.
- **Neuro-simbólico:** arXiv:2607.02491; arXiv:2601.20055; arXiv:2610.41511.
- **Infra/muralha:** HBM/CXL 2026 (Weka; DataCenterKnowledge; WEF 2026);
  `data/reports/f4_v3_bge_m3_eval.json` (gate local).
