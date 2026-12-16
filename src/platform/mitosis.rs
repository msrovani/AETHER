//! Predicado de saturação, plano de mitose celular e supervisor de spawn (`T2`).
//!
//! Decide quando um domínio deve bifurcar em filhos `N=64` para manter o
//! *working set* dentro do orçamento L2 de `1,25 MB`, sem perder fatos e sem
//! descer abaixo do piso de densidade. O plano é determinístico; o supervisor
//! ([`spawn_children`]) materializa cada shard num filho real (thread própria,
//! `ScopeId` próprio) e reconcilia os registros no ledger multi-valor: a mesma
//! chave em escopos diferentes são valores concorrentes preservados, e só
//! dentro do **mesmo** escopo um payload diferente supersede o anterior (com
//! *gist*). Processos isolados são um detalhe de deploy; o contrato de escopo e
//! reconciliação é o mesmo.

use crate::core::knowledge_bridge_f1::{DraftRecord, ScopeId};
use crate::core::knowledge_fusion::FusionLedger;

/// Orçamento de working set da L2.
pub const L2_BUDGET_BYTES: usize = 1_250_000;
/// Piso de densidade de acoplamento: abaixo disto não há mitose.
pub const MIN_DENSITY_FLOOR: f32 = 0.15;
/// Filhos máximos de um plano.
pub const MAX_CHILDREN: usize = 16;
/// Teto de fatos por shard.
pub const SHARD_CAP: usize = 48;

/// Estado observado de um domínio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MitosisInput {
    /// Bytes do working set atual.
    pub working_bytes: usize,
    /// Densidade de acoplamento `0..=1`.
    pub coupling_density: f32,
    /// Fatos vivos.
    pub facts: usize,
    /// Shards do domínio.
    pub shards: usize,
    /// Ordem local `R_local` `0..=1`.
    pub local_order: f32,
}

/// Plano determinístico de mitose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MitosisPlan {
    /// Houve bifurcação?
    pub split: bool,
    /// Número de filhos (`1` sem split).
    pub children: usize,
    /// Fatos por filho (arredonda para cima: nada se perde).
    pub facts_per_child: usize,
    /// Bytes estimados por filho.
    pub child_bytes: usize,
    /// Cada filho cabe no orçamento L2?
    pub within_l2: bool,
    /// Motivo estável.
    pub reason: &'static str,
}

impl MitosisPlan {
    fn no_split(reason: &'static str) -> Self {
        Self {
            split: false,
            children: 1,
            facts_per_child: 0,
            child_bytes: 0,
            within_l2: true,
            reason,
        }
    }

    /// O plano cobre todos os fatos (sem perda)?
    pub fn covers(&self, facts: usize) -> bool {
        !self.split || self.children.saturating_mul(self.facts_per_child) >= facts
    }
}

/// Descritor de um filho planejado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChildShard {
    /// Escopo do filho (distinto do pai e dos irmãos).
    pub scope: crate::core::knowledge_bridge_f1::ScopeId,
    /// Fatos atribuídos.
    pub facts: usize,
}

/// Materializa o plano em descritores de filhos `N=64`.
///
/// **Não cria processos**: devolve o que um supervisor de `spawn` consumiria.
/// A partição é determinística e cobre todos os fatos (resto nos primeiros).
/// Cada filho recebe `run_id = pai + 1 + i`; chamadas repetidas a partir do
/// mesmo pai colidiriam, então o chamador deve avançar o `run_id` do pai.
pub fn supervise(
    plan: &MitosisPlan,
    parent: crate::core::knowledge_bridge_f1::ScopeId,
    facts: usize,
) -> Vec<ChildShard> {
    if !plan.split {
        return vec![ChildShard {
            scope: parent,
            facts,
        }];
    }
    let children = plan.children.max(1);
    let base = facts / children;
    let rem = facts % children;
    (0..children)
        .map(|i| ChildShard {
            scope: crate::core::knowledge_bridge_f1::ScopeId::new(
                parent.organism_id,
                parent.run_id.saturating_add(1 + i as u64),
                parent.app_tag,
            ),
            facts: base + usize::from(i < rem),
        })
        .collect()
}

/// Planeja a mitose por saturação.
///
/// Regras, nesta ordem:
/// 1. acoplamento abaixo do piso (`0,15`) ou inválido ⇒ não divide;
/// 2. sem shards ⇒ não divide;
/// 3. saturação = working set acima de 80% da L2, densidade `> 0,8`,
///    fatos/shard acima de `48` ou ordem local `> 0,85`;
/// 4. filhos = `max(ceil(bytes/L2), ceil(fatos/(48·shards)), 2)`, teto 16.
pub fn plan(input: MitosisInput) -> MitosisPlan {
    if !input.coupling_density.is_finite() || input.coupling_density < MIN_DENSITY_FLOOR {
        return MitosisPlan::no_split("abaixo_do_piso_de_densidade");
    }
    if input.shards == 0 {
        return MitosisPlan::no_split("sem_shards");
    }
    let per_shard = input.facts.div_ceil(input.shards);
    let l2_pressure = input.working_bytes > L2_BUDGET_BYTES * 8 / 10;
    let saturated = l2_pressure
        || input.coupling_density > 0.80
        || per_shard > SHARD_CAP
        || input.local_order > 0.85;
    if !saturated {
        return MitosisPlan::no_split("folga");
    }
    let by_bytes = input.working_bytes.div_ceil(L2_BUDGET_BYTES).max(1);
    let by_facts = input.facts.div_ceil(SHARD_CAP * input.shards);
    let children = by_bytes.max(by_facts).clamp(2, MAX_CHILDREN);
    let facts_per_child = input.facts.div_ceil(children);
    let child_bytes = input.working_bytes.div_ceil(children);
    let reason = if l2_pressure {
        "l2"
    } else if input.coupling_density > 0.80 {
        "acoplamento"
    } else if per_shard > SHARD_CAP {
        "shard"
    } else {
        "ordem"
    };
    MitosisPlan {
        split: true,
        children,
        facts_per_child,
        child_bytes,
        within_l2: child_bytes <= L2_BUDGET_BYTES,
        reason,
    }
}

/// Relatório de uma rodada do supervisor de spawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpawnReport {
    /// Filhos executados (na ordem do plano).
    pub children: usize,
    /// Fatos processados (soma dos shards; igual à entrada).
    pub facts: usize,
    /// Registros devolvidos pelos filhos.
    pub records: usize,
    /// Entradas novas no ledger reconciliado.
    pub committed: usize,
    /// Valores concorrentes substituídos dentro do **mesmo** escopo.
    pub superseded: u64,
    /// Escopo de cada filho, na ordem do plano.
    pub scopes: Vec<ScopeId>,
    /// Cada filho cabe no orçamento L2?
    pub within_l2: bool,
}

/// Executa o plano: um filho real por shard, depois reconciliação no ledger.
///
/// Cada filho roda em thread própria com o `ScopeId` que [`supervise`] atribuiu
/// e recebe exatamente a sua fatia de `facts` (partição determinística, sem
/// perda). Os `DraftRecord`s retornados são reconciliados como valores
/// multi-valor: `(scope, key, layer)` identifica o valor, então a mesma chave
/// em filhos diferentes coexiste, e só um payload diferente no **mesmo**
/// escopo supersede o anterior (guardando o *gist*). O worker deve ser
/// determinístico para o relatório ser reprodutível.
pub fn spawn_children<T, F>(
    plan: &MitosisPlan,
    parent: ScopeId,
    facts: &[T],
    worker: F,
) -> std::io::Result<SpawnReport>
where
    T: Sync,
    F: Fn(ScopeId, &[T]) -> Vec<DraftRecord> + Sync,
{
    let shards = supervise(plan, parent, facts.len());
    let mut offset = 0usize;
    let mut joined = Vec::with_capacity(shards.len());
    std::thread::scope(|scope| -> std::io::Result<()> {
        let mut handles = Vec::with_capacity(shards.len());
        for (i, shard) in shards.iter().enumerate() {
            let slice = &facts[offset..offset + shard.facts];
            offset += shard.facts;
            let child = shard.scope;
            let worker = &worker;
            let handle = std::thread::Builder::new()
                .name(format!("mitose-{i}-{}-{}", child.organism_id, child.run_id))
                .spawn_scoped(scope, move || worker(child, slice))?;
            handles.push(handle);
        }
        // Junta tudo antes de decidir: nenhum pânico escapa do escopo.
        for handle in handles {
            joined.push(handle.join());
        }
        Ok(())
    })?;
    let mut ledger = FusionLedger::new();
    let mut records = 0usize;
    for result in joined {
        let batch =
            result.map_err(|_| std::io::Error::other("filho da mitose entrou em panico"))?;
        records += batch.len();
        ledger.stage_batch(batch);
    }
    let committed = ledger.commit_run();
    Ok(SpawnReport {
        children: shards.len(),
        facts: shards.iter().map(|s| s.facts).sum(),
        records,
        committed,
        superseded: ledger.superseded(),
        scopes: shards.iter().map(|s| s.scope).collect(),
        within_l2: plan.within_l2,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sem_saturacao_nao_divide_e_piso_manda() {
        let idle = MitosisInput {
            working_bytes: 100_000,
            coupling_density: 0.5,
            facts: 100,
            shards: 24,
            local_order: 0.4,
        };
        assert!(!plan(idle).split);
        let dense_but_low = MitosisInput {
            working_bytes: 50_000_000,
            coupling_density: 0.1,
            ..idle
        };
        assert!(!plan(dense_but_low).split, "piso de densidade manda");
    }

    #[test]
    fn saturado_divide_sem_perder_fatos() {
        let hot = MitosisInput {
            working_bytes: 4_000_000,
            coupling_density: 0.9,
            facts: 5_000,
            shards: 24,
            local_order: 0.9,
        };
        let a = plan(hot);
        let b = plan(hot);
        assert_eq!(a, b, "deterministico");
        assert!(a.split);
        assert!(a.children >= 2);
        assert!(a.covers(hot.facts));
        assert!(a.within_l2, "cada filho cabe na L2");
    }

    #[test]
    fn supervisor_particiona_sem_perder_e_sem_colidir_escopo() {
        use crate::core::knowledge_bridge_f1::ScopeId;
        let parent = ScopeId::new(1, 0, 1);
        let idle = plan(MitosisInput {
            working_bytes: 100_000,
            coupling_density: 0.5,
            facts: 100,
            shards: 24,
            local_order: 0.4,
        });
        let one = supervise(&idle, parent, 100);
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].scope, parent);
        assert_eq!(one[0].facts, 100);

        let hot = plan(MitosisInput {
            working_bytes: 4_000_000,
            coupling_density: 0.9,
            facts: 5_000,
            shards: 24,
            local_order: 0.9,
        });
        let children = supervise(&hot, parent, 5_000);
        assert_eq!(children.len(), hot.children);
        assert_eq!(children.iter().map(|c| c.facts).sum::<usize>(), 5_000);
        let mut scopes: Vec<_> = children.iter().map(|c| c.scope).collect();
        let n = scopes.len();
        scopes.sort_by_key(|s| (s.organism_id, s.run_id, s.app_tag));
        scopes.dedup();
        assert_eq!(scopes.len(), n, "escopos de filhos colidiram");
        assert!(scopes.iter().all(|s| *s != parent), "filho reusa o pai");
        assert_eq!(children, supervise(&hot, parent, 5_000), "deterministico");
    }

    fn hot_input() -> MitosisInput {
        MitosisInput {
            working_bytes: 4_000_000,
            coupling_density: 0.9,
            facts: 5_000,
            shards: 24,
            local_order: 0.9,
        }
    }

    fn idle_input() -> MitosisInput {
        MitosisInput {
            working_bytes: 100_000,
            coupling_density: 0.5,
            facts: 100,
            shards: 24,
            local_order: 0.4,
        }
    }

    fn record(scope: ScopeId, key: u128, payload: u8) -> DraftRecord {
        use crate::core::knowledge_bridge_f1::{Certificate, Layer};
        DraftRecord {
            key,
            layer: Layer::L4Semantic,
            certificate: Certificate::default(),
            authority: 120,
            scope,
            tick: 0,
            wall_ms: 1,
            payload: vec![payload],
        }
    }

    #[test]
    fn spawn_executa_filhos_em_escopos_proprios_e_preserva_multivalor() {
        let hot = plan(hot_input());
        assert!(hot.split);
        let parent = ScopeId::new(1, 0, 7);
        let facts: Vec<u32> = (0..5_000).collect();
        let worker = |scope: ScopeId, slice: &[u32]| -> Vec<_> {
            slice
                .chunks(100)
                .enumerate()
                .map(|(i, chunk)| record(scope, i as u128, (chunk.len() % 251) as u8))
                .collect()
        };
        let a = spawn_children(&hot, parent, &facts, worker).expect("spawn");
        let b = spawn_children(&hot, parent, &facts, worker).expect("spawn");
        assert_eq!(a, b, "deterministico");
        assert_eq!(a.children, hot.children);
        assert_eq!(a.facts, 5_000);
        assert!(a.within_l2);
        let mut scopes = a.scopes.clone();
        scopes.sort_by_key(|s| (s.organism_id, s.run_id, s.app_tag));
        scopes.dedup();
        assert_eq!(scopes.len(), a.children, "escopos de filhos colidiram");
        assert!(scopes.iter().all(|s| *s != parent), "filho reusa o pai");
        // A mesma chave aparece em todos os filhos; escopos distintos = valores
        // concorrentes preservados, nada supersede entre filhos.
        assert_eq!(a.committed, a.records, "multivalor colapsou entre escopos");
        assert_eq!(a.superseded, 0);
    }

    #[test]
    fn reconciliacao_supersede_apenas_no_mesmo_escopo() {
        let idle = plan(idle_input());
        assert!(!idle.split);
        let parent = ScopeId::new(1, 0, 7);
        let facts = [0u8; 2];
        let report = spawn_children(&idle, parent, &facts, |scope, _| {
            vec![record(scope, 42, 1), record(scope, 42, 2)]
        })
        .expect("spawn");
        assert_eq!(report.children, 1);
        assert_eq!(report.records, 2);
        assert_eq!(report.committed, 1, "chave deveria ser unica no ledger");
        assert_eq!(report.superseded, 1, "payload diferente nao supersedeu");
    }
}
