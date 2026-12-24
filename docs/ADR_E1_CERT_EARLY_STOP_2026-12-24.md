# ADR — E1/T2: certificado de métrica ≠ varredura total (HITL-E1-4)

> **Status:** ACEITO por HITL do gestor (chat 2026-12-24: `e1-4 sim`).  
> **Escopo:** apenas `quasi_qi` / sondas N6 (T2). **T0 intocado.**  
> Autoridade de registro ≤ 120 (sanção humana em chat; não simula `255` no DB).

## Contexto

Com `search_n6` exigindo varredura para `Certified`, `evaluated == |espaço|`
(C-02j) e a compressão por candidatos degenera. `first_fit` test-free já
mede posição do 1º consistente treino+val sem ler o teste.

## Decisão

1. Autorizar path **default-off** (feature/env/API de sonda) em que a
   **unidade de compressão E1** usa `first_fit` / norm (spec §5.2 HITL-E1-1),
   sem exigir que o certificado de produção varra o espaço inteiro para a
   métrica.
2. Paradas permitidas no path T2 de métrica: `first_consistent` (treino+val)
   e/ou bound MDL (`first_bound`), conforme pré-registro da fatia.
3. `false_act` e verificador independente **continuam** a avaliar `task.test`
   só como medição — nunca alimentam `first_fit` nem seleção de macro.
4. O `search_n6` de produção usado noutros contratos **não** muda até fatia
   pré-registrada + Red Team; este ADR autoriza o desenho, não um flip
   silencioso do default.

## Consequências

- Sondas C-12+ alinhadas à spec emendada.
- Fatias futuras (ex. early-stop explícito na busca) precisam pré-reg próprio.
- Sem `unsafe`, sem tokens no T0, sem crate GPL.

## Anti-escopo

Não autoriza baixar 0,50, dropar yoked, nem promover N6 pleno.
