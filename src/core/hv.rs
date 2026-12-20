//! HvBank — geometria transplantada (10.240 bits), camada T1/T2.
//!
//! Formato AETHV1 (`docs/INTAKE_PLAN.md`). Não entra no hot path T0.
//! CLAIM fórum MSG 0229 / 0244. Feature `m1`.
//! A4: multi-probe LSH (arxiv 1809.07471 / 1310.4136) — buckets vizinhos.

use std::fs;
use std::path::Path;

const MAGIC: &[u8; 8] = b"AETHV1\0\0";
const HEADER_SIZE: usize = 128;
/// Probes extras por tabela (além do bucket exato). 0 = LSH clássico.
const DEFAULT_LSH_PROBES: usize = 8;
/// Lei E1B (MSG 0103/0196 / OPENCODE 0520): capacidade ≈ 0,4 × D_bits.
/// D=10240 → 4096 átomos/shard. Acima disso recall degrada por lei.
pub const E1B_CAPACITY_FRAC: f64 = 0.4;

/// A10: leitura de campo do header sem `unwrap`. `bank.bin` é entrada hostil:
/// offset fora do buffer vira erro tipado, nunca panic.
fn read_u32(raw: &[u8], off: usize) -> Result<u32, String> {
    raw.get(off..off + 4)
        .and_then(|s| s.try_into().ok())
        .map(u32::from_le_bytes)
        .ok_or_else(|| "bank.bin truncado no header".to_string())
}

/// A10: idem para u64 (header do bank e registros de 24 B do idx).
fn read_u64(raw: &[u8], off: usize) -> Result<u64, String> {
    raw.get(off..off + 8)
        .and_then(|s| s.try_into().ok())
        .map(u64::from_le_bytes)
        .ok_or_else(|| "bank.bin truncado no header".to_string())
}

/// Banco de hipervetores binários (1,28 KB/átomo @ 10.240 bits).
#[derive(Debug, Clone)]
pub struct HvBank {
    pub dim: usize,
    pub words: usize,
    pub dim_in: usize,
    pub seed: u64,
    pub bits: Vec<u64>,
    pub keys: Vec<u128>,
    /// LSH em CSR plano: por tabela, início de cada bucket (`buckets + 1`).
    /// Auto se `count ≥ 10_000`; shards ≤ 4k usam varredura.
    pub lsh_offsets: Vec<Vec<u32>>,
    /// LSH em CSR plano: por tabela, índices de átomo concatenados.
    pub lsh_items: Vec<Vec<u32>>,
    /// Bits por bucket (todas as tabelas usam o mesmo).
    pub lsh_bits: usize,
    /// Multi-probe: nº de buckets vizinhos (Hamming-1) por tabela.
    pub lsh_probes: usize,
    /// Scratch da consulta: marca por átomo para dedup por epoch.
    mark: Vec<u32>,
    /// Epoch corrente de `mark` (evita zerar o vetor a cada consulta).
    mark_epoch: u32,
}

impl HvBank {
    pub fn load(bank_path: &Path, idx_path: &Path) -> Result<Self, String> {
        let raw = fs::read(bank_path).map_err(|e| e.to_string())?;
        if raw.len() < HEADER_SIZE {
            return Err("bank.bin curto".into());
        }
        if &raw[0..8] != MAGIC {
            return Err("magic inválido".into());
        }
        let version = read_u32(&raw, 8)?;
        if version != 1 {
            return Err(format!("version {version}"));
        }
        let dim_bits = read_u32(&raw, 12)? as usize;
        let words = read_u32(&raw, 16)? as usize;
        let dim_in = read_u32(&raw, 20)? as usize;
        let count = read_u64(&raw, 28)? as usize;
        let seed = read_u64(&raw, 36)?;
        // R5: aritmética verificada antes de qualquer alocação — header hostil
        // (count/words gigantes de um bin truncado) antes wrapava em release
        // (overflow-checks=false) e `with_capacity` ia a OOM/abort.
        const MAX_COUNT: usize = 1 << 24;
        const MAX_WORDS: usize = 1 << 20;
        if count > MAX_COUNT || words == 0 || words > MAX_WORDS {
            return Err(format!(
                "bank header fora dos caps (count={count}, words={words})"
            ));
        }
        let want_payload = (count * words)
            .checked_mul(8)
            .ok_or("bank header overflow")?;
        let want_idx = count.checked_mul(24).ok_or("bank header overflow")?;
        let payload = &raw[HEADER_SIZE..];
        if payload.len() != want_payload {
            return Err("payload size mismatch".into());
        }
        let mut bits = Vec::with_capacity(count * words);
        for chunk in payload.chunks_exact(8) {
            // INVARIANTE: `chunks_exact(8)` só entrega 8 B; o mapa mantém o
            // caminho livre de panic caso a garantia mude.
            let w: [u8; 8] = chunk.try_into().map_err(|_| "payload com chunk inválido")?;
            bits.push(u64::from_le_bytes(w));
        }
        let idx = fs::read(idx_path).map_err(|e| e.to_string())?;
        if idx.len() != want_idx {
            return Err("idx size mismatch".into());
        }
        let mut keys = Vec::with_capacity(count);
        for rec in idx.chunks_exact(24) {
            let lo = read_u64(rec, 0)?;
            let hi = read_u64(rec, 8)?;
            keys.push((u128::from(hi) << 64) | u128::from(lo));
        }
        let bank = Self {
            dim: dim_bits,
            words,
            dim_in,
            seed,
            bits,
            keys,
            lsh_offsets: Vec::new(),
            lsh_items: Vec::new(),
            lsh_bits: 0,
            lsh_probes: 0,
            mark: vec![0; count],
            mark_epoch: 0,
        };
        // T16: LSH **lazy** — o build no load() era trabalho desperdiçado: o
        // único consumidor em produção (`hier_moe`) faz varredura linear e
        // nunca usa as tabelas. O build acontece na primeira query
        // (`ensure_lsh`) ou quando o host pede (`build_lsh` público).
        Ok(bank)
    }

    /// Constrói o LSH **se** o banco atingir o piso E1B e as tabelas estiverem
    /// vazias (T16 — chamado no caminho de query; idempotente).
    pub fn ensure_lsh(&mut self) {
        if self.has_lsh() {
            return;
        }
        let lsh_floor = e1b_atom_capacity(self.dim).max(1);
        if self.count() >= lsh_floor {
            self.build_lsh(4, 16);
        }
    }

    pub fn count(&self) -> usize {
        self.keys.len()
    }

    /// O LSH já foi construído?
    pub fn has_lsh(&self) -> bool {
        !self.lsh_offsets.is_empty()
    }

    /// Número de tabelas LSH (0 = varredura exata).
    pub fn lsh_table_count(&self) -> usize {
        self.lsh_offsets.len()
    }

    /// Capacidade E1B para a geometria deste bank (`0,4 × dim`).
    pub fn e1b_capacity(&self) -> usize {
        e1b_atom_capacity(self.dim)
    }

    /// `true` se `count` excede a lei de capacidade (shard obrigatório).
    pub fn over_capacity(&self) -> bool {
        self.count() > self.e1b_capacity()
    }

    pub fn atom_words(&self, i: usize) -> &[u64] {
        let o = i * self.words;
        &self.bits[o..o + self.words]
    }

    pub fn hamming(a: &[u64], b: &[u64]) -> u32 {
        a.iter()
            .zip(b.iter())
            .map(|(x, y)| (x ^ y).count_ones())
            .sum()
    }

    /// Top-k por menor Hamming; `out` pré-alocado `(dist, key)`.
    /// T16: constrói o LSH sob demanda (`ensure_lsh`) antes do caminho rápido.
    pub fn top_k_into(&mut self, q: &[u64], k: usize, out: &mut [(u32, u128)]) -> usize {
        // Dimensão errada: sem LSH o `hamming` truncaria em silêncio e com LSH
        // `q[word]` indexaria fora. Recusa explícita em vez de resultado falso.
        if self.words == 0 || q.len() != self.words {
            return 0;
        }
        self.ensure_lsh();
        let k = k.min(out.len()).min(self.count());
        if k == 0 {
            return 0;
        }
        if self.has_lsh() {
            return self.top_k_lsh(q, k, out);
        }
        for slot in out.iter_mut().take(k) {
            *slot = (u32::MAX, 0);
        }
        // Inserção ordenada (k ≤ 20): substitui o `sort` da janela inteira a
        // cada melhoria, preservando a ordem estável que o sort dava.
        fn insert_ordered(buf: &mut [(u32, u128)], len: usize, item: (u32, u128)) {
            let mut p = len;
            while p > 0 && buf[p - 1].0 > item.0 {
                buf[p] = buf[p - 1];
                p -= 1;
            }
            buf[p] = item;
        }
        let mut filled = 0usize;
        for i in 0..self.count() {
            let d = Self::hamming(q, self.atom_words(i));
            let key = self.keys[i];
            if filled < k {
                insert_ordered(out, filled, (d, key));
                filled += 1;
            } else if d < out[k - 1].0 {
                insert_ordered(out, k - 1, (d, key));
            }
        }
        filled
    }

    /// LSH: `n_tables` tabelas, cada uma usa `bits_per` bits do hipervetor como chave.
    /// Ativa multi-probe com [`DEFAULT_LSH_PROBES`] vizinhos Hamming-1.
    pub fn build_lsh(&mut self, n_tables: usize, bits_per: usize) {
        self.build_lsh_probes(n_tables, bits_per, DEFAULT_LSH_PROBES);
    }

    /// Como [`build_lsh`], com controle explícito de probes (0 = só bucket exato).
    pub fn build_lsh_probes(&mut self, n_tables: usize, bits_per: usize, probes: usize) {
        let n_tables = n_tables.max(1);
        let bits_per = bits_per.clamp(1, 16);
        let buckets = 1usize << bits_per;
        let n = self.count();
        self.lsh_probes = probes;
        self.lsh_bits = bits_per;
        self.lsh_offsets = Vec::with_capacity(n_tables);
        self.lsh_items = Vec::with_capacity(n_tables);
        let mut counts = vec![0u32; buckets + 1];
        let mut cursor = vec![0u32; buckets];
        for t in 0..n_tables {
            let word = (t * 3) % self.words;
            let shift = (t * 5) % (64usize.saturating_sub(bits_per).max(1));
            let mask = (1u64 << bits_per) - 1;
            counts.fill(0);
            for i in 0..n {
                let code = ((self.atom_words(i)[word] >> shift) & mask) as usize;
                counts[code + 1] += 1;
            }
            for b in 1..=buckets {
                counts[b] += counts[b - 1];
            }
            // `counts` vira o offsets da tabela; o cursor é reusado.
            cursor.copy_from_slice(&counts[..buckets]);
            let mut items = vec![0u32; n];
            for i in 0..n {
                let code = ((self.atom_words(i)[word] >> shift) & mask) as usize;
                let at = cursor[code] as usize;
                items[at] = i as u32;
                cursor[code] += 1;
            }
            self.lsh_offsets.push(std::mem::take(&mut counts));
            self.lsh_items.push(items);
            counts = vec![0u32; buckets + 1];
        }
    }

    /// Códigos a sondar: bucket exato + até `probes` flips de 1 bit (multi-probe).
    fn multiprobe_codes(code: usize, bits_per: usize, probes: usize) -> Vec<usize> {
        let mut out = Vec::with_capacity(1 + probes.min(bits_per));
        out.push(code);
        let limit = probes.min(bits_per);
        for b in 0..limit {
            out.push(code ^ (1usize << b));
        }
        out
    }

    /// Índices de linha candidatos do multi-probe (bucket + vizinhos de 1 bit),
    /// união de todas as tabelas, sem duplicata. Sem tabelas: bank inteiro.
    pub fn lsh_candidate_indices(&self, q: &[u64]) -> Vec<usize> {
        if !self.has_lsh() {
            return (0..self.count()).collect();
        }
        // Conveniência alocadora (API histórica): o laço quente usa
        // [`Self::lsh_candidates_into`], que deduplica por epoch sem sort.
        let mask = (1u64 << self.lsh_bits) - 1;
        let mut cand: Vec<usize> = Vec::with_capacity(512);
        for t in 0..self.lsh_offsets.len() {
            let word = (t * 3) % self.words;
            let shift = (t * 5) % (64usize.saturating_sub(self.lsh_bits).max(1));
            let code = ((q[word] >> shift) & mask) as usize;
            let offs = &self.lsh_offsets[t];
            let items = &self.lsh_items[t];
            for probe in Self::multiprobe_codes(code, self.lsh_bits, self.lsh_probes) {
                if probe + 1 >= offs.len() {
                    continue;
                }
                let (start, end) = (offs[probe] as usize, offs[probe + 1] as usize);
                cand.extend(items[start..end].iter().map(|&i| i as usize));
            }
        }
        cand.sort_unstable();
        cand.dedup();
        cand
    }

    /// Preenche `out` com os índices candidatos (multi-probe, sem duplicata).
    ///
    /// **Sem alocação e sem `sort`** quando `out` já tem capacidade: o dedup usa
    /// o scratch `mark` por epoch. É a versão do laço de [`crate::agent::hier_moe`].
    pub fn lsh_candidates_into(&mut self, q: &[u64], out: &mut Vec<usize>) {
        out.clear();
        if !self.has_lsh() {
            out.extend(0..self.count());
            return;
        }
        self.mark_epoch = self.mark_epoch.wrapping_add(1);
        if self.mark_epoch == 0 {
            self.mark.fill(0);
            self.mark_epoch = 1;
        }
        let epoch = self.mark_epoch;
        let mask = (1u64 << self.lsh_bits) - 1;
        let words = self.words;
        let offsets = &self.lsh_offsets;
        let items = &self.lsh_items;
        let mark = &mut self.mark;
        for t in 0..offsets.len() {
            let word = (t * 3) % words;
            let shift = (t * 5) % (64usize.saturating_sub(self.lsh_bits).max(1));
            let code = ((q[word] >> shift) & mask) as usize;
            let probes = self.lsh_probes.min(self.lsh_bits);
            for p in 0..=probes {
                let probe = if p == 0 {
                    code
                } else {
                    code ^ (1usize << (p - 1))
                };
                let start = offsets[t][probe] as usize;
                let end = offsets[t][probe + 1] as usize;
                for &idx in &items[t][start..end] {
                    let i = idx as usize;
                    if mark[i] == epoch {
                        continue;
                    }
                    mark[i] = epoch;
                    out.push(i);
                }
            }
        }
    }

    /// Top-k no LSH **sem alocar**: percorre os buckets do CSR plano e usa
    /// dedup por epoch (nenhum átomo é avaliado duas vezes entre tabelas/probes).
    fn top_k_lsh(&mut self, q: &[u64], k: usize, out: &mut [(u32, u128)]) -> usize {
        self.mark_epoch = self.mark_epoch.wrapping_add(1);
        if self.mark_epoch == 0 {
            self.mark.fill(0);
            self.mark_epoch = 1;
        }
        let epoch = self.mark_epoch;
        for slot in out.iter_mut().take(k) {
            *slot = (u32::MAX, 0);
        }
        let mask = (1u64 << self.lsh_bits) - 1;
        let words = self.words;
        let bits = &self.bits;
        let keys = &self.keys;
        let offsets = &self.lsh_offsets;
        let items = &self.lsh_items;
        let mark = &mut self.mark;
        let mut filled = 0usize;
        for t in 0..offsets.len() {
            let word = (t * 3) % words;
            let shift = (t * 5) % (64usize.saturating_sub(self.lsh_bits).max(1));
            let code = ((q[word] >> shift) & mask) as usize;
            let probes = self.lsh_probes.min(self.lsh_bits);
            for p in 0..=probes {
                let probe = if p == 0 {
                    code
                } else {
                    code ^ (1usize << (p - 1))
                };
                let start = offsets[t][probe] as usize;
                let end = offsets[t][probe + 1] as usize;
                for &idx in &items[t][start..end] {
                    let i = idx as usize;
                    if mark[i] == epoch {
                        continue;
                    }
                    mark[i] = epoch;
                    let d = Self::hamming(q, &bits[i * words..(i + 1) * words]);
                    let key = keys[i];
                    if filled < k {
                        out[filled] = (d, key);
                        filled += 1;
                        if filled == k {
                            out[..k].sort_by_key(|t| t.0);
                        }
                    } else if d < out[k - 1].0 {
                        out[k - 1] = (d, key);
                        out[..k].sort_by_key(|t| t.0);
                    }
                }
            }
        }
        filled
    }
}

/// Capacidade máxima de átomos sob a lei E1B (`0,4 × dim_bits`).
pub fn e1b_atom_capacity(dim_bits: usize) -> usize {
    (E1B_CAPACITY_FRAC * dim_bits as f64) as usize
}

/// Plano de shards B2: fatias ≤ capacidade E1B (default 4096 @ 10240 bits).
///
/// OPENCODE 0520: bank monolítico > capacidade degrada recall@1 por lei;
/// 100k = ⌈n / cap⌉ shards (ex.: 25 × 4k).
pub fn shard_plan_e1b(n_atoms: usize, dim_bits: usize) -> Vec<(usize, usize)> {
    let cap = e1b_atom_capacity(dim_bits).max(1);
    let mut out = Vec::new();
    let mut off = 0usize;
    while off < n_atoms {
        let n = (n_atoms - off).min(cap);
        out.push((off, n));
        off += n;
    }
    out
}

/// Reconstrói plano de shards a partir de fatos (≤48/relação) — view materializada.
pub fn shard_plan_from_relations(rel_counts: &[(String, usize)]) -> Vec<(String, usize, usize)> {
    let mut out = Vec::new();
    for (rel, c) in rel_counts {
        let mut off = 0usize;
        while off < *c {
            let n = (*c - off).min(48);
            out.push((rel.clone(), off, n));
            off += n;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hamming_zero() {
        let a = [0u64; 160];
        assert_eq!(HvBank::hamming(&a, &a), 0);
    }

    #[test]
    fn multiprobe_includes_exact_and_neighbors() {
        let codes = HvBank::multiprobe_codes(0b1010, 4, 3);
        assert_eq!(codes[0], 0b1010);
        assert_eq!(codes.len(), 4); // exact + 3 flips
        assert!(codes.contains(&0b1011));
        assert!(codes.contains(&0b1000));
        assert!(codes.contains(&0b1110));
    }

    #[test]
    fn e1b_capacity_10240_is_4096() {
        assert_eq!(e1b_atom_capacity(10_240), 4_096);
        let plan = shard_plan_e1b(100_000, 10_240);
        assert_eq!(plan.len(), 25); // 24×4096 + 1×1024? 100000/4096 = 24.41 → 25
        assert!(plan.iter().all(|&(_, n)| n <= 4_096));
        assert_eq!(plan.iter().map(|p| p.1).sum::<usize>(), 100_000);
    }

    fn small_bank(n: usize) -> HvBank {
        let mut x = 0x1234_5678_9ABC_DEF1u64;
        let mut bits = Vec::with_capacity(n * 4);
        for _ in 0..n * 4 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            bits.push(x);
        }
        HvBank {
            dim: 256,
            words: 4,
            dim_in: 0,
            seed: 0,
            bits,
            keys: (0..n as u128).collect(),
            lsh_offsets: Vec::new(),
            lsh_items: Vec::new(),
            lsh_bits: 0,
            lsh_probes: 0,
            mark: vec![0; n],
            mark_epoch: 0,
        }
    }

    /// Referência ingênua: átomo é candidato se o código dele casa algum probe.
    fn naive_candidates(bank: &HvBank, q: &[u64]) -> Vec<usize> {
        let mask = (1u64 << bank.lsh_bits) - 1;
        let mut out = Vec::new();
        for i in 0..bank.count() {
            'atom: for t in 0..bank.lsh_offsets.len() {
                let word = (t * 3) % bank.words;
                let shift = (t * 5) % (64usize.saturating_sub(bank.lsh_bits).max(1));
                let code = ((q[word] >> shift) & mask) as usize;
                let atom = ((bank.atom_words(i)[word] >> shift) & mask) as usize;
                let probes = bank.lsh_probes.min(bank.lsh_bits);
                for p in 0..=probes {
                    let probe = if p == 0 {
                        code
                    } else {
                        code ^ (1usize << (p - 1))
                    };
                    if atom == probe {
                        out.push(i);
                        continue 'atom;
                    }
                }
            }
        }
        out
    }

    #[test]
    fn lsh_csr_igual_ao_referencia_ingenuo() {
        let mut bank = small_bank(50);
        bank.build_lsh_probes(3, 4, 2);
        assert_eq!(bank.lsh_table_count(), 3);
        for qi in 0..8usize {
            let src = bank.atom_words(qi % 50).to_vec();
            let q: Vec<u64> = src.iter().map(|w| w ^ qi as u64).collect();
            let mut got = bank.lsh_candidate_indices(&q);
            let mut want = naive_candidates(&bank, &q);
            got.sort_unstable();
            want.sort_unstable();
            want.dedup(); // a referência casa em várias tabelas; o CSR deduplica
            assert_eq!(got, want, "query {qi}");
        }
    }

    #[test]
    fn top_k_lsh_igual_ao_top_k_dos_candidatos() {
        let mut bank = small_bank(50);
        bank.build_lsh_probes(3, 4, 2);
        let q = bank.atom_words(7).to_vec();
        let n_cand = bank.lsh_candidate_indices(&q).len();
        let mut out = vec![(u32::MAX, 0u128); n_cand];
        let got = bank.top_k_lsh(&q, n_cand, &mut out);
        assert_eq!(got, n_cand);
        let mut want: Vec<(u32, u128)> = bank
            .lsh_candidate_indices(&q)
            .into_iter()
            .map(|i| (HvBank::hamming(&q, bank.atom_words(i)), bank.keys[i]))
            .collect();
        want.sort_by_key(|&(d, k)| (d, k));
        let mut gotv = out[..got].to_vec();
        gotv.sort_by_key(|&(d, k)| (d, k));
        assert_eq!(gotv, want);
    }
}
