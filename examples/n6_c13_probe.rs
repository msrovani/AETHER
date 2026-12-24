//! C-13 — seleção gulosa de conjunto vs 1-a-1 (ablación).
//!
//! Critério: `docs/W31c13_PREREG_SET_SELECT_2026-12-24.md`
//! (`md/L3/mcp/1798120161879081`). Smoke: `AETHER_N6_C13_SMOKE=1`.

use aether_engine::quasi_qi::arena::Transform;
use aether_engine::quasi_qi::n6_ood::{
    classify_e1_seed_fail, e1_curriculum_c12_select, e1_product_verdict, e1_sonda_verdict,
    e1_verdict_seed, E1FitSpaceReport, E1SeedFailClass, E1Verdict, Macro, MacroSelectKind,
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
const B_MAX: usize = 4;
const EPS: f64 = 0.02;
const SEEDS: [u64; 5] = [
    0x4E36_0081,
    0x4E36_0082,
    0x4E36_0083,
    0x4E36_0084,
    0x4E36_0085,
];
const OUT: &str = "data/n6_c13_set_select_2026-12-24.json";

fn run(
    seed: u64,
    extract: bool,
    fixed: Option<&[Macro]>,
    select: MacroSelectKind,
) -> E1FitSpaceReport {
    e1_curriculum_c12_select(
        TASKS, seed, &LIB, extract, fixed, PERIOD, DEPTH, MOTIFS, TRAIN, VAL, BLOCK_K, select,
    )
}

fn main() {
    let smoke = std::env::var("AETHER_N6_C13_SMOKE").ok().as_deref() == Some("1");
    let seeds: &[u64] = if smoke { &SEEDS[..2] } else { &SEEDS };
    let n = seeds.len();
    let one = MacroSelectKind::OneByOne;
    let set = MacroSelectKind::SetGreedy {
        b_max: B_MAX,
        eps: EPS,
    };

    let mut a0s = Vec::with_capacity(n);
    let mut a1_set = Vec::with_capacity(n);
    let mut a1_one = Vec::with_capacity(n);
    for &seed in seeds {
        a0s.push(run(seed, false, None, one));
        a1_set.push(run(seed, true, None, set));
        a1_one.push(run(seed, true, None, one));
    }
    let mut a2s = Vec::with_capacity(n);
    for i in 0..n {
        let donor = &a1_set[(i + 1) % n].macros_final;
        a2s.push(run(seeds[i], false, Some(donor.as_slice()), one));
    }

    let mut rows = Vec::new();
    let mut seed_go = vec![false; n];
    let mut fail_class = vec![E1SeedFailClass::None; n];
    let mut comps_set = Vec::with_capacity(n);
    let mut comps_one = Vec::with_capacity(n);
    let mut false_act_total = 0usize;

    for i in 0..n {
        let (a0, aset, aone, a2) = (&a0s[i], &a1_set[i], &a1_one[i], &a2s[i]);
        let seed = seeds[i];
        let fa = a0.false_act + aset.false_act + a2.false_act;
        false_act_total += fa;
        comps_set.push(aset.compression);
        comps_one.push(aone.compression);
        let v = e1_verdict_seed(a0.compression, aset.compression, a2.compression, fa);
        let cls = classify_e1_seed_fail(
            a0.compression,
            aset.compression,
            a2.compression,
            fa,
            aset.macros_final.len(),
        );
        seed_go[i] = v == E1Verdict::Go;
        fail_class[i] = cls;
        rows.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"a0\":{:.6},\"a1_set\":{:.6},\"a1_1a1\":{:.6},\"a2\":{:.6},\"macros_set\":{},\"macros_1a1\":{},\"seed_go\":{},\"fail_class\":\"{cls:?}\"}}",
            a0.compression,
            aset.compression,
            aone.compression,
            a2.compression,
            aset.macros_final.len(),
            aone.macros_final.len(),
            seed_go[i]
        ));
        println!(
            "seed 0x{seed:X}: set={:.4} one={:.4} a2={:.4} go={} macros_set={}",
            aset.compression,
            aone.compression,
            a2.compression,
            seed_go[i],
            aset.macros_final.len()
        );
    }

    if smoke {
        println!(
            "C-13 SMOKE go={}/{} (sem artefato)",
            seed_go.iter().filter(|g| **g).count(),
            n
        );
        return;
    }

    let mut cs = comps_set.clone();
    let mut co = comps_one.clone();
    cs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    co.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let med_set = cs[cs.len() / 2];
    let med_one = co[co.len() / 2];
    let ablate_ok = med_set > med_one;

    let sonda = e1_sonda_verdict(&seed_go, &fail_class);
    let produto = e1_product_verdict(&seed_go);
    let go_n = seed_go.iter().filter(|g| **g).count();
    let c13_go = sonda == E1Verdict::Go && ablate_ok && false_act_total == 0;
    let decisao = if n < 5 {
        "UNKNOWN"
    } else if c13_go {
        "GO"
    } else {
        "NOGO"
    };
    let justificativa = format!(
        "go_seeds={go_n}/{n} sonda={sonda:?} produto={produto:?} med_set={med_set:.4} med_1a1={med_one:.4} ablate_ok={ablate_ok} fa={false_act_total}"
    );

    let json = format!(
        "{{\n  \"schema\":\"aether.n6_curriculum/1\",\n  \"probe\":\"n6_c13_set_select\",\n  \"pergunta\":\"Selecao gulosa de conjunto (B_max=4, eps=0.02) supera 1-a-1 e fecha GO_sonda?\",\n  \"hipotese\":\"C-13 pre-registrado md/L3/mcp/1798120161879081\",\n  \"medida\":\"e1_verdict_seed + e1_sonda_verdict + mediana(comp_set)>mediana(comp_1a1)\",\n  \"artefato\":\"{OUT}\",\n  \"host\":\"msrov Windows UTC-3\",\n  \"seed\":\"0x4E360081..0x4E360085\",\n  \"versao\":\"0.9.x\",\n  \"decisao\":\"{decisao}\",\n  \"justificativa\":\"{justificativa}\",\n  \"autoridade\":120,\n  \"config\":{{\"b_max\":{B_MAX},\"eps\":{EPS},\"block_k\":{BLOCK_K},\"go_seeds\":{go_n},\"med_set\":{med_set:.6},\"med_1a1\":{med_one:.6},\"ablate_ok\":{ablate_ok},\"false_act_total\":{false_act_total}}},\n  \"seeds\":[\n    {}\n  ]\n}}\n",
        rows.join(",\n    ")
    );
    std::fs::create_dir_all("data").expect("data");
    std::fs::write(OUT, json).expect("artefato");
    println!("decisao={decisao} ({justificativa})");
    println!("artefato: {OUT}");
}
