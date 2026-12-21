//! Adaptador DIMACS e runner de corpus externo (I1.4, caminho B).
//!
//! O gerador do corpus é externo (publicador do benchmark); este módulo só
//! traduz `p cnf n m` + cláusulas para [`Clause3`] e roda o solver com teto de
//! nós, reportando SAT/UNSAT/`Unknown` sem esconder nenhum caso.
//!
//! Limites declarados: `Clause3` representa até 3 literais distintos; cláusula
//! mais larga é erro tipado, não truncamento silencioso. Cláusula vazia
//! (`0` sozinho) é UNSAT e é contada separadamente.

use std::path::Path;

use crate::agent::law_pruning::search_nodes;
use crate::core::logic_pipeline::Clause3;

/// Erro de leitura/parse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DimacsError {
    /// Cabeçalho `p cnf n m` ausente.
    MissingHeader,
    /// Cabeçalho malformado.
    BadHeader(String),
    /// Literal não numérico ou fora de `1..=n`.
    BadLiteral(String),
    /// Cláusula com mais de 3 literais distintos.
    TooWide {
        /// Quantidade de literais distintos.
        len: usize,
    },
    /// Arquivo termina no meio de uma cláusula (sem `0`).
    UnterminatedClause,
    /// Falha de I/O.
    Io(String),
}

impl DimacsError {
    /// Rótulo estável.
    pub const fn label(&self) -> &'static str {
        match self {
            Self::MissingHeader => "missing_header",
            Self::BadHeader(_) => "bad_header",
            Self::BadLiteral(_) => "bad_literal",
            Self::TooWide { .. } => "too_wide",
            Self::UnterminatedClause => "unterminated_clause",
            Self::Io(_) => "io",
        }
    }
}

/// Instância DIMACS convertida.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dimacs {
    /// Número de variáveis declarado.
    pub n: usize,
    /// Cláusulas declaradas no cabeçalho.
    pub declared_clauses: usize,
    /// Cláusulas representáveis.
    pub clauses: Vec<Clause3>,
    /// Cláusulas vazias (`0` sozinho): a fórmula é UNSAT.
    pub empty_clauses: usize,
    /// Cláusulas descartadas por serem tautologias.
    pub skipped_tautologies: usize,
}

/// Lê e converte um arquivo DIMACS.
pub fn parse_file(path: &Path) -> Result<Dimacs, DimacsError> {
    let text = std::fs::read_to_string(path).map_err(|e| DimacsError::Io(e.to_string()))?;
    parse_str(&text)
}

/// Converte texto DIMACS.
pub fn parse_str(text: &str) -> Result<Dimacs, DimacsError> {
    let mut n: Option<usize> = None;
    let mut declared_clauses = 0usize;
    let mut numbers: Vec<i64> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('%') {
            // Fim de arquivo DIMACS: o resto é ignorado (inclusive um `0` final).
            break;
        }
        if line.is_empty() || line.starts_with('c') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("p ") {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.len() < 3 || parts[0] != "cnf" {
                return Err(DimacsError::BadHeader(line.to_string()));
            }
            let vars: usize = parts[1]
                .parse()
                .map_err(|_| DimacsError::BadHeader(line.to_string()))?;
            let clauses: usize = parts[2]
                .parse()
                .map_err(|_| DimacsError::BadHeader(line.to_string()))?;
            n = Some(vars);
            declared_clauses = clauses;
        } else {
            for tok in line.split_whitespace() {
                let v: i64 = tok
                    .parse()
                    .map_err(|_| DimacsError::BadLiteral(tok.to_string()))?;
                numbers.push(v);
            }
        }
    }
    let n = n.ok_or(DimacsError::MissingHeader)?;
    let mut out = Dimacs {
        n,
        declared_clauses,
        clauses: Vec::new(),
        empty_clauses: 0,
        skipped_tautologies: 0,
    };
    // Separa cláusulas pelo terminador 0.
    let mut raw: Vec<Vec<i64>> = Vec::new();
    let mut current: Vec<i64> = Vec::new();
    for number in numbers {
        if number == 0 {
            raw.push(std::mem::take(&mut current));
        } else {
            current.push(number);
        }
    }
    if !current.is_empty() {
        return Err(DimacsError::UnterminatedClause);
    }
    for clause in raw {
        let mut lits: Vec<(usize, i8)> = Vec::new();
        let mut tautology = false;
        for number in clause {
            let var = number.unsigned_abs() as usize;
            if var == 0 || var > n {
                return Err(DimacsError::BadLiteral(number.to_string()));
            }
            let v = var - 1;
            let s = if number > 0 { 1 } else { -1 };
            if let Some(&(_, prev)) = lits.iter().find(|&&(u, _)| u == v) {
                if prev != s {
                    tautology = true;
                    break;
                }
            } else {
                lits.push((v, s));
            }
        }
        if tautology {
            out.skipped_tautologies += 1;
            continue;
        }
        if lits.is_empty() {
            out.empty_clauses += 1;
            continue;
        }
        if lits.len() > 3 {
            return Err(DimacsError::TooWide { len: lits.len() });
        }
        out.clauses.push(match lits.as_slice() {
            [(v, s)] => Clause3::new2(*v, *s, *v, *s),
            [(a, sa), (b, sb)] => Clause3::new2(*a, *sa, *b, *sb),
            [(a, sa), (b, sb), (c, sc)] => Clause3::new3(*a, *sa, *b, *sb, *c, *sc),
            _ => unreachable!("len validado acima"),
        });
    }
    Ok(out)
}

/// Placar de um corpus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DimacsRun {
    /// Arquivos lidos.
    pub files: usize,
    /// Instâncias resolvidas.
    pub instances: usize,
    /// Satisfatíveis.
    pub sat: usize,
    /// Insatisfatíveis.
    pub unsat: usize,
    /// Teto de nós.
    pub unknown: usize,
    /// UNSAT por cláusula vazia.
    pub empty_clause_unsat: usize,
    /// Nós de DPLL somados.
    pub nodes: usize,
}

/// Roda cada instância com teto de nós.
pub fn run_corpus(corpus: &[Dimacs], node_cap: usize) -> DimacsRun {
    let mut rep = DimacsRun::default();
    for d in corpus {
        rep.instances += 1;
        if d.empty_clauses > 0 {
            rep.unsat += 1;
            rep.empty_clause_unsat += 1;
            continue;
        }
        let (r, nodes) = search_nodes(&d.clauses, d.n, node_cap);
        rep.nodes += nodes;
        match r {
            Some(true) => rep.sat += 1,
            Some(false) => rep.unsat += 1,
            None => rep.unknown += 1,
        }
    }
    rep
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAT_FIXTURE: &str = "\
c exemplo satisfativel
p cnf 3 2
1 -2 0
2 3 0
";

    const UNSAT_FIXTURE: &str = "\
c exemplo insatisfativel
p cnf 2 4
1 2 0
1 -2 0
-1 2 0
-1 -2 0
";

    #[test]
    fn parseia_cabecalho_e_clausulas() {
        let d = parse_str(SAT_FIXTURE).expect("parse");
        assert_eq!(d.n, 3);
        assert_eq!(d.declared_clauses, 2);
        assert_eq!(d.clauses.len(), 2);
        assert_eq!(d.clauses[0], Clause3::new2(0, 1, 1, -1));
        assert_eq!(d.clauses[1], Clause3::new2(1, 1, 2, 1));
    }

    #[test]
    fn aceita_clausula_em_varias_linhas() {
        let d = parse_str("p cnf 3 1\n1\n-2\n3 0\n").expect("parse");
        assert_eq!(d.clauses, vec![Clause3::new3(0, 1, 1, -1, 2, 1)]);
    }

    /// A14: texto DIMACS é entrada hostil — o parser nunca panica e é
    /// determinístico; quando aceita, os literais ficam dentro de `n`.
    #[test]
    fn fuzz_parser_nunca_panica_e_e_deterministico() {
        let alphabet = [
            "p ",
            "cnf",
            " ",
            "0",
            "1",
            "2",
            "-",
            "3",
            "\n",
            "c",
            "%",
            "x",
            "999999999999999999999",
        ];
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        for _ in 0..2_000 {
            let len = (next() % 60) as usize;
            let mut s = String::new();
            for _ in 0..len {
                s.push_str(alphabet[(next() % alphabet.len() as u64) as usize]);
            }
            let a = parse_str(&s);
            let b = parse_str(&s);
            assert_eq!(a.is_ok(), b.is_ok(), "{s:?}");
            if let (Ok(a), Ok(b)) = (a, b) {
                assert_eq!(a, b, "{s:?}");
                for clause in &a.clauses {
                    for i in 0..clause.len() {
                        let (v, _) = clause.lit(i);
                        assert!(v < a.n, "{s:?}: var {v} fora de n={}", a.n);
                    }
                }
            }
        }
    }

    #[test]
    fn tautologia_e_descartada() {
        let d = parse_str("p cnf 2 1\n1 -1 2 0\n").expect("parse");
        assert!(d.clauses.is_empty());
        assert_eq!(d.skipped_tautologies, 1);
    }

    #[test]
    fn clausula_larga_e_erro_tipado() {
        assert_eq!(
            parse_str("p cnf 4 1\n1 2 3 4 0\n"),
            Err(DimacsError::TooWide { len: 4 })
        );
    }

    #[test]
    fn literal_fora_do_intervalo_e_erro() {
        assert_eq!(
            parse_str("p cnf 2 1\n1 3 0\n"),
            Err(DimacsError::BadLiteral("3".into()))
        );
    }

    #[test]
    fn sem_cabecalho_e_erro() {
        assert_eq!(parse_str("1 2 0\n"), Err(DimacsError::MissingHeader));
    }

    #[test]
    fn clausula_sem_terminador_e_erro() {
        assert_eq!(
            parse_str("p cnf 2 1\n1 2\n"),
            Err(DimacsError::UnterminatedClause)
        );
    }

    #[test]
    fn clausula_vazia_conta_como_unsat() {
        let d = parse_str("p cnf 2 1\n0\n").expect("parse");
        assert_eq!(d.empty_clauses, 1);
        let rep = run_corpus(&[d], 20_000);
        assert_eq!(rep.unsat, 1);
        assert_eq!(rep.empty_clause_unsat, 1);
    }

    #[test]
    fn percentual_encerra_o_arquivo_sem_criar_clausula_vazia() {
        let d = parse_str("p cnf 2 1\n1 2 0\n%\n0\n").expect("parse");
        assert_eq!(d.clauses.len(), 1);
        assert_eq!(d.empty_clauses, 0);
    }

    #[test]
    fn cabecalho_com_contagem_divergente_e_preservado() {
        let d = parse_str("p cnf 3 99\n1 0\n").expect("parse");
        assert_eq!(d.declared_clauses, 99);
        assert_eq!(d.clauses.len(), 1);
    }

    #[test]
    fn runner_conta_sat_unsat_e_nos() {
        let sat = parse_str(SAT_FIXTURE).expect("parse");
        let unsat = parse_str(UNSAT_FIXTURE).expect("parse");
        let rep = run_corpus(&[sat, unsat], 20_000);
        assert_eq!(rep.instances, 2);
        assert_eq!(rep.sat, 1);
        assert_eq!(rep.unsat, 1);
        assert_eq!(rep.unknown, 0);
        assert!(rep.nodes > 0);
    }

    #[test]
    fn runner_e_deterministico() {
        let sat = parse_str(SAT_FIXTURE).expect("parse");
        assert_eq!(
            run_corpus(std::slice::from_ref(&sat), 20_000),
            run_corpus(&[sat], 20_000)
        );
    }
}
