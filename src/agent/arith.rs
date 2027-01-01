//! Avaliador aritmético determinístico da borda.
//!
//! Sem LLM e sem token no T0: a expressão vira um número por descida
//! recursiva (`+ - * /`, parênteses, menos unário). Divisão por zero,
//! lixo residual ou overflow falham fechado.

/// Resultado de uma expressão bem formada.
#[derive(Clone, Debug, PartialEq)]
pub struct ArithValue {
    /// Valor numérico.
    pub value: f64,
    /// Forma estável para a claim (`4`, `2.5`).
    pub text: String,
}

/// Extrai uma expressão da pergunta, se o resto for só invólucro (`quanto é`).
pub fn extract_question_expr(text: &str) -> Option<String> {
    let (expr, start, end) = find_expr_span(text)?;
    let before = fold_fillers(&text[..start]);
    let after = fold_fillers(&text[end..]);
    if before && after {
        Some(expr)
    } else {
        None
    }
}

/// Avalia a expressão. `None` = mal formada ou indefinida.
pub fn eval_expr(expr: &str) -> Option<ArithValue> {
    let mut p = Parser {
        chars: expr.chars().filter(|c| !c.is_whitespace()).collect(),
        i: 0,
    };
    let value = p.parse_expr()?;
    if p.i != p.chars.len() || !value.is_finite() {
        return None;
    }
    Some(ArithValue {
        text: format_value(value),
        value,
    })
}

fn find_expr_span(text: &str) -> Option<(String, usize, usize)> {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if is_expr_char(bytes[i]) {
            let start = i;
            let mut end = i + 1;
            while end < bytes.len() && is_expr_char(bytes[end]) {
                end += 1;
            }
            let raw = text[start..end].trim();
            if looks_like_expr(raw) {
                let lead = text[start..end].find(raw).unwrap_or(0);
                return Some((raw.to_string(), start + lead, start + lead + raw.len()));
            }
            i = end;
        } else {
            i += 1;
        }
    }
    None
}

fn is_expr_char(b: u8) -> bool {
    matches!(
        b,
        b'0'..=b'9' | b'+' | b'-' | b'*' | b'/' | b'(' | b')' | b'.' | b' ' | b'\t'
    )
}

fn looks_like_expr(raw: &str) -> bool {
    let mut digits = 0usize;
    let mut ops = 0usize;
    for c in raw.chars() {
        if c.is_ascii_digit() {
            digits += 1;
        } else if matches!(c, '+' | '-' | '*' | '/') {
            ops += 1;
        }
    }
    digits >= 1 && ops >= 1
}

fn fold_fillers(text: &str) -> bool {
    let folded: String = text
        .chars()
        .map(|c| {
            let l = c.to_lowercase().next().unwrap_or(c);
            match l {
                'á' | 'à' | 'â' | 'ã' => 'a',
                'é' | 'è' | 'ê' => 'e',
                'í' => 'i',
                'ó' | 'ô' | 'õ' => 'o',
                'ú' => 'u',
                other => other,
            }
        })
        .collect();
    folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .all(|tok| {
            matches!(
                tok,
                "quanto"
                    | "quanta"
                    | "quantos"
                    | "quantas"
                    | "e"
                    | "eh"
                    | "o"
                    | "a"
                    | "que"
                    | "qual"
                    | "what"
                    | "is"
                    | "the"
                    | "of"
                    | "equals"
                    | "igual"
                    | "resultado"
                    | "vale"
                    | "me"
                    | "diga"
                    | "diz"
                    | "please"
                    | "por"
                    | "favor"
            )
        })
}

fn format_value(value: f64) -> String {
    if (value - value.round()).abs() < 1e-9 {
        format!("{}", value.round() as i64)
    } else {
        let t = format!("{value:.6}");
        t.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

struct Parser {
    chars: Vec<char>,
    i: usize,
}

impl Parser {
    fn parse_expr(&mut self) -> Option<f64> {
        let mut left = self.parse_term()?;
        loop {
            match self.peek() {
                Some('+') => {
                    self.i += 1;
                    left += self.parse_term()?;
                }
                Some('-') => {
                    self.i += 1;
                    left -= self.parse_term()?;
                }
                _ => return Some(left),
            }
        }
    }

    fn parse_term(&mut self) -> Option<f64> {
        let mut left = self.parse_unary()?;
        loop {
            match self.peek() {
                Some('*') => {
                    self.i += 1;
                    left *= self.parse_unary()?;
                }
                Some('/') => {
                    self.i += 1;
                    let right = self.parse_unary()?;
                    if right.abs() < 1e-15 {
                        return None;
                    }
                    left /= right;
                }
                _ => return Some(left),
            }
        }
    }

    fn parse_unary(&mut self) -> Option<f64> {
        match self.peek() {
            Some('+') => {
                self.i += 1;
                self.parse_unary()
            }
            Some('-') => {
                self.i += 1;
                Some(-self.parse_unary()?)
            }
            _ => self.parse_atom(),
        }
    }

    fn parse_atom(&mut self) -> Option<f64> {
        if self.peek() == Some('(') {
            self.i += 1;
            let inner = self.parse_expr()?;
            if self.peek() != Some(')') {
                return None;
            }
            self.i += 1;
            return Some(inner);
        }
        self.parse_number()
    }

    fn parse_number(&mut self) -> Option<f64> {
        let start = self.i;
        while matches!(self.peek(), Some('0'..='9')) {
            self.i += 1;
        }
        if self.peek() == Some('.') {
            self.i += 1;
            while matches!(self.peek(), Some('0'..='9')) {
                self.i += 1;
            }
        }
        if self.i == start {
            return None;
        }
        self.chars[start..self.i]
            .iter()
            .collect::<String>()
            .parse()
            .ok()
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.i).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dois_mais_dois() {
        assert_eq!(eval_expr("2+2").unwrap().text, "4");
        assert_eq!(
            extract_question_expr("quanto é 2+2").as_deref(),
            Some("2+2")
        );
        assert_eq!(extract_question_expr("2 + 2").as_deref(), Some("2 + 2"));
    }

    #[test]
    fn precedencia_e_parenteses() {
        assert_eq!(eval_expr("2+2*3").unwrap().text, "8");
        assert_eq!(eval_expr("(2+2)*3").unwrap().text, "12");
        assert_eq!(eval_expr("10/4").unwrap().text, "2.5");
    }

    #[test]
    fn divisao_por_zero_falha() {
        assert!(eval_expr("1/0").is_none());
    }
}
