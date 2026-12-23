# C-02h · Pré-registro da métrica de compressão NORMALIZADA (2026-12-19)

> **Sessão:** OC-2 `ses_d71284bf4ffefJNd9lQFNZISMs` · **IDE:** SubQ · **Missão:** C-02h
> **Worktree:** `subq-p6-ood` · **Spec only: nenhuma corrida foi feita.**
> Claim: `md/L3/mcp/1797714152538535` · **Regra:** escrito ANTES da corrida; `UNKNOWN ≠ GO`.

## 1. Pergunta

A compressão do E1 pode ser medida sem **punir** o crescimento da biblioteca de macros?

## 2. Motivação (evidência já gravada)

C-02g (`md/L3/mcp/1797713563509523`): a métrica atual `1 − last/first` deu negativa em
4/5 seeds porque, ao aprender macros, o espaço `(12+m)+(12+m)²+(12+m)³` **cresce** — e em
4/5 seeds `last` foi exatamente o espaço inteiro. A métrica mede certificado antecipado,
não aprendizado (W-30 A4; `md/L3/mcp/1797713521275516`).

## 3. Métrica candidata (congelada)

Para cada tarefa `i` do currículo (biblioteca vigente):

```text
espaco_i  = |n6_space(atomos_i, depth)|
norm_i    = evaluated_i / espaco_i        (só tarefas CERTIFIED entram)
M(seed)   = mediana{ norm_i : i Certified }
compressao_norm(seed) = 1 - M(seed)
```

Interpretação: fração do espaço que a busca **evita** para certificar
(`0,50` = certifica usando no máximo metade do espaço vigente).
Normalizar pelo espaço vigente remove o efeito "macro aumenta o denominador".

## 4. Critério GO/NO-GO (congelado)

- **Por seed:** GO se **todas** valerem:
  1. `compressao_norm >= 0,50`;
  2. `compressao_norm_yoked < compressao_norm_aprendida`;
  3. `false_act = 0`;
  4. `certified >= 40` de 50 (amostra suficiente).
- **Currículo:** GO somente **5/5** seeds GO.
- **UNKNOWN:** seed com `certified < 40`; qualquer UNKNOWN → currículo **UNKNOWN**,
  nunca GO.
- **NO-GO:** qualquer outra falha, registrada com número.

## 5. Corrida futura (única)

Seeds `0x4E360001`…`0x4E360005`; rampa; depth 3; 8 pares de treino / 3 de validação;
período 10; braços A1 (aprendido), A2 (yoked) e A0 (sem extração, só leitura).
Artefato: `data/n6_oof_probe_2026-12-19_subq_r5_norm.json` (`aether.n6_curriculum/1`).
Uma corrida; a métrica não usa τ.

## 6. STOP

- Parar após a corrida e registrar por seed `GO | NOGO | UNKNOWN` com os números.
- Nada de "quase GO"; **nenhum** ajuste da métrica depois do dado.
- Se NO-GO: a linha E1 continua NOGO e nenhum default é promovido.

## 7. O que NÃO muda no E1 congelado

- O piso `0,50`, as seeds, o braço yoked, `false_act = 0`, a configuração
  (rampa/depth 3/8-3) e o gate E1 da borda; o **T0** permanece intocado.
- A métrica antiga continua sendo a do E1 congelado (NOGO 1/5 no r3 e 0/5 no r4
  registrados). Esta é uma métrica **nova** pré-registrada, não um re-tune da antiga.
- `N6` não é promovido por esta métrica; `τ` e `induce_pass2_selective` continuam
  como estão; parecer do Red Team continua obrigatório.

## 8. Anti-overfit

Critério escrito antes; uma corrida; mesma configuração para todas as seeds; sem
ajuste pós-dado; a métrica não escolhe τ nem hiperparâmetro olhando o teste.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.
