# Auditoria HITL — travas do core vs destravar E1/GI (2026-12-24)

> Revisão *read-only* do que está congelado no núcleo, na governação e no
> eixo E1/N6. Objetivo: listar premissas que **só com sanção HITL explícita**
> poderiam flexibilizar-se para progresso real — e o que **não** deve abrir
> mesmo com HITL. Autoridade deste texto ≤ 120. `UNKNOWN ≠ GO`.
> Evidência C-12: `md/L3/mcp/1798118966845076` (4/5, A0 limpo, yoked ok).
> nsgdb ACK: `md/L3/mcp/1798119122841077`.
>
> **Sanção gestor 2026-12-24:** E1-1…E1-4 = **SIM** — ver
> [`HITL_E1_SANCAO_2026-12-24.md`](HITL_E1_SANCAO_2026-12-24.md).

---

## 0. Achado central (antes da lista)

**O gargalo atual do GO_E1 não está no `src/core/` (T0).**

Está em três camadas de **governação / laboratório T2** (`quasi_qi::n6_ood`):

1. **Definição canônica de `busca` e compressão** (spec N6 §5.2 ainda fala
   ponta-a-ponta / candidatos; C-12 já mostrou norm+bloco viável).
2. **Regra 5/5 seeds** (C-12 = 4/5 por uma seed sem macros).
3. **Allowlist de crates** (Stitch/E-Stitch/egg bloqueados — GPL ou crate nova).

Afrouxar `unsafe`, `N=64`, `0 B` alloc, anti-LWW ou tokens-no-T0 **não**
aproxima o GO_E1. Pode até destruir a premissa pós-token. HITL útil aqui é
quase todo **amendment de spec/métrica/dependência**, não “liberar o hot-path”.

```text
src/core (T0)          — física / contratos binários / CapGate
        ↑ raramente é a trava do E1
src/quasi_qi (T2 lab)  — N6, macros, first_fit, sondas C-*
        ↑ aqui mora o mecanismo E1
docs + rules + allowlist — o que congela a forma do GO
        ↑ aqui HITL destrava de verdade
```

---

## 1. Inventário de travas (por classe)

### Classe A — Núcleo físico (`src/core/`) — **NÃO flexibilizar para E1**

| Trava | Onde | Se HITL “abrir” | Ajuda E1? |
|---|---|---|---|
| Pós-token (0 tokenizer/backprop/attention no T0) | `ADR_POST_TOKEN`, `lib.rs` | Vira outro produto | **Não** — contradiz a missão |
| `#![deny(unsafe_code)]` | `src/lib.rs` | Performance marginal | **Não** para library learning |
| `0 B` alloc / `N=64` / L2 1,25 MB em `step_into` | envelope T0 | Escala monólito T0 | **Não** — E1 é T2 |
| Anti-LWW / `SameTickDifferentDigest` → HITL | S0 / ledgers | Mentira temporal | **Não** |
| `Act` irreversível só `auth==255` | `verdict.rs`, `capgate.rs` | Autonomia perigosa | **Não** (e não é E1) |
| Latch de degradação monotônico | core | Esconde livelock | **Não** |
| Contratos `S0` 80 B / bridge_bridge 32 B / verdict | congelados ADR | Quebra ponte | **Não** sem redesign total |
| Pisos G1–G7 Opção B | `ADR_POST_TOKEN` | “Verde” cosmético | **Não** misturar com E1 |

**Veredito A:** nenhuma destas travas, se abertas, compra compressão de busca
N6. Pedido HITL para “relaxar o core” neste eixo seria **desvio**.

### Classe B — Governação de experimento (T2 / docs) — **HITL útil**

| Trava | Estado | Bloqueio medido | HITL faria o quê |
|---|---|---|---|
| Forma `busca_50/busca_1` na spec §5.2 | Canônica escrita | Degenerada com certificado-varredura; C-11 pontas ruins | **Canonizar** norm+bloco (C-12) como unidade E1 de sonda/gate |
| Piso 0,50 | Spec + regra master | Já quase atingido (C-12: 0,54–0,99); Red Team já rotulou “piso de sonda” (`C-02l`) | Manter 0,50 **ou** re-justificar com curva ROC — afrouxar sem evidência = GO cosmética |
| Yoked obrigatório | Spec §5.2 | C-11 invertido falhou; C-12 cross-seed **funcionou** | Formalizar yoked = cross-seed (já permitido na tabela da spec: “outra seed”) |
| 5/5 seeds | Spec + disciplina GI | C-12 **4/5** (só `0x72` macros=0) | Opções: (i) manter 5/5 e atacar extração; (ii) HITL **4/5 + gap** para *sonda* E1 (não gate de produto) |
| `false_act == 0` | Spec | Cumprido | **Não abrir** |
| Sonda ≠ gate / não promover N6 | AGENTS / master | Correto | Manter; HITL só para *promover* após E2∧E3 |
| Crate nova / `Cargo.lock` | `DEPENDENCY_POLICY` | Sem Stitch/egg MIT no path | HITL + allowlist para **uma** lib MDL (MIT/Apache) *ou* manter nativo |
| E-Stitch GPL | Revisão 4 agentes | Bloqueio de licença | HITL **não** deve importar GPL no core; sidecar isolado no máximo |
| Reabrir NO-GO (P1/X4, S-Hop SF, CEGAR…) | master §5 | Já refutados | Só com mecanismo **qualitativamente novo** + pré-reg |

### Classe C — Capacidade / produto (fora do E1 imediato)

| Trava | HITL | Nota |
|---|---|---|
| Auth 255 / PolicyMemory | Token servidor | Já existe canal; não muda E1 |
| Embed / crypto na allowlist | HITL + supply chain | GI-02, não E1 |
| Bump `1.0.0` | HITL | Irrelevante agora |
| `H-a` eq.tk/s canônico | HITL | Não é compressão de busca |
| `induce_pass2_selective` default-on / tau N5 | HITL | In-family ≠ GI |

---

## 2. Pacote HITL recomendado (ordem de ROI para destravar E1)

Pedidos **concretos** ao gestor humano — cada um isolado, com redação pronta.
Nada disto é executado sem sanção explícita.

### HITL-E1-1 · Canonizar unidade de busca (alto ROI, baixo risco ontológico)

**Pedido:** Emendar `docs/N6_CURRICULO_OUT_OF_FAMILY.md` §5.2:

```text
busca_i := first_fit_i / |espaço_i|   # test-free
compressao := 1 - med(norm_últimos K) / med(norm_primeiros K)  # K=10
A2 yoked := macros de seed vizinha (corpos intactos)
```

Manter: `≥ 0,50`, `A2 < A1`, `A2 < 0,50`, `A0 < 0,50`, `false_act=0`.

**Por quê:** C-12 já opera assim e remove o artefato A0 do C-11; a spec
escrita ainda aponta a forma antiga (impossível sob certificado-varredura).

**Não é:** baixar o piso. É alinhar a lei ao instrumento que mede compressão
de busca de verdade.

### HITL-E1-2 · Quórum de sonda 4/5 (ROI médio, só para *sonda* E1)

**Pedido:** Para **sonda curricular E1** (não gate de borda/CI):  
`GO_sonda ⇔ ≥4/5 seeds` **e** a seed falha deve ser classificada
(`macros=0` | `yoked` | `A0`) no artefato; gate de **produto** permanece 5/5.

**Por quê:** C-12 está a 4/5 por falha de extração numa seed, não por métrica
podre. Evita eternizar NO-GO por cauda estocástica enquanto o mecanismo já
discrimina.

**Risco:** pressão para “GO” prematuro — mitigar exigindo classificação da
falha + Red Team antes de qualquer promoção.

### HITL-E1-3 · Allowlist de *uma* crate MDL MIT/Apache (ROI incerto, custo supply-chain)

**Pedido:** Revisar e, se limpa, allowlist **uma** dependência opt-in
`feature = "n6_stitch_mit"` (nome a escolher após auditoria) — **nunca** GPL
E-Stitch no grafo do `aether_engine` default. Alternativa preferível: zero
crate, C-13 nativo (já no plano).

**Por quê:** literature Stitch; nosso extrator 2..=3 + MDL é limitado
(C-10).  
**Contra:** C-12 falhou por seed sem macros, não por falta de Stitch; C-13
guloso pode bastar. Preferir esgotar C-13 **antes** deste HITL.

### HITL-E1-4 · Certificado com early-stop / `first_fit` na busca de produção (ROI alto, risco semântico alto)

**Pedido:** Autorizar path default-off (ou T2-only) onde a parada de busca
pode ser `first_consistent` / bound MDL **sem** exigir varredura total para
o certificado usado na métrica de compressão — desde que `false_act` e
verificador independente continuem a medir o teste.

**Por quê:** C-02j: certificado atual = espaço inteiro ⇒ `evaluated` inútil.  
**Risco:** mudar o significado de “Certified”. Exige Red Team + ADR novo.
Não misturar com T0.

### HITL-E1-5 · Não pedir (anti-lista)

Mesmo sob pressão de “precisamos GO”, **recusar** HITL para:

- dropar yoked ou `false_act=0`;
- baixar 0,50 sem curva/justificativa nova;
- `unsafe` / tokens / backprop no T0;
- importar E-Stitch GPL no crate principal;
- reabrir NO-GOs encerrados sem mecanismo novo;
- declarar N6 pleno ou igualdade a LLM sem E2∧E3 + artefato lado a lado.

---

## 3. O que já se destravou *sem* HITL (e deve continuar assim)

| Mudança | Status | HITL? |
|---|---|---|
| `first_fit` test-free (C-02n/o) | no código | Não |
| Seleção por custo 1-a-1 (C-11) | default-off | Não |
| Norm + bloco + yoked cross-seed (C-12) | sonda NO-GO 4/5 | Não — falta é quórum/extração ou canonização |
| Soft MDL / anti-atalho | refutados | Não reabrir |

Próximo passo **sem** HITL (plano vigente): **C-13** (seleção de conjunto /
robustez quando MDL devolve 0 macros) — ataca diretamente a seed `0x72`.

---

## 4. Matriz decisão rápida para o gestor

| Se o objetivo é… | Peça HITL… | Não peça… |
|---|---|---|
| Fechar GO_E1 de **sonda** alinhado à física medida | **E1-1** (canonizar C-12) ± **E1-2** (4/5 sonda) | mexer no T0 |
| Acelerar library learning externo | **E1-3** só após C-13 nativo falhar | E-Stitch GPL |
| Mudar o que “certificar” significa | **E1-4** + ADR | silêncio no `search_n6` |
| “Ficar verde” afrouxando regra | — | qualquer item da anti-lista |

---

## 5. Pedido HITL consolidado (texto curto para o dono)

> **HITL-E1 (2026-12-24):** Autorizar emenda à spec N6 §5.2 para adotar como
> unidade canônica de compressão E1 a métrica C-12 (`norm=first_fit/|espaço|`,
> mediana de bloco K=10, yoked = macros de seed vizinha), mantendo piso 0,50,
> `false_act=0` e A0&lt;0,50. Opcional: quórum de sonda 4/5 com falha
> classificada (gate de produto permanece 5/5). Não autorizar afrouxar T0,
> unsafe, yoked nulo, nem crate GPL. Crate MDL MIT só após C-13 nativo.

Sem commit, sem push, sem edição de `.env`, sem `authority 255` simulada.
