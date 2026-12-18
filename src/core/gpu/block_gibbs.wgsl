// Block-Gibbs de grafo de fatores: uma thread por partícula.
//
// Espelho do oráculo CPU (`quasi_qi::gibbs`), com RNG contra-campos
// (`hash32`) no lugar do ChaCha8 para ser reproduzível na GPU. A referência
// Rust (`block_gibbs::cpu_reference`) implementa exatamente este algoritmo.

const MAX_SCOPE: u32 = 6u;

@group(0) @binding(0) var<uniform> params: array<vec4<u32>, 3>;
@group(0) @binding(1) var<storage, read_write> out_state: array<i32>;
@group(0) @binding(2) var<storage, read> block_vars: array<u32>;
@group(0) @binding(3) var<storage, read> factor_vars: array<u32>;
@group(0) @binding(4) var<storage, read> factor_meta: array<vec2<u32>>;
@group(0) @binding(5) var<storage, read> tables: array<f32>;

var<private> state: array<i32, 64>;
var<private> blockv: array<u32, 6>;
var<private> bk: u32;

fn hash32(x0: u32) -> u32 {
    var x = x0;
    x = (x ^ 61u) ^ (x >> 16u);
    x = x * 9u;
    x = x ^ (x >> 4u);
    x = x * 0x27d4eb2du;
    x = x ^ (x >> 15u);
    return x;
}

fn unif(seed: u32, p: u32, step: u32, i: u32) -> f32 {
    let key = seed ^ (p * 0x9E3779B9u) ^ (step * 0x85EBCA6Bu) ^ (i * 0xC2B2AE35u);
    return f32(hash32(key)) / 4294967296.0;
}

fn fenergy(f: u32, mask: u32) -> f32 {
    let fm = factor_meta[f];
    let vc = fm.y;
    var idx: u32 = 0u;
    for (var pos: u32 = 0u; pos < vc; pos = pos + 1u) {
        let v = factor_vars[f * MAX_SCOPE + pos];
        var val: i32 = state[v];
        for (var bp: u32 = 0u; bp < bk; bp = bp + 1u) {
            if (blockv[bp] == v) {
                val = select(-1, 1, ((mask >> bp) & 1u) == 1u);
            }
        }
        if (val > 0) {
            idx = idx | (1u << pos);
        }
    }
    return tables[fm.x + idx];
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let p = gid.x;
    let n = params[0].x;
    let nf = params[0].y;
    let nb = params[0].z;
    let sweeps = params[0].w;
    let k = params[1].x;
    let seed = params[1].y;
    let particles = params[1].z;
    let temp = bitcast<f32>(params[2].x);
    if (p >= particles || k > 6u || k == 0u) {
        return;
    }
    for (var i: u32 = 0u; i < n; i = i + 1u) {
        state[i] = select(-1, 1, (hash32(seed ^ (p * 0x9E3779B9u) ^ (i * 0x85EBCA6Bu)) & 1u) == 1u);
    }
    let t = max(temp, 1e-6);
    for (var sw: u32 = 0u; sw < sweeps; sw = sw + 1u) {
        for (var b: u32 = 0u; b < nb; b = b + 1u) {
            bk = k;
            for (var j: u32 = 0u; j < k; j = j + 1u) {
                blockv[j] = block_vars[b * k + j];
            }
            let nm = 1u << k;
            var emin: f32 = 1e30;
            for (var m: u32 = 0u; m < nm; m = m + 1u) {
                var e: f32 = 0.0;
                for (var f: u32 = 0u; f < nf; f = f + 1u) {
                    e = e + fenergy(f, m);
                }
                emin = min(emin, e);
            }
            var total: f32 = 0.0;
            for (var m: u32 = 0u; m < nm; m = m + 1u) {
                var e: f32 = 0.0;
                for (var f: u32 = 0u; f < nf; f = f + 1u) {
                    e = e + fenergy(f, m);
                }
                total = total + exp(-(e - emin) / t);
            }
            var draw = unif(seed, p, sw * nb + b, 0u) * total;
            var chosen = nm - 1u;
            for (var m: u32 = 0u; m < nm; m = m + 1u) {
                var e: f32 = 0.0;
                for (var f: u32 = 0u; f < nf; f = f + 1u) {
                    e = e + fenergy(f, m);
                }
                let w = exp(-(e - emin) / t);
                if (draw < w) {
                    chosen = m;
                    break;
                }
                draw = draw - w;
            }
            for (var bp: u32 = 0u; bp < k; bp = bp + 1u) {
                state[blockv[bp]] = select(-1, 1, ((chosen >> bp) & 1u) == 1u);
            }
        }
    }
    for (var i: u32 = 0u; i < n; i = i + 1u) {
        out_state[p * n + i] = state[i];
    }
}
