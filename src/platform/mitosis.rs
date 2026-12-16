//! Predicado de saturação e plano de mitose celular (`T2`).
//!
//! Decide quando um domínio deve bifurcar em filhos `N=64` para manter o
//! *working set* dentro do orçamento L2 de `1,25 MB`, sem perder fatos e sem
//! descer abaixo do piso de densidade. **Não cria processos**: o supervisor de
//! `spawn` (e a reconciliação multi-valor no `neural-sgdb`) é a etapa seguinte;
//! aqui o contrato é o plano determinístico que ele consumiria.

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
}
