//! C-12 / adequação HITL E1-1…E1-2 — norm+bloco + yoked cross-seed.
//!
//! Pré-reg original: `docs/W31c12_PREREG_NORM_BLOCK_YOKED_2026-12-24.md`.
//! Spec canônica: N6 §5.2 (HITL-E1-1/2). Smoke: `AETHER_N6_C12_SMOKE=1`.
//! Artefato de adequação (não sobrescreve o JSON C-12 congelado).

use aether_engine::quasi_qi::arena::Transform;
use aether_engine::quasi_qi::n6_ood::{
    classify_e1_seed_fail, e1_curriculum_c12, e1_product_verdict, e1_sonda_verdict,
    e1_verdict_seed, E1FitSpaceReport, E1SeedFailClass, E1Verdict, Macro,
};

const LIB: [Transform; 12] = [
    Transform::Identity,
    Transform::HFlip,
    Transform::VFlip,
    Transform::Rot90,
    Transform::Rot180,
    Transform::GravityDown,
    Transform::MajorityNeighbor,
    Transform::KeepLargest,
    Transform::CropToContent,
    Transform::Tile2x2,
    Transform::ColorSwap(0, 2),
    Transform::FillEnclosed(1),
];

const TASKS: usize = 50;
const PERIOD: usize = 10;
const DEPTH: usize = 3;
const MOTIFS: usize = 4;
const TRAIN: usize = 8;
const VAL: usize = 3;
const BLOCK_K: usize = 10;
const SEEDS: [u64; 5] = [
    0x4E36_0071,
    0x4E36_0072,
    0x4E36_0073,
    0x4E36_0074,
    0x4E36_0075,
];
const OUT: &str = "data/n6_hitl_e1_adequacao_probe_2026-12-24.json";

fn run_arm(seed: u64, extract: bool, fixed: Option<&[Macro]>) -> E1FitSpaceReport {
    e1_curriculum_c12(
        TASKS, seed, &LIB, extract, fixed, PERIOD, DEPTH, MOTIFS, TRAIN, VAL, BLOCK_K,
    )
}

fn fail_class_str(c: E1SeedFailClass) -> &'static str {
    match c {
        E1SeedFailClass::None => "none",
        E1SeedFailClass::MacrosZero => "macros=0",
        E1SeedFailClass::Yoked => "yoked",
        E1SeedFailClass::A0 => "A0",
        E1SeedFailClass::FalseAct => "false_act",
        E1SeedFailClass::CompressionLow => "compression_low",
    }
}

fn main() {
    let smoke = std::env::var("AETHER_N6_C12_SMOKE").ok().as_deref() == Some("1");
    let seeds: &[u64] = if smoke { &SEEDS[..2] } else { &SEEDS };
    let n = seeds.len();

    let mut a0s = Vec::with_capacity(n);
    let mut a1s = Vec::with_capacity(n);
    for &seed in seeds {
        a0s.push(run_arm(seed, false, None));
        a1s.push(run_arm(seed, true, None));
    }
    let mut a2s = Vec::with_capacity(n);
    for i in 0..n {
        let donor = &a1s[(i + 1) % n].macros_final;
        a2s.push(run_arm(seeds[i], false, Some(donor.as_slice())));
    }

    let mut rows = Vec::new();
    let mut seed_go = vec![false; n];
    let mut fail_class = vec![E1SeedFailClass::None; n];
    let mut false_act_total = 0usize;

    for i in 0..n {
        let (a0, a1, a2) = (&a0s[i], &a1s[i], &a2s[i]);
        let seed = seeds[i];
        let fa = a0.false_act + a1.false_act + a2.false_act;
        false_act_total += fa;
        let v = e1_verdict_seed(a0.compression, a1.compression, a2.compression, fa);
        let cls = classify_e1_seed_fail(
            a0.compression,
            a1.compression,
            a2.compression,
            fa,
            a1.macros_final.len(),
        );
        seed_go[i] = v == E1Verdict::Go;
        fail_class[i] = cls;
        rows.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"a0_compression\":{:.6},\"a1_compression\":{:.6},\"a2_yoked_compression\":{:.6},\"a1_macros\":{},\"false_act\":{},\"seed_go\":{},\"fail_class\":\"{}\"}}",
            a0.compression,
            a1.compression,
            a2.compression,
            a1.macros_final.len(),
            fa,
            seed_go[i],
            fail_class_str(cls)
        ));
        println!(
            "seed 0x{seed:X}: a0={:.4} a1={:.4} a2={:.4} go={} class={}",
            a0.compression,
            a1.compression,
            a2.compression,
            seed_go[i],
            fail_class_str(cls)
        );
    }

    if smoke {
        println!(
            "HITL adequacao SMOKE: go={}/{} fa={false_act_total} mdl_ext={} (sem artefato)",
            seed_go.iter().filter(|g| **g).count(),
            n,
            aether_engine::quasi_qi::n6_ood::n6_mdl_ext_enabled()
        );
        return;
    }

    let sonda = e1_sonda_verdict(&seed_go, &fail_class);
    let produto = e1_product_verdict(&seed_go);
    let go_n = seed_go.iter().filter(|g| **g).count();
    let decisao_sonda = match sonda {
        E1Verdict::Go => "GO",
        E1Verdict::NoGo => "NOGO",
        E1Verdict::Unknown => "UNKNOWN",
    };
    let decisao_produto = match produto {
        E1Verdict::Go => "GO",
        E1Verdict::NoGo => "NOGO",
        E1Verdict::Unknown => "UNKNOWN",
    };
    let justificativa = format!(
        "HITL-E1-1/2: go_seeds={go_n}/{n} sonda={decisao_sonda} produto={decisao_produto} false_act={false_act_total}; nao promove N6 pleno"
    );

    let json = format!(
        "{{\n  \"schema\":\"aether.n6_curriculum/1\",\n  \"probe\":\"n6_hitl_e1_adequacao\",\n  \"pergunta\":\"APIs HITL E1-1/2 (verdict_seed, sonda 4/5, produto 5/5) fecham na suíte C-12?\",\n  \"hipotese\":\"HITL E1-1..4 md/L3/mcp/1798119304872078; metrica C-12; quorum sonda>=4/5\",\n  \"medida\":\"e1_verdict_seed + classify_e1_seed_fail + e1_sonda_verdict + e1_product_verdict\",\n  \"artefato\":\"{OUT}\",\n  \"host\":\"msrov Windows UTC-3\",\n  \"seed\":\"0x4E360071..0x4E360075\",\n  \"versao\":\"0.9.x\",\n  \"decisao_sonda\":\"{decisao_sonda}\",\n  \"decisao_produto\":\"{decisao_produto}\",\n  \"justificativa\":\"{justificativa}\",\n  \"autoridade\":120,\n  \"config\":{{\"block_k\":{BLOCK_K},\"go_seeds\":{go_n},\"false_act_total\":{false_act_total},\"n6_mdl_ext\":false}},\n  \"seeds\":[\n    {}\n  ]\n}}\n",
        rows.join(",\n    ")
    );
    std::fs::create_dir_all("data").expect("data");
    std::fs::write(OUT, json).expect("artefato");
    println!("decisao_sonda={decisao_sonda} decisao_produto={decisao_produto}");
    println!("artefato: {OUT}");
}
