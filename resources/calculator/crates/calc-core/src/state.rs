//! Estado da calculadora e ações compartilhadas pelas interfaces.
//!
//! Tudo aqui é puro: nada conhece GTK, wgpu, clipboard ou janela. As duas UIs
//! (a GTK de fallback e a de vidro) chamam os mesmos métodos e mostram as
//! mesmas mensagens, então o comportamento não diverge entre elas.
//!
//! A vírgula é o separador decimal da interface; o motor recebe a expressão
//! como foi digitada e já aceita ponto e vírgula. `format_number` devolve
//! ponto; `number_ui` troca o ponto por vírgula na apresentação.

use std::env;
use std::fs;
use std::path::PathBuf;

use crate::engine;

/// Máximo de cálculos guardados no histórico persistente.
pub const MAX_HISTORY: usize = 40;

const FUNCTION_NAMES: [&str; 11] = [
    "asin", "acos", "atan", "sqrt", "exp", "sin", "cos", "tan", "log", "ln", "abs",
];

/// Uma conta do histórico.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Expressão como foi digitada (operadores ASCII internos).
    pub expr: String,
    /// Resultado calculado.
    pub result: f64,
    /// Valor de `ans` antes desta conta (para reproduzir a reutilização).
    pub ans_before: f64,
}

/// O que uma ação pediu para a interface mostrar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Mensagem para o toast, quando houver.
    pub toast: Option<String>,
    /// O histórico persistido mudou (uma conta entrou ou foi limpo).
    pub history_changed: bool,
}

/// Ações da calculadora, independentes de tecla ou botão.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Digit(char),
    Comma,
    Operator(char),
    Clear,
    Backspace,
    Equals,
    Percent,
    Factorial,
    OpenParen,
    CloseParen,
    ToggleSign,
    Token(&'static str),
    Square,
    Inverse,
    MemoryClear,
    MemoryRecall,
    MemoryAdd,
    MemorySubtract,
    MemoryStore,
}

/// Operações de memória (MC, MR, M+, M−, MS).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemOp {
    Clear,
    Recall,
    Add,
    Subtract,
    Store,
}

/// Mapeia um caractere digitado no teclado físico para a ação equivalente do
/// teclado virtual. `None` para caracteres que não são entrada da calculadora.
pub fn act_for_char(character: char) -> Option<Act> {
    match character {
        '0'..='9' => Some(Act::Digit(character)),
        ',' | '.' => Some(Act::Comma),
        '+' | '-' | '*' | '/' | '^' => Some(Act::Operator(character)),
        '%' => Some(Act::Percent),
        '!' => Some(Act::Factorial),
        '(' => Some(Act::OpenParen),
        ')' => Some(Act::CloseParen),
        '=' => Some(Act::Equals),
        _ => None,
    }
}

/// Estado da calculadora: expressão em edição, último resultado, memória,
/// modo de ângulo, histórico e mensagem de erro.
#[derive(Clone, Debug)]
pub struct Calc {
    /// Expressão em edição, no formato interno (operadores ASCII).
    pub expr: String,
    /// Último resultado (`ans`).
    pub ans: f64,
    /// Valor guardado na memória, se houver.
    pub memory: Option<f64>,
    /// `true` para graus, `false` para radianos.
    pub degrees: bool,
    /// A expressão atual é o resultado recém-calculado.
    pub just_evaluated: bool,
    /// Expressão que originou o resultado atual, se veio de um `=`.
    pub last_equation: Option<String>,
    /// Mensagem de erro da última avaliação, se falhou.
    pub error: Option<String>,
    /// Histórico persistente, do mais recente para o mais antigo.
    pub history: Vec<Entry>,
    /// Arquivo do histórico (`$XDG_DATA_HOME/roseus-calculator/history.tsv`).
    /// `None` na calculadora em memória, que nunca lê nem grava disco.
    history_file: Option<PathBuf>,
}

impl Calc {
    /// Cria a calculadora e carrega o histórico persistente do disco.
    pub fn new(degrees: bool) -> Self {
        let path = history_path();
        Self {
            expr: String::new(),
            ans: 0.0,
            memory: None,
            degrees,
            just_evaluated: false,
            last_equation: None,
            error: None,
            history: path.as_deref().map(load_history).unwrap_or_default(),
            history_file: path,
        }
    }

    /// Cria a calculadora sem tocar no disco: histórico vazio e nada é
    /// gravado. Use em testes, capturas e scripts descartáveis.
    pub fn blank(degrees: bool) -> Self {
        Self {
            expr: String::new(),
            ans: 0.0,
            memory: None,
            degrees,
            just_evaluated: false,
            last_equation: None,
            error: None,
            history: Vec::new(),
            history_file: None,
        }
    }

    fn begin_new(&mut self) {
        self.expr.clear();
        self.just_evaluated = false;
        self.last_equation = None;
        self.error = None;
    }

    pub fn digit(&mut self, digit: char) {
        if self.just_evaluated {
            self.begin_new();
        }
        self.error = None;

        if digit != '0' {
            if self.expr == "0" {
                self.expr.clear();
            } else {
                let cut = {
                    let trimmed = self.expr.trim_end();
                    if trimmed.ends_with(" 0") {
                        Some(trimmed.len() - 1)
                    } else {
                        None
                    }
                };
                if let Some(cut) = cut {
                    self.expr.truncate(cut);
                }
            }
        }

        let trimmed = self.expr.trim_end();
        let tail_start = trimmed
            .rfind(|c: char| matches!(c, ' ' | '+' | '*' | '/' | '^' | '(' | ')'))
            .map(|index| index + 1)
            .unwrap_or(0);
        let has_exponent = trimmed[tail_start..]
            .chars()
            .any(|character| character == 'e' || character == 'E');
        if ends_value(&self.expr) && (!last_char_is_digit(&self.expr) || has_exponent) {
            self.expr.push('*');
        }
        self.expr.push(digit);
    }

    pub fn comma(&mut self) {
        if self.just_evaluated {
            self.begin_new();
        }
        self.error = None;

        let trimmed = self.expr.trim_end().to_string();
        if trimmed.is_empty() || last_is_operator(&trimmed) || trimmed.ends_with('(') {
            self.expr.push_str("0.");
            return;
        }
        if trimmed.ends_with(')')
            || trimmed.ends_with('%')
            || trimmed.ends_with('!')
            || trimmed.ends_with("pi")
            || trimmed.ends_with("ans")
        {
            self.expr.push_str("*0.");
            return;
        }
        if current_number(&trimmed).contains('.') {
            return;
        }
        if last_char_is_digit(&trimmed) || trimmed.ends_with('.') {
            self.expr.push('.');
        } else {
            self.expr.push_str("0.");
        }
    }

    pub fn operator(&mut self, op: char) {
        self.error = None;
        self.last_equation = None;
        self.just_evaluated = false;

        let trimmed = self.expr.trim_end().to_string();
        if trimmed.is_empty() {
            if op == '-' {
                self.expr.push('-');
            }
            return;
        }
        if trimmed.ends_with('(') {
            if op == '-' {
                self.expr.push('-');
            }
            return;
        }
        if op == '-' && matches!(trimmed.chars().last(), Some('*') | Some('/') | Some('^')) {
            self.expr.push_str("- ");
            return;
        }

        let kept = trim_trailing_operator(&trimmed);
        if kept == "-" || kept.ends_with("(-") {
            return;
        }
        self.expr.truncate(kept.len());
        self.expr.push(' ');
        self.expr.push(op);
        self.expr.push(' ');
    }

    pub fn backspace(&mut self) {
        if self.just_evaluated {
            self.begin_new();
            return;
        }
        self.error = None;
        self.last_equation = None;

        let mut text = self.expr.trim_end().to_string();
        if text.ends_with("ans") {
            text.truncate(text.len() - 3);
        } else if text.ends_with("pi") {
            text.truncate(text.len() - 2);
        } else {
            text.pop();
            for function in FUNCTION_NAMES {
                if text.ends_with(function) {
                    text.truncate(text.len() - function.len());
                    break;
                }
            }
        }
        while text.ends_with(' ') || text.ends_with('\t') {
            text.pop();
        }
        self.expr = text;
    }

    pub fn clear(&mut self) {
        self.expr.clear();
        self.just_evaluated = false;
        self.last_equation = None;
        self.error = None;
    }

    pub fn insert_token(&mut self, token: &str) {
        if self.just_evaluated {
            self.begin_new();
        }
        self.error = None;
        if ends_value(&self.expr) {
            self.expr.push('*');
        }
        self.expr.push_str(token);
    }

    pub fn insert_number(&mut self, value: f64) {
        if self.just_evaluated {
            self.begin_new();
        }
        self.error = None;
        if ends_value(&self.expr) {
            self.expr.push('*');
        }
        let formatted = engine::format_number(value);
        if formatted.contains('e') || formatted.contains('E') {
            self.expr.push('(');
            self.expr.push_str(&formatted);
            self.expr.push(')');
        } else {
            self.expr.push_str(&formatted);
        }
    }

    pub fn percent(&mut self) {
        if self.just_evaluated {
            self.just_evaluated = false;
            self.last_equation = None;
        }
        self.error = None;
        if ends_value(&self.expr) {
            self.expr.push('%');
        }
    }

    pub fn factorial(&mut self) {
        if self.just_evaluated {
            self.just_evaluated = false;
            self.last_equation = None;
        }
        self.error = None;
        if ends_value(&self.expr) {
            self.expr.push('!');
        }
    }

    pub fn open_paren(&mut self) {
        if self.just_evaluated {
            self.begin_new();
        }
        self.error = None;
        if ends_value(&self.expr) {
            self.expr.push('*');
        }
        self.expr.push('(');
    }

    pub fn close_paren(&mut self) {
        let opens = self.expr.chars().filter(|c| *c == '(').count();
        let closes = self.expr.chars().filter(|c| *c == ')').count();
        if opens > closes && ends_value(&self.expr) {
            self.expr.push(')');
            self.error = None;
        }
    }

    pub fn toggle_sign(&mut self) {
        if self.just_evaluated {
            self.just_evaluated = false;
            self.last_equation = None;
        }
        self.error = None;

        let text = self.expr.trim().to_string();
        if text.is_empty() {
            self.expr.push('-');
            return;
        }
        if last_is_operator(&text) || text.ends_with('(') {
            self.expr.push('-');
            return;
        }
        if text.starts_with("-(") && text.ends_with(')') {
            self.expr = text[2..text.len() - 1].to_string();
            return;
        }
        if text.parse::<f64>().is_ok() {
            if let Some(rest) = text.strip_prefix('-') {
                self.expr = rest.to_string();
            } else {
                self.expr = format!("-{text}");
            }
        } else {
            self.expr = format!("-({text})");
        }
    }

    pub fn square(&mut self) {
        if self.just_evaluated {
            self.just_evaluated = false;
            self.last_equation = None;
        }
        self.error = None;
        if ends_value(&self.expr) {
            self.expr.push_str("^2");
        }
    }

    pub fn inverse(&mut self) {
        if self.just_evaluated {
            self.just_evaluated = false;
            self.last_equation = None;
        }
        self.error = None;
        let text = self.expr.trim().to_string();
        if text.is_empty() {
            self.expr.push_str("1/(");
        } else {
            self.expr = format!("1/({text})");
        }
    }

    /// Resultado da pré-visualização enquanto a expressão é digitada.
    pub fn preview(&self) -> Option<f64> {
        let raw = self.expr.trim();
        if raw.is_empty() || self.just_evaluated {
            return None;
        }
        engine::evaluate(raw, self.ans, self.degrees).ok()
    }

    /// Valor atual para memória e cópia: o `ans` se a expressão está vazia.
    pub fn live_value(&self) -> Option<f64> {
        let raw = self.expr.trim();
        if raw.is_empty() {
            return Some(self.ans);
        }
        engine::evaluate(raw, self.ans, self.degrees).ok()
    }

    pub fn equals(&mut self) -> Result<f64, String> {
        if self.just_evaluated && self.last_equation.is_some() {
            return Ok(self.ans);
        }

        let raw = self.expr.trim().to_string();
        self.error = None;

        if raw.is_empty() {
            self.just_evaluated = true;
            self.last_equation = None;
            self.expr = engine::format_number(self.ans);
            return Ok(self.ans);
        }

        match engine::evaluate(&raw, self.ans, self.degrees) {
            Ok(value) => {
                let ans_before = self.ans;
                self.history.insert(
                    0,
                    Entry {
                        expr: raw.clone(),
                        result: value,
                        ans_before,
                    },
                );
                if self.history.len() > MAX_HISTORY {
                    self.history.truncate(MAX_HISTORY);
                }
                self.save_history();
                self.ans = value;
                self.expr = engine::format_number(value);
                self.just_evaluated = true;
                self.last_equation = Some(raw);
                Ok(value)
            }
            Err(error) => {
                let message = if error.trim().is_empty() {
                    "Expressão inválida".to_string()
                } else {
                    error
                };
                self.error = Some(format!("Erro: {message}"));
                self.just_evaluated = false;
                self.last_equation = None;
                Err(message)
            }
        }
    }

    /// Executa uma ação completa (o que o botão ou a tecla pediu) e devolve
    /// o aviso a mostrar, se houver. É o caminho único das duas UIs.
    pub fn perform(&mut self, act: Act) -> Outcome {
        match act {
            Act::Equals => {
                let mut out = Outcome::default();
                match self.equals() {
                    Ok(_) => out.history_changed = true,
                    Err(_) => out.toast = Some("Não foi possível calcular".to_string()),
                }
                out
            }
            Act::MemoryClear => self.memory_op(MemOp::Clear),
            Act::MemoryRecall => self.memory_op(MemOp::Recall),
            Act::MemoryAdd => self.memory_op(MemOp::Add),
            Act::MemorySubtract => self.memory_op(MemOp::Subtract),
            Act::MemoryStore => self.memory_op(MemOp::Store),
            Act::Digit(digit) => {
                self.digit(digit);
                Outcome::default()
            }
            Act::Comma => {
                self.comma();
                Outcome::default()
            }
            Act::Operator(op) => {
                self.operator(op);
                Outcome::default()
            }
            Act::Clear => {
                self.clear();
                Outcome::default()
            }
            Act::Backspace => {
                self.backspace();
                Outcome::default()
            }
            Act::Percent => {
                self.percent();
                Outcome::default()
            }
            Act::Factorial => {
                self.factorial();
                Outcome::default()
            }
            Act::OpenParen => {
                self.open_paren();
                Outcome::default()
            }
            Act::CloseParen => {
                self.close_paren();
                Outcome::default()
            }
            Act::ToggleSign => {
                self.toggle_sign();
                Outcome::default()
            }
            Act::Token(token) => {
                self.insert_token(token);
                Outcome::default()
            }
            Act::Square => {
                self.square();
                Outcome::default()
            }
            Act::Inverse => {
                self.inverse();
                Outcome::default()
            }
        }
    }

    /// Executa uma operação de memória e devolve o toast correspondente.
    pub fn memory_op(&mut self, op: MemOp) -> Outcome {
        let mut out = Outcome::default();
        match op {
            MemOp::Clear => {
                self.memory = None;
                out.toast = Some("Memória limpa".to_string());
            }
            MemOp::Recall => match self.memory {
                Some(value) => self.insert_number(value),
                None => out.toast = Some("Memória vazia".to_string()),
            },
            MemOp::Store | MemOp::Add | MemOp::Subtract => match self.live_value() {
                Some(value) => {
                    let total = match op {
                        MemOp::Store => {
                            self.memory = Some(value);
                            self.memory
                        }
                        MemOp::Add => {
                            let current = self.memory.unwrap_or(0.0);
                            self.memory = Some(current + value);
                            self.memory
                        }
                        MemOp::Subtract => {
                            let current = self.memory.unwrap_or(0.0);
                            self.memory = Some(current - value);
                            self.memory
                        }
                        MemOp::Clear | MemOp::Recall => None,
                    };
                    if let Some(total) = total {
                        out.toast = Some(format!("Memória: {}", number_ui(total)));
                    }
                }
                None => out.toast = Some("Nada para guardar".to_string()),
            },
        }
        out
    }

    /// Limpa o histórico em memória e no disco.
    pub fn clear_history(&mut self) -> Outcome {
        self.history.clear();
        self.save_history();
        Outcome {
            toast: Some("Histórico limpo".to_string()),
            history_changed: true,
        }
    }

    /// Grava o histórico no arquivo da sessão, quando há um.
    pub fn save_history(&self) {
        let Some(path) = self.history_file.as_deref() else {
            return;
        };
        save_history_at(path, &self.history);
    }

    /// Reaproveita uma conta do histórico: volta a expressão e o `ans` de
    /// antes dela, sem marcar como resultado pronto.
    pub fn restore_history(&mut self, index: usize) -> bool {
        let Some(entry) = self.history.get(index).cloned() else {
            return false;
        };
        self.expr = entry.expr;
        self.ans = entry.ans_before;
        self.just_evaluated = false;
        self.last_equation = None;
        self.error = None;
        true
    }

    /// O que o "Copiar resultado" deve enviar para a área de transferência.
    /// `None` quando não há nada para copiar. O `bool` é `true` quando o texto
    /// é o resultado calculado e `false` quando é a expressão digitada.
    pub fn copy_payload(&self) -> Option<(String, bool)> {
        let value = self.live_value();
        let text = match value {
            Some(value) => number_ui(value),
            None => {
                if self.expr.trim().is_empty() {
                    String::new()
                } else {
                    expr_ui(&self.expr)
                }
            }
        };
        if text.trim().is_empty() {
            None
        } else {
            Some((text, value.is_some()))
        }
    }
}

fn history_path() -> Option<PathBuf> {
    let base = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))?;
    Some(base.join("roseus-calculator").join("history.tsv"))
}

fn load_history(path: &std::path::Path) -> Vec<Entry> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };

    text.lines()
        .take(MAX_HISTORY)
        .filter_map(|line| {
            let mut fields = line.splitn(3, '\t');
            let expr = fields.next()?.trim();
            if expr.is_empty() {
                return None;
            }
            let result = fields.next()?.trim().parse::<f64>().ok()?;
            let ans_before = fields
                .next()
                .and_then(|value| value.trim().parse::<f64>().ok())
                .unwrap_or(0.0);
            Some(Entry {
                expr: expr.to_string(),
                result,
                ans_before,
            })
        })
        .collect()
}

fn save_history_at(path: &std::path::Path, history: &[Entry]) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut text = String::new();
    for entry in history.iter().take(MAX_HISTORY) {
        text.push_str(
            &entry
                .expr
                .replace(|character| matches!(character, '\n' | '\r' | '\t'), " "),
        );
        text.push('\t');
        text.push_str(&engine::format_number(entry.result));
        text.push('\t');
        text.push_str(&engine::format_number(entry.ans_before));
        text.push('\n');
    }
    let _ = fs::write(path, text);
}

fn ends_value(expr: &str) -> bool {
    let trimmed = expr.trim_end();
    if trimmed.is_empty() {
        return false;
    }
    if trimmed.ends_with("pi") || trimmed.ends_with("ans") {
        return true;
    }
    matches!(
        trimmed.chars().last(),
        Some(character) if character.is_ascii_digit()
            || character == ')'
            || character == '%'
            || character == '!'
    )
}

fn last_char_is_digit(expr: &str) -> bool {
    expr.trim_end()
        .chars()
        .last()
        .map(|character| character.is_ascii_digit())
        .unwrap_or(false)
}

fn last_is_operator(expr: &str) -> bool {
    matches!(
        expr.trim_end().chars().last(),
        Some('+') | Some('-') | Some('*') | Some('/') | Some('^')
    )
}

fn trim_trailing_operator(expr: &str) -> &str {
    let trimmed = expr.trim_end();
    if trimmed.len() <= 1 {
        return trimmed;
    }
    if let Some(character) = trimmed.chars().last() {
        if "+-*/^".contains(character) {
            let end = trimmed.len() - character.len_utf8();
            return trimmed[..end].trim_end();
        }
    }
    trimmed
}

fn current_number(expr: &str) -> &str {
    let trimmed = expr.trim_end();
    let mut start = trimmed.len();
    for (index, character) in trimmed.char_indices().rev() {
        if character.is_ascii_digit() || character == '.' {
            start = index;
        } else {
            break;
        }
    }
    &trimmed[start..]
}

fn pretty_expr(expr: &str) -> String {
    expr.replace('*', "×").replace('/', "÷").replace('-', "−")
}

fn ui_number_text(text: &str) -> String {
    text.replace('.', ",")
}

/// Formata uma expressão para a interface (vírgula decimal e sinais Unicode).
pub fn expr_ui(expr: &str) -> String {
    ui_number_text(&pretty_expr(expr))
}

/// Formata um número para a interface, com vírgula decimal.
pub fn number_ui(value: f64) -> String {
    ui_number_text(&engine::format_number(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_calc(degrees: bool) -> Calc {
        // Em memória: nunca lê nem grava o histórico real do usuário.
        Calc::blank(degrees)
    }

    #[test]
    fn digitos_e_comma_montam_a_expressao() {
        let mut c = temp_calc(true);
        for d in ['1', '2'] {
            c.digit(d);
        }
        c.comma();
        c.digit('5');
        assert_eq!(c.expr, "12.5");
        assert_eq!(expr_ui(&c.expr), "12,5");
    }

    #[test]
    fn equals_guarda_no_historico_e_reaproveita() {
        let mut c = temp_calc(true);
        c.digit('2');
        c.operator('+');
        c.digit('3');
        c.operator('*');
        c.digit('4');
        let out = c.perform(Act::Equals);
        assert!(out.history_changed);
        assert_eq!(c.ans, 14.0);
        assert_eq!(entry_text(&c), "14");
        assert_eq!(
            c.history.first().map(|e| e.expr.as_str()),
            Some("2 + 3 * 4")
        );
        assert!(c.restore_history(0));
        assert_eq!(c.expr, "2 + 3 * 4");
        assert_eq!(c.ans, 0.0);
    }

    fn entry_text(c: &Calc) -> String {
        number_ui(c.ans)
    }

    #[test]
    fn erro_vira_toast_e_nao_grava_historico() {
        let mut c = temp_calc(true);
        c.digit('1');
        c.operator('/');
        c.digit('0');
        let out = c.perform(Act::Equals);
        assert_eq!(out.toast.as_deref(), Some("Não foi possível calcular"));
        assert!(!out.history_changed);
        assert!(c.error.as_deref().unwrap_or("").starts_with("Erro:"));
    }

    #[test]
    fn memoria_avisa_em_cada_operacao() {
        let mut c = temp_calc(true);
        c.digit('7');
        let out = c.perform(Act::MemoryStore);
        assert_eq!(out.toast.as_deref(), Some("Memória: 7"));
        assert_eq!(c.memory, Some(7.0));
        let out = c.perform(Act::MemoryAdd);
        assert_eq!(out.toast.as_deref(), Some("Memória: 14"));
        assert_eq!(c.memory, Some(14.0));
        let out = c.perform(Act::MemoryRecall);
        assert_eq!(out.toast, None);
        assert_eq!(c.expr, "7*14");
        let out = c.perform(Act::MemoryClear);
        assert_eq!(out.toast.as_deref(), Some("Memória limpa"));
        assert_eq!(c.memory, None);
        let out = c.perform(Act::MemoryRecall);
        assert_eq!(out.toast.as_deref(), Some("Memória vazia"));
    }

    #[test]
    fn copiar_usa_o_valor_ao_vivo_ou_a_expressao() {
        let mut c = temp_calc(true);
        c.perform(Act::Digit('2'));
        c.perform(Act::Operator('+'));
        c.perform(Act::Digit('3'));
        let (text, is_result) = c.copy_payload().expect("há o que copiar");
        assert_eq!(text, "5");
        assert!(is_result);
        c.perform(Act::Clear);
        c.perform(Act::Digit('9'));
        c.perform(Act::Operator('/'));
        let (text, is_result) = c.copy_payload().expect("expressão copiável");
        assert_eq!(text, "9 ÷ ");
        assert!(!is_result);
        // Expressão vazia copia o último resultado (ans), como antes.
        c.perform(Act::Clear);
        assert_eq!(c.copy_payload(), Some(("0".to_string(), true)));
    }

    #[test]
    fn virgula_e_sinais_unicode_chegam_ao_motor() {
        let mut c = temp_calc(true);
        for ch in "2,5*2".chars() {
            let act = act_for_char(ch).expect("caractere mapeado");
            c.perform(act);
        }
        c.perform(Act::Equals);
        assert_eq!(c.ans, 5.0);
        assert_eq!(expr_ui(&c.history[0].expr), "2,5 × 2");
    }

    #[test]
    fn acoes_do_teclado_virtual() {
        let mut c = temp_calc(false);
        for act in [
            Act::Token("sin("),
            Act::Digit('0'),
            Act::CloseParen,
            Act::Square,
            Act::ToggleSign,
        ] {
            c.perform(act);
        }
        assert_eq!(c.expr, "-(sin(0)^2)");
        c.perform(Act::Inverse);
        assert_eq!(c.expr, "1/(-(sin(0)^2))");
    }

    #[test]
    fn apagar_token_inteiro() {
        let mut c = temp_calc(true);
        c.perform(Act::Token("sqrt("));
        c.perform(Act::Token("pi"));
        c.perform(Act::Backspace);
        assert_eq!(c.expr, "sqrt(");
        c.perform(Act::Backspace);
        assert_eq!(c.expr, "");
    }
}
