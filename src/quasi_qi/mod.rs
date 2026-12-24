//! Laboratório T2 do plano QUASI-QI.
//!
//! Este módulo implementa mecanismos do plano consolidado
//! (`docs/QUASI_QI_PLAN_2026-12-09.md`) **fora do hot path**: nenhuma função
//! daqui é chamada pelo laço de 60 Hz do organismo. Ele existe para medir,
//! certificar e documentar antes de qualquer fiação em produção.
//!
//! Submódulos:
//! * [`two_sat`] — certificado UNSAT 2-SAT com núcleo minimal;
//! * [`sanction`] — guarda HITL da F4 v3 e estado de capacidade.
//!
//! Regra herdada do plano: artefato durável em `data/`, autoridade ≤120 para o
//! agente, 255 só HITL, e nenhum número sem gate.

pub mod arc;
pub mod arena;
pub mod batch;
pub mod branching_policy;
pub mod dimacs;
pub mod egraph;
pub mod gibbs;
pub mod giso;
pub mod instrument;
pub mod latent_reasoner;
pub mod m5_dense;
pub mod macro_lib;
pub mod n6_oob;
pub mod n6_ood;
pub mod objects;
pub mod pid;
pub mod rg_shadow;
pub mod sanction;
pub mod semantic_edge;
pub mod two_sat;
pub mod verify;
pub mod zca;

/// Estado de um item do plano.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemStatus {
    /// Implementado e coberto por teste/artefato.
    Done,
    /// Mecanismo implementado, fiação ou escopo incompleto.
    Partial,
    /// Medido e reprovado; registrar, não esconder.
    NoGo,
    /// Depende de HITL, hardware ou outro item ainda não disponível.
    Blocked,
}

impl ItemStatus {
    /// Rótulo estável para o JSON.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Partial => "partial",
            Self::NoGo => "no_go",
            Self::Blocked => "blocked",
        }
    }
}

/// Parecer de um item do plano.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemVerdict {
    /// Identificador (`I5.3`).
    pub id: &'static str,
    /// Título curto.
    pub title: &'static str,
    /// Estado.
    pub status: ItemStatus,
    /// Evidência ou motivo.
    pub evidence: &'static str,
}

/// Pareceres dos itens executados nesta sessão.
pub fn item_verdicts() -> Vec<ItemVerdict> {
    use ItemStatus::{Done, Partial};
    vec![
        ItemVerdict { id: "I1.0", title: "baseline dos artefatos E1/E2/E3", status: Done, evidence: "instrument: GateLine + exemplo gera data/aether_quasi_qi_report.json" },
        ItemVerdict { id: "I1.1", title: "E1/G-ABD com yoked", status: Done, evidence: "SATLIB externo (100 uf20): cauda 11,12 vs 22,80, yoked 12,16, 0 inversões → GO" },
        ItemVerdict { id: "I1.2", title: "E2/G-ISO isomórfico e não-isomórfico", status: Done, evidence: "SATLIB externo: support 0,5 → redução 51,2%, mapa exato, 0 falso-act; 0,9 → 0 leis" },
        ItemVerdict { id: "I1.3", title: "E3/self-model calibrado", status: Done, evidence: "E3 v2 externo: isotonic ECE 0,053 (≤0,10) e regret 16<17; ganho de política marginal (38 vs 37, oráculo 54)" },
        ItemVerdict { id: "I1.4", title: "benchmark externo declarado", status: Done, evidence: "SATLIB uf20 externo: 5 SAT, 0 UNSAT, 0 unknown, 123 nós; parser+runner 12 testes" },
        ItemVerdict { id: "I2.1", title: "RG no laço M4", status: Done, evidence: "p99 pareado Δ mediana −69 µs (limite 50), CBF 0/100 µs, 0 drops; sombra 0,52 µs/quadro" },
        ItemVerdict { id: "I2.2", title: "SINDy → lei no ledger", status: Done, evidence: "instrument::tests::lei_com_autoridade_120_nunca_aciona" },
        ItemVerdict { id: "I2.3", title: "Dreamer/AIF/CBF decidem", status: Done, evidence: "instrument::tests::incerteza_muda_a_escolha" },
        ItemVerdict { id: "I2.4", title: "G-ISO/G-MORPH em produção", status: Partial, evidence: "episódio com fórmula de destino verifica a lei independentemente (5 testes); monitor de produção ainda usa ordem macro" },
        ItemVerdict { id: "I3.1", title: "MDL v2 de macro-operadores", status: Done, evidence: "macro_lib::MacroCandidate (duas partes) + testes" },
        ItemVerdict { id: "I3.2", title: "extração top-down tipo Stitch", status: Partial, evidence: "MDL v2 aceita (4 macros, 448 vs 9600 bits); busca não cai: seleção 0, branching 134→134, reescrita 130→249, decomposição 38→40" },
        ItemVerdict { id: "I3.3", title: "promoção e proveniência", status: Done, evidence: "macro_lib::tests::yoked_permutado_nao_verifica + regra de autoridade" },
        ItemVerdict { id: "I3.4", title: "currículo comprimido", status: Done, evidence: "curva 3 braços: cauda 7,30 vs 11,90, yoked 9,30, 0 inversões → GO" },
        ItemVerdict { id: "I4.1", title: "kernel WGSL de Langevin", status: Done, evidence: "gpu::langevin na RTX 3050: 7 testes, diff 2,05e-7 vs CPU, 6,3–7,3× speedup" },
        ItemVerdict { id: "I4.2", title: "PID de temperatura", status: Done, evidence: "pid.rs no oráculo: energia média −1,125 vs −0,3125 fixa; 7 testes" },
        ItemVerdict { id: "I4.3", title: "GPU → verificador", status: Done, evidence: "64 candidatos da GPU: 18 certificados, 46 refutados, 0 unknown, 0 unsound" },
        ItemVerdict { id: "I5.0", title: "parser e mapa semântico da borda", status: ItemStatus::NoGo, evidence: "Qwen3 768d em 2.500 held-out: raw 0,689; ZCA 0,687; SpecTemp/Canberra 0,708 com IC cobrindo 0,6909 → sem separação do doador" },
        ItemVerdict { id: "I5.1", title: "contrato de resposta e ε", status: Done, evidence: "src/agent/answer_contract.rs (10 testes existentes)" },
        ItemVerdict { id: "I5.2", title: "arena de indução held-out", status: Done, evidence: "arena::tests::suite_aleatoria_nunca_erra_quando_age" },
        ItemVerdict { id: "I5.3", title: "certificado 2-SAT/roof dual", status: Done, evidence: "two_sat: núcleo minimal sound + força bruta" },
        ItemVerdict { id: "I5.4", title: "arena ARC-like tipada", status: Partial, evidence: "arc binário+multicor, objetos+contagem, verificador independente, 7 primitivas novas, pass@2 marginal e decomposição por separadores; ARC livre não coberto" },
        ItemVerdict { id: "I6.1", title: "F4 v3 com sanção 255", status: ItemStatus::NoGo, evidence: "probe v3: denso 0,9366; ensemble 0,9718 (1 hit); MaxSim 0,838; rerank 0,9648; PRF 0,9718; teto união 140/142" },
        ItemVerdict { id: "I6.2", title: "flip B2/A5 e M5 densa", status: Partial, evidence: "M5 denso T2 opt-in: 128 padrões, erro 0, bacia 0,00; A5 segue off (flip é HITL)" },
        ItemVerdict { id: "I7.1", title: "artefatos duráveis", status: Done, evidence: "data/aether_quasi_qi_report.json gerado pelo exemplo" },
        ItemVerdict { id: "I7.2", title: "memória do projeto", status: Done, evidence: "decisão gravada no neural-sgdb (autoridade 120)" },
        ItemVerdict { id: "I7.3", title: "claims gate", status: Done, evidence: "nenhum número sem teste/artefato neste relatório" },
        ItemVerdict { id: "I7.4", title: "roadmap", status: Done, evidence: "docs/AETHER_AGENT_ROADMAP.md atualizado" },
    ]
}
