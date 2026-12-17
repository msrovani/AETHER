//! Instrumento de expiração e decisão por evidência (T1/T2 do plano).
//!
//! Reúne as três linhas do critério `E1 ∧ E2 ∧ E3` num tipo auditável
//! ([`GateLine`]) e codifica duas regras que o núcleo não pode violar:
//!
//! * autoridade `≤120` nunca vira `Act` ([`action_for`]);
//! * incerteza epistêmica precisa mudar a escolha, não só a telemetria
//!   ([`select_by_uncertainty`]).
//!
//! O instrumento mede; ele não promove nada.

use crate::agent::law_pruning::{CurriculumReport, TransferReport};

/// Fração mínima de redução para E1/E2.
pub const REDUCTION_MIN: f64 = 0.30;
/// ECE máximo para E3.
pub const ECE_MAX: f64 = 0.10;

/// Uma linha de gate com número, teto e veredito.
#[derive(Clone, Debug, PartialEq)]
pub struct GateLine {
    /// Identificador estável (`E1_abd`, ...).
    pub id: &'static str,
    /// Número medido.
    pub metric: f64,
    /// Limiar exigido.
    pub threshold: f64,
    /// Passou?
    pub pass: bool,
    /// Contexto legível.
    pub note: String,
}

impl GateLine {
    /// Linha a partir de números já medidos.
    pub fn new(id: &'static str, metric: f64, threshold: f64, pass: bool, note: String) -> Self {
        Self {
            id,
            metric,
            threshold,
            pass,
            note,
        }
    }
}

/// Linha E1: redução de candidatos na cauda do currículo, sem perder acerto.
pub fn e1_line(rep: &CurriculumReport) -> GateLine {
    let (after, before) = rep.tail_means();
    let reduction = if before <= 0.0 {
        0.0
    } else {
        (1.0 - after / before).clamp(-1.0, 1.0)
    };
    let no_loss = rep.solved_with >= rep.solved_without;
    GateLine::new(
        "E1_abd",
        reduction,
        REDUCTION_MIN,
        reduction >= REDUCTION_MIN && no_loss,
        format!(
            "cauda {before:.2} -> {after:.2}; resolvidas {} -> {}; leis {}",
            rep.solved_without, rep.solved_with, rep.laws_after
        ),
    )
}

/// Linha E2: transferência A→B com 0 falso-act.
pub fn e2_line(rep: &TransferReport) -> GateLine {
    let reduction = if rep.nodes_before == 0 {
        0.0
    } else {
        (1.0 - rep.nodes_after as f64 / rep.nodes_before as f64).clamp(-1.0, 1.0)
    };
    GateLine::new(
        "E2_iso",
        reduction,
        REDUCTION_MIN,
        rep.permutation_found && reduction >= REDUCTION_MIN && rep.false_act == 0,
        format!(
            "mapa {} (exato {}); nós {} -> {}; falso-act {}",
            rep.permutation_found,
            rep.permutation_exact,
            rep.nodes_before,
            rep.nodes_after,
            rep.false_act
        ),
    )
}

/// Linha E3: calibração e arrependimento contra política fixa.
pub fn e3_line(ece: Option<f64>, regret: f64, regret_fixed: f64) -> GateLine {
    let ece = ece.unwrap_or(f64::INFINITY);
    GateLine::new(
        "E3_selfmodel",
        ece,
        ECE_MAX,
        ece <= ECE_MAX && regret < regret_fixed,
        format!("ECE {ece:.4}; arrependimento {regret:.4} vs fixo {regret_fixed:.4}"),
    )
}

/// Ação que a evidência autoriza.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceAction {
    /// Acionar (autoridade ≥128 e suporte ≥0,5).
    Act,
    /// Citar sem acionar.
    Cite,
    /// Propor quando falta fronteira.
    Propose,
    /// Abster.
    Abstain,
}

/// Regra 2D autoridade × suporte, idêntica à do núcleo.
pub fn action_for(authority: u8, support: f64) -> EvidenceAction {
    let support = support.clamp(0.0, 1.0);
    if authority >= 128 && support >= 0.5 {
        EvidenceAction::Act
    } else if authority >= 96 && support >= 0.5 {
        EvidenceAction::Cite
    } else if authority >= 96 {
        EvidenceAction::Propose
    } else {
        EvidenceAction::Abstain
    }
}

/// Escolhe por `score − λ·incerteza`; `None` se não há candidatos.
///
/// Empate é decidido pelo menor índice (determinismo).
pub fn select_by_uncertainty(candidates: &[(f64, f64)], lambda: f64) -> Option<usize> {
    candidates
        .iter()
        .enumerate()
        .map(|(i, &(score, unc))| (i, score - lambda * unc))
        .fold(None, |best: Option<(usize, f64)>, (i, v)| match best {
            Some((_, bv)) if bv >= v => best,
            _ => Some((i, v)),
        })
        .map(|(i, _)| i)
}

/// Ponto da curva risco–cobertura.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiskCoveragePoint {
    /// Fração de tarefas respondidas em `(0, 1]`.
    pub coverage: f64,
    /// Taxa de erro entre as respondidas em `[0, 1]`.
    pub risk: f64,
}

/// Utilidade de uma política seletiva para um custo de erro declarado.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UtilityPoint {
    /// Custo por resposta errada (`λ`).
    pub wrong_cost: f64,
    /// Melhor utilidade média por tarefa (responder paga; abster vale 0).
    pub utility: f64,
    /// Cobertura no ótimo.
    pub coverage: f64,
}

/// Relatório seletivo: risco–cobertura e utilidade com abstenção valendo zero.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectiveReport {
    /// Curva por número de respostas, da maior confiança para a menor.
    pub curve: Vec<RiskCoveragePoint>,
    /// Área sob a curva risco–cobertura (menor é melhor).
    pub aurc: f64,
    /// Utilidade ótima para cada custo declarado.
    pub utilities: Vec<UtilityPoint>,
}

/// Mede a curva risco–cobertura de um seletor.
///
/// `confidence[i]` ordena as tarefas e `correct[i]` diz se a resposta foi
/// certa. Responder as `k` primeiras vale `(acertos − λ · erros) / n`;
/// abster as demais vale `0`. Empate fica com a menor cobertura (mais
/// conservador). Devolve `None` para entrada vazia ou tamanhos diferentes.
pub fn selective_report(
    confidence: &[f64],
    correct: &[bool],
    wrong_costs: &[f64],
) -> Option<SelectiveReport> {
    let n = confidence.len();
    if n == 0 || correct.len() != n {
        return None;
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| {
        confidence[b]
            .partial_cmp(&confidence[a])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(&b))
    });
    let mut curve = Vec::with_capacity(n);
    let mut hits = 0usize;
    for (k, &i) in order.iter().enumerate() {
        if correct[i] {
            hits += 1;
        }
        let answered = k + 1;
        curve.push(RiskCoveragePoint {
            coverage: answered as f64 / n as f64,
            risk: 1.0 - hits as f64 / answered as f64,
        });
    }
    let aurc = curve.iter().map(|p| p.risk).sum::<f64>() / n as f64;
    let utilities = wrong_costs
        .iter()
        .map(|&lambda| {
            let mut best = UtilityPoint {
                wrong_cost: lambda,
                utility: 0.0,
                coverage: 0.0,
            };
            let (mut h, mut w) = (0usize, 0usize);
            for (k, &i) in order.iter().enumerate() {
                if correct[i] {
                    h += 1;
                } else {
                    w += 1;
                }
                let u = (h as f64 - lambda * w as f64) / n as f64;
                if u > best.utility {
                    best.utility = u;
                    best.coverage = (k + 1) as f64 / n as f64;
                }
            }
            best
        })
        .collect();
    Some(SelectiveReport {
        curve,
        aurc,
        utilities,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::law_pruning::{discover_permutation, measure_transfer};
    use crate::agent::self_model::SelfModel;
    use crate::core::logic_pipeline::Clause3;

    fn curr(
        with: Vec<usize>,
        without: Vec<usize>,
        solved_with: usize,
        solved_without: usize,
    ) -> CurriculumReport {
        CurriculumReport {
            with_library: with,
            without_library: without,
            laws_after: 3,
            solved_without,
            solved_with,
        }
    }

    fn transfer(nodes_before: usize, nodes_after: usize, false_act: usize) -> TransferReport {
        TransferReport {
            permutation_found: true,
            permutation_exact: true,
            laws: 2,
            verified: 4,
            nodes_before,
            nodes_after,
            false_act,
        }
    }

    #[test]
    fn e1_go_com_reducao_e_sem_perda() {
        let l = e1_line(&curr(vec![10, 10], vec![20, 20], 4, 4));
        assert!(l.pass);
        assert!((l.metric - 0.5).abs() < 1e-12);
    }

    #[test]
    fn e1_no_go_com_reducao_pequena() {
        let l = e1_line(&curr(vec![18, 18], vec![20, 20], 4, 4));
        assert!(!l.pass);
    }

    #[test]
    fn e1_no_go_se_perde_acerto() {
        let l = e1_line(&curr(vec![10, 10], vec![20, 20], 3, 4));
        assert!(!l.pass);
    }

    #[test]
    fn e2_go_com_reducao_e_zero_falso_act() {
        assert!(e2_line(&transfer(100, 60, 0)).pass);
    }

    #[test]
    fn e2_no_go_com_falso_act_ou_sem_mapa() {
        assert!(!e2_line(&transfer(100, 60, 1)).pass);
        let mut r = transfer(100, 60, 0);
        r.permutation_found = false;
        assert!(!e2_line(&r).pass);
    }

    #[test]
    fn e3_go_e_no_go() {
        assert!(e3_line(Some(0.05), 8.4, 240.0).pass);
        assert!(!e3_line(Some(0.2), 8.4, 240.0).pass);
        assert!(!e3_line(Some(0.05), 300.0, 240.0).pass);
        assert!(!e3_line(None, 0.0, 1.0).pass);
    }

    #[test]
    fn lei_com_autoridade_120_nunca_aciona() {
        assert_eq!(action_for(120, 1.0), EvidenceAction::Cite);
        assert_eq!(action_for(128, 0.49), EvidenceAction::Propose);
        assert_eq!(action_for(128, 0.5), EvidenceAction::Act);
        assert_eq!(action_for(95, 1.0), EvidenceAction::Abstain);
        assert_eq!(action_for(200, 1.0), EvidenceAction::Act);
    }

    #[test]
    fn incerteza_muda_a_escolha() {
        let c = [(0.9, 0.8), (0.7, 0.0)];
        assert_eq!(select_by_uncertainty(&c, 0.0), Some(0));
        assert_eq!(select_by_uncertainty(&c, 1.0), Some(1));
        assert_eq!(select_by_uncertainty(&[], 1.0), None);
    }

    #[test]
    fn empate_e_deterministico_pelo_menor_indice() {
        let c = [(0.5, 0.0), (0.5, 0.0)];
        assert_eq!(select_by_uncertainty(&c, 1.0), Some(0));
    }

    #[test]
    fn seletor_perfeito_tem_aurc_menor_que_invertido() {
        let conf = [0.9, 0.8, 0.2, 0.1];
        let ok = [true, true, false, false];
        let good = selective_report(&conf, &ok, &[]).expect("relatorio");
        let bad = selective_report(&[0.1, 0.2, 0.8, 0.9], &ok, &[]).expect("relatorio");
        assert!(good.aurc < bad.aurc);
        assert!((good.curve[0].coverage - 0.25).abs() < 1e-12);
    }

    #[test]
    fn custo_alto_de_erro_prefere_abster() {
        let r = selective_report(&[0.9, 0.2], &[false, true], &[2.0]).expect("relatorio");
        let u = r.utilities[0];
        assert_eq!(u.utility, 0.0);
        assert_eq!(u.coverage, 0.0);
    }

    #[test]
    fn custo_zero_prefere_responder_tudo() {
        let r = selective_report(&[0.4, 0.9], &[true, false], &[0.0]).expect("relatorio");
        let u = r.utilities[0];
        assert!((u.utility - 0.5).abs() < 1e-12);
        assert_eq!(u.coverage, 1.0);
    }

    #[test]
    fn seletor_vazio_ou_tamanho_diferente_e_none() {
        assert!(selective_report(&[], &[], &[]).is_none());
        assert!(selective_report(&[0.5], &[], &[]).is_none());
    }

    #[test]
    fn self_model_com_predicoes_perfeitas_tem_ece_zero() {
        let mut sm = SelfModel::new(None);
        for i in 0..20 {
            let success = i % 2 == 0;
            sm.record_prediction(if success { 1.0 } else { 0.0 }, success);
        }
        let ece = sm.expected_calibration_error(10).expect("há amostras");
        assert!(ece < 0.1, "ECE de predições perfeitas = {ece}");
    }

    #[test]
    fn self_model_descalibrado_reprova() {
        let mut sm = SelfModel::new(None);
        for _ in 0..20 {
            sm.record_prediction(0.9, false);
        }
        let ece = sm.expected_calibration_error(10).expect("há amostras");
        assert!(ece > 0.1, "ECE descalibrado = {ece}");
    }

    /// Família com assinaturas de variável distintas (graus únicos).
    fn distinct_family(n: usize) -> Vec<Clause3> {
        let mut q = Vec::new();
        for v in 0..n {
            for _ in 0..=v {
                q.push(Clause3::new2(v, 1, 0, 1));
            }
        }
        q
    }

    #[test]
    fn transferencia_isomorfica_e_exata() {
        let n = 6;
        let a = distinct_family(n);
        let perm: Vec<usize> = (0..n).map(|v| (v * 5 + 1) % n).collect();
        let b: Vec<Clause3> = a
            .iter()
            .map(|c| {
                let (i, si) = c.lit(0);
                let (j, sj) = c.lit(1);
                Clause3::new2(perm[i], si, perm[j], sj)
            })
            .collect();
        assert_eq!(
            discover_permutation(std::slice::from_ref(&a), std::slice::from_ref(&b), n),
            Some(perm.clone())
        );
        let rep = measure_transfer(&[a], &[b], n, 1, 20_000, Some(&perm));
        assert!(rep.permutation_found);
        assert!(rep.permutation_exact);
        assert_eq!(rep.false_act, 0);
    }

    #[test]
    fn familia_nao_isomorfica_abstem() {
        let n = 6;
        let a = distinct_family(n);
        // B sem estrutura: todas as variáveis aparecem uma vez.
        let b = vec![
            Clause3::new2(0, 1, 1, 1),
            Clause3::new2(2, 1, 3, 1),
            Clause3::new2(4, 1, 5, 1),
        ];
        let rep = measure_transfer(&[a], &[b], n, 1, 20_000, None);
        assert!(!rep.permutation_found);
        assert_eq!(rep.false_act, 0);
    }
}
