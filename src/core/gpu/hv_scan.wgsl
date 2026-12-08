// Varredura Hamming exata de hipervetores binarios.
//
// Layout do banco: word-major (k * n_atoms + atom) para leitura coalescida.
// Consultas: q-major (qi * words2 + k). Saida: dists[qi * n_atoms + atom].
// Cada thread trata um atomo e acumula Q consultas em registradores: a palavra
// do banco e lida UMA vez por passe.

struct Params {
    n_atoms: u32,
    words: u32,   // palavras de 64 bits por atomo
    q_batch: u32,
    _pad: u32,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> bank: array<u32>;
@group(0) @binding(2) var<storage, read> queries: array<u32>;
@group(0) @binding(3) var<storage, read_write> dists: array<u32>;

const Q_MAX: u32 = 16u;

@compute @workgroup_size(256)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let atom = gid.x;
    if (atom >= params.n_atoms) {
        return;
    }
    let w2 = params.words * 2u;
    var acc: array<u32, 16>;
    for (var i: u32 = 0u; i < Q_MAX; i = i + 1u) {
        acc[i] = 0u;
    }
    for (var k: u32 = 0u; k < w2; k = k + 1u) {
        let b = bank[k * params.n_atoms + atom];
        // Limite CONSTANTE (Q_MAX) com guarda: o compilador desenrola e mantém
        // `acc` em registradores. Com limite dinâmico (`q_batch`) o array ia
        // para memória local e o kernel ficava ~12x acima do piso de banda.
        for (var qi: u32 = 0u; qi < Q_MAX; qi = qi + 1u) {
            if (qi < params.q_batch) {
                acc[qi] = acc[qi] + countOneBits(b ^ queries[qi * w2 + k]);
            }
        }
    }
    for (var qi: u32 = 0u; qi < Q_MAX; qi = qi + 1u) {
        if (qi < params.q_batch) {
            dists[qi * params.n_atoms + atom] = acc[qi];
        }
    }
}
