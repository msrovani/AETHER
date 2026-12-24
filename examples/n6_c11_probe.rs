//! C-11 — E1 com `first_fit` + seleção de macro por custo de busca.
//!
//! Critério em `docs/W31c11_PREREG_E1_FIRST_FIT_2026-12-24.md`
//! (`md/L3/mcp/1798118268626072`). Smoke: `AETHER_N6_C11_SMOKE=1`.

use aether_engine::quasi_qi::arena::Transform;
use aether_engine::quasi_qi::n6_ood::{e1_curriculum_first_fit_motifs, e1_verdict, E1Verdict};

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
const SEEDS: [u64; 5] = [
    0x4E36_0061,
    0x4E36_0062,
    0x4E36_0063,
    0x4E36_0064,
    0x4E36_0065,
];
const OUT: &str = "data/n6_c11_e1_first_fit_2026-12-24.json";

fn main() {
    let smoke = std::env::var("AETHER_N6_C11_SMOKE").ok().as_deref() == Some("1");
    let seeds: &[u64] = if smoke { &SEEDS[..2] } else { &SEEDS };

    let mut rows = Vec::new();
    let mut go_seeds = 0usize;
    let mut false_act_total = 0usize;

    for &seed in seeds {
        let a0 = e1_curriculum_first_fit_motifs(
            TASKS, seed, &LIB, false, false, PERIOD, DEPTH, MOTIFS, TRAIN, VAL,
        );
        let a1 = e1_curriculum_first_fit_motifs(
            TASKS, seed, &LIB, true, false, PERIOD, DEPTH, MOTIFS, TRAIN, VAL,
        );
        let a2 = e1_curriculum_first_fit_motifs(
            TASKS, seed, &LIB, true, true, PERIOD, DEPTH, MOTIFS, TRAIN, VAL,
        );
        let verdict = e1_verdict(&a1, &a2);
        let fa = a1.false_act + a2.false_act;
        false_act_total += fa;
        let seed_go = verdict == E1Verdict::Go && fa == 0;
        if seed_go {
            go_seeds += 1;
        }
        let curve = a1
            .search_curve
            .iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join(",");
        rows.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"a0_compression\":{:.6},\"a1_compression\":{:.6},\"a2_yoked_compression\":{:.6},\"a0_solved\":{},\"a1_solved\":{},\"a2_solved\":{},\"a1_macros\":{},\"a1_false_act\":{},\"a2_false_act\":{},\"busca_1\":{},\"busca_50\":{},\"e1_verdict\":\"{:?}\",\"seed_go\":{},\"a1_curve\":[{curve}]}}",
            a0.compression,
            a1.compression,
            a2.compression,
            a0.solved,
            a1.solved,
            a2.solved,
            a1.macros,
            a1.false_act,
            a2.false_act,
            a1.search_curve.first().copied().unwrap_or(0),
            a1.search_curve.last().copied().unwrap_or(0),
            verdict,
            seed_go
        ));
        println!(
            "seed 0x{seed:X}: a1_comp={:.4} a2_comp={:.4} macros={} solved={} verdict={:?} go={}",
            a1.compression, a2.compression, a1.macros, a1.solved, verdict, seed_go
        );
    }

    if smoke {
        println!(
            "C-11 SMOKE: go_seeds={go_seeds}/{} false_act={false_act_total} (sem artefato)",
            seeds.len()
        );
        return;
    }

    let decisao = if go_seeds == 5 && false_act_total == 0 {
        "GO"
    } else if seeds.len() < 5 {
        "UNKNOWN"
    } else {
        "NOGO"
    };
    let justificativa = match decisao {
        "GO" => format!(
            "GO_C11: {go_seeds}/5 seeds com e1_verdict=Go e false_act=0; nao promove gate E1/N6"
        ),
        "UNKNOWN" => "menos de 5 seeds validas".to_string(),
        _ => format!("GO_C11 falhou: go_seeds={go_seeds}/5 false_act_total={false_act_total}"),
    };

    let json = format!(
        "{{\n  \"schema\":\"aether.n6_curriculum/1\",\n  \"probe\":\"n6_c11_e1_first_fit\",\n  \"pergunta\":\"first_fit test-free + selecao de macro por custo de busca fecha GO_E1 forma >=0.50 yoked em 5/5?\",\n  \"hipotese\":\"C-11 pre-registrado md/L3/mcp/1798118268626072: unidade busca:=first_fit; macros MDL filtradas por mediana first_fit no holdout; curriculo 50 tarefas 4 motivos; seeds 0x4E360061..65\",\n  \"medida\":\"compressao=1-busca_50/busca_1 com busca=first_fit; e1_verdict(A1,A2); false_act\",\n  \"artefato\":\"{OUT}\",\n  \"host\":\"msrov Windows UTC-3\",\n  \"seed\":\"0x4E360061..0x4E360065\",\n  \"versao\":\"0.9.x\",\n  \"decisao\":\"{decisao}\",\n  \"justificativa\":\"{justificativa}\",\n  \"autoridade\":120,\n  \"config\":{{\"tasks\":{TASKS},\"period\":{PERIOD},\"depth\":{DEPTH},\"motifs\":{MOTIFS},\"train_pairs\":{TRAIN},\"val_pairs\":{VAL},\"go_seeds\":{go_seeds},\"false_act_total\":{false_act_total}}},\n  \"seeds\":[\n    {}\n  ]\n}}\n",
        rows.join(",\n    ")
    );
    std::fs::create_dir_all("data").expect("data");
    std::fs::write(OUT, json).expect("artefato");
    println!("decisao: {decisao} ({justificativa})");
    println!("artefato: {OUT}");
}
