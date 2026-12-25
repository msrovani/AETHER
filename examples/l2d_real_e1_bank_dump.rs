//! Dump E1/PLH `encode_sentence` → fasores reais [re|im] ∈ R^{320}.
//!
//! Pré-reg: docs/W_LAB_DENSE_AM_L2D_REAL_PREREG_2026-12-24.md
//! Saídas:
//!   data/l2d_real_e1_bank_2026-12-24.bin   (f32 LE, row-major N×320)
//!   data/l2d_real_e1_bank_meta_2026-12-24.json
//!
//! Realificação: `concat(re, im)` de Bundle (C^160 → R^320). Não usa θ cru
//! nem só Re. T0/CapGate intocados.

#![deny(unsafe_code)]

use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::Path;

use aether_engine::core::phase_language::{
    encode_sentence, Anchors, Bundle, Codebooks, D, N_ENT, N_MOD, N_VERB,
};

const D_C: usize = D;
const D_EFF: usize = D_C * 2;
const N_FIT: usize = 512;
const N_EVAL_ID: usize = 256;
const N_NOVEL_RECOMBO: usize = 128;
const N_NOVEL_ATOMS: usize = 128;
const N_ISO_FIT: usize = 512;
const N_ISO_EVAL: usize = 256;

fn bundle_to_row(b: &Bundle) -> [f32; D_EFF] {
    let mut ss = 0.0f64;
    for j in 0..D_C {
        ss += (b.re[j] as f64) * (b.re[j] as f64) + (b.im[j] as f64) * (b.im[j] as f64);
    }
    let nrm = (ss.sqrt().max(1e-12)) as f32;
    let mut row = [0.0f32; D_EFF];
    for j in 0..D_C {
        row[j] = b.re[j] / nrm;
        row[D_C + j] = b.im[j] / nrm;
    }
    row
}

fn ids_key(ids: [usize; 4]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for x in ids {
        h ^= x as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

fn fmt_usize_list(xs: &[usize]) -> String {
    let mut s = String::from("[");
    for (i, x) in xs.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&x.to_string());
    }
    s.push(']');
    s
}

fn main() {
    let seed: u64 = 0x12D0_EA11;
    let cb = Codebooks::build(seed);
    let anchors = Anchors::build(seed);

    let ent_fit = 200usize;
    let ent_novel = 200usize;
    assert!(ent_fit + ent_novel <= N_ENT);
    let base = ent_fit;

    let mut rows: Vec<[f32; D_EFF]> = Vec::new();
    let mut id_rows: Vec<[usize; 4]> = Vec::new();
    let mut split_tags: Vec<&'static str> = Vec::new();
    let mut seen: HashSet<u64> = HashSet::new();

    let mut push = |ids: [usize; 4], tag: &'static str| -> bool {
        let k = ids_key(ids);
        if !seen.insert(k) {
            return false;
        }
        let b = encode_sentence(&cb, &anchors, ids);
        rows.push(bundle_to_row(&b));
        id_rows.push(ids);
        split_tags.push(tag);
        true
    };

    let mut n_fit = 0usize;
    'fit: for s in 0..ent_fit {
        for v in 0..N_VERB {
            for o in 0..ent_fit {
                if o == s {
                    continue;
                }
                for m in 0..N_MOD {
                    if n_fit >= N_FIT {
                        break 'fit;
                    }
                    if push([s, v, o, m], "fit") {
                        n_fit += 1;
                    }
                }
            }
        }
    }

    let mut n_eval = 0usize;
    'eval: for s in 0..ent_fit {
        for v in 0..N_VERB {
            for o in (0..ent_fit).rev() {
                if o == s {
                    continue;
                }
                for m in (0..N_MOD).rev() {
                    if n_eval >= N_EVAL_ID {
                        break 'eval;
                    }
                    if push([s, v, o, m], "eval_id") {
                        n_eval += 1;
                    }
                }
            }
        }
    }

    let mut n_rec = 0usize;
    'rec: for s in (0..ent_fit).rev() {
        for v in (0..N_VERB).rev() {
            for o in 0..ent_fit {
                if o == s {
                    continue;
                }
                for m in 0..N_MOD {
                    if n_rec >= N_NOVEL_RECOMBO {
                        break 'rec;
                    }
                    if push([s, v, o, m], "eval_novel_recombo") {
                        n_rec += 1;
                    }
                }
            }
        }
    }

    let mut n_na = 0usize;
    'na: for s in base..(base + ent_novel) {
        for v in 0..N_VERB {
            for o in base..(base + ent_novel) {
                if o == s {
                    continue;
                }
                for m in 0..N_MOD {
                    if n_na >= N_NOVEL_ATOMS {
                        break 'na;
                    }
                    if push([s, v, o, m], "eval_novel_atoms") {
                        n_na += 1;
                    }
                }
            }
        }
    }

    let n_total = rows.len();
    let bin_path = Path::new("data/l2d_real_e1_bank_2026-12-24.bin");
    let meta_path = Path::new("data/l2d_real_e1_bank_meta_2026-12-24.json");
    if let Some(p) = bin_path.parent() {
        let _ = fs::create_dir_all(p);
    }
    let mut f = fs::File::create(bin_path).expect("bin");
    for row in &rows {
        for v in row {
            f.write_all(&v.to_le_bytes()).expect("write");
        }
    }

    let mut idx_fit = Vec::new();
    let mut idx_eval = Vec::new();
    let mut idx_recombo = Vec::new();
    let mut idx_atoms = Vec::new();
    for (i, t) in split_tags.iter().enumerate() {
        match *t {
            "fit" => idx_fit.push(i),
            "eval_id" => idx_eval.push(i),
            "eval_novel_recombo" => idx_recombo.push(i),
            "eval_novel_atoms" => idx_atoms.push(i),
            _ => {}
        }
    }

    let bytes_per_pat = D_EFF * 4;
    let eff_slots = 1024.0 / (bytes_per_pat as f64);

    // ids as compact nested arrays
    let mut ids_json = String::from("[");
    for (i, ids) in id_rows.iter().enumerate() {
        if i > 0 {
            ids_json.push(',');
        }
        ids_json.push_str(&format!("[{},{},{},{}]", ids[0], ids[1], ids[2], ids[3]));
    }
    ids_json.push(']');

    let mut tags_json = String::from("[");
    for (i, t) in split_tags.iter().enumerate() {
        if i > 0 {
            tags_json.push(',');
        }
        tags_json.push('"');
        tags_json.push_str(t);
        tags_json.push('"');
    }
    tags_json.push(']');

    let meta = format!(
        r#"{{
  "op": "l2d_real_e1_bank_dump",
  "seed": {seed},
  "source": "aether_engine::core::phase_language::encode_sentence",
  "codebooks_note": "Codebooks::build ChaCha8Rng — fases PRNG, sem geometria semantica entre simbolos",
  "complex_D": {D_C},
  "realification": {{
    "kind": "concat_re_im",
    "D_eff": {D_EFF},
    "note": "Bundle C^160 → R^320 = [re|im], L2-normalized; NOT theta, NOT re-only"
  }},
  "dtype": "f32",
  "bytes_per_pattern": {bytes_per_pat},
  "eff_slots_pat_per_KiB": {eff_slots},
  "N_total": {n_total},
  "N_fit": {nf},
  "N_eval_id": {ne},
  "N_eval_novel_recombo": {nr},
  "N_eval_novel_atoms": {na},
  "N_iso_fit": {N_ISO_FIT},
  "N_iso_eval": {N_ISO_EVAL},
  "ent_fit_range": [0, {ent_fit}],
  "ent_novel_range": [{base}, {end}],
  "N_ENT": {N_ENT},
  "N_VERB": {N_VERB},
  "N_MOD": {N_MOD},
  "bin": "{bin}",
  "layout": "row_major_N_x_Deff_f32_le",
  "idx_fit": {idx_fit},
  "idx_eval_id": {idx_eval},
  "idx_eval_novel_recombo": {idx_recombo},
  "idx_eval_novel_atoms": {idx_atoms},
  "ids": {ids_json},
  "split_tags": {tags_json},
  "promotes_gate": false,
  "authority_cap": 120
}}
"#,
        seed = seed,
        D_C = D_C,
        D_EFF = D_EFF,
        bytes_per_pat = bytes_per_pat,
        eff_slots = eff_slots,
        n_total = n_total,
        nf = idx_fit.len(),
        ne = idx_eval.len(),
        nr = idx_recombo.len(),
        na = idx_atoms.len(),
        N_ISO_FIT = N_ISO_FIT,
        N_ISO_EVAL = N_ISO_EVAL,
        ent_fit = ent_fit,
        base = base,
        end = base + ent_novel,
        N_ENT = N_ENT,
        N_VERB = N_VERB,
        N_MOD = N_MOD,
        bin = bin_path.display(),
        idx_fit = fmt_usize_list(&idx_fit),
        idx_eval = fmt_usize_list(&idx_eval),
        idx_recombo = fmt_usize_list(&idx_recombo),
        idx_atoms = fmt_usize_list(&idx_atoms),
        ids_json = ids_json,
        tags_json = tags_json,
    );
    fs::write(meta_path, meta).expect("meta");

    println!(
        "{{\"ok\":true,\"N_total\":{},\"N_fit\":{},\"N_eval_id\":{},\"N_recombo\":{},\"N_novel_atoms\":{},\"D_eff\":{},\"bytes_per_pat\":{},\"eff_slots\":{:.4}}}",
        n_total,
        idx_fit.len(),
        idx_eval.len(),
        idx_recombo.len(),
        idx_atoms.len(),
        D_EFF,
        bytes_per_pat,
        eff_slots
    );
}
