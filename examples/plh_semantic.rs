//! P1: PLH com codebook semântico vs fallback determinístico por id.
//!
//! Carrega os fatos L2, constrói dois índices PLH (fallback e codebook do
//! doador) e compara acerto e margem das consultas. Grava
//! `data/aether_plh_semantic.json`. T2 apenas.

use aether_engine::agent::plh::{PlhCodebook, PlhIndex};
use aether_engine::core::phase_language::D;
use aether_engine::json::Json;

/// Ortonormaliza as fases por Gram-Schmidt no espaço complexo (hermitiano) e
/// volta para fases unitárias. Separa "semântica" de "correlação".
fn orthogonalize(phases: &[(String, [f32; D])]) -> Vec<(String, [f32; D])> {
    let mut basis: Vec<Vec<f32>> = Vec::new();
    let mut out = Vec::new();
    for (label, p) in phases {
        let mut v: Vec<f32> = (0..D).flat_map(|j| [p[j].cos(), p[j].sin()]).collect();
        for u in &basis {
            let (mut re, mut im) = (0.0f32, 0.0f32);
            for j in 0..D {
                let (ur, ui) = (u[2 * j], u[2 * j + 1]);
                let (vr, vi) = (v[2 * j], v[2 * j + 1]);
                re += ur * vr + ui * vi;
                im += ur * vi - ui * vr;
            }
            for j in 0..D {
                let (ur, ui) = (u[2 * j], u[2 * j + 1]);
                v[2 * j] -= re * ur - im * ui;
                v[2 * j + 1] -= re * ui + im * ur;
            }
        }
        basis.push(v.clone());
        let mut ph = [0.0f32; D];
        for (j, slot) in ph.iter_mut().enumerate() {
            *slot = v[2 * j + 1].atan2(v[2 * j]);
        }
        out.push((label.clone(), ph));
    }
    out
}

fn load_facts() -> Vec<(String, String, String)> {
    let text = std::fs::read_to_string("data/l2_wikidata.jsonl").expect("fatos");
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| {
            let doc = Json::parse(l).ok()?;
            if doc.get("kind").and_then(Json::as_str)? != "fact" {
                return None;
            }
            Some((
                doc.get("subject")?.as_str()?.to_string(),
                doc.get("relation")?.as_str()?.to_string(),
                doc.get("object")?.as_str()?.to_string(),
            ))
        })
        .collect()
}

fn measure(index: &mut PlhIndex, facts: &[(String, String, String)]) -> (usize, usize, f64) {
    let (mut correct, mut answered, mut sim_sum) = (0usize, 0usize, 0.0f64);
    for (s, r, o) in facts {
        if let Some((value, sim)) = index.query(s, r) {
            answered += 1;
            if value == *o {
                correct += 1;
            }
            sim_sum += f64::from(sim);
        }
    }
    let mean = if answered == 0 {
        0.0
    } else {
        sim_sum / answered as f64
    };
    (correct, answered, mean)
}

fn main() {
    let facts = load_facts();
    let codebook = PlhCodebook::load("data/aether_plh_codebook.json").expect("codebook");
    let mut ortho = codebook.clone();
    ortho.entities = orthogonalize(&codebook.entities);
    ortho.verbs = orthogonalize(&codebook.verbs);
    let mut fallback = PlhIndex::new(&facts);
    let mut semantic = PlhIndex::from_codebook(&facts, &codebook);
    let mut orthogonal = PlhIndex::from_codebook(&facts, &ortho);
    let (c0, a0, s0) = measure(&mut fallback, &facts);
    let (c1, a1, s1) = measure(&mut semantic, &facts);
    let (c2, a2, s2) = measure(&mut orthogonal, &facts);
    println!("fallback     : acertos {c0}/{a0} · margem {s0:.4}");
    println!("semantico    : acertos {c1}/{a1} · margem {s1:.4}");
    println!("ortogonalizado: acertos {c2}/{a2} · margem {s2:.4}");
    let json = format!(
        "{{\n  \"schema\":\"aether.plh_semantic/2\",\n  \"facts\":{},\n  \"codebook_entities\":{},\n  \"fallback\":{{\"correct\":{c0},\"answered\":{a0},\"mean_sim\":{s0:.6}}},\n  \"semantic\":{{\"correct\":{c1},\"answered\":{a1},\"mean_sim\":{s1:.6}}},\n  \"orthogonalized\":{{\"correct\":{c2},\"answered\":{a2},\"mean_sim\":{s2:.6}}}\n}}\n",
        facts.len(),
        codebook.entities.len()
    );
    std::fs::write("data/aether_plh_semantic.json", json).expect("artefato");
}
