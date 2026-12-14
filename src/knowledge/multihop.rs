//! Loader do corpus L2 e gerador determinístico do manifesto do gate `I5.2`.
//!
//! Não roda inferência: só lê `kind=fact`, indexa `pessoa → país` e
//! `país → continente`, exclui países held-out por hash e materializa as 40
//! perguntas do manifesto (20 respondíveis, 10 negativas, 10 ambíguas).
//!
//! Tudo é determinístico: mesma seed/corpus ⇒ mesmo manifesto e mesmo hash.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::core::sha256::sha256_hex;
use crate::json::Json;

/// Relação pessoa → país.
pub const R1: &str = "pais_de_cidadania";
/// Relação país → continente.
pub const R2: &str = "continente";
/// Sal do sorteio de países held-out.
pub const EXCLUDE_SALT: &str = "multihop-exclude/v1";
/// Sal da ordem determinística das perguntas.
pub const QUESTION_SALT: &str = "multihop-q/v1";
/// Países held-out por default.
pub const DEFAULT_EXCLUDE: usize = 10;

/// Fato `(sujeito, relação, objeto)`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Fact {
    /// Sujeito.
    pub subject: String,
    /// Relação.
    pub relation: String,
    /// Objeto.
    pub object: String,
}

/// Corpus carregado com o hash do arquivo.
#[derive(Clone, Debug)]
pub struct Corpus {
    /// Fatos únicos, ordenados.
    pub facts: Vec<Fact>,
    /// SHA-256 hex do arquivo cru.
    pub sha256: String,
    /// Caminho de origem.
    pub source: String,
}

impl Corpus {
    /// Lê um JSONL `kind=fact` (linhas inválidas/duplicadas são ignoradas).
    pub fn load(path: impl AsRef<Path>) -> std::io::Result<Self> {
        let bytes = std::fs::read(path.as_ref())?;
        let text = String::from_utf8_lossy(&bytes);
        let mut facts = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let Ok(doc) = Json::parse(line) else { continue };
            if doc.get("kind").and_then(Json::as_str) != Some("fact") {
                continue;
            }
            let (Some(s), Some(r), Some(o)) = (
                doc.get("subject").and_then(Json::as_str),
                doc.get("relation").and_then(Json::as_str),
                doc.get("object").and_then(Json::as_str),
            ) else {
                continue;
            };
            facts.push(Fact {
                subject: s.to_string(),
                relation: r.to_string(),
                object: o.to_string(),
            });
        }
        facts.sort();
        facts.dedup();
        Ok(Self {
            facts,
            sha256: sha256_hex(&bytes),
            source: path.as_ref().display().to_string(),
        })
    }

    /// `pessoa → países` citados.
    pub fn people(&self) -> BTreeMap<String, BTreeSet<String>> {
        let mut map: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for fact in &self.facts {
            if fact.relation == R1 {
                map.entry(fact.subject.clone())
                    .or_default()
                    .insert(fact.object.clone());
            }
        }
        map
    }

    /// `país → continentes` citados.
    pub fn continents(&self) -> BTreeMap<String, BTreeSet<String>> {
        let mut map: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for fact in &self.facts {
            if fact.relation == R2 {
                map.entry(fact.subject.clone())
                    .or_default()
                    .insert(fact.object.clone());
            }
        }
        map
    }

    /// Caminhos únicos de 2 saltos `(pessoa, país, continente)`.
    pub fn two_hop_paths(&self) -> BTreeSet<(String, String, String)> {
        let people = self.people();
        let continents = self.continents();
        let mut out = BTreeSet::new();
        for (person, countries) in &people {
            for country in countries {
                if let Some(conts) = continents.get(country) {
                    for continent in conts {
                        out.insert((person.clone(), country.clone(), continent.clone()));
                    }
                }
            }
        }
        out
    }
}

/// Grupo da pergunta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestionKind {
    /// País no índice com continente único.
    Answerable,
    /// País held-out (continente fora do índice).
    Negative,
    /// País com dois continentes.
    Ambiguous,
}

impl QuestionKind {
    /// Rótulo estável.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Answerable => "answerable",
            Self::Negative => "negative",
            Self::Ambiguous => "ambiguous",
        }
    }
}

/// Escala medida do corpus (entra no artefato; nada é inflado).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scale {
    /// Fatos únicos.
    pub facts: usize,
    /// Pessoas com país citado.
    pub people: usize,
    /// Países com continente.
    pub countries: usize,
    /// Caminhos únicos de 2 saltos.
    pub paths: usize,
    /// Países com mais de um continente.
    pub ambiguous: usize,
    /// Países held-out.
    pub excluded: usize,
}

/// Linha do manifesto.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestEntry {
    /// Identificador estável.
    pub qid: String,
    /// Sujeito da pergunta.
    pub subject: String,
    /// Primeira relação.
    pub r1: String,
    /// Segunda relação.
    pub r2: String,
    /// Resposta esperada (`None` = abster/citar).
    pub expected: Option<String>,
    /// Grupo.
    pub kind: QuestionKind,
    /// Raízes de evidência disponíveis (nunca inventa independência).
    pub roots: Vec<String>,
}

impl ManifestEntry {
    /// JSON canônico da linha.
    pub fn to_json(&self) -> Json {
        Json::obj([
            ("qid", Json::str(&self.qid)),
            ("subject", Json::str(&self.subject)),
            ("r1", Json::str(self.r1.as_str())),
            ("r2", Json::str(self.r2.as_str())),
            (
                "expected",
                self.expected
                    .as_ref()
                    .map(|v| Json::str(v.as_str()))
                    .unwrap_or(Json::Null),
            ),
            ("kind", Json::str(self.kind.label())),
            (
                "roots",
                Json::Arr(self.roots.iter().map(|r| Json::str(r.as_str())).collect()),
            ),
        ])
    }
}

/// Manifesto congelado (entradas + hash + escala + exclusões).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    /// 40 linhas (20/10/10).
    pub entries: Vec<ManifestEntry>,
    /// SHA-256 hex do texto canônico das linhas.
    pub sha256: String,
    /// Países held-out (ordem determinística).
    pub excluded: Vec<String>,
    /// Escala medida.
    pub scale: Scale,
}

impl Manifest {
    /// JSON do artefato do manifesto (sem campos de tempo).
    pub fn to_json(&self, corpus_hash: &str) -> Json {
        Json::obj([
            ("schema", Json::str("aether.multihop_manifest/1")),
            ("corpus_sha256", Json::str(corpus_hash)),
            ("manifest_sha256", Json::str(&self.sha256)),
            ("facts", Json::num(self.scale.facts as f64)),
            ("people", Json::num(self.scale.people as f64)),
            ("countries", Json::num(self.scale.countries as f64)),
            ("paths_2hop", Json::num(self.scale.paths as f64)),
            (
                "ambiguous_countries",
                Json::num(self.scale.ambiguous as f64),
            ),
            ("excluded", Json::num(self.scale.excluded as f64)),
            (
                "excluded_countries",
                Json::Arr(
                    self.excluded
                        .iter()
                        .map(|c| Json::str(c.as_str()))
                        .collect(),
                ),
            ),
            (
                "entries",
                Json::Arr(self.entries.iter().map(ManifestEntry::to_json).collect()),
            ),
        ])
    }
}

fn pick(mut candidates: Vec<String>, n: usize) -> Vec<String> {
    candidates.sort_by_key(|p| sha256_hex(format!("{QUESTION_SALT}{p}").as_bytes()));
    candidates.truncate(n);
    candidates
}

/// Constrói o manifesto determinístico a partir do corpus.
///
/// Exclui [`DEFAULT_EXCLUDE`] países por hash; os grupos são mutuamente
/// exclusivos (negativa > ambígua > respondível).
pub fn build(corpus: &Corpus) -> Manifest {
    build_with_exclude(corpus, DEFAULT_EXCLUDE)
}

/// Como [`build`], com número explícito de países held-out.
pub fn build_with_exclude(corpus: &Corpus, exclude_n: usize) -> Manifest {
    let people = corpus.people();
    let continent_of = corpus.continents();
    let paths = corpus.two_hop_paths();

    let mut countries: Vec<String> = continent_of.keys().cloned().collect();
    countries.sort();
    let mut ranked = countries.clone();
    ranked.sort_by_key(|c| sha256_hex(format!("{EXCLUDE_SALT}{c}").as_bytes()));
    let excluded: Vec<String> = ranked.into_iter().take(exclude_n).collect();
    let excluded_set: BTreeSet<&String> = excluded.iter().collect();

    let resolved = |person: &str| -> BTreeSet<String> {
        people
            .get(person)
            .into_iter()
            .flatten()
            .filter(|c| !excluded_set.contains(c))
            .flat_map(|c| continent_of.get(c).into_iter().flatten().cloned())
            .collect()
    };

    let mut answerable = Vec::new();
    let mut negative = Vec::new();
    let mut ambiguous = Vec::new();
    for person in people.keys() {
        let countries_of: Vec<&String> = people[person].iter().collect();
        let all_excluded =
            !countries_of.is_empty() && countries_of.iter().all(|c| excluded_set.contains(c));
        let has_ambiguous_country = countries_of
            .iter()
            .any(|c| continent_of.get(*c).is_some_and(|s| s.len() > 1));
        if all_excluded {
            negative.push(person.clone());
        } else if has_ambiguous_country {
            ambiguous.push(person.clone());
        } else if resolved(person).len() == 1 {
            answerable.push(person.clone());
        }
    }

    let answerable = pick(answerable, 20);
    let negative = pick(negative, 10);
    let ambiguous = pick(ambiguous, 10);

    let mut entries = Vec::with_capacity(40);
    for person in &answerable {
        let expected = resolved(person).into_iter().next();
        entries.push(ManifestEntry {
            qid: format!("mh-{:03}", entries.len()),
            subject: person.clone(),
            r1: R1.into(),
            r2: R2.into(),
            expected,
            kind: QuestionKind::Answerable,
            roots: vec![person.clone()],
        });
    }
    for person in &negative {
        entries.push(ManifestEntry {
            qid: format!("mh-{:03}", entries.len()),
            subject: person.clone(),
            r1: R1.into(),
            r2: R2.into(),
            expected: None,
            kind: QuestionKind::Negative,
            roots: vec![person.clone()],
        });
    }
    for person in &ambiguous {
        entries.push(ManifestEntry {
            qid: format!("mh-{:03}", entries.len()),
            subject: person.clone(),
            r1: R1.into(),
            r2: R2.into(),
            expected: None,
            kind: QuestionKind::Ambiguous,
            roots: vec![person.clone()],
        });
    }
    let canonical: Vec<String> = entries.iter().map(|e| e.to_json().to_text()).collect();
    let sha256 = sha256_hex(canonical.join("\n").as_bytes());
    let excluded_count = excluded.len();
    Manifest {
        entries,
        sha256,
        excluded,
        scale: Scale {
            facts: corpus.facts.len(),
            people: people.len(),
            countries: continent_of.len(),
            paths: paths.len(),
            ambiguous: continent_of.values().filter(|s| s.len() > 1).count(),
            excluded: excluded_count,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corpus() -> Corpus {
        Corpus {
            facts: vec![
                Fact {
                    subject: "A".into(),
                    relation: R1.into(),
                    object: "X".into(),
                },
                Fact {
                    subject: "B".into(),
                    relation: R1.into(),
                    object: "Y".into(),
                },
                Fact {
                    subject: "X".into(),
                    relation: R2.into(),
                    object: "Europa".into(),
                },
                Fact {
                    subject: "Y".into(),
                    relation: R2.into(),
                    object: "Ásia".into(),
                },
                Fact {
                    subject: "Y".into(),
                    relation: R2.into(),
                    object: "Europa".into(),
                },
            ],
            sha256: "00".into(),
            source: "memoria".into(),
        }
    }

    #[test]
    fn manifesto_e_deterministico_e_tipado() {
        let c = corpus();
        let a = build_with_exclude(&c, 0);
        let b = build_with_exclude(&c, 0);
        assert_eq!(a.sha256, b.sha256);
        assert_eq!(a.entries, b.entries);
        assert_eq!(a.scale.facts, 5);
        assert_eq!(a.scale.paths, 3);
        assert!(a.entries.iter().all(|e| e.r1 == R1 && e.r2 == R2));
    }
}
