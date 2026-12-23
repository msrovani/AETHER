# C-02k · Pré-registro da métrica FIRST_HIT (2026-12-19)

> **Sessão:** OC-2 `ses_d71284bf4ffefJNd9lQFNZISMs` · **IDE:** SubQ · **Missão:** C-02k
> **Worktree:** `subq-p6-ood` · **Spec only: nenhuma corrida, nenhum cargo.**
> Claim: `md/L3/mcp:1797714449727573` (ACK no put)
> **Regra:** escrito ANTES da corrida; `UNKNOWN ≠ GO`; N6 NOGO; τ não é retunado.

## 1. Contexto medido (não re-tunar)

C-02j (`md/L3/mcp/1797714400462568`): a métrica normalizada do C-02h deu `M=1`, compressão 0,
porque o certificado só existe após varrer o espaço inteiro (`evaluated == espaço` em toda
tarefa Certified). O C-02h fica **falsificado** e **não** é reajustado depois do dado.

## 2. Métrica candidata (congelada)

Para cada tarefa `i` (biblioteca vigente, espaço `n6_space(átomos_i, depth)`):

```text
scan_i    = varredura completa (mesmo search_n6_with_stop atual)
W_i       = saída do programa vencedor, se a tarefa foi CERTIFIED
first_hit_i = posição (1-based) do PRIMEIRO programa p no espaço com
              p explica treino+validação E p.apply(test.0) == W_i
norm_fh_i = first_hit_i / |espaço_i|          (só CERTIFIED entra)
M_fh(seed) = mediana{ norm_fh_i : i Certified }
compressao_fh(seed) = 1 - M_fh(seed)
```

**Natureza declarada:** `first_hit` é um diagnóstico com oráculo do vencedor
(calculado após a varredura). Mede o limite superior do que uma parada antecipada
poderia economizar; **não** é um critério executável em tempo real e **não** será
apresentado como early stopping.

## 3. Critério GO/NO-GO (congelado)

- **Por seed:** GO se **todas** valerem:
  1. `compressao_fh >= 0,50`;
  2. `compressao_fh_yoked < compressao_fh_aprendida`;
  3. `false_act = 0`;
  4. `certified >= 40` de 50.
- **Currículo:** GO somente **5/5**.
- **UNKNOWN:** seed com `certified < 40`; qualquer UNKNOWN → currículo **UNKNOWN**, nunca GO.
- **NO-GO:** qualquer outra falha, registrada com número.
- Seeds `0x4E360001`…`0x4E360005` (5 seeds; 1 seed é sonda).

## 4. Corrida futura (única)

Config do r4: rampa, depth 3, 8 pares de treino / 3 de validação, período 10.
Braços obrigatórios: A1 (aprendido) e **A2 (yoked)**; A0 opcional.
Artefato: `data/n6_oof_probe_2026-12-19_subq_r6_firsthit.json` (`aether.n6_curriculum/1`).

**Pré-requisito de código (não autorizado neste tick):** `TaskDiag` não grava
`first_hit` nem `space_size`; será preciso um ticket de edição no worktree.

## 5. STOP

- Parar após a corrida e registrar por seed `GO | NOGO | UNKNOWN` com números.
- Nada de "quase GO"; **nenhum** ajuste da métrica depois do dado.
- Se NO-GO: a linha E1 continua NOGO e nada é promovido.

## 6. O que NÃO muda

- O E1 congelado: piso `0,50`, seeds, yoked, `false_act=0`, configuração e gate da
  borda; o **T0** permanece intocado.
- As métricas antigas (E1 original no r3/r4, C-02h) continuam com seus NO-GOs registrados.
- `τ`/`induce_pass2_selective` não são promovidos; Red Team continua obrigatório.

Sem commit, sem push, sem edição de `.env`, sem `authority 255`.

---

## ERRATA (C-02l, 2026-12-19)

> Acrescenta ao critério do §3, **sem reescrever o corpo acima**.
>
> - **Por seed (critério completo):** GO se `compressao_fh >= 0,50` **e**
>   `compressao_fh_yoked < compressao_fh_aprendida` **e**
>   **`compressao_fh_yoked < 0,50`** (spec-mãe §5.2,
>   `docs/N6_CURRICULO_OUT_OF_FAMILY.md:303`) **e** `false_act = 0` **e**
>   `certified >= 40` de 50.
> - O piso `0,50` desta métrica é **piso de sonda, NÃO o gate E1**: `first_hit` é
>   oráculo (limite superior), não early stopping; a corrida r6 continua **não
>   autorizada**.
> - Nada mais muda: sem re-tunar após o dado, sem promover N6.
