//! Índice `PLH` (*Phase-Language Head*) para o agente: shards `24 × ≤48`.
//!
//! Mapeia fatos textuais `(sujeito, relação, objeto)` para o mundo de fase do
//! [`crate::core::phase_language`] (codebooks de entidade/verbo, âncoras de
//! papel e acumuladores sharded) e responde por `hot_query` **sem varredura
//! linear**: o shard é `(sujeito, verbo)` e o teto é 48 fatos por acumulador.
//!
//! Autoridade: este índice devolve valor + confiança; quem emite a `Claim` é o
//! especialista, sempre com `authority <= 120` (nunca `Act`).

use std::collections::HashMap;

use crate::core::phase_language::{
    build_sharded, hot_query, shard_of, Anchors, AtomBook, BVec, Codebooks, Fact, PairFactors,
    PlhMemory, QueryScratch, D, K_TRACES, N_ENT, N_MOD, N_VERB, SHARDS, SHARD_CAP,
};

/// Semente canônica do mundo PLH do agente.
pub const PLH_SEED: u64 = 0xA37E_9E11;

/// Índice PLH construído a partir de fatos textuais.
pub struct PlhIndex {
    memory: PlhMemory,
    codebooks: Codebooks,
    anchors: Anchors,
    scratch: QueryScratch,
    ent: HashMap<String, u16>,
    verb: HashMap<String, u16>,
    rev_ent: Vec<String>,
    rev_verb: Vec<String>,
    dropped: usize,
    max_load: usize,
}

impl std::fmt::Debug for PlhIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PlhIndex")
            .field("entities", &self.rev_ent.len())
            .field("verbs", &self.rev_verb.len())
            .field("dropped", &self.dropped)
            .field("max_load", &self.max_load)
            .finish()
    }
}

fn id_of(
    label: &str,
    map: &mut HashMap<String, u16>,
    rev: &mut Vec<String>,
    cap: usize,
) -> Option<u16> {
    if let Some(id) = map.get(label) {
        return Some(*id);
    }
    if rev.len() >= cap {
        return None;
    }
    let id = rev.len() as u16;
    rev.push(label.to_string());
    map.insert(label.to_string(), id);
    Some(id)
}

/// Fase determinística de fallback para um id sem embedding.
fn fallback_phases(id: usize) -> [f32; D] {
    std::array::from_fn(|j| ((id * 37 + j * 11) % 360) as f32 * std::f32::consts::PI / 180.0)
}

fn phase_atoms(labels: &[&str], given: &[(String, [f32; D])]) -> Vec<BVec> {
    labels
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let phases = given
                .iter()
                .find(|(name, _)| name == label)
                .map(|(_, p)| *p)
                .unwrap_or_else(|| fallback_phases(i));
            BVec::from_radians(&phases).expect("D")
        })
        .collect()
}

/// Codebooks semânticos: entidade/verbo das fases dadas; modificador
/// determinístico (não há papel de modificador nos fatos da borda).
fn semantic_codebooks(
    facts: &[(String, String, String)],
    ent_phases: &[(String, [f32; D])],
    verb_phases: &[(String, [f32; D])],
) -> Codebooks {
    let mut ent_labels: Vec<&str> = Vec::new();
    let mut verb_labels: Vec<&str> = Vec::new();
    for (subject, relation, object) in facts {
        if !ent_labels.contains(&subject.as_str()) {
            ent_labels.push(subject);
        }
        if !verb_labels.contains(&relation.as_str()) {
            verb_labels.push(relation);
        }
        if !ent_labels.contains(&object.as_str()) {
            ent_labels.push(object);
        }
    }
    let ent = AtomBook::from_vectors(phase_atoms(&ent_labels, ent_phases));
    let verb = AtomBook::from_vectors(phase_atoms(&verb_labels, verb_phases));
    let modu = AtomBook::from_vectors(
        (0..N_MOD)
            .map(|i| BVec::from_radians(&fallback_phases(i)).expect("D"))
            .collect(),
    );
    Codebooks::from_parts(ent, verb, modu)
}

impl PlhIndex {
    /// Constrói o índice com codebooks aleatórios; fatos que estouram codebook
    /// ou shard são descartados e contados em [`Self::dropped`].
    pub fn new(facts: &[(String, String, String)]) -> Self {
        Self::build(facts, Codebooks::build(PLH_SEED), Anchors::build(PLH_SEED))
    }

    /// Constrói com codebooks derivados de fases externas (embedding),
    /// alinhando cada rótulo à sua fase. Rótulos ausentes caem numa fase
    /// determinística por id.
    pub fn from_phases(
        facts: &[(String, String, String)],
        ent_phases: &[(String, [f32; D])],
        verb_phases: &[(String, [f32; D])],
    ) -> Self {
        Self::build(
            facts,
            semantic_codebooks(facts, ent_phases, verb_phases),
            Anchors::build(PLH_SEED),
        )
    }

    fn build(facts: &[(String, String, String)], codebooks: Codebooks, anchors: Anchors) -> Self {
        let mut ent = HashMap::new();
        let mut verb = HashMap::new();
        let mut rev_ent: Vec<String> = Vec::new();
        let mut rev_verb: Vec<String> = Vec::new();
        let mut dropped = 0usize;
        let mut encoded: Vec<Fact> = Vec::new();
        for (subject, relation, object) in facts {
            let (Some(s), Some(v), Some(o)) = (
                id_of(subject, &mut ent, &mut rev_ent, N_ENT),
                id_of(relation, &mut verb, &mut rev_verb, N_VERB),
                id_of(object, &mut ent, &mut rev_ent, N_ENT),
            ) else {
                dropped += 1;
                continue;
            };
            encoded.push(Fact { ids: [s, v, o, 0] });
        }
        // Teto por shard: mantém os primeiros 48 de cada acumulador.
        let mut per_shard = [0usize; SHARDS];
        let mut kept: Vec<Fact> = Vec::with_capacity(encoded.len());
        for fact in encoded {
            let shard = shard_of(fact.ids[0] as usize, fact.ids[1] as usize);
            if per_shard[shard] < SHARD_CAP {
                per_shard[shard] += 1;
                kept.push(fact);
            } else {
                dropped += 1;
            }
        }

        let memory = build_sharded(&kept, &codebooks, &anchors, K_TRACES, PLH_SEED);
        let max_load = memory.max_load();
        Self {
            memory,
            codebooks,
            anchors,
            scratch: QueryScratch::new(),
            ent,
            verb,
            rev_ent,
            rev_verb,
            dropped,
            max_load,
        }
    }

    /// Fatos descartados (capacidade de codebook ou de shard).
    pub fn dropped(&self) -> usize {
        self.dropped
    }

    /// Maior carga de um shard (invariante: `<= SHARD_CAP`).
    pub fn max_load(&self) -> usize {
        self.max_load
    }

    /// Entidades indexadas.
    pub fn entities(&self) -> usize {
        self.rev_ent.len()
    }

    /// Relações indexadas.
    pub fn verbs(&self) -> usize {
        self.rev_verb.len()
    }

    /// Consulta sem alocar: fatores do predicado via S-Hop/ACF.
    pub fn query_pair(&mut self, subject: &str, relation: &str) -> Option<PairFactors> {
        let s = *self.ent.get(subject)?;
        let v = *self.verb.get(relation)?;
        let fact = Fact { ids: [s, v, 0, 0] };
        hot_query(
            &self.memory,
            &self.codebooks,
            &self.anchors,
            &fact,
            &mut self.scratch,
        )
    }

    /// Consulta textual (o `String` de retorno é a única alocação, fora do T0).
    pub fn query(&mut self, subject: &str, relation: &str) -> Option<(String, f32)> {
        let pair = self.query_pair(subject, relation)?;
        if !pair.validated {
            return None;
        }
        let value = self.rev_ent.get(pair.obj)?.clone();
        Some((value, pair.sim_obj.min(pair.sim_mod)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexa_e_consulta_sem_varrer() {
        let facts: Vec<(String, String, String)> = (0..12)
            .map(|i| (format!("s{i}"), "r".to_string(), format!("o{i}")))
            .collect();
        let mut index = PlhIndex::new(&facts);
        assert_eq!(index.dropped(), 0);
        assert!(index.max_load() <= SHARD_CAP);
        let (value, sim) = index.query("s3", "r").expect("recall");
        assert_eq!(value, "o3");
        assert!(sim > 0.0);
    }
}
