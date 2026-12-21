//! P7 lab: fase pura vs magnitude-ponderada na memória associativa do PLH.
//!
//! Reproduz o mecanismo do S-Hop fora do núcleo: ids por primeira aparição
//! (N_ENT/N_VERB), shard `(sujeito, verbo)`, bundle `Σ e^{i(θs+θr+θo)}`,
//! consulta por unbind e cleanup no codebook. Compara:
//!
//! * **fase pura**: normaliza o query a fasor unitário (descarta magnitude);
//! * **magnitude**: usa o vetor complexo cru, ponderando cada eixo pela
//!   magnitude acumulada.
//!
//! Grava `data/aether_plh_magnitude.json`. T2 apenas; o T0 não é tocado.

use aether_engine::agent::plh::PlhCodebook;
use aether_engine::core::phase_language::{shard_of, D, SHARDS};
use aether_engine::json::Json;

/// Capacidade do laboratório ampliado (não é a do PLH: `N_ENT=64`).
const LAB_ENT: usize = 640;
const LAB_VERB: usize = 16;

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

fn fallback(id: usize) -> [f32; D] {
    std::array::from_fn(|j| ((id * 37 + j * 11) % 360) as f32 * std::f32::consts::PI / 180.0)
}

fn main() {
    let facts = load_facts();
    let codebook = PlhCodebook::load("data/aether_plh_codebook_lab.json").expect("codebook");
    // Ids por primeira aparição, replicados aqui.
    use std::collections::HashMap;
    let (mut ent, mut verb): (HashMap<String, usize>, HashMap<String, usize>) = Default::default();
    let (mut rev_e, mut rev_v): (Vec<String>, Vec<String>) = Default::default();
    for (s, r, o) in &facts {
        for label in [s, r, o] {
            if label == r {
                if !verb.contains_key(r) && rev_v.len() < LAB_VERB {
                    verb.insert(r.clone(), rev_v.len());
                    rev_v.push(r.clone());
                }
            } else if !ent.contains_key(label) && rev_e.len() < LAB_ENT {
                ent.insert(label.clone(), rev_e.len());
                rev_e.push(label.clone());
            }
        }
    }

    let phase_of = |label: &str, semantic: bool| -> Option<[f32; D]> {
        if semantic {
            codebook
                .entities
                .iter()
                .find(|(l, _)| l == label)
                .map(|(_, p)| *p)
        } else {
            ent.get(label).map(|&id| fallback(id))
        }
    };

    let mut report = Vec::new();
    for semantic in [false, true] {
        // Bundle por shard: Σ e^{i(θs+θr+θo)}.
        let mut bundle: Vec<[(f32, f32); D]> = vec![[(0.0, 0.0); D]; SHARDS];
        let mut kept: Vec<(usize, usize, usize, usize)> = Vec::new(); // shard, s, v, o
        for (s, r, o) in &facts {
            let (Some(si), Some(vi), Some(oi)) = (ent.get(s), verb.get(r), ent.get(o)) else {
                continue;
            };
            let (Some(ps), Some(pr), Some(po)) = (
                phase_of(s, semantic),
                codebook
                    .verbs
                    .iter()
                    .find(|(l, _)| l == r)
                    .map(|(_, p)| *p)
                    .or(Some(fallback(0))),
                phase_of(o, semantic),
            ) else {
                continue;
            };
            let shard = shard_of(*si, *vi);
            for j in 0..D {
                let th = ps[j] + pr[j] + po[j];
                bundle[shard][j].0 += th.cos();
                bundle[shard][j].1 += th.sin();
            }
            kept.push((shard, *si, *vi, *oi));
        }
        // Objetos do codebook em fase.
        let objects: Vec<(usize, [f32; D])> = rev_e
            .iter()
            .enumerate()
            .filter_map(|(id, label)| phase_of(label, semantic).map(|p| (id, p)))
            .collect();

        let (mut ok_phase, mut ok_mag, mut margin_phase, mut margin_mag) =
            (0usize, 0usize, 0.0f64, 0.0f64);
        let (mut only_p, mut only_m) = (0usize, 0usize);
        for &(shard, si, vi, oi) in &kept {
            let (ps, pr) = (
                phase_of(&rev_e[si], semantic).unwrap(),
                codebook
                    .verbs
                    .iter()
                    .find(|(l, _)| l == &rev_v[vi])
                    .map(|(_, p)| *p)
                    .unwrap_or(fallback(0)),
            );
            let q: [(f32, f32); D] = std::array::from_fn(|j| {
                let th = ps[j] + pr[j];
                let (c, s) = (th.cos(), th.sin());
                let (re, im) = bundle[shard][j];
                (re * c + im * s, im * c - re * s) // q = B · conj(bind)
            });
            let norm = q.iter().map(|(a, b)| a * a + b * b).sum::<f32>().sqrt();
            let mut best_ph = (f64::MIN, usize::MAX);
            let mut second_ph = f64::MIN;
            let mut best_mg = (f64::MIN, usize::MAX);
            let mut second_mg = f64::MIN;
            for (id, po) in &objects {
                // fase pura
                let mut sp = 0.0f64;
                for j in 0..D {
                    let a = q[j].1.atan2(q[j].0);
                    sp += f64::from((a - po[j]).cos());
                }
                sp /= D as f64;
                // magnitude (produto interno complexo normalizado)
                let mut sm = 0.0f64;
                for j in 0..D {
                    let c = po[j].cos();
                    let s = po[j].sin();
                    sm += f64::from(q[j].0 * c + q[j].1 * s);
                }
                sm /= D as f64 * f64::from(norm.max(1e-12));
                if sp > best_ph.0 {
                    second_ph = best_ph.0;
                    best_ph = (sp, *id);
                } else {
                    second_ph = second_ph.max(sp);
                }
                if sm > best_mg.0 {
                    second_mg = best_mg.0;
                    best_mg = (sm, *id);
                } else {
                    second_mg = second_mg.max(sm);
                }
            }
            ok_phase += usize::from(best_ph.1 == oi);
            ok_mag += usize::from(best_mg.1 == oi);
            match (best_ph.1 == oi, best_mg.1 == oi) {
                (true, false) => only_p += 1,
                (false, true) => only_m += 1,
                _ => {}
            }
            margin_phase += best_ph.0 - second_ph;
            margin_mag += best_mg.0 - second_mg;
        }
        let n = kept.len().max(1);
        let disc = only_p + only_m;
        let p_val = if disc == 0 {
            1.0
        } else {
            let m = only_p.min(only_m);
            let mut tail = 0.0f64;
            let mut binom = 1.0f64;
            for i in 0..=m {
                if i > 0 {
                    binom *= (disc - i + 1) as f64 / i as f64;
                }
                tail += binom;
            }
            (2.0 * tail / 2f64.powi(disc as i32)).min(1.0)
        };
        report.push((
            semantic,
            ok_phase,
            ok_mag,
            margin_phase / n as f64,
            margin_mag / n as f64,
            only_p,
            only_m,
            p_val,
        ));
        println!(
            "codebook={semantic}: acertos fase {ok_phase}/{n} · magnitude {ok_mag}/{n} · margem fase {:.4} · magnitude {:.4} · discordantes so-fase {only_p} / so-magnitude {only_m} (McNemar exato p={p_val:.4})",
            margin_phase / n as f64,
            margin_mag / n as f64
        );
    }

    let rows: Vec<String> = report
        .iter()
        .map(|(sem, a, b, ma, mb, op, om, pv)| {
            format!(
                "{{\"semantic_codebook\":{sem},\"correct_phase\":{a},\"correct_magnitude\":{b},\"margin_phase\":{ma:.6},\"margin_magnitude\":{mb:.6},\"discordant_phase\":{op},\"discordant_magnitude\":{om},\"mcnemar_p\":{pv:.6}}}"
            )
        })
        .collect();
    let json = format!(
        "{{\n  \"schema\":\"aether.plh_magnitude/1\",\n  \"dim\":{D},\n  \"shards\":{SHARDS},\n  \"entities_indexed\":{},\n  \"rows\":[\n    {}\n  ]\n}}\n",
        rev_e.len(),
        rows.join(",\n    ")
    );
    std::fs::write("data/aether_plh_magnitude.json", json).expect("artefato");
}
