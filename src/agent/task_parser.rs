//! Parser PEG (Parsing Expression Grammar) formal: linguagem natural → Task enum.
//! Zero tokenization: gramática estrutural, sem BPE/vocabulary treinado.
//!
//! Gramática simplificada:
//!   Task ← Fact / Math / Classification / Recall / Unknown
//!
//! Fato: "o que é <subject> de <relação>"
//! Math: "resolva <expressão>" ou "<base> elevado a <expoente>"
//! Classification: "classifique <features> como <labels>"
//! Recall: "lembre-se de <cue>" (já em formato de phases)
//! Unknown: qualquer outra coisa → erro com sugestão

use crate::agent::Task;

/// Resultado do parser: tarefa reconhecida ou erro legível.
#[derive(Debug, Clone)]
pub enum ParseResult {
    /// Tarefa reconhecida com sucesso.
    Task(Task),
    /// Erro de parsing com sugestão de formato.
    Error { message: String, suggestion: String },
}

/// Tarefa estruturada (corresponde a `agent::Task`).
#[derive(Debug, Clone, PartialEq)]
pub enum ParsedTask {
    /// Fato relacional: "qual X de Y?"
    Fact { subject: String, relation: String },
    /// Problema matemático simbólico: "resolva x + 2 = 5"
    Math { expression: String },
    /// Classificação: "classifique esse texto como positivo/negativo"
    Classification {
        features_description: String,
        labels: Vec<String>,
    },
    /// Recall de padrão de fase: "lembre-se do padrão D"
    Recall { cue: Vec<f32> },
    /// Tarefa desconhecida / não suportada
    Unknown,
}

impl ParsedTask {
    /// Retorna o "kind" da tarefa (para features do roteador).
    pub fn kind(&self) -> &'static str {
        match self {
            ParsedTask::Fact { .. } => "fact",
            ParsedTask::Math { .. } => "math",
            ParsedTask::Classification { .. } => "classification",
            ParsedTask::Recall { .. } => "recall",
            ParsedTask::Unknown => "unknown",
        }
    }
}

/// Erros de parsing com sugestão de formato.
#[derive(Debug, Clone)]
pub enum ParseError {
    EmptyInput,
    UnknownSyntax(String),
    InvalidFormat { expected: String, found: String },
}

impl ParseError {
    pub fn message(&self) -> String {
        match self {
            ParseError::EmptyInput => "entrada vazia".into(),
            ParseError::UnknownSyntax(s) => format!("sintaxe desconhecida: {}", s),
            ParseError::InvalidFormat { expected, found } => {
                format!(
                    "formato inválido: esperado {}, encontrado {}",
                    expected, found
                )
            }
        }
    }

    pub fn suggestion(&self) -> String {
        match self {
            ParseError::EmptyInput => "digite uma pergunta como 'qual a capital do Brasil?'".into(),
            ParseError::UnknownSyntax(_s) => "Tente: 'qual a capital do Brasil?', 'resolva 3x + 2 = 11' ou 'classifique este texto como positivo'".into(),
            ParseError::InvalidFormat { expected, found: _ } => {
                format!("Tente o formato: {}", expected)
            }
        }
    }
}

/// Parser PEG principal.
///
/// Analisa texto em linguagem natural e retorna `ParsedTask` ou `ParseError`.
/// Todas as regras são determinísticas e não usam aprendizado de máquina,
/// vocabulário BPE ou tokenização estatística.
pub fn parse(task_text: &str) -> Result<ParsedTask, ParseError> {
    let t = task_text.trim();
    if t.is_empty() {
        return Err(ParseError::EmptyInput);
    }

    // Regra 1: Fact - "o que é X de Y" ou "qual X de Y"
    if let Ok(fact) = try_parse_fact(t) {
        return Ok(fact);
    }

    // Regra 2: Math - "resolva <expressão>" ou contém operadores matemáticos
    if t.to_lowercase().starts_with("resolva") || contains_math_operators(t) {
        if let Ok(math) = try_parse_math(t) {
            return Ok(math);
        }
    }

    // Regra 3: Classification - "classifique <features> como <labels>"
    if contains_classification_keyword(t) {
        if let Ok(classification) = try_parse_classification(t) {
            return Ok(classification);
        }
    }

    // Regra 4: Recall - padrões de fase (vetor de f32)
    if try_is_recall_cue(t) {
        if let Ok(recall) = try_parse_recall(t) {
            return Ok(recall);
        }
    }

    // Fallthrough: desconhecido
    Ok(ParsedTask::Unknown)
}

/// Verifica se a entrada contém operadores matemáticos (+ - * / =).
fn contains_math_operators(s: &str) -> bool {
    let lower = s.to_lowercase();
    lower.contains('=')
        || (lower.contains('+') && lower.contains('x'))
        || lower.contains("*")
        || lower.contains("/")
}

/// Verifica se contém palavra-chave de classificação
fn contains_classification_keyword(s: &str) -> bool {
    let lower = s.to_lowercase();
    lower.contains("classifique")
        || lower.contains("classificar")
        || lower.contains("é positivo")
        || lower.contains("é negativo")
        || lower.contains("sentimento")
        || lower.contains("sentiment")
}

/// Tenta parsear como Fact: "o que é <subject> de <relation>" ou "qual <subject> de <relation>"
fn try_parse_fact(s: &str) -> Result<ParsedTask, ParseError> {
    let lower = s.to_lowercase();

    // Padrão: "o que é X de Y" ou "qual X de Y"
    // Remover prefixos "o que é" ou "qual"
    let (rest, is_qual) = if lower.starts_with("o que é ") {
        (&s["o que é ".len()..], false)
    } else if lower.starts_with("qual ") {
        (&s["qual ".len()..], true)
    } else {
        return Err(ParseError::UnknownSyntax(s.into()));
    };

    // Procurar o último separador relacional delimitado por espaços.
    let lower_rest = rest.to_lowercase();
    let mut split: Option<(usize, usize)> = None;
    for delim in [" de ", " do ", " da ", " dos ", " das "] {
        if let Some(pos) = lower_rest.rfind(delim) {
            if split.map_or(true, |(best, _)| pos >= best) {
                split = Some((pos, delim.len()));
            }
        }
    }
    if let Some((pos, len)) = split {
        let left = trim_spaces(strip_article(trim_spaces(&rest[..pos])));
        let right = trim_spaces(strip_article(trim_spaces(&rest[pos + len..])));
        if !left.is_empty() && !right.is_empty() {
            // "qual <relação> de <subject>" inverte; "o que é <subject> de <relação>" não.
            let (subject, relation) = if is_qual {
                (right, left)
            } else {
                (left, right)
            };
            return Ok(ParsedTask::Fact {
                subject: subject.to_string(),
                relation: relation.to_string(),
            });
        }
    }

    Err(ParseError::InvalidFormat {
        expected: "subject + 'de' + relation".into(),
        found: s.into(),
    })
}

/// Tenta parsear como Math: "resolva <expressão>" ou expressão com operadores
fn try_parse_math(s: &str) -> Result<ParsedTask, ParseError> {
    let expr = if s.to_lowercase().starts_with("resolva ") {
        &s["resolva ".len()..]
    } else {
        s
    };

    // Remover prefixos comuns
    let expr = expr.trim();

    // Validar que tem operadores matemáticos
    if !contains_math_operators(expr) {
        return Err(ParseError::InvalidFormat {
            expected: "expressão matemática com +, -, *, /, =".into(),
            found: expr.into(),
        });
    }

    Ok(ParsedTask::Math {
        expression: expr.to_string(),
    })
}

/// Tenta parsear como Classification: "classifique <features> como <labels>"
fn try_parse_classification(s: &str) -> Result<ParsedTask, ParseError> {
    let lower = s.to_lowercase();

    // Remover prefixo "classifique" ou "classificar"
    let rest = if lower.starts_with("classifique ") {
        &s["classifique ".len()..]
    } else if lower.starts_with("classificar ") {
        &s["classificar ".len()..]
    } else {
        return Err(ParseError::UnknownSyntax(s.into()));
    };

    // Procurar "como" separator
    let parts: Vec<&str> = rest.splitn(2, "como").collect();
    if parts.len() == 2 {
        let features = trim_spaces(parts[0]);
        let labels_str = trim_spaces(parts[1]).replace(" ou ", "/");

        // Parsear labels (separados por "/", "," ou "ou")
        let labels: Vec<String> = labels_str
            .split('/')
            .map(|l| l.trim().to_string())
            .chain(labels_str.split(',').map(|l| l.trim().to_string()))
            .filter(|l| !l.is_empty())
            .collect();

        if !features.is_empty() && !labels.is_empty() {
            return Ok(ParsedTask::Classification {
                features_description: features.to_string(),
                labels,
            });
        }
    }

    Err(ParseError::InvalidFormat {
        expected: "features 'como' label1/label2".into(),
        found: s.into(),
    })
}

/// Tenta interpretar como Recall cue (padrão de fase)
fn try_is_recall_cue(s: &str) -> bool {
    // Cues de recall são vetores de f32; em texto podemos ter indicações
    // como "padrão D", "fase L", etc. Para simplificar, verificamos se
    // a entrada tem formato de lista ou contém palavras-chave.
    let lower = s.to_lowercase();
    lower.contains("padrão") || lower.contains("fase") && (s.contains('[') || s.contains('('))
}

/// Tenta parsear como Recall a partir de texto
fn try_parse_recall(s: &str) -> Result<ParsedTask, ParseError> {
    // Em modo simplificado, extrair números da entrada como cue
    let numbers: Vec<f32> = s
        .split(['[', '(', ',', ' ', '\t'])
        .filter_map(|s| s.trim().parse::<f32>().ok())
        .collect();

    if numbers.len() >= 2 {
        // Normalizar para dim padrão (128) - ou usar como-is
        let cue = if numbers.len() <= 128 {
            let mut padded = vec![0.0f32; 128];
            for (i, &val) in numbers.iter().take(128).enumerate() {
                padded[i] = val;
            }
            padded
        } else {
            numbers.into_iter().take(128).collect()
        };

        Ok(ParsedTask::Recall { cue })
    } else {
        Err(ParseError::InvalidFormat {
            expected: "vetor de fases (números f32) ou 'padrão D'".into(),
            found: s.into(),
        })
    }
}

/// Remove artigo definido inicial ("a", "o", "as", "os"), se presente.
fn strip_article(s: &str) -> &str {
    let lower = s.to_lowercase();
    for art in ["as ", "os ", "a ", "o "] {
        if lower.starts_with(art) {
            return &s[art.len()..];
        }
    }
    s
}

/// Remove espaços extras de ambos os lados
fn trim_spaces(s: &str) -> &str {
    let start = s
        .char_indices()
        .find(|(_, c)| !c.is_whitespace())
        .map(|(i, _)| i)
        .unwrap_or(0);
    let end = s
        .char_indices()
        .rfind(|(_, c)| !c.is_whitespace())
        .map(|(i, _)| i + 1)
        .unwrap_or(s.len());
    &s[start..end]
}

/// Tenta parsear todo o texto e devolve Result.
/// Se não reconhecer nenhuma regra, retorna Unknown.
pub fn try_parse_full(s: &str) -> Result<ParsedTask, ParseError> {
    parse(s).map_err(|e| e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fact_parser() {
        let result = parse("qual a capital do Brasil");
        assert!(
            matches!(result, Ok(ParsedTask::Fact { subject, relation }) if subject == "Brasil" && relation == "capital")
        );
    }

    #[test]
    fn test_math_parser_simple() {
        let result = parse("resolva 3x + 2 = 11");
        assert!(matches!(result, Ok(ParsedTask::Math { .. })));
    }

    #[test]
    fn test_classification_parser() {
        let result = parse("classifique este texto como positivo ou negativo");
        assert!(
            matches!(result, Ok(ParsedTask::Classification { labels, .. }) if labels.contains(&"positivo".to_string()) || labels.contains(&"negativo".to_string()))
        );
    }

    #[test]
    fn test_empty_input() {
        let result = parse("");
        assert!(matches!(result, Err(ParseError::EmptyInput)));
    }

    #[test]
    fn test_unknown_input() {
        let result = parse("isso aqui não faz sentido nenhum");
        // Deve retornar Unknown, não error
        assert!(matches!(result, Ok(ParsedTask::Unknown)));
    }
}
