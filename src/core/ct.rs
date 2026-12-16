//! Comparações em tempo constante para segredos (tokens/HITL).
//!
//! Um único ponto de auditoria para borda, shell e política de risco: a
//! diferença de comprimento entra no acumulador sem truncamento e nunca há
//! saída antecipada pelo primeiro byte diferente.

/// Compara dois segredos sem vazar o conteúdo por tempo.
///
/// O comprimento é coberto pelo XOR em `usize` (não `u8`): comprimentos que
/// diferem por múltiplos de 256 continuam diferentes.
#[inline]
pub fn token_eq(a: &str, b: &str) -> bool {
    let mut diff = a.len() ^ b.len();
    let max = a.len().max(b.len());
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    for i in 0..max {
        let x = ab.get(i).copied().unwrap_or(0);
        let y = bb.get(i).copied().unwrap_or(0);
        diff |= usize::from(x ^ y);
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::token_eq;

    #[test]
    fn igualdades_e_desigualdades_basicas() {
        assert!(token_eq("", ""));
        assert!(token_eq("segredo", "segredo"));
        assert!(!token_eq("segredo", "segreda"));
        assert!(!token_eq("segredo", "segredos"));
        assert!(!token_eq("a", ""));
    }

    #[test]
    fn comprimento_diferente_por_256_nao_colide() {
        let short = "\0".repeat(256);
        let long = "\0".repeat(257);
        assert_eq!(short.len() % 256, 0);
        assert_eq!(long.len() - short.len(), 1);
        assert!(!token_eq(&short, &long));
        let padded = format!("{short}{}", "\0".repeat(256));
        assert_eq!(padded.len() - short.len(), 256);
        assert!(!token_eq(&short, &padded));
        let mut other = short.clone().into_bytes();
        other[0] = 1;
        assert!(!token_eq(&short, std::str::from_utf8(&other).unwrap()));
    }

    #[test]
    fn propriedade_comprimentos_e_conteudo() {
        let mut state = 0xA37E_91B5_u32;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state
        };
        for len in 0..=1024usize {
            let bytes: Vec<u8> = (0..len).map(|_| (next() % 128) as u8).collect();
            let s = String::from_utf8(bytes).expect("ASCII");
            assert!(token_eq(&s, &s));
            let longer = format!("{s}x");
            assert!(!token_eq(&s, &longer), "len {len}");
            if len > 0 {
                let mut mutated = s.clone().into_bytes();
                let idx = (next() as usize) % mutated.len();
                mutated[idx] = if mutated[idx] == b'a' { b'b' } else { b'a' };
                let m = String::from_utf8(mutated).expect("ASCII");
                assert!(!token_eq(&s, &m), "len {len}");
            }
            let padded: String = std::iter::repeat('x').take(len + 256).collect();
            assert!(!token_eq(&s, &padded), "len {len}");
        }
    }
}
