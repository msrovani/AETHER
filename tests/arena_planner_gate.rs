//! Gate do planner de arena (Task 7): property com PRNG próprio, sem crate `rand`.

use aether_engine::core::arena::{plan_arena, BufferDecl, DType};

/// xorshift64* com semente fixa — determinístico entre execuções/plataformas.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next_u64() % n
    }
}

fn tamanho(dtype: DType) -> usize {
    match dtype {
        DType::F32 => 4,
        DType::F64 => 8,
    }
}

#[test]
fn planner_property_200_decls() {
    let mut rng = Rng(0x853c_49e6_748f_ea9b);
    let mut decls: Vec<BufferDecl> = Vec::with_capacity(200);
    for i in 0..200 {
        // ids 'static via leak — aceitável em teste (processo curto).
        let id: &'static str = Box::leak(format!("buf{i}").into_boxed_str());
        let elems = 1 + rng.below(64) as usize;
        let birth = rng.below(50) as usize;
        let death = birth + rng.below(11) as usize;
        let dtype = if rng.next_u64() & 1 == 0 {
            DType::F32
        } else {
            DType::F64
        };
        decls.push(BufferDecl {
            id,
            elems,
            dtype,
            birth,
            death,
        });
    }

    let plan = plan_arena(&decls).unwrap();
    let plan2 = plan_arena(&decls).unwrap();

    // (a) mesmo dtype + vidas sobrepostas (inclusivas) => intervalos de bytes disjuntos.
    for (i, a) in decls.iter().enumerate() {
        let (_, off_a, len_a) = plan.slot(a.id).unwrap();
        assert_eq!(len_a, a.elems);
        for b in &decls[i + 1..] {
            if a.dtype != b.dtype {
                continue;
            }
            if !(a.birth <= b.death && b.birth <= a.death) {
                continue;
            }
            let (_, off_b, len_b) = plan.slot(b.id).unwrap();
            let ini_a = off_a * tamanho(a.dtype);
            let fim_a = (off_a + len_a) * tamanho(a.dtype);
            let ini_b = off_b * tamanho(b.dtype);
            let fim_b = (off_b + len_b) * tamanho(b.dtype);
            assert!(
                fim_a <= ini_b || fim_b <= ini_a,
                "sobreposição {} x {}: [{ini_a},{fim_a}) x [{ini_b},{fim_b})",
                a.id,
                b.id
            );
        }
    }

    // (b) len_* == fim máximo dos slots do dtype.
    let fim_max = |dtype: DType| {
        decls
            .iter()
            .filter(|d| d.dtype == dtype)
            .map(|d| {
                let (_, off, len) = plan.slot(d.id).unwrap();
                off + len
            })
            .max()
            .unwrap_or(0)
    };
    assert_eq!(plan.len_f32(), fim_max(DType::F32));
    assert_eq!(plan.len_f64(), fim_max(DType::F64));

    // (c) total <= soma ingênua.
    let ingenuo: usize = decls.iter().map(|d| d.elems * tamanho(d.dtype)).sum();
    assert!(plan.total_bytes() <= ingenuo);

    // (d) determinismo: segunda execução idêntica.
    for d in &decls {
        assert_eq!(
            plan.slot(d.id),
            plan2.slot(d.id),
            "slot divergente: {}",
            d.id
        );
    }
    assert_eq!(plan.len_f32(), plan2.len_f32());
    assert_eq!(plan.len_f64(), plan2.len_f64());
    assert_eq!(plan.total_bytes(), plan2.total_bytes());
}
