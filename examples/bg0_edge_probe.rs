//! B-G0 (probe) — retrieval da borda hash vs do transdutor doador.
//!
//! Lê `data/bg0_pairs.tsv` (`variante<TAB>base`) e mede recall@1 do caminho
//! hash do agente (`symbol_phases`, FNV-1a + xorshift): para cada variante, o
//! conceito-base mais próximo em similaridade de fase média (`cos(Δθ)`).
//!
//! O lado do doador (Qwen3-Embedding-0.6B, Apache-2.0) é medido por
//! `tools/bg0_probe.py` sobre a MESMA fixture. Números comparativos ficam em
//! `docs/AETHER_AGENT_ROADMAP.md` (Trilha B, status B-G0).
//!
//! ```text
//! cargo run --release --example bg0_edge_probe
//! ```

use aether_engine::agent::experts::symbol_phases;

fn phase_similarity(a: &str, b: &str, dim: usize) -> f64 {
    let pa = symbol_phases(a, dim);
    let pb = symbol_phases(b, dim);
    let acc: f64 = pa
        .iter()
        .zip(pb.iter())
        .map(|(x, y)| f64::from((x - y).cos()))
        .sum();
    acc / dim as f64
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "data/bg0_pairs.tsv".into());
    let text = std::fs::read_to_string(&path).expect("ler data/bg0_pairs.tsv");
    let pairs: Vec<(String, String)> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| l.split_once('\t'))
        .map(|(v, b)| (v.trim().to_string(), b.trim().to_string()))
        .collect();
    let mut bases: Vec<String> = Vec::new();
    for (_, b) in &pairs {
        if !bases.iter().any(|x| x == b) {
            bases.push(b.clone());
        }
    }

    let dim = 160; // FHRR do agente
    println!("B-G0 · borda hash (symbol_phases, dim={dim}) sobre {path}");
    println!("{:-<62}", "");
    let mut hits = 0usize;
    for (v, b) in &pairs {
        let (best, sim) = bases
            .iter()
            .map(|bb| (bb, phase_similarity(v, bb, dim)))
            .max_by(|x, y| x.1.total_cmp(&y.1))
            .expect("bases não vazio");
        let ok = best == b;
        hits += usize::from(ok);
        println!(
            "hash {v:>12} -> {best:<10} (esperado {b:<10}) sim={sim:+.4} {}",
            if ok { "ok" } else { "ERRO" }
        );
    }
    println!(
        "hash recall@1 = {hits}/{} = {:.3}",
        pairs.len(),
        hits as f64 / pairs.len() as f64
    );
}
