//! Motor de cálculo da Calculadora Roseus Linux.
//!
//! Parser de descida recursiva, seguro e sem dependências externas. Suporta
//! precedência de operadores, parênteses, decimais com ponto ou vírgula,
//! sinais Unicode, notação científica, potência, fatorial e porcentagem
//! pós-fixados, funções trigonométricas (graus ou radianos), logaritmos,
//! raiz quadrada, valor absoluto, exponencial, `pi` e `ans`.
//!
//! Limites de recurso: entrada de até 4096 caracteres, 2048 tokens e 256
//! níveis de aninhamento. Nada aqui aloca sem limite ou usa `unsafe`.

use std::f64::consts::PI;

const MAX_INPUT_CHARS: usize = 4096;
const MAX_TOKENS: usize = 2048;
const MAX_DEPTH: usize = 256;
const MAX_FACTORIAL: f64 = 170.0;

#[derive(Clone, Debug)]
enum Token {
    Number(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    Bang,
    Percent,
    LParen,
    RParen,
}

/// Avalia uma expressão matemática.
///
/// `ans` é o valor anterior (constante `ans`) e `degrees` indica se as
/// funções trigonométricas trabalham em graus. Retorna uma mensagem de erro
/// clara, em português, quando a expressão é inválida ou o resultado não é
/// um número finito.
pub fn evaluate(input: &str, ans: f64, degrees: bool) -> Result<f64, String> {
    let mut parser = Parser::new(input, ans, degrees)?;
    parser.parse()
}

/// Formata um número para exibição, usando ponto como separador decimal.
///
/// Mantém até 12 algarismos significativos, remove zeros à direita e usa
/// notação científica para valores muito grandes ou muito pequenos.
pub fn format_number(value: f64) -> String {
    if value.is_nan() {
        return "Indefinido".to_string();
    }
    if value.is_infinite() {
        return if value.is_sign_positive() {
            "∞".to_string()
        } else {
            "-∞".to_string()
        };
    }
    if value == 0.0 {
        return "0".to_string();
    }

    let magnitude = value.abs();
    if magnitude >= 1e15 || magnitude < 1e-9 {
        return format_scientific(&format!("{:.9e}", value));
    }

    let digits_before = magnitude.log10().floor() as i32 + 1;
    let decimals = (12 - digits_before).clamp(0, 12) as usize;
    let mut text = format!("{:.*}", decimals, value);

    if text.contains('.') {
        while text.ends_with('0') {
            let _ = text.pop();
        }
        if text.ends_with('.') {
            let _ = text.pop();
        }
    }

    if text == "-0" {
        "0".to_string()
    } else {
        text
    }
}

fn format_scientific(raw: &str) -> String {
    let (mantissa, exponent) = match raw.split_once('e') {
        Some(parts) => parts,
        None => return raw.to_string(),
    };

    let mut mantissa = mantissa.to_string();
    if mantissa.contains('.') {
        while mantissa.ends_with('0') {
            let _ = mantissa.pop();
        }
        if mantissa.ends_with('.') {
            let _ = mantissa.pop();
        }
    }

    let exponent = exponent.parse::<i32>().unwrap_or(0);
    format!("{}e{}", mantissa, exponent)
}

#[derive(Clone, Copy)]
enum TermOp {
    Multiply,
    Divide,
    Implicit,
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    ans: f64,
    degrees: bool,
    depth: usize,
}

impl Parser {
    fn new(input: &str, ans: f64, degrees: bool) -> Result<Self, String> {
        let tokens = tokenize(input)?;
        Ok(Self {
            tokens,
            pos: 0,
            ans,
            degrees,
            depth: 0,
        })
    }

    fn parse(&mut self) -> Result<f64, String> {
        if self.tokens.is_empty() {
            return Err("expressão vazia".to_string());
        }

        let value = self.parse_expr()?;

        if let Some(token) = self.peek() {
            let message = match token {
                Token::RParen => {
                    "parêntese de fechamento ')' sem abertura correspondente".to_string()
                }
                other => format!("conteúdo inesperado perto de {}", token_label(other)),
            };
            return Err(message);
        }

        ensure_finite(value)
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn advance(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.pos).cloned();
        if token.is_some() {
            self.pos += 1;
        }
        token
    }

    fn bump(&mut self) {
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
    }

    fn enter_depth(&mut self) -> Result<(), String> {
        if self.depth >= MAX_DEPTH {
            return Err(format!(
                "expressão aninhada demais (limite de {} níveis)",
                MAX_DEPTH
            ));
        }
        self.depth += 1;
        Ok(())
    }

    fn leave_depth(&mut self) {
        debug_assert!(self.depth > 0);
        self.depth -= 1;
    }

    fn parse_expr(&mut self) -> Result<f64, String> {
        self.enter_depth()?;
        let result = self.parse_expr_inner();
        self.leave_depth();
        result
    }

    fn parse_expr_inner(&mut self) -> Result<f64, String> {
        let mut value = self.parse_term()?;

        loop {
            let operation = match self.peek() {
                Some(Token::Plus) => '+',
                Some(Token::Minus) => '-',
                _ => break,
            };
            self.bump();
            let right = self.parse_term()?;
            value = match operation {
                '+' => value + right,
                _ => value - right,
            };
            value = ensure_finite(value)?;
        }

        Ok(value)
    }

    fn parse_term(&mut self) -> Result<f64, String> {
        let mut value = self.parse_unary()?;

        loop {
            let operation = match self.peek() {
                Some(Token::Star) => Some(TermOp::Multiply),
                Some(Token::Slash) => Some(TermOp::Divide),
                Some(token) if starts_primary(token) => Some(TermOp::Implicit),
                _ => None,
            };

            let operation = match operation {
                Some(operation) => operation,
                None => break,
            };

            match operation {
                TermOp::Multiply => {
                    self.bump();
                    let right = self.parse_unary()?;
                    value = ensure_finite(value * right)?;
                }
                TermOp::Implicit => {
                    let right = self.parse_unary()?;
                    value = ensure_finite(value * right)?;
                }
                TermOp::Divide => {
                    self.bump();
                    let right = self.parse_unary()?;
                    if right == 0.0 {
                        return Err("divisão por zero".to_string());
                    }
                    value = ensure_finite(value / right)?;
                }
            }
        }

        Ok(value)
    }

    fn parse_unary(&mut self) -> Result<f64, String> {
        let mut negative = false;

        loop {
            match self.peek() {
                Some(Token::Plus) => self.bump(),
                Some(Token::Minus) => {
                    self.bump();
                    negative = !negative;
                }
                _ => break,
            }
        }

        let value = self.parse_power()?;
        Ok(if negative { -value } else { value })
    }

    fn parse_power(&mut self) -> Result<f64, String> {
        self.enter_depth()?;
        let result = self.parse_power_inner();
        self.leave_depth();
        result
    }

    fn parse_power_inner(&mut self) -> Result<f64, String> {
        let base = self.parse_postfix()?;

        if matches!(self.peek(), Some(Token::Caret)) {
            self.bump();
            let exponent = self.parse_unary()?;
            return power(base, exponent);
        }

        Ok(base)
    }

    fn parse_postfix(&mut self) -> Result<f64, String> {
        let mut value = self.parse_primary()?;

        loop {
            match self.peek() {
                Some(Token::Bang) => {
                    self.bump();
                    value = factorial(value)?;
                }
                Some(Token::Percent) => {
                    self.bump();
                    value = ensure_finite(value / 100.0)?;
                }
                _ => break,
            }
        }

        Ok(value)
    }

    fn parse_primary(&mut self) -> Result<f64, String> {
        let token = match self.advance() {
            Some(token) => token,
            None => return Err("expressão incompleta".to_string()),
        };

        match token {
            Token::Number(value) => Ok(value),
            Token::LParen => {
                if matches!(self.peek(), Some(Token::RParen)) {
                    return Err("parênteses vazios: falta uma expressão dentro de '()'".to_string());
                }
                let value = self.parse_expr()?;
                if matches!(self.peek(), Some(Token::RParen)) {
                    self.bump();
                    Ok(value)
                } else {
                    Err("parêntese não fechado: falta ')'".to_string())
                }
            }
            Token::Ident(raw) => self.parse_ident(raw),
            Token::RParen => Err("expressão incompleta: ')' inesperado".to_string()),
            other => Err(format!(
                "esperava um número, função ou '('; encontrei {}",
                token_label(&other)
            )),
        }
    }

    fn parse_ident(&mut self, raw: String) -> Result<f64, String> {
        let name = raw.to_ascii_lowercase();
        let has_paren = matches!(self.peek(), Some(Token::LParen));

        if is_function(&name) {
            if !has_paren {
                return Err(format!(
                    "a função '{}' precisa de parênteses, por exemplo {}(...)",
                    name, name
                ));
            }
            self.bump();

            if matches!(self.peek(), Some(Token::RParen)) {
                return Err(format!("função '{}' sem argumento", name));
            }

            let argument = self.parse_expr()?;

            if !matches!(self.peek(), Some(Token::RParen)) {
                return Err(format!("faltou ')' depois do argumento de '{}'", name));
            }
            self.bump();

            return self.apply_function(&name, argument);
        }

        if has_paren {
            return Err(format!("função desconhecida: '{}'", name));
        }

        match name.as_str() {
            "pi" => Ok(PI),
            "ans" => {
                if self.ans.is_finite() {
                    Ok(self.ans)
                } else {
                    Err("valor anterior (ans) inválido".to_string())
                }
            }
            _ => Err(format!("constante desconhecida: '{}'", name)),
        }
    }

    fn apply_function(&self, name: &str, argument: f64) -> Result<f64, String> {
        let value = match name {
            "sin" => snap_tiny(self.to_radians(argument).sin()),
            "cos" => snap_tiny(self.to_radians(argument).cos()),
            "tan" => {
                let radians = self.to_radians(argument);
                if radians.cos().abs() < 1e-12 {
                    return Err("tangente indefinida nesse ângulo".to_string());
                }
                radians.tan()
            }
            "asin" => {
                let value = unit_argument(argument, "asin")?;
                self.from_radians(value.asin())
            }
            "acos" => {
                let value = unit_argument(argument, "acos")?;
                self.from_radians(value.acos())
            }
            "atan" => self.from_radians(argument.atan()),
            "ln" => {
                if argument <= 0.0 {
                    return Err("logaritmo de número não positivo".to_string());
                }
                argument.ln()
            }
            "log" => {
                if argument <= 0.0 {
                    return Err("logaritmo de número não positivo".to_string());
                }
                argument.log10()
            }
            "sqrt" => {
                if argument < 0.0 {
                    if argument > -1e-12 {
                        0.0
                    } else {
                        return Err("raiz quadrada de número negativo".to_string());
                    }
                } else {
                    argument.sqrt()
                }
            }
            "abs" => argument.abs(),
            "exp" => argument.exp(),
            _ => return Err(format!("função desconhecida: '{}'", name)),
        };

        ensure_finite(value)
    }

    fn to_radians(&self, angle: f64) -> f64 {
        if self.degrees {
            angle.to_radians()
        } else {
            angle
        }
    }

    fn from_radians(&self, angle: f64) -> f64 {
        if self.degrees {
            angle.to_degrees()
        } else {
            angle
        }
    }
}

fn starts_primary(token: &Token) -> bool {
    matches!(
        token,
        Token::Number(_) | Token::Ident(_) | Token::LParen
    )
}

fn is_function(name: &str) -> bool {
    matches!(
        name,
        "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "ln" | "log" | "sqrt" | "abs" | "exp"
    )
}

fn ensure_finite(value: f64) -> Result<f64, String> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err("resultado fora do intervalo numérico".to_string())
    }
}

fn snap_tiny(value: f64) -> f64 {
    if value.abs() < 1e-12 {
        0.0
    } else {
        value
    }
}

fn unit_argument(value: f64, name: &str) -> Result<f64, String> {
    if value < -1.0 - 1e-12 || value > 1.0 + 1e-12 {
        Err(format!(
            "{} exige um valor entre -1 e 1 (recebeu {})",
            name, value
        ))
    } else {
        Ok(value.clamp(-1.0, 1.0))
    }
}

fn power(base: f64, exponent: f64) -> Result<f64, String> {
    if base == 0.0 && exponent < 0.0 {
        return Err("divisão por zero na potência".to_string());
    }
    if base < 0.0 && exponent.fract() != 0.0 {
        return Err("potência indefinida: base negativa com expoente não inteiro".to_string());
    }
    ensure_finite(base.powf(exponent))
}

fn factorial(value: f64) -> Result<f64, String> {
    if value < 0.0 || value.fract() != 0.0 {
        return Err("fatorial exige um inteiro não negativo".to_string());
    }
    if value > MAX_FACTORIAL {
        return Err("fatorial grande demais (máximo 170)".to_string());
    }

    let limit = value as u64;
    let mut result = 1.0;
    for factor in 2..=limit {
        result *= factor as f64;
    }
    ensure_finite(result)
}

fn token_label(token: &Token) -> String {
    match token {
        Token::Number(value) => format!("número {}", value),
        Token::Ident(name) => format!("'{}'", name),
        Token::Plus => "'+'".to_string(),
        Token::Minus => "'-'".to_string(),
        Token::Star => "'*'".to_string(),
        Token::Slash => "'/'".to_string(),
        Token::Caret => "'^'".to_string(),
        Token::Bang => "'!'".to_string(),
        Token::Percent => "'%'".to_string(),
        Token::LParen => "'('".to_string(),
        Token::RParen => "')'".to_string(),
    }
}

fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = input.chars().collect();
    if chars.len() > MAX_INPUT_CHARS {
        return Err(format!(
            "expressão longa demais (máximo de {} caracteres)",
            MAX_INPUT_CHARS
        ));
    }

    let mut tokens = Vec::new();
    let mut index = 0;

    while index < chars.len() {
        let current = chars[index];

        if current.is_whitespace() {
            index += 1;
            continue;
        }

        if current.is_ascii_digit() || current == '.' || current == ',' {
            let (value, next) = lex_number(&chars, index)?;
            push_token(&mut tokens, Token::Number(value))?;
            index = next;
            continue;
        }

        match current {
            '+' | '＋' => {
                push_token(&mut tokens, Token::Plus)?;
                index += 1;
            }
            '-' | '−' | '–' | '－' => {
                push_token(&mut tokens, Token::Minus)?;
                index += 1;
            }
            '*' | '×' | '·' | '⋅' => {
                push_token(&mut tokens, Token::Star)?;
                index += 1;
            }
            '/' | '÷' | '∕' | '⁄' => {
                push_token(&mut tokens, Token::Slash)?;
                index += 1;
            }
            '^' => {
                push_token(&mut tokens, Token::Caret)?;
                index += 1;
            }
            '!' => {
                push_token(&mut tokens, Token::Bang)?;
                index += 1;
            }
            '%' => {
                push_token(&mut tokens, Token::Percent)?;
                index += 1;
            }
            '(' => {
                push_token(&mut tokens, Token::LParen)?;
                index += 1;
            }
            ')' => {
                push_token(&mut tokens, Token::RParen)?;
                index += 1;
            }
            'π' | 'Π' => {
                push_token(&mut tokens, Token::Ident("pi".to_string()))?;
                index += 1;
            }
            '²' => {
                push_token(&mut tokens, Token::Caret)?;
                push_token(&mut tokens, Token::Number(2.0))?;
                index += 1;
            }
            '³' => {
                push_token(&mut tokens, Token::Caret)?;
                push_token(&mut tokens, Token::Number(3.0))?;
                index += 1;
            }
            other if other.is_alphabetic() => {
                let start = index;
                while index < chars.len() && chars[index].is_alphabetic() {
                    index += 1;
                }
                let name: String = chars[start..index].iter().copied().collect();
                push_token(&mut tokens, Token::Ident(name))?;
            }
            other => {
                return Err(format!(
                    "caractere inválido '{}' na posição {}",
                    other,
                    index + 1
                ));
            }
        }
    }

    Ok(tokens)
}

fn push_token(tokens: &mut Vec<Token>, token: Token) -> Result<(), String> {
    if tokens.len() >= MAX_TOKENS {
        return Err(format!(
            "expressão longa demais (limite de {} termos)",
            MAX_TOKENS
        ));
    }
    tokens.push(token);
    Ok(())
}

fn lex_number(chars: &[char], start: usize) -> Result<(f64, usize), String> {
    let mut end = start;
    while end < chars.len()
        && (chars[end].is_ascii_digit() || chars[end] == '.' || chars[end] == ',')
    {
        end += 1;
    }

    let raw = &chars[start..end];
    let raw_text: String = raw.iter().copied().collect();

    if raw.is_empty() || !raw.iter().any(|c| c.is_ascii_digit()) {
        return Err("número inválido: falta um dígito antes do separador".to_string());
    }

    let is_separator = |c: char| c == '.' || c == ',';

    for (position, character) in raw.iter().copied().enumerate() {
        if !is_separator(character) {
            continue;
        }
        if position > 0 && is_separator(raw[position - 1]) {
            return Err("número inválido: separadores decimais repetidos".to_string());
        }
        if position + 1 >= raw.len() {
            return Err(format!(
                "número inválido: falta a parte decimal em '{}'",
                raw_text
            ));
        }
        if is_separator(raw[position + 1]) {
            return Err("número inválido: separadores decimais repetidos".to_string());
        }
    }

    let mut separators: Vec<(usize, char)> = Vec::new();
    for (position, character) in raw.iter().copied().enumerate() {
        if is_separator(character) {
            separators.push((position, character));
        }
    }

    let mut normalized = String::new();

    if separators.is_empty() {
        for character in raw {
            normalized.push(*character);
        }
    } else if separators.len() == 1 {
        let (position, _) = separators[0];
        let integer: String = raw[..position]
            .iter()
            .copied()
            .filter(|c| c.is_ascii_digit())
            .collect();
        let fraction: String = raw[position + 1..]
            .iter()
            .copied()
            .filter(|c| c.is_ascii_digit())
            .collect();

        if integer.is_empty() {
            normalized.push('0');
        } else {
            normalized.push_str(&integer);
        }
        normalized.push('.');
        normalized.push_str(&fraction);
    } else {
        let all_same = separators
            .iter()
            .all(|(_, character)| *character == separators[0].1);

        if all_same {
            let kind = separators[0].1;
            let parts: Vec<&str> = raw_text.split(kind).collect();
            if !valid_grouping(&parts) {
                return Err(format!(
                    "número inválido: agrupamento de milhares incorreto em '{}'",
                    raw_text
                ));
            }
            for character in raw {
                if character.is_ascii_digit() {
                    normalized.push(*character);
                }
            }
        } else {
            let (last_position, last_kind) = match separators.last() {
                Some(last) => *last,
                None => return Err("número inválido".to_string()),
            };
            let earlier_kind = separators[0].1;

            if earlier_kind == last_kind
                || separators[..separators.len() - 1]
                    .iter()
                    .any(|(_, character)| *character != earlier_kind)
            {
                return Err("número inválido: mistura de separadores decimais".to_string());
            }

            let integer_text: String = raw[..last_position].iter().copied().collect();
            let parts: Vec<&str> = integer_text.split(earlier_kind).collect();
            if !valid_grouping(&parts) {
                return Err(format!(
                    "número inválido: agrupamento de milhares incorreto em '{}'",
                    raw_text
                ));
            }

            let integer_digits: String = integer_text
                .chars()
                .filter(|c| c.is_ascii_digit())
                .collect();
            let fraction_digits: String = raw[last_position + 1..]
                .iter()
                .copied()
                .filter(|c| c.is_ascii_digit())
                .collect();

            normalized.push_str(&integer_digits);
            normalized.push('.');
            normalized.push_str(&fraction_digits);
        }
    }

    let mut next = end;
    if next < chars.len() && (chars[next] == 'e' || chars[next] == 'E') {
        let mut cursor = next + 1;
        let mut sign: Option<char> = None;

        if cursor < chars.len() && (chars[cursor] == '+' || chars[cursor] == '-' || chars[cursor] == '−')
        {
            sign = Some(if chars[cursor] == '-' || chars[cursor] == '−' {
                '-'
            } else {
                '+'
            });
            cursor += 1;
        }

        let digits_start = cursor;
        while cursor < chars.len() && chars[cursor].is_ascii_digit() {
            cursor += 1;
        }

        if cursor > digits_start {
            normalized.push('e');
            if let Some(sign) = sign {
                normalized.push(sign);
            }
            for character in &chars[digits_start..cursor] {
                normalized.push(*character);
            }
            next = cursor;
        } else if cursor < chars.len() && chars[cursor].is_alphabetic() {
            // Deixa o identificador para o tokenizador (por exemplo, "2exp(3)").
        } else {
            return Err("expoente inválido: falta o número depois de 'e'".to_string());
        }
    }

    let value = normalized
        .parse::<f64>()
        .map_err(|_| format!("número inválido ou grande demais: '{}'", raw_text))?;

    if !value.is_finite() {
        return Err(format!("número grande demais: '{}'", raw_text));
    }

    Ok((value, next))
}

fn valid_grouping(parts: &[&str]) -> bool {
    if parts.is_empty() {
        return false;
    }
    if parts[0].is_empty() || parts[0].len() > 3 {
        return false;
    }
    parts.iter().skip(1).all(|part| part.len() == 3)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(actual: f64, expected: f64) {
        let tolerance = 1e-9 * expected.abs().max(1.0);
        assert!(
            (actual - expected).abs() <= tolerance,
            "esperado {}, obtido {}",
            expected,
            actual
        );
    }

    fn calc(input: &str) -> f64 {
        evaluate(input, 0.0, false).unwrap_or_else(|error| panic!("'{}': {}", input, error))
    }

    fn calc_degrees(input: &str) -> f64 {
        evaluate(input, 0.0, true).unwrap_or_else(|error| panic!("'{}': {}", input, error))
    }

    fn error(input: &str) -> String {
        match evaluate(input, 0.0, false) {
            Ok(value) => panic!("'{}' deveria falhar, mas retornou {}", input, value),
            Err(message) => message,
        }
    }

    #[test]
    fn precedencia_e_agrupamento() {
        approx(calc("2+3*4"), 14.0);
        approx(calc("(2+3)*4"), 20.0);
        approx(calc("10-2-3"), 5.0);
        approx(calc("8/4/2"), 1.0);
        approx(calc("2+3*4-6/3"), 12.0);
    }

    #[test]
    fn decimais_com_ponto_e_virgula() {
        approx(calc("1.5+2,5"), 4.0);
        approx(calc("0,125*8"), 1.0);
        approx(calc(".5+.5"), 1.0);
        approx(calc(",25*4"), 1.0);
        approx(calc("1.234,56"), 1234.56);
        approx(calc("1,234.56"), 1234.56);
        approx(calc("1.234.567"), 1_234_567.0);
        approx(calc("1,5e2"), 150.0);
        approx(calc("2.5e-3"), 0.0025);
    }

    #[test]
    fn sinais_unicode_e_pi() {
        approx(calc("5−3"), 2.0);
        approx(calc("6×7"), 42.0);
        approx(calc("8÷2"), 4.0);
        approx(calc("2·3"), 6.0);
        approx(calc("2π"), 2.0 * PI);
        approx(calc("π"), PI);
        approx(calc("2²"), 4.0);
        approx(calc("2³"), 8.0);
    }

    #[test]
    fn unarios_e_potencias() {
        approx(calc("-2^2"), -4.0);
        approx(calc("(-2)^2"), 4.0);
        approx(calc("2^-2"), 0.25);
        approx(calc("--3"), 3.0);
        approx(calc("+5"), 5.0);
        approx(calc("2^3^2"), 512.0);
        approx(calc("(-2)^3"), -8.0);
    }

    #[test]
    fn fatorial_e_porcentagem() {
        approx(calc("5!"), 120.0);
        approx(calc("0!"), 1.0);
        approx(calc("(2+3)!"), 120.0);
        approx(calc("3!+2"), 8.0);
        approx(calc("5!%"), 1.2);
        approx(calc("50%"), 0.5);
        approx(calc("200*10%"), 20.0);
        approx(calc("3!^2"), 36.0);
    }

    #[test]
    fn funcoes_em_graus() {
        approx(calc_degrees("sin(30)"), 0.5);
        approx(calc_degrees("cos(60)"), 0.5);
        approx(calc_degrees("tan(45)"), 1.0);
        approx(calc_degrees("asin(0.5)"), 30.0);
        approx(calc_degrees("acos(0.5)"), 60.0);
        approx(calc_degrees("atan(1)"), 45.0);
        approx(calc_degrees("sin(30)cos(60)"), 0.25);
        approx(calc_degrees("sin(180)"), 0.0);
        approx(calc_degrees("cos(90)"), 0.0);
    }

    #[test]
    fn funcoes_em_radianos() {
        approx(calc("sin(pi/2)"), 1.0);
        approx(calc("sin(pi)"), 0.0);
        approx(calc("cos(0)"), 1.0);
        approx(calc("atan(1)"), PI / 4.0);
        approx(calc("ln(1)"), 0.0);
        approx(calc("log(1000)"), 3.0);
        approx(calc("sqrt(81)"), 9.0);
        approx(calc("abs(-7)"), 7.0);
        approx(calc("exp(0)"), 1.0);
    }

    #[test]
    fn multiplicacao_implicita() {
        approx(calc("2(3+4)"), 14.0);
        approx(calc("2pi"), 2.0 * PI);
        approx(calc_degrees("3sin(30)"), 1.5);
        approx(calc("(1+1)(2+2)"), 8.0);
        approx(calc("2exp(0)"), 2.0);
    }

    #[test]
    fn ans_funciona() {
        approx(evaluate("ans*2", 21.0, false).expect("ans"), 42.0);
        assert!(evaluate("ans", f64::NAN, false).is_err());
    }

    #[test]
    fn erros_de_sintaxe() {
        assert!(error("").contains("vazia"));
        assert!(error("   ").contains("vazia"));
        assert!(error("1+").contains("incompleta"));
        assert!(error("(1+2").contains("não fechado"));
        assert!(error("1+2)").contains("sem abertura"));
        assert!(error("2$3").contains("caractere inválido"));
        assert!(error("2..3").contains("separadores"));
        assert!(error("1,2,3").contains("número inválido"));
        assert!(error("sin()").contains("sem argumento"));
        assert!(error("foo(2)").contains("função desconhecida"));
        assert!(error("bar").contains("constante desconhecida"));
        assert!(error("sin 30").contains("parênteses"));
    }

    #[test]
    fn erros_matematicos() {
        assert!(error("1/0").contains("divisão por zero"));
        assert!(error("sqrt(-4)").contains("raiz quadrada"));
        assert!(error("ln(0)").contains("logaritmo"));
        assert!(error("log(-1)").contains("logaritmo"));
        assert!(error("asin(2)").contains("entre -1 e 1"));
        assert!(error("acos(-2)").contains("entre -1 e 1"));
        assert!(error("tan(pi/2)").contains("tangente indefinida"));
        assert!(evaluate("tan(90)", 0.0, true)
            .expect_err("tangente em graus")
            .contains("tangente indefinida"));
        assert!(error("0^-1").contains("divisão por zero"));
        assert!(error("(-2)^0.5").contains("potência indefinida"));
        assert!(error("2^1024").contains("intervalo"));
        assert!(error("1e999").contains("grande demais"));
        approx(calc("-1!"), -1.0);
        assert!(error("(-1)!").contains("inteiro não negativo"));
        assert!(error("2.5!").contains("inteiro não negativo"));
        assert!(error("171!").contains("grande demais"));
    }

    #[test]
    fn limites_de_recurso() {
        let deep = format!("{}1{}", "(".repeat(300), ")".repeat(300));
        assert!(evaluate(&deep, 0.0, false)
            .expect_err("profundidade")
            .contains("aninhada demais"));

        let long = "1+".repeat(3000);
        assert!(evaluate(&long, 0.0, false)
            .expect_err("comprimento")
            .contains("longa demais"));

        let many_tokens = "1+".repeat(1100);
        assert!(evaluate(&many_tokens, 0.0, false)
            .expect_err("tokens")
            .contains("termos"));
    }

    #[test]
    fn formatacao_de_numeros() {
        assert_eq!(format_number(42.0), "42");
        assert_eq!(format_number(2.5), "2.5");
        assert_eq!(format_number(-3.25), "-3.25");
        assert_eq!(format_number(0.1 + 0.2), "0.3");
        assert_eq!(format_number(1.0 / 3.0), "0.333333333333");
        assert_eq!(format_number(1_000_000.0), "1000000");
        assert_eq!(format_number(1.5e-10), "1.5e-10");
        assert_eq!(format_number(1.23e20), "1.23e20");
        assert_eq!(format_number(-0.0), "0");
        assert_eq!(format_number(f64::NAN), "Indefinido");
        assert_eq!(format_number(f64::INFINITY), "∞");
        assert_eq!(format_number(f64::NEG_INFINITY), "-∞");
    }

    #[test]
    fn fatorial_no_limite() {
        let value = calc("170!");
        assert!(value.is_finite());
        assert!(value > 1e300);
    }
}
