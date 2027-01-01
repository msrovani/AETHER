//! Memória de trabalho associativa da tarefa única (`T2`).
//!
//! Indexa a chave de fase de cada tarefa no [`SHopMemory`] (`D=160`) e devolve
//! o vizinho mais próximo com o alinhamento da pista. É um cache de trabalho:
//! **nunca** concede autoridade — entradas carregam `authority <= 120` e o
//! consumidor só pode citar/propor.
//!
//! O mapeamento automático lei→chave de trabalho ainda é do `SleepCycle`
//! (futuro); aqui existe a API explícita [`WorkingMemory::insert`] usada por
//! quem consolida.

use crate::quasi_qi::m5_dense::{SHopMemory, SHOP_DIM};

use super::experts::symbol_phases;
use super::Task;

/// Capacidade do cache de trabalho.
pub const WORKING_CAP: usize = 32;
/// Teto de autoridade de qualquer entrada.
pub const WORKING_AUTH_CAP: u8 = 120;

/// Entrada do cache.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkingEntry {
    /// Chave de fase da tarefa.
    pub key: [f32; SHOP_DIM],
    /// Rótulo estável (`fact`, `qubo`, `law/0`, …).
    pub label: String,
    /// Suporte observado quando a entrada foi criada.
    pub support: f32,
    /// Autoridade da entrada (sempre `<= 120`).
    pub authority: u8,
}

/// Cache associativo de trabalho.
#[derive(Debug)]
pub struct WorkingMemory {
    entries: Vec<WorkingEntry>,
    memory: Option<SHopMemory>,
    cap: usize,
}

impl Default for WorkingMemory {
    fn default() -> Self {
        Self::new(WORKING_CAP)
    }
}

fn is_task_kind(label: &str) -> bool {
    matches!(
        label,
        "fact" | "recall" | "satisfy" | "optimize" | "memory" | "predict"
    )
}

impl WorkingMemory {
    /// Cache com capacidade `cap` (limitada a 32, o teto do S-Hop).
    pub fn new(cap: usize) -> Self {
        Self {
            entries: Vec::new(),
            memory: None,
            cap: cap.clamp(1, WORKING_CAP),
        }
    }

    /// Entradas vivas.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// `true` sem entradas.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Entrada por índice.
    pub fn entry(&self, idx: usize) -> Option<&WorkingEntry> {
        self.entries.get(idx)
    }

    /// Vizinho mais próximo: `(índice, alinhamento da pista em [-1,1])`.
    pub fn recall(&self, key: &[f32; SHOP_DIM]) -> Option<(usize, f32)> {
        let memory = self.memory.as_ref()?;
        let r = memory.recall(key);
        Some((r.best, r.cue_best_m))
    }

    /// Insere (FIFO no teto) e reconstrói o índice S-Hop.
    ///
    /// Chave já presente é **atualizada** (rótulo/suporte), não duplicada; a
    /// autoridade é capada em [`WORKING_AUTH_CAP`]. Devolve o índice.
    pub fn insert(&mut self, key: [f32; SHOP_DIM], label: &str, support: f32) -> usize {
        if let Some(idx) = self.entries.iter().position(|e| e.key == key) {
            let entry = &mut self.entries[idx];
            // Rótulo consolidado é pegajoso: um turno cru não o rebaixa.
            if is_task_kind(&entry.label) || !is_task_kind(label) {
                entry.label = label.to_string();
            }
            entry.support = entry.support.max(support);
            entry.authority = WORKING_AUTH_CAP;
            return idx;
        }
        if self.entries.len() >= self.cap {
            self.entries.remove(0);
        }
        self.entries.push(WorkingEntry {
            key,
            label: label.to_string(),
            support,
            authority: WORKING_AUTH_CAP,
        });
        self.rebuild();
        self.entries.len() - 1
    }

    fn rebuild(&mut self) {
        let patterns: Vec<[f32; SHOP_DIM]> = self.entries.iter().map(|e| e.key).collect();
        self.memory = SHopMemory::new(&patterns, 32.0);
    }
}

/// Chave de fase determinística de uma tarefa.
pub fn task_key(task: &Task) -> [f32; SHOP_DIM] {
    let label = match task {
        Task::Fact { subject, relation } => format!("fact|{subject}|{relation}"),
        Task::Recall { cue } => format!("recall|{}", cue.len()),
        Task::Satisfy { n, clauses } => format!("sat|{n}|{}", clauses.len()),
        Task::Optimize { n, .. } => format!("qubo|{n}"),
        Task::Memory { query, scope, .. } => {
            format!("memory|{}|{}", query, scope.organism_id)
        }
        Task::Predict { series, horizon } => {
            let len = series.len().max(1);
            let mean = series.iter().sum::<f32>() / len as f32;
            let crossings = series
                .windows(2)
                .filter(|w| (w[0] >= 0.0) != (w[1] >= 0.0))
                .count();
            format!("predict|{}|{horizon}|{mean:.2}|{crossings}", series.len())
        }
        Task::Math { expression } => format!("math|{}", expression.len()),
        Task::Classification { features, labels } => {
            format!("classify|{}|{}", features.len(), labels.len())
        }
        Task::Generation { cue, max_len } => format!("gen|{}|{max_len}", cue.len()),
    };
    let phases = symbol_phases(&label, SHOP_DIM);
    let mut key = [0.0f32; SHOP_DIM];
    key.copy_from_slice(&phases);
    key
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chave_e_deterministica_e_distingue_tarefas() {
        let a = Task::Fact {
            subject: "Brasil".into(),
            relation: "capital".into(),
        };
        let b = Task::Fact {
            subject: "França".into(),
            relation: "capital".into(),
        };
        assert_eq!(task_key(&a), task_key(&a));
        assert_ne!(task_key(&a), task_key(&b));
    }

    #[test]
    fn insercao_capa_autoridade_e_recall_acha_o_vizinho() {
        let mut working = WorkingMemory::new(4);
        let key = [0.3f32; SHOP_DIM];
        working.insert(key, "fact", 0.9);
        let (idx, m) = working.recall(&key).expect("hit");
        assert_eq!(idx, 0);
        assert!(m > 0.99, "m={m}");
        assert_eq!(working.entry(0).unwrap().authority, WORKING_AUTH_CAP);
    }
}
