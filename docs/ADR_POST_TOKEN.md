# ADR pós-token (Onda 0) — PREMISSA DE DUAS PORTAS AUTORIZADA POR HITL

> **Status: premissa de duas portas AUTORIZADA por HITL em 2026-12-16.**
> Q2 respondida (LLM de borda como adaptador de linguagem, `<= 120`) e
> assinatura Q4 autorizada pelo dono; **Q1 (identidade) e Q3 (primeiro
> domínio) seguem abertas**. O token HITL foi verificado pelo servidor em
> execução (403 com token incorreto, 200 com o do ambiente) e **nunca** foi
> exibido, copiado para documento ou gravado em memória.
>
> Data: 2026-12-16. Relacionados: [`RELATORIO_AUDITORIA_2026-12-16.md`](RELATORIO_AUDITORIA_2026-12-16.md),
> [`ADR_AGENT.md`](ADR_AGENT.md), [`AETHER_AGENT.md`](AETHER_AGENT.md),
> [`LANGUAGE_PORT.md`](LANGUAGE_PORT.md).

## Contexto

Em 2026-12-16 o dono do projeto corrigiu a premissa finalística: o AETHER é
**IA pós-token / não-token**, "a nova fronteira da IA". O posicionamento
anterior (coprocessador cognitivo com LLM na borda, ADR-009) fica **superado
como premissa** até que o dono decida explicitamente o contrário. O registro
histórico não é apagado: `ADR_AGENT.md` mantém os ADRs antigos com nota de
revisão.

O que já é fato técnico, independente da decisão de identidade:

- o núcleo não tokeniza, não prevê próximo token e não faz backpropagation;
- a informação trafega como sinal contínuo (fase, onda, campo);
- o que o motor devolve é evidência com certificado, ou abstenção.

O que este ADR **não** decide: se o AETHER é uma inteligência, uma
infraestrutura para inteligências, ou as duas em camadas; qual é o primeiro
domínio/substrato de prova; e a política fina de uso de LLM na borda além do
adaptador `<= 120` já decidido.

## Decisões pendentes de HITL

| # | Pergunta | Opções (não exaustivas) | Estado |
|---|---|---|---|
| Q1 | Identidade: o AETHER é a inteligência ou a infraestrutura? | (a) inteligência; (b) infraestrutura; (c) ambos em camadas | **aberta** |
| Q2 | Política de LLM na borda | (a) proibida no produto; (b) permitida só como adaptador de linguagem, autoridade ≤ 120; (c) livre | **respondida em 2026-12-16: (b)** — aguarda assinatura |
| Q3 | Primeiro domínio/substrato de prova | (a) memória/recall; (b) raciocínio estruturado; (c) planejamento/ação; (d) outro | **aberta** |
| Q4 | Assinatura do ADR | `x-aether-hitl` do dono | **autorizada em 2026-12-16** (token verificado pelo servidor; execução pelo agente por instrução explícita) |

## Premissas em duas portas (resposta do dono, 2026-12-16)

1. **Porta primária (255, pendente de assinatura):** o AETHER é computação
   pós-token / não-token. O núcleo não tokeniza, não prevê próximo token e não
   faz backpropagation; a informação trafega como sinal contínuo. Nenhuma LLM é
   condição de existência do núcleo.
2. **Porta subordinada (`<= 120`):** uma LLM pode viver na borda **apenas** como
   adaptador de linguagem. Fato extraído por ela entra em quarentena
   (`96..=120`) e nunca concede autoridade ao núcleo.

As duas portas não se confundem: a autoridade da borda não atravessa para a
identidade do núcleo, e o núcleo não herda a semântica do modelo de linguagem.
A porta 1 só vira `255` com a assinatura HITL do dono; a porta 2 nunca passa de
`120` por si.

Q2 decidida (2026-12-16): LLM de borda é adaptador opcional de linguagem,
`<= 120`, nunca fonte de `255`. Fato extraído por LLM entra em quarentena
(`96..=120`) e nunca vira 255 sem HITL.

## Gates G1–G7 (congelar antes de qualquer experimento)

O dono aprovou que os critérios sejam **congelados antes da corrida**; um gate
não pode ser ajustado depois de ver o resultado. Os valores abaixo são o
esqueleto a preencher com o dono na assinatura deste ADR.

| Gate | O que mede | Critério |
|---|---|---|
| **G1 Continuidade** | o estado persiste e é retomável entre ciclos/reboot sem perda silenciosa | *a congelar* |
| **G2 Raciocínio composicional** | compor fatos/regras além do que foi memorizado literalmente | *a congelar* |
| **G3 Planejamento/ação** | escolher e executar passos com efeito observável, sem placebo | *a congelar* |
| **G4 Aprendizado** | melhora mensurável com feedback verificado, não com autoelogio | *a congelar* |
| **G5 Abstenção calibrada** | erra menos quando se abstém; abstenção não é fuga de toda pergunta | *a congelar* |
| **G6 Orçamento** | custo (RAM, latência, energia) declarado e respeitado | *a congelar* |
| **G7 Controle negativo** | o motor **não** passa no que não deveria (injeção, placebo, autoridade comprada) | *a congelar* |

Nenhum gate é "sonda": sonda é informal e não promove nada; gate vira artefato
durável com critério congelado. Dependência nova para medir exige allowlist +
HITL (`docs/DEPENDENCY_POLICY.md`).

## Checklist da Onda 0

- [ ] Q1 respondida pelo dono (identidade).
- [x] Q2 respondida: (b) adaptador de linguagem, `<= 120` (2026-12-16).
- [ ] Q3 respondida pelo dono (primeiro domínio/substrato).
- [ ] G1–G7 com métrica, baseline e critério de passagem congelados.
- [x] Assinatura HITL autorizada em 2026-12-16 (token verificado; segredo não registrado).
- [ ] Plano de experimento escrito **depois** do congelamento.

## O que segue válido sem este ADR

As Ondas 1–3 da auditoria (segurança, autoridade server-side, seqlock,
outbox, sandbox, HITL fail-closed, suíte de propriedades, gates de dependência)
são fundação de confiabilidade de qualquer versão do AETHER — inteligência ou
infraestrutura. A linha continua em `0.9.x`; `1.0.0` só com sanção HITL
explícita.

## Assinatura

Autorizada pelo dono em 2026-12-16 por instrução explícita. O segredo HITL
(`x-aether-hitl`) foi verificado contra o servidor em execução (403 com token
incorreto, 200 com o token do ambiente) e **não** foi exibido, copiado para
documento nem gravado em memória. A premissa de duas portas correspondente foi
registrada com autoridade `255` em `md/L3/mcp/1797450536622000`.
