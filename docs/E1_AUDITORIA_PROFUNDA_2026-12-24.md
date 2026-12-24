# Auditoria profunda E1 — 2026-12-24

> Revisão do eixo E1 (compressão de busca N6). `UNKNOWN ≠ GO`. Autoridade ≤ 120.
> Web em quarentena até spike falsificável. Não promove N5/N6/E1 gate.

## 1. O que E1 exige (spec congelada)

Fonte: [`docs/N6_CURRICULO_OUT_OF_FAMILY.md`](N6_CURRICULO_OUT_OF_FAMILY.md) §5 +
código `e1_verdict` em [`src/quasi_qi/n6_ood.rs`](../src/quasi_qi/n6_ood.rs):

```text
GO_E1 ⇔ compressão ≥ 0,50
       ∧ yoked < aprendida
       ∧ yoked < 0,50
       ∧ falso_ato = 0
       ∧ 5/5 seeds
```

`compressão = 1 − busca_50 / busca_1`, com `busca` = candidatos até certificado
(ou abstenção). Braços A0/A1/A2 (yoked). Extração só de provas fechadas de
**treino**. Queda de bits MDL sem queda de busca = NO-GO (eco I3.2).

## 2. Mapa de evidência no HEAD (recheck)

| Artefato / key | Resultado | Bloqueio |
|---|---|---|
| r0 depth2 (`n6_oof_probe…subq.json`) | E1 **0/5**; macros=0 | ovo-galinha depth |
| r1 depth3 | E1 **0/5**; solved piora | ambiguidade |
| r2 ramp | E1 **1/5** (só seed `003`) | corpus insuficiente |
| r4 8/3 pares (`…_r4.json`) | solved **48–50/50**, macros 2–7, **compressões negativas ou &lt;0,5** | **métrica**, não solubilidade |
| C-02j norm | M=1,0 → compressão_norm=0 | certificado exige varredura total |
| C-02o/first_fit | diag implementado, **não** virou critério GO | métrica certa ainda não pré-registrada como E1 |
| C-03 bound search | NO-GO (massa vs unicidade) | troca de certificado |
| C-06 macros vs depth | **GO_C06** (M depth3 &gt; P até depth6 em candidatos) | **não** é E1 curricular; sem transferência (Y=P3) |
| C-07/C-08 | transfer/equiv | T &lt; P; equiv ≡ literal |
| C-09 anti-atalho | NO-GO; T_long **pior** que T_all | filtro errado |
| C-10 MDL soft | NO-GO; T_soft **78** &gt; T_mdl **65** mas &lt; P **97** | soft ajuda extração; depth T≤3 vs P≤6 |

Chaves nsgdb (evidência, não ordem): `1797708056990266`, `1797708204592276`,
`1797708542308286`, `1797712109952456`, `1797714400462568`, `1798117695664068`,
`1798118005959070`.

## 3. Diagnóstico raiz (síntese)

Há **dois** E1 distintos misturados no discurso:

1. **E1-solubilidade / alcance** — o sistema resolve e as macros *existem*
   (r4, C-06, C-10 parcial). Isto **já ocorre** em sondas isoladas.
2. **E1-GO curricular** — a razão `busca_50/busca_1` com o certificado atual
   **quase nunca** pode dar ≥0,50, porque certificar = varrer o espaço
   (`evaluated == |space|`). C-02j formalizou a degeneração.

Logo: **pedir GO_E1 com a métrica atual é pedir o impossível** sem mudar o
critério de parada ou a definição de `busca`. Afrouxar o piso 0,50 em silêncio
é proibido. Mudar a unidade de `busca` exige **novo pré-registro** (não é
retune).

C-07…C-10 atacaram o extrator; o gargalo do GO_E1 é **métrica + política de
seleção de macro que minimize custo de busca futuro**, não só MDL das provas.

## 4. Repesquisa web (quarentena → princípio)

| Fonte | Achado | Marcação |
|---|---|---|
| Stitch (POPL 2023) | Library learning top-down; otimiza **compressividade** do corpus, não custo de busca online | princípio MDL |
| DreamCoder / LILO | Wake: achar programas; sleep: comprimir. Chunking reduz **profundidade** e aumenta **largura** | princípio |
| Cuculich 2026 *On the Value of Abstractions* | Selecionar abstrações por **search-cost minimization** supera compressão MDL de soluções passadas (+4,08/100); biblioteca grande esgota budget | **princípio transferido** — alinhado ao nosso gap |
| Chollet *Measure of Intelligence* | Inteligência = eficiência de aquisição; skill ≠ inteligência | nativo (já na doutrina GI) |
| ARC survey / CompressARC | Library learning em ARC fica ~5%; compressão MDL sem search branching é outra linha | quarentena; não reabre F4 |

Implicação operacional: o próximo slice deve **escolher macros pelo ganho de
busca em validação de treino** (held-out interno), com unidade `first_fit` ou
parada MDL em sucesso — instrumentos **já no código** (C-02o), ainda sem
pré-registro E1 que os use.

## 5. Caminho falsificável para GO (C-11 proposto — não executado aqui)

**Não** repetir C-08…C-10. **Não** baixar 0,50.

1. **Pré-registrar C-11** *antes* de qualquer corrida:
   - Unidade `busca_i` := `first_fit` (posição 1-based do 1º programa que
     explica treino+val; test-free — já em `TaskDiag`).
   - Alternativa documentada se first_fit empata: `first_bound` (massa MDL).
   - Currículo: 50 tarefas, famílias recorrentes (rampa ou motivos plantados
     com ≥8 pares), extração a cada 10.
   - Seleção de macro: entre candidatas MDL, ficar com as que **reduzem
     mediana de first_fit** num holdout de treino (princípio Cuculich;
     implementação nativa sem crate Stitch — E-Stitch GPL continua BLOQUEAR).
   - Braços A0/A1/A2 yoked; GO_E1 inalterado em forma (≥0,50, yoked, 5/5).
   - Seeds novas `0x4E360061..65`.
2. Smoke 2 seeds → uma corrida 5 seeds → artefato
   `data/n6_c11_e1_first_fit_2026-12-24.json`.
3. Se GO_C11: ainda **não** promove gate E1 da borda / N6 pleno até Red Team
   e E2∧E3. Se NO-GO: números + causa; sem afrouxar.

## 6. Veredito desta auditoria

| Pergunta | Resposta |
|---|---|
| E1 GO hoje? | **Não.** Currículo E1 = NO-GO / métrica degenerada. |
| Há evidência de compressão útil? | **Sim, parcial:** C-06 GO_C06; C-10 +13 acertos soft; r4 resolve quase tudo. |
| Precisamos GO — o que falta? | **Critério de busca não degenerado + seleção por custo de busca**, pré-registrados. |
| Posso declarar GO agora? | **Não.** `UNKNOWN ≠ GO`. |

Sem commit, sem push, sem `.env`, sem `authority 255`.
