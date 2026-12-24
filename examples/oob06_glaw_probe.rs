//! OOB-06 — G-LAW causal held-out (SINDy), lab T2.
//! Artefato: `data/oob06_glaw_2026-12-24.json`
//!
//! Requer features `agent`.

use aether_engine::agent::law_distill::fit_law;

fn series(seed: u64, n: usize, a: f32, b: f32, dt: f32) -> Vec<[f32; 2]> {
    let mut x = [0.1f32, -0.2f32];
    let mut out = Vec::with_capacity(n);
    let mut st = seed;
    for _ in 0..n {
        out.push(x);
        let noise = ((st % 100) as f32) * 1e-5;
        st = st.wrapping_mul(6364136223846793005).wrapping_add(1);
        let nx0 = x[0] + dt * (a * x[0] + noise);
        let nx1 = x[1] + dt * (b * x[1] - noise);
        x = [nx0, nx1];
    }
    out
}

fn main() {
    let seeds = [
        0x4E36_0601u64,
        0x4E36_0602,
        0x4E36_0603,
        0x4E36_0604,
        0x4E36_0605,
    ];
    let dt = 0.05f32;
    let mut ok = 0usize;
    let mut rows = Vec::new();
    for &seed in &seeds {
        let a = -0.3f32;
        let b = -0.5f32;
        let full = series(seed, 80, a, b, dt);
        let (train, held) = full.split_at(50);
        let law = fit_law(train, held, dt);
        let (err, form_ok) = match &law {
            Some(l) => {
                let err = l.candidate.held_out_err;
                (err, !l.terms.is_empty() && err < 0.04)
            }
            None => (1.0, false),
        };
        if form_ok {
            ok += 1;
        }
        rows.push(format!(
            "{{\"seed\":\"0x{seed:X}\",\"held_out_err\":{err:.6},\"form_ok\":{form_ok}}}"
        ));
    }
    let verdict = if ok >= 3 {
        "SONDA_GO"
    } else {
        "SONDA_NOGO"
    };
    let body = format!(
        "{{\n  \"schema\":\"aether.oob06_glaw/1\",\n  \"promotes_gate\":false,\n  \"decisao\":\"{verdict}\",\n  \"seeds_ok\":{ok}/5,\n  \"piso_held_out\":0.04,\n  \"rows\":[{}],\n  \"autoridade\":120\n}}\n",
        rows.join(",")
    );
    std::fs::write("data/oob06_glaw_2026-12-24.json", body).unwrap();
    println!("oob06 {verdict} ok={ok}/5");
}
