// Langevin paralelo: um workgroup por partícula, uma thread por spin.
//
// A referência CPU (mesmo RNG contra-campos, mesmas equações) vive em
// `langevin.rs::cpu_reference`; o kernel tem de bater com ela dentro da
// tolerância declarada.

struct Params {
    n: u32,
    steps: u32,
    seed: u32,
    particles: u32,
    dt: f32,
    temp: f32,
    a0: f32,
    gamma: f32,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> jmat: array<f32>;
@group(0) @binding(2) var<storage, read> hvec: array<f32>;
@group(0) @binding(3) var<storage, read_write> out_x: array<f32>;

const MAX_N: u32 = 64u;
var<workgroup> sx: array<f32, 64>;
var<workgroup> sy: array<f32, 64>;

fn hash32(x0: u32) -> u32 {
    var x = x0;
    x = (x ^ 61u) ^ (x >> 16u);
    x = x * 9u;
    x = x ^ (x >> 4u);
    x = x * 0x27d4eb2du;
    x = x ^ (x >> 15u);
    return x;
}

fn uniform(seed: u32, p: u32, step: u32, i: u32) -> f32 {
    let k = seed ^ (p * 0x9E3779B9u) ^ (step * 0x85EBCA6Bu) ^ (i * 0xC2B2AE35u);
    return f32(hash32(k)) / 4294967296.0;
}

@compute @workgroup_size(64)
fn main(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
    let p = wid.x;
    if (p >= params.particles) {
        return;
    }
    let i = lid.x;
    let n = params.n;
    if (i < n) {
        sx[i] = (uniform(params.seed, p, 0u, i) - 0.5) * 0.2;
        sy[i] = (uniform(params.seed, p, 1u, i) - 0.5) * 0.2;
    }
    workgroupBarrier();
    let c0 = 0.5 / sqrt(f32(max(n, 1u)));
    for (var step: u32 = 0u; step < params.steps; step = step + 1u) {
        var grad: f32 = 0.0;
        if (i < n) {
            grad = hvec[i];
            for (var k: u32 = 0u; k < n; k = k + 1u) {
                grad = grad + jmat[i * n + k] * sx[k];
            }
        }
        workgroupBarrier();
        if (i < n) {
            let a = params.a0 * f32(step) / f32(max(params.steps, 1u));
            let u1 = max(uniform(params.seed, p, step * 2u + 2u, i), 1e-7);
            let u2 = uniform(params.seed, p, step * 2u + 3u, i);
            let z = sqrt(-2.0 * log(u1))
                * cos(6.283185307179586 * u2)
                * sqrt(max(2.0 * params.temp * params.dt, 0.0));
            sy[i] = sy[i]
                + (-(params.a0 - a) * sx[i] + c0 * grad - params.gamma * sy[i]) * params.dt
                + z;
            sx[i] = sx[i] + params.a0 * sy[i] * params.dt;
            if (abs(sx[i]) > 1.0) {
                sx[i] = sign(sx[i]);
                sy[i] = 0.0;
            }
        }
        workgroupBarrier();
    }
    if (i < n) {
        out_x[p * n + i] = sx[i];
    }
}
