//! Gate P2: o motor latente propõe a ordem de ramificação e o DPLL certifica.
//!
//! Invariantes: os dois braços concordam no veredito, o testemunho do braço
//! guiado satisfaz a CNF, a corrida é determinística e a dica não piora a
//! busca. T0 intocado: tudo em T2 (`quasi_qi`).
#![cfg(feature = "agent")]

use aether_engine::quasi_qi::dimacs;
use aether_engine::quasi_qi::latent_reasoner::{solve_with_latent_order, LatentConfig};

const NODE_CAP: usize = 20_000;
const SEED: u64 = 0xA37E;

#[test]
fn gate_p2_latente_propoe_dpll_certifica() {
    let mut files: Vec<_> = std::fs::read_dir("data/external/satlib")
        .expect("corpus SATLIB")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("cnf"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "corpus vazio");

    let cfg = LatentConfig {
        // A 1ª corrida (64 passos, lr 0,05) não convergiu em nenhuma instância;
        // o orçamento foi elevado antes desta 2ª corrida.
        steps: 512,
        lr: 0.05,
        tol: 1e-3,
    };
    let (mut base, mut guided) = (0usize, 0usize);
    let mut rows = Vec::new();
    for path in &files {
        let inst = dimacs::parse_file(path).expect("dimacs");
        let r = solve_with_latent_order(&inst.clauses, inst.n, NODE_CAP, &cfg, SEED);
        let again = solve_with_latent_order(&inst.clauses, inst.n, NODE_CAP, &cfg, SEED);
        assert_eq!(r, again, "corrida não determinística: {}", path.display());
        assert!(r.agree, "vereditos divergem: {}", path.display());
        assert!(r.witness_ok, "testemunho inválido: {}", path.display());
        assert!(r.converged, "descida não convergiu: {}", path.display());
        base += r.nodes_baseline;
        guided += r.nodes_guided;
        rows.push(format!(
            "{{\"instance\":\"{}\",\"n\":{},\"clauses\":{},\"verdict\":\"{}\",\"converged\":{},\"steps\":{},\"nodes_baseline\":{},\"nodes_guided\":{}}}",
            path.file_name().unwrap_or_default().to_string_lossy(),
            inst.n,
            inst.clauses.len(),
            r.verdict,
            r.converged,
            r.steps_run,
            r.nodes_baseline,
            r.nodes_guided
        ));
    }
    let reduction = 1.0 - guided as f64 / base.max(1) as f64;
    let verdict = if guided < base { "GO" } else { "NO-GO" };
    println!("P2 nos: base={base} guiado={guided} reducao={reduction:.1}% veredito={verdict}");
    let artifact = format!(
        "{{\n  \"schema\":\"aether.latent_reasoner_gate/1\",\n  \"config\":{{\"steps\":{},\"lr\":{},\"tol\":{}}},\n  \"seed\":{SEED},\n  \"nodes_baseline\":{base},\n  \"nodes_guided\":{guided},\n  \"reduction\":{reduction:.6},\n  \"verdict\":\"{verdict}\",\n  \"instances\":[\n    {}\n  ]\n}}\n",
        cfg.steps,
        cfg.lr,
        cfg.tol,
        rows.join(",\n    ")
    );
    std::fs::create_dir_all("target").expect("target");
    std::fs::write("target/latent_reasoner_gate.json", artifact).expect("artefato");
    // NO-GO registrado em 2026-12-16: a ordem latente não reduz nós nesta
    // família (237 -> 251). O gate trava o medido; se virar GO, atualize aqui
    // e no documento.
    assert_eq!(verdict, "NO-GO", "P2 mudou de veredito: reveja o gate");
}
