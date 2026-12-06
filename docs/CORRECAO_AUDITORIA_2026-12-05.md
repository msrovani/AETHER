# Correção da auditoria adversarial — 2026-12-05

Plano aprovado pelo dono. Princípio: endurecer a periferia sem inflar o centro.

## Decisões aprovadas

1. **HTTP**: adotar `httparse` na borda em vez de parser manual.
2. **Autoridade**: server-authored (`Authority` com construtores por origem).
3. **JIT**: correção por epoch/hazard (nenhum módulo é liberado com leitor em voo).
4. **Código morto**: remover com ACK do dono.
5. Aproveitar a revitalização para aplicar otimizações comprovadas.

## Ondas

### Onda 0 — bloqueantes
- [x] C1–C14 do adendo de núcleo (diagonal de J, Cholesky, cache de espectro,
  `len=0`, `steps+1`, shift BAM, literais, dimensões, NaN).
- [x] `ToolRegistry` aceita tool sem args (`mcp.list`).
- [x] Isolamento dos testes `governor_e2e` e atualização do `api_decision`.
- [x] `cue` não segura o lock do estado durante a hidratação SGDB (deadlock).
- [x] JIT com epoch/hazard (UAF entre load do ponteiro e chamada).
- [~] `Authority` server-authored nas fronteiras: texto do SGDB ≤120, peer ≤96,
  undo exige token nos dois lados, fila HITL valida `0..=255`.
- [ ] `cert_digest` da rota de decisão amarrado ao S0; sem testemunhas fabricadas
  (muda contrato público e ~8 gates — precisa de decisão de contrato).
- [x] Leitor HTTP com deadline total e teto de linha/corpo (`httparse`).
- [x] Frame temporário com nome imprevisível + `create_new` (symlink em /dev/shm).
- [x] Leitura dos contratos S0/estado rejeita symlink e arquivo de outro dono.

### Onda 1 — contratos e durabilidade
- [x] Outbox com `tmp + sync_all + rename`; túmulo com `sync_data`.
- [x] Dedupe da hidratação + cap do ledger (503 ao atingir 200k).
- [x] `cue_scored` sem alocação por candidato.
- [x] Teto de linha do MCP e `env_clear` no servidor MCP.

### Onda 2 — qualidade e CI
- [x] Jobs do dashboard drenam stdout/stderr em threads (sem deadlock de pipe).
- [x] Chave `seen` do P2P inclui o hash (sem supressão de evidência legítima).
- [ ] Miri nos módulos `unsafe`; Actions pinadas por SHA (exigem nightly/rede).
- [ ] Documentação alinhada (política `unsafe`, `INV-T4`).
- [ ] Cutover de perfil atômico.

## Plano aprovado (2ª rodada)

Ordem: **Tier A** (bloqueia exposição) → **Tier B curto** → S0 HMAC/P2P só se a
API sair de localhost ou houver multi-nó → Miri/Actions quando houver
nightly/rede.

### Executado
- [x] HITL com `request_id` único (goals da CLI nasciam todos com 0).
- [x] Sandbox de FS canonicaliza o ancestral existente mais próximo.
- [x] `gate_before_effect` chamado no executor: irreversível exige 255/HITL
  mesmo com `risk_ceiling=High`.
- [x] Leitura de S0/estado só de arquivo do próprio usuário e sem symlink.
- [x] Cap do ledger; dedupe da hidratação; outbox/túmulo com fsync.
- [x] `httparse` na borda; temporários com nome imprevisível + `create_new`.
- [x] JIT epoch/hazard; autoridade de texto/peer capada; undo e fila HITL.

### Pendente com decisão
- [x] **P0.4** `cert_digest` da decisão amarrado ao S0 + sem testemunhas
  fabricadas. Contrato quebrado (decisão do dono): `chains` agora é a única
  cadeia verificada (o certificado), e gates `api_decision_gate` atualizados.
- [x] `VerifyTool` só promove o par `(certificado, claims)` emitido pela mesma
  chamada de tool (`ToolContext.certified`).
- [x] Actions pinadas por SHA (`checkout`, `rust-cache`, `rust-toolchain`,
  `audit-check`). Descoberta: `audit-check@v2.0.1` **não existe**; pinado em
  v2.0.0 (`69366f3`), o que também conserta o job de audit.
- [ ] Miri: **no-go neste ambiente** (só stable e 1.89 instalados; sem nightly,
  sem componente miri; exige download). Documentado, não bloqueia release.
- [ ] Compilar e validar `--features dashboard`; cutover de perfil atômico.

## Critério de sucesso

- `cargo test --release` e `--all-features` verdes.
- Um teste de regressão por correção de Onda 0.
- Nenhum `panic` em entrada arbitrária nas APIs públicas.
