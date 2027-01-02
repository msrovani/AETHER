//! Planner de arena por liveness: interval coloring greedy determinístico
//! sobre slabs tipados `f32`/`f64` (sem `unsafe`, sem crate nova).
//!
//! Contrato: buffers com vidas `[birth, death]` inclusivas disjuntas podem
//! compartilhar offset (aliasing); vidas que se tocam (`death == birth`)
//! ainda se sobrepõem. Views de slab zeram a região antes de entregar
//! ("scratch por quadro").

use std::collections::BTreeSet;

/// Tipo de elemento da slab associada a um buffer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DType {
    F32,
    F64,
}

impl DType {
    fn size_bytes(self) -> usize {
        match self {
            DType::F32 => 4,
            DType::F64 => 8,
        }
    }
}

/// Declaração de um buffer: vida inclusiva `[birth, death]` em estágios.
#[derive(Clone, Copy, Debug)]
pub struct BufferDecl {
    pub id: &'static str,
    pub elems: usize,
    pub dtype: DType,
    pub birth: usize,
    pub death: usize,
}

/// Erros do planner.
#[derive(Debug)]
pub enum ArenaError {
    UnknownBuffer(&'static str),
    EmptyInput,
    Duplicate(&'static str),
}

/// Bloco já colocado, usado internamente durante o planejamento.
#[derive(Clone, Copy)]
struct Bloco {
    offset: usize,
    len: usize,
    dtype: DType,
    death: usize,
}

/// Plano imutável: slots por id `(dtype, offset_elems, len_elems)`.
#[derive(Debug)]
pub struct ArenaPlan {
    slots: Vec<(&'static str, DType, usize, usize)>,
    len_f32: usize,
    len_f64: usize,
}

impl ArenaPlan {
    /// Elementos totais da slab `f32`.
    pub fn len_f32(&self) -> usize {
        self.len_f32
    }

    /// Elementos totais da slab `f64`.
    pub fn len_f64(&self) -> usize {
        self.len_f64
    }

    /// Slot de `id`, ou `None` se desconhecido.
    pub fn slot(&self, id: &str) -> Option<(DType, usize, usize)> {
        self.slots
            .iter()
            .find(|(s, _, _, _)| *s == id)
            .map(|(_, dtype, offset, len)| (*dtype, *offset, *len))
    }

    /// Bytes totais das duas slabs.
    pub fn total_bytes(&self) -> usize {
        self.len_f32 * DType::F32.size_bytes() + self.len_f64 * DType::F64.size_bytes()
    }
}

/// Monta o plano por first-fit determinístico (ver doc do módulo).
pub fn plan_arena(decls: &[BufferDecl]) -> Result<ArenaPlan, ArenaError> {
    if decls.is_empty() {
        return Err(ArenaError::EmptyInput);
    }
    for (i, d) in decls.iter().enumerate() {
        if decls[..i].iter().any(|outro| outro.id == d.id) {
            return Err(ArenaError::Duplicate(d.id));
        }
    }

    let mut ordem: Vec<&BufferDecl> = decls.iter().collect();
    ordem.sort_by(|a, b| (a.birth, a.death, a.id).cmp(&(b.birth, b.death, b.id)));

    let mut active: Vec<Bloco> = Vec::new();
    let mut ever: Vec<Bloco> = Vec::new();
    let mut slots: Vec<(&'static str, DType, usize, usize)> = Vec::with_capacity(decls.len());
    let mut len_f32 = 0usize;
    let mut len_f64 = 0usize;

    for decl in ordem {
        // Vidas inclusivas: só expira quem morreu estritamente antes do nascimento.
        active.retain(|b| !(b.dtype == decl.dtype && b.death < decl.birth));

        let mut candidatas: BTreeSet<usize> = BTreeSet::from([0]);
        for b in &ever {
            if b.dtype == decl.dtype {
                candidatas.insert(b.offset + b.len);
            }
        }

        let offset = candidatas.iter().copied().find(|&cand| {
            let fim = cand + decl.elems;
            !active
                .iter()
                .filter(|b| b.dtype == decl.dtype)
                .any(|b| cand < b.offset + b.len && b.offset < fim)
        });

        let offset = match offset {
            Some(off) => off,
            None => match decl.dtype {
                DType::F32 => len_f32,
                DType::F64 => len_f64,
            },
        };

        let bloco = Bloco {
            offset,
            len: decl.elems,
            dtype: decl.dtype,
            death: decl.death,
        };
        active.push(bloco);
        ever.push(bloco);
        slots.push((decl.id, decl.dtype, offset, decl.elems));
        match decl.dtype {
            DType::F32 => len_f32 = len_f32.max(offset + decl.elems),
            DType::F64 => len_f64 = len_f64.max(offset + decl.elems),
        }
    }

    Ok(ArenaPlan {
        slots,
        len_f32,
        len_f64,
    })
}

/// Slabs tipadas dimensionadas por um [`ArenaPlan`].
#[derive(Debug)]
pub struct ArenaSlab {
    data_f32: Vec<f32>,
    data_f64: Vec<f64>,
}

impl ArenaSlab {
    pub fn new(plan: &ArenaPlan) -> Self {
        Self {
            data_f32: vec![0.0; plan.len_f32()],
            data_f64: vec![0.0; plan.len_f64()],
        }
    }

    /// View `f32` exclusiva de `id`, zerada na entrega.
    ///
    /// # Panics
    /// `UnknownBuffer` se `id` não existe no plano (ou o dtype diverge).
    pub fn view_f32_mut(&mut self, plan: &ArenaPlan, id: &str) -> &mut [f32] {
        let (_, offset, len) = plan
            .slot(id)
            .filter(|(dtype, _, _)| *dtype == DType::F32)
            .unwrap_or_else(|| {
                panic!("UnknownBuffer: buffer '{id}' desconhecido ou dtype divergente")
            });
        let vista = &mut self.data_f32[offset..offset + len];
        vista.fill(0.0);
        vista
    }

    /// View `f64` exclusiva de `id`, zerada na entrega.
    ///
    /// # Panics
    /// `UnknownBuffer` se `id` não existe no plano (ou o dtype diverge).
    pub fn view_f64_mut(&mut self, plan: &ArenaPlan, id: &str) -> &mut [f64] {
        let (_, offset, len) = plan
            .slot(id)
            .filter(|(dtype, _, _)| *dtype == DType::F64)
            .unwrap_or_else(|| {
                panic!("UnknownBuffer: buffer '{id}' desconhecido ou dtype divergente")
            });
        let vista = &mut self.data_f64[offset..offset + len];
        vista.fill(0.0);
        vista
    }

    /// Par de views `f64` simultâneas e disjuntas (ex.: `raw`/`h` vivos ao
    /// mesmo tempo), zeradas na entrega, via `split_at_mut`.
    ///
    /// # Panics
    /// `UnknownBuffer` se algum `id` não existe no plano (ou o dtype diverge);
    /// pânico se os ranges dos dois buffers se sobrepõem no plano.
    pub fn two_views_f64_mut(
        &mut self,
        plan: &ArenaPlan,
        a: &str,
        b: &str,
    ) -> (&mut [f64], &mut [f64]) {
        par_f64(&mut self.data_f64, plan, a, b)
    }

    /// Três views simultâneas: uma `f32` e um par `f64` disjunto, todas
    /// zeradas na entrega. Útil quando os três scratches vivem no mesmo
    /// quadro sem nunca se sobrepor no tempo (campos disjuntos da slab).
    ///
    /// # Panics
    /// Mesmas condições de [`Self::two_views_f64_mut`] e de
    /// [`Self::view_f32_mut`].
    pub fn views_f32_e_par_f64_mut(
        &mut self,
        plan: &ArenaPlan,
        id_f32: &str,
        id_a: &str,
        id_b: &str,
    ) -> (&mut [f32], &mut [f64], &mut [f64]) {
        let (_, off, len) = plan
            .slot(id_f32)
            .filter(|(dtype, _, _)| *dtype == DType::F32)
            .unwrap_or_else(|| {
                panic!("UnknownBuffer: buffer '{id_f32}' desconhecido ou dtype divergente")
            });
        self.data_f32[off..off + len].fill(0.0);
        let vista_f32 = &mut self.data_f32[off..off + len];
        let (a, b) = par_f64(&mut self.data_f64, plan, id_a, id_b);
        (vista_f32, a, b)
    }
}

/// Par `f64` disjunto sobre um slice cru, zerado na entrega, via
/// `split_at_mut`. Panica se os ranges se sobrepõem no plano.
fn par_f64<'a>(
    data: &'a mut [f64],
    plan: &ArenaPlan,
    a: &str,
    b: &str,
) -> (&'a mut [f64], &'a mut [f64]) {
    let slot = |id: &str| {
        plan.slot(id)
            .filter(|(dtype, _, _)| *dtype == DType::F64)
            .unwrap_or_else(|| {
                panic!("UnknownBuffer: buffer '{id}' desconhecido ou dtype divergente")
            })
    };
    let (_, off_a, len_a) = slot(a);
    let (_, off_b, len_b) = slot(b);
    if off_a + len_a > off_b && off_b + len_b > off_a {
        panic!(
            "ArenaPlan: par '{a}'/'{b}' se sobrepoem no plano \
             (offsets {off_a}+{len_a}, {off_b}+{len_b})"
        );
    }
    data[off_a..off_a + len_a].fill(0.0);
    data[off_b..off_b + len_b].fill(0.0);
    if off_a <= off_b {
        let (esq, dir) = data.split_at_mut(off_b);
        (&mut esq[off_a..off_a + len_a], &mut dir[..len_b])
    } else {
        let (esq, dir) = data.split_at_mut(off_a);
        (&mut dir[..len_a], &mut esq[off_b..off_b + len_b])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decl(
        id: &'static str,
        elems: usize,
        dtype: DType,
        birth: usize,
        death: usize,
    ) -> BufferDecl {
        BufferDecl {
            id,
            elems,
            dtype,
            birth,
            death,
        }
    }

    #[test]
    fn vidas_disjuntas_compartilham_offset() {
        let decls = [
            decl("a", 4, DType::F32, 0, 1),
            decl("b", 4, DType::F32, 2, 3),
        ];
        let plan = plan_arena(&decls).unwrap();
        let (_, off_a, _) = plan.slot("a").unwrap();
        let (_, off_b, _) = plan.slot("b").unwrap();
        assert_eq!(off_a, off_b);
    }

    #[test]
    fn vidas_sobrepostas_offsets_disjuntos() {
        // `b` nasce exatamente em `death` de `a`: intervalos inclusivos se tocam.
        let decls = [
            decl("a", 4, DType::F32, 0, 2),
            decl("b", 4, DType::F32, 2, 5),
        ];
        let plan = plan_arena(&decls).unwrap();
        let (_, off_a, len_a) = plan.slot("a").unwrap();
        let (_, off_b, len_b) = plan.slot("b").unwrap();
        assert!(off_a + len_a <= off_b || off_b + len_b <= off_a);
    }

    #[test]
    fn determinismo_mesma_entrada_mesmos_slots() {
        let decls = [
            decl("a", 3, DType::F64, 0, 2),
            decl("b", 5, DType::F32, 1, 4),
            decl("c", 2, DType::F64, 3, 6),
        ];
        let p1 = plan_arena(&decls).unwrap();
        let p2 = plan_arena(&decls).unwrap();
        for id in ["a", "b", "c"] {
            assert_eq!(p1.slot(id), p2.slot(id));
        }
        assert_eq!(p1.total_bytes(), p2.total_bytes());
    }

    #[test]
    fn view_nova_vem_zerada_apos_escrita() {
        let decls = [
            decl("a", 3, DType::F32, 0, 1),
            decl("d", 2, DType::F64, 0, 1),
        ];
        let plan = plan_arena(&decls).unwrap();
        let mut slab = ArenaSlab::new(&plan);
        slab.view_f32_mut(&plan, "a").fill(7.0);
        slab.view_f64_mut(&plan, "d").fill(-1.5);
        assert!(slab.view_f32_mut(&plan, "a").iter().all(|v| *v == 0.0));
        assert!(slab.view_f64_mut(&plan, "d").iter().all(|v| *v == 0.0));
    }

    #[test]
    fn slot_desconhecido_none() {
        let plan = plan_arena(&[decl("a", 1, DType::F32, 0, 0)]).unwrap();
        assert_eq!(plan.slot("fantasma"), None);
    }

    #[test]
    #[should_panic(expected = "UnknownBuffer")]
    fn view_desconhecida_panica() {
        let plan = plan_arena(&[decl("a", 1, DType::F32, 0, 0)]).unwrap();
        let mut slab = ArenaSlab::new(&plan);
        let _ = slab.view_f32_mut(&plan, "fantasma");
    }

    #[test]
    fn entrada_vazia_e_duplicada() {
        assert!(matches!(plan_arena(&[]), Err(ArenaError::EmptyInput)));
        let decls = [
            decl("a", 1, DType::F32, 0, 0),
            decl("a", 2, DType::F32, 1, 1),
        ];
        assert!(matches!(
            plan_arena(&decls),
            Err(ArenaError::Duplicate("a"))
        ));
    }

    #[test]
    fn par_f64_disjunto_zerado_e_independente() {
        // `raw`/`h` nascem juntos (vidas sobrepostas): slots disjuntos no plano.
        let decls = [
            decl("raw", 3, DType::F64, 5, 8),
            decl("h", 3, DType::F64, 5, 8),
        ];
        let plan = plan_arena(&decls).unwrap();
        let mut slab = ArenaSlab::new(&plan);
        {
            let (raw, h) = slab.two_views_f64_mut(&plan, "raw", "h");
            assert!(raw.iter().all(|v| *v == 0.0));
            assert!(h.iter().all(|v| *v == 0.0));
            raw.fill(1.0);
            h.fill(2.0);
            raw[0] = 9.0;
            assert_eq!(h[0], 2.0);
        }
        // Segunda entrega do par volta zerada.
        let (raw, h) = slab.two_views_f64_mut(&plan, "raw", "h");
        assert!(raw.iter().all(|v| *v == 0.0));
        assert!(h.iter().all(|v| *v == 0.0));
    }

    #[test]
    fn tres_views_simultaneas_disjuntas() {
        let decls = [
            decl("u", 4, DType::F32, 2, 4),
            decl("raw", 3, DType::F64, 5, 8),
            decl("h", 3, DType::F64, 5, 8),
        ];
        let plan = plan_arena(&decls).unwrap();
        let mut slab = ArenaSlab::new(&plan);
        {
            let (u, raw, h) = slab.views_f32_e_par_f64_mut(&plan, "u", "raw", "h");
            u.fill(1.0);
            raw.fill(2.0);
            h.fill(3.0);
            assert_eq!(u[0], 1.0);
            assert_eq!(raw[0], 2.0);
            assert_eq!(h[0], 3.0);
        }
        let (u, raw, h) = slab.views_f32_e_par_f64_mut(&plan, "u", "raw", "h");
        assert!(u.iter().all(|v| *v == 0.0));
        assert!(raw.iter().all(|v| *v == 0.0));
        assert!(h.iter().all(|v| *v == 0.0));
    }

    #[test]
    #[should_panic(expected = "sobrepoem")]
    fn par_f64_sobreposto_no_plano_panica() {
        // Vidas disjuntas compartilham offset: pedir o par junto é erro de plano.
        let decls = [
            decl("a", 3, DType::F64, 0, 1),
            decl("b", 3, DType::F64, 2, 3),
        ];
        let plan = plan_arena(&decls).unwrap();
        let mut slab = ArenaSlab::new(&plan);
        let _ = slab.two_views_f64_mut(&plan, "a", "b");
    }
}
