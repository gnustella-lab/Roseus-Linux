//! App rust-glass da Calculadora Roseus.
//!
//! A janela e' a mesma calculadora do app GTK (mesmo `Calc` de calc-core:
//! motor, historico, memoria, virgula decimal) redesenhada em Liquid Glass:
//!
//! - fundo ameixa -> rosa (o papel de parede da sessao) para o vidro refratar;
//! - barra superior, corpo (visor + memoria + teclados) e historico como tres
//!   paineis de vidro flutuando sobre o fundo;
//! - visor escuro de encaixe com expressao em JetBrains Mono que encolhe ate
//!   caber, selos DEG/RAD e M, previa do resultado/erro;
//! - 40 teclas (cientifico + basico) como preenchimentos sobre o painel,
//!   com o efeito de pressao do proprio framework (PressEffect);
//! - historico lateral com rolagem virtual (ScrollArea::show_rows), clique
//!   para reutilizar, limpar e animacao de largura em mola;
//! - teclado fisico (digitos, operadores, Enter, Esc, Backspace, Delete),
//!   Ctrl+C copiar, Ctrl+H historico, Ctrl+Q sair, F1 Sobre;
//! - menu no botao de reticencias, toasts e modal Sobre.
//!
//! O desenho usa coordenadas absolutas em pontos a partir de [`compute_layout`]
//! (funcao pura testavel nos tamanhos 1000x540 e 900x500). O protocolo com o
//! launcher (READY/exit 42) esta em `main.rs` e `calc_core::protocol`.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use calc_core::protocol::{LAUNCHER_ENV, READY_LINE};
use calc_core::{APP_NAME, Act, Calc, VERSION, act_for_char, expr_ui, number_ui};
use rust_glass::accessibility::Role;
use rust_glass::context::{Cursor, HostCommand};
use rust_glass::headless::Headless;
use rust_glass::input::Key;
use rust_glass::prelude::*;
use rust_glass::text::{TextLayout, TextStyle, Weight};
use rust_glass::widgets::press::PressEffect;
use rust_glass::widgets::scroll::set_scroll_offset;

use crate::theme;

// ---------------------------------------------------------------------------
// Medidas (pontos) e definicao das teclas
// ---------------------------------------------------------------------------

const MARGIN: f32 = 12.0;
const GAP: f32 = 10.0;
const HEADER_H: f32 = 52.0;
const HISTORY_WIDTH: f32 = 224.0;
const COLUMN_MAX: f32 = 680.0;
const DISPLAY_H: f32 = 112.0;
const MEMORY_H: f32 = 26.0;
const KEY_GAP: f32 = 6.0;
const GRID_GAP: f32 = 10.0;
const HISTORY_ROW_H: f32 = 46.0;

const MEMORY_KEYS: [(&str, Act, &str); 5] = [
    ("MC", Act::MemoryClear, "Limpar memória"),
    ("MR", Act::MemoryRecall, "Inserir o valor da memória"),
    ("M+", Act::MemoryAdd, "Somar à memória"),
    ("M−", Act::MemorySubtract, "Subtrair da memória"),
    ("MS", Act::MemoryStore, "Guardar na memória"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyClass {
    Digit,
    Function,
    Operator,
    Clear,
    Equals,
    Comma,
}

#[derive(Clone, Copy, Debug)]
struct KeyDef {
    label: &'static str,
    act: Act,
    class: KeyClass,
}

const fn key(label: &'static str, act: Act, class: KeyClass) -> KeyDef {
    KeyDef { label, act, class }
}

/// Teclado cientifico em ordem de linha (4 colunas x 5 linhas), igual ao
/// `science_grid` do app GTK.
const SCIENCE_KEYS: [KeyDef; 20] = [
    key("sin", Act::Token("sin("), KeyClass::Function),
    key("cos", Act::Token("cos("), KeyClass::Function),
    key("tan", Act::Token("tan("), KeyClass::Function),
    key("√", Act::Token("sqrt("), KeyClass::Function),
    key("asin", Act::Token("asin("), KeyClass::Function),
    key("acos", Act::Token("acos("), KeyClass::Function),
    key("atan", Act::Token("atan("), KeyClass::Function),
    key("^", Act::Operator('^'), KeyClass::Operator),
    key("ln", Act::Token("ln("), KeyClass::Function),
    key("log", Act::Token("log("), KeyClass::Function),
    key("abs", Act::Token("abs("), KeyClass::Function),
    key("!", Act::Factorial, KeyClass::Function),
    key("π", Act::Token("pi"), KeyClass::Function),
    key("ans", Act::Token("ans"), KeyClass::Function),
    key("(", Act::OpenParen, KeyClass::Operator),
    key(")", Act::CloseParen, KeyClass::Operator),
    key("exp", Act::Token("exp("), KeyClass::Function),
    key("%", Act::Percent, KeyClass::Function),
    key("x²", Act::Square, KeyClass::Function),
    key("1/x", Act::Inverse, KeyClass::Function),
];

/// Teclado basico em ordem de linha (4 colunas x 5 linhas), igual ao
/// `basic_grid` do app GTK.
const BASIC_KEYS: [KeyDef; 20] = [
    key("AC", Act::Clear, KeyClass::Clear),
    key("⌫", Act::Backspace, KeyClass::Function),
    key("%", Act::Percent, KeyClass::Function),
    key("÷", Act::Operator('/'), KeyClass::Operator),
    key("7", Act::Digit('7'), KeyClass::Digit),
    key("8", Act::Digit('8'), KeyClass::Digit),
    key("9", Act::Digit('9'), KeyClass::Digit),
    key("×", Act::Operator('*'), KeyClass::Operator),
    key("4", Act::Digit('4'), KeyClass::Digit),
    key("5", Act::Digit('5'), KeyClass::Digit),
    key("6", Act::Digit('6'), KeyClass::Digit),
    key("−", Act::Operator('-'), KeyClass::Operator),
    key("1", Act::Digit('1'), KeyClass::Digit),
    key("2", Act::Digit('2'), KeyClass::Digit),
    key("3", Act::Digit('3'), KeyClass::Digit),
    key("+", Act::Operator('+'), KeyClass::Operator),
    key("±", Act::ToggleSign, KeyClass::Function),
    key("0", Act::Digit('0'), KeyClass::Digit),
    key(",", Act::Comma, KeyClass::Comma),
    key("=", Act::Equals, KeyClass::Equals),
];

fn key_tooltip(label: &str) -> Option<&'static str> {
    match label {
        "AC" => Some("Limpar a expressão"),
        "⌫" => Some("Apagar o último caractere"),
        "±" => Some("Trocar o sinal"),
        "%" => Some("Porcentagem"),
        "!" => Some("Fatorial"),
        "^" => Some("Potência"),
        "√" => Some("Raiz quadrada"),
        "π" => Some("Constante pi"),
        "ans" => Some("Último resultado"),
        "exp" => Some("Exponencial"),
        "x²" => Some("Elevar ao quadrado"),
        "1/x" => Some("Inverso"),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Layout puro (testavel sem GPU)
// ---------------------------------------------------------------------------

/// Retangulos da janela em pontos. `history` e' vazio (largura 0) quando o
/// painel esta' oculto; `science` e' `Rect::NOTHING` quando o modo cientifico
/// esta' desligado (o basico entao ocupa a coluna toda).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Layout {
    pub header: Rect,
    pub history: Rect,
    pub main: Rect,
    pub display: Rect,
    pub memory: Rect,
    pub science: Rect,
    pub basic: Rect,
}

/// Calcula o layout a partir do tamanho da janela, da largura (animada) do
/// historico e do modo cientifico. Nao depende de estado global.
pub(crate) fn compute_layout(screen: Rect, history_width: f32, show_science: bool) -> Layout {
    let margin = MARGIN;
    let gap = GAP;
    let header = Rect::from_min_size(
        vec2(screen.min.x + margin, screen.min.y + margin),
        vec2((screen.width() - margin * 2.0).max(200.0), HEADER_H),
    );
    let top = header.max.y + gap;
    let content_h = (screen.max.y - margin - top).max(160.0);
    let hist_w = history_width.clamp(0.0, 260.0);
    let history = Rect::from_min_size(vec2(header.min.x, top), vec2(hist_w, content_h));
    let main_x = if hist_w > 0.0 {
        header.min.x + hist_w + gap
    } else {
        header.min.x
    };
    let main_w = (header.max.x - main_x).max(200.0);
    let main = Rect::from_min_size(vec2(main_x, top), vec2(main_w, content_h));

    // Coluna interna do corpo, centralizada e limitada a COLUMN_MAX pontos.
    let inner = main.shrink(14.0);
    let col_w = inner.width().min(COLUMN_MAX).max(100.0);
    let col_x = inner.min.x + (inner.width() - col_w) * 0.5;
    let display = Rect::from_min_size(vec2(col_x, inner.min.y), vec2(col_w, DISPLAY_H));
    let memory = Rect::from_min_size(vec2(col_x, display.max.y + 8.0), vec2(col_w, MEMORY_H));
    let key_top = memory.max.y + 8.0;
    let key_h = (inner.max.y - key_top).max(80.0);
    let (science, basic) = if show_science {
        let grid_w = ((col_w - GRID_GAP) * 0.5).max(80.0);
        (
            Rect::from_min_size(vec2(col_x, key_top), vec2(grid_w, key_h)),
            Rect::from_min_size(
                vec2(col_x + grid_w + GRID_GAP, key_top),
                vec2(grid_w, key_h),
            ),
        )
    } else {
        (
            Rect::NOTHING,
            Rect::from_min_size(vec2(col_x, key_top), vec2(col_w, key_h)),
        )
    };

    Layout {
        header,
        history,
        main,
        display,
        memory,
        science,
        basic,
    }
}

/// Celula `index` (ordem de linha) de uma grade 4x5 dentro de `area`.
fn grid_cell(area: Rect, index: usize) -> Rect {
    let cols = 4usize;
    let rows = 5usize;
    let cw = ((area.width() - KEY_GAP * (cols as f32 - 1.0)) / cols as f32).max(10.0);
    let ch = ((area.height() - KEY_GAP * (rows as f32 - 1.0)) / rows as f32).max(10.0);
    let col = index % cols;
    let row = index / cols;
    Rect::from_min_size(
        vec2(
            area.min.x + col as f32 * (cw + KEY_GAP),
            area.min.y + row as f32 * (ch + KEY_GAP),
        ),
        vec2(cw, ch),
    )
}

// ---------------------------------------------------------------------------
// Texto que encolhe/corta para caber
// ---------------------------------------------------------------------------

/// Estrategia de ajuste quando o texto nao cabe no tamanho minimo.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cut {
    /// Mantem o inicio e corta o fim com "…" (dicas, historico).
    End,
    /// Mantem o fim e corta o inicio com "…" (visor de expressao).
    Start,
}

/// Mede `text` com o maior tamanho de `max_size` ate' `min_size` que cabe em
/// `max_width`. Se nem no minimo couber, corta no lado indicado por `cut`.
#[allow(clippy::too_many_arguments)]
fn fit_text(
    ui: &mut Ui,
    text: &str,
    max_width: f32,
    max_size: f32,
    min_size: f32,
    weight: Weight,
    mono: bool,
    cut: Cut,
) -> Rc<TextLayout> {
    let style = |size: f32| {
        let mut st = TextStyle::new(size).weight(weight);
        st.mono = mono;
        st
    };
    if text.is_empty() {
        return ui.layout_text("", &style(min_size));
    }
    let full = ui.layout_text(text, &style(max_size));
    if full.size.x <= max_width {
        return full;
    }
    let mut size = max_size - 1.0;
    while size >= min_size {
        let l = ui.layout_text(text, &style(size));
        if l.size.x <= max_width {
            return l;
        }
        size -= 1.0;
    }
    let chars: Vec<char> = text.chars().collect();
    let min_style = style(min_size);
    for keep in (1..chars.len()).rev() {
        let piece = match cut {
            Cut::Start => {
                let tail: String = chars[chars.len() - keep..].iter().collect();
                format!("…{tail}")
            }
            Cut::End => {
                let head: String = chars[..keep].iter().collect();
                format!("{head}…")
            }
        };
        let l = ui.layout_text(&piece, &min_style);
        if l.size.x <= max_width {
            return l;
        }
    }
    ui.layout_text("…", &min_style)
}

// ---------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuAction {
    Copy,
    ClearHistory,
    About,
    Quit,
}

/// Estado da janela: o `Calc` compartilhado com o app GTK mais o estado so'
/// da UI de vidro (paineis visiveis, modal, menu).
pub struct Calculator {
    calc: Calc,
    show_history: bool,
    show_science: bool,
    about_open: bool,
    menu_id: Option<Id>,
    /// Imprime READY no primeiro quadro (protocolo com o launcher).
    announce_ready: bool,
    /// Vira `true` no primeiro `update`: sinal de que janela e GPU existem.
    ready: Arc<AtomicBool>,
    announced: bool,
    /// Chave da conta no topo do historico, para rolar para o topo quando
    /// entra uma conta nova (como o rebuild do app GTK).
    history_top: Option<(String, f64)>,
}

impl Calculator {
    /// Janela normal: carrega o historico do disco e imprime READY se o
    /// launcher pediu (variavel `LAUNCHER_ENV` no ambiente).
    pub fn new(degrees: bool, ready: Arc<AtomicBool>) -> Self {
        Self {
            calc: Calc::new(degrees),
            show_history: true,
            show_science: true,
            about_open: false,
            menu_id: None,
            announce_ready: std::env::var_os(LAUNCHER_ENV).is_some(),
            ready,
            announced: false,
            history_top: None,
        }
    }

    /// Sem disco e sem READY: para testes de lógica sem GPU.
    #[cfg(test)]
    pub fn headless(degrees: bool) -> Self {
        Self::with_calc(Calc::blank(degrees))
    }

    fn with_calc(calc: Calc) -> Self {
        Self {
            calc,
            show_history: true,
            show_science: true,
            about_open: false,
            menu_id: None,
            announce_ready: false,
            ready: Arc::new(AtomicBool::new(false)),
            announced: false,
            history_top: None,
        }
    }

    // ----- ações -----

    fn apply_act(&mut self, ctx: &mut Context, act: Act) {
        let outcome = self.calc.perform(act);
        if let Some(message) = outcome.toast {
            ctx.toast(None, message);
        }
    }

    fn copy_to_clipboard(&mut self, ctx: &mut Context) {
        match self.calc.copy_payload() {
            Some((text, is_result)) => {
                ctx.copy_text(text);
                ctx.toast(
                    None,
                    if is_result {
                        "Resultado copiado"
                    } else {
                        "Expressão copiada"
                    },
                );
            }
            None => ctx.toast(None, "Nada para copiar"),
        }
    }

    // ----- teclado global -----

    fn handle_input(&mut self, ctx: &mut Context) {
        // Com o Sobre aberto o modal e' quem consome Escape; o teclado da
        // calculadora fica bloqueado atras dele. Ctrl+Q continua valendo.
        if self.about_open {
            if ctx.input.modifiers.command && ctx.input.take_key(Key::Char('q')) {
                ctx.host_commands.push(HostCommand::Close);
            }
            return;
        }

        // Ctrl/Command: atalhos, nada de caracteres na expressao (o Ctrl+V
        // vira Event::Paste no texto, que fica ignorado aqui).
        if ctx.input.modifiers.command {
            if ctx.input.take_key(Key::Char('c')) {
                self.copy_to_clipboard(ctx);
            }
            if ctx.input.take_key(Key::Char('q')) {
                ctx.host_commands.push(HostCommand::Close);
            }
            if ctx.input.take_key(Key::Char('h')) {
                self.show_history = !self.show_history;
            }
            return;
        }

        // F1 abre o Sobre (variante Key::F1 adicionada pelo patch do vendor;
        // ver vendor/PATCHES.md).
        if ctx.input.take_key(Key::F1) {
            self.about_open = true;
            return;
        }

        // Com o menu aberto, Escape e clique sao do popup; o teclado nao
        // digita na calculadora enquanto ele esta' na frente.
        let menu_open = self.menu_id.is_some_and(|id| ctx.popup_open(id));
        if menu_open {
            return;
        }

        // Caracteres primeiro (digitos/operadores tambem chegam por
        // Event::Text), depois as teclas de controle: se o usuario digitar e
        // apertar Enter no mesmo lote de eventos, a conta e' avaliada.
        let text = std::mem::take(&mut ctx.input.text);
        for ch in text.chars() {
            if let Some(act) = act_for_char(ch) {
                self.apply_act(ctx, act);
            }
        }
        if ctx.input.take_key(Key::Delete) {
            self.apply_act(ctx, Act::Clear);
        }
        if ctx.input.take_key(Key::Escape) {
            self.apply_act(ctx, Act::Clear);
        }
        if ctx.input.take_key(Key::Backspace) {
            self.apply_act(ctx, Act::Backspace);
        }
        if ctx.input.take_key(Key::Enter) {
            self.apply_act(ctx, Act::Equals);
        }
    }

    // ----- fundo -----

    fn paint_background(ctx: &mut Context) {
        let screen = ctx.screen;
        let w = screen.width().max(1.0);
        let h = screen.height().max(1.0);
        let full = screen.expand(64.0);
        let top_right = Rect::from_center_size(
            vec2(screen.max.x - w * 0.05, screen.min.y + h * 0.10),
            vec2(w * 0.64, h * 0.74),
        );
        let bottom_left = Rect::from_center_size(
            vec2(screen.min.x + w * 0.12, screen.max.y - h * 0.06),
            vec2(w * 0.60, h * 0.68),
        );
        let center = Rect::from_center_size(
            vec2(screen.center().x - w * 0.08, screen.center().y + h * 0.06),
            vec2(w * 0.42, h * 0.55),
        );
        let mut p = ctx.background();
        // Tres camadas nas cores da Roseus (ameixa, rosa profundo, rosa luz):
        // o suficiente para o vidro ter o que refratar sem virar arco-iris.
        // As petalas sao `shadow` (retangulo arredondado com borda bem
        // desfocada): ficam brilhos suaves atras do vidro, sem aresta reta
        // aparecendo entre uma camada e outra.
        p.gradient(full, 0.0, theme::PLUM_DARK, theme::PLUM, vec2(0.35, 1.0));
        p.shadow(
            top_right,
            Corner::Radius(240.0),
            90.0,
            theme::ROSE_DEEP.alpha(0.80),
        );
        p.shadow(
            bottom_left,
            Corner::Radius(240.0),
            80.0,
            theme::ROSE.alpha(0.52),
        );
        p.shadow(
            center,
            Corner::Radius(180.0),
            70.0,
            theme::ROSE_LIGHT.alpha(0.20),
        );
    }

    // ----- painel do historico -----

    fn show_history_panel(&mut self, ctx: &mut Context, area: Rect) {
        Panel::new("history", area)
            .corner(24.0)
            .padding(0.0)
            .show(ctx, |ui| {
                let inner = ui.max_rect;
                if inner.width() < 120.0 {
                    return;
                }
                let pad = 12.0;

                // Cabecalho: titulo + lixeira.
                let head = Rect::from_min_size(
                    vec2(inner.min.x + pad, inner.min.y + 10.0),
                    vec2(inner.width() - pad * 2.0, 36.0),
                );
                let title_st = TextStyle::new(15.0).weight(Weight::Semibold);
                let ltitle = ui.layout_text("Histórico", &title_st);
                {
                    let mut p = ui.painter();
                    p.text(
                        vec2(head.min.x, head.center().y - ltitle.size.y * 0.5),
                        &ltitle,
                        theme::TEXT,
                    );
                }
                let trash_rect = Rect::from_center_size(
                    vec2(head.max.x - 15.64, head.center().y),
                    Vec2::splat(30.0),
                );
                let cleared = ui.in_rect("hist-clear", trash_rect, |ui| {
                    let r = ui.add(Button::icon_only(Icon::Trash).small().plain());
                    ui.ctx.access_label(r.id, "Limpar histórico");
                    r.on_hover_text(ui, "Limpar histórico").clicked
                });
                if cleared {
                    let outcome = self.calc.clear_history();
                    if let Some(message) = outcome.toast {
                        ui.ctx.toast(None, message);
                    }
                }

                // Separador, dica do rodape e area de rolagem.
                let sep_y = head.max.y + 6.0;
                let hint_y = inner.max.y - 24.0;
                let hint_st = TextStyle::new(10.0);
                let lhint = ui.layout_text("Clique para reutilizar", &hint_st);
                {
                    let mut p = ui.painter();
                    p.fill(
                        Rect::from_min_size(
                            vec2(inner.min.x + pad, sep_y),
                            vec2(inner.width() - pad * 2.0, 1.0),
                        ),
                        0.0,
                        Color::white(0.07),
                    );
                    p.text(vec2(inner.min.x + pad, hint_y), &lhint, theme::TEXT_4);
                }
                let scroll = Rect {
                    min: vec2(inner.min.x + pad - 4.0, sep_y + 8.0),
                    max: vec2(inner.max.x - 6.0, hint_y - 8.0),
                };
                let history = self.calc.history.clone();

                if history.is_empty() {
                    let cx = inner.center().x;
                    let cy = inner.center().y;
                    let t1_st = TextStyle::new(13.0).weight(Weight::Semibold);
                    let l1 = ui.layout_text("Sem cálculos", &t1_st);
                    let mut t2_st = TextStyle::new(11.0);
                    t2_st.align = TextAlign::Center;
                    let l2 = ui.layout_text(
                        "Os cálculos aparecem aqui\npara serem reutilizados.",
                        &t2_st,
                    );
                    let mut p = ui.painter();
                    p.icon(
                        vec2(cx, cy - 46.0),
                        28.0,
                        Icon::Layers,
                        theme::TEXT_3.alpha(0.75),
                    );
                    p.text(vec2(cx - l1.size.x * 0.5, cy - 22.0), &l1, theme::TEXT_2);
                    p.text(vec2(cx - l2.size.x * 0.5, cy + 2.0), &l2, theme::TEXT_3);
                    return;
                }

                let top = history.first().map(|e| (e.expr.clone(), e.result));
                let reset = top != self.history_top;
                self.history_top = top;
                let mut restore = None;
                ui.spacing = 2.0;
                ui.in_rect("hist-scroll", scroll, |ui| {
                    if reset {
                        set_scroll_offset(ui, "history", Vec2::ZERO);
                    }
                    ScrollArea::new()
                        .id("history")
                        .height(scroll.height())
                        .bar_inset(0.0)
                        .show_rows(ui, HISTORY_ROW_H, history.len(), |ui, rows| {
                            for index in rows {
                                let entry = &history[index];
                                let row = ui.allocate(vec2(ui.max_rect.width(), HISTORY_ROW_H));
                                let id = Id::new(("hist-row", index));
                                let r = ui.interact(id, row, Sense::Click);
                                let expr_text = expr_ui(&entry.expr);
                                let result_text = format!("= {}", number_ui(entry.result));
                                if let Some(n) = ui.access(id, Role::ListItem, row) {
                                    n.label(format!("{expr_text} = {}", number_ui(entry.result)));
                                }
                                if r.hovered {
                                    ui.ctx.cursor = Cursor::Pointer;
                                }
                                let h = ui.ctx.animate_bool(id, r.hovered, Tuning::SNAP);
                                let le = fit_text(
                                    ui,
                                    &expr_text,
                                    row.width() - 16.0,
                                    11.5,
                                    9.0,
                                    Weight::Regular,
                                    true,
                                    Cut::End,
                                );
                                let lr = fit_text(
                                    ui,
                                    &result_text,
                                    row.width() - 16.0,
                                    13.5,
                                    10.0,
                                    Weight::Semibold,
                                    true,
                                    Cut::End,
                                );
                                {
                                    let mut p = ui.painter();
                                    p.fill(row, Corner::Radius(9.0), theme::ROSE.alpha(0.09 * h));
                                    p.text(
                                        vec2(row.min.x + 8.0, row.min.y + 5.0),
                                        &le,
                                        theme::TEXT_2,
                                    );
                                    p.text(
                                        vec2(row.min.x + 8.0, row.min.y + 22.0),
                                        &lr,
                                        theme::ROSE_SOFT,
                                    );
                                }
                                if r.hovered {
                                    tooltip(ui.ctx, id, row, &expr_text);
                                }
                                if r.clicked {
                                    restore = Some(index);
                                }
                            }
                        });
                });
                if let Some(index) = restore {
                    self.calc.restore_history(index);
                }
            });
    }

    // ----- barra superior -----

    fn show_header(&mut self, ctx: &mut Context, rect: Rect) {
        Panel::new("header", rect)
            .corner(20.0)
            .padding(8.0)
            .show(ctx, |ui| {
                let inner = ui.max_rect;

                // Marca: "r" rosa sem ponto + nome + versao.
                let mark_st = TextStyle::new(26.0).weight(Weight::Bold);
                let lmark = ui.layout_text("r", &mark_st);
                let name_st = TextStyle::new(14.0).weight(Weight::Semibold);
                let lname = ui.layout_text(APP_NAME, &name_st);
                let sub = format!("Roseus Linux v{VERSION}");
                let sub_st = TextStyle::new(10.0);
                let lsub = ui.layout_text(&sub, &sub_st);
                {
                    let mut p = ui.painter();
                    let cy = inner.center().y;
                    p.text(
                        vec2(inner.min.x + 4.0, cy - lmark.size.y * 0.5 + 1.0),
                        &lmark,
                        theme::ROSE,
                    );
                    let x = inner.min.x + 4.0 + lmark.size.x + 9.0;
                    let total_h = lname.size.y + lsub.size.y - 2.0;
                    let top = cy - total_h * 0.5;
                    p.text(vec2(x, top), &lname, theme::TEXT);
                    p.text(vec2(x, top + lname.size.y - 2.0), &lsub, theme::TEXT_3);
                }

                // Acoes a direita: fx, historico, copiar, menu.
                ui.horizontal_right(|ui| {
                    ui.spacing = 6.0;
                    if ui
                        .add(Button::new("fx").small().selected(self.show_science))
                        .on_hover_text(ui, "Modo científico")
                        .clicked()
                    {
                        self.show_science = !self.show_science;
                    }
                    let r = ui.add(Button::icon_only(Icon::Layers).selected(self.show_history));
                    ui.ctx.access_label(r.id, "Histórico (Ctrl+H)");
                    if r.on_hover_text(ui, "Histórico (Ctrl+H)").clicked() {
                        self.show_history = !self.show_history;
                    }
                    let r = ui.add(Button::icon_only(Icon::Copy));
                    ui.ctx.access_label(r.id, "Copiar resultado");
                    if r.on_hover_text(ui, "Copiar resultado (Ctrl+C)").clicked() {
                        self.copy_to_clipboard(ui.ctx);
                    }

                    let mut action = None;
                    let menu = MenuButton::new("")
                        .icon(Icon::Ellipsis)
                        .menu_width(240.0)
                        .show(ui, |ui| {
                            if ui
                                .add(
                                    MenuItem::new("Copiar resultado")
                                        .icon(Icon::Copy)
                                        .shortcut("Ctrl+C"),
                                )
                                .clicked()
                            {
                                action = Some(MenuAction::Copy);
                            }
                            if ui
                                .add(MenuItem::new("Limpar histórico").icon(Icon::Trash))
                                .clicked()
                            {
                                action = Some(MenuAction::ClearHistory);
                            }
                            if ui
                                .add(
                                    MenuItem::new("Sobre a Calculadora")
                                        .icon(Icon::Info)
                                        .shortcut("F1"),
                                )
                                .clicked()
                            {
                                action = Some(MenuAction::About);
                            }
                            ui.separator();
                            if ui
                                .add(MenuItem::new("Sair").icon(Icon::Close).shortcut("Ctrl+Q"))
                                .clicked()
                            {
                                action = Some(MenuAction::Quit);
                            }
                        })
                        .on_hover_text(ui, "Menu");
                    ui.ctx.access_label(menu.id, "Menu");
                    self.menu_id = Some(menu.id);
                    if let Some(action) = action {
                        ui.ctx.set_popup(menu.id, false);
                        match action {
                            MenuAction::Copy => self.copy_to_clipboard(ui.ctx),
                            MenuAction::ClearHistory => {
                                let outcome = self.calc.clear_history();
                                if let Some(message) = outcome.toast {
                                    ui.ctx.toast(None, message);
                                }
                            }
                            MenuAction::About => self.about_open = true,
                            MenuAction::Quit => ui.ctx.host_commands.push(HostCommand::Close),
                        }
                    }
                });
            });
    }

    // ----- corpo: visor, memoria e teclados -----

    fn show_body(&mut self, ctx: &mut Context, layout: &Layout) {
        Panel::new("calc-body", layout.main)
            .corner(26.0)
            .padding(0.0)
            .show(ctx, |ui| {
                self.draw_display(ui, layout.display);
                self.draw_memory_row(ui, layout.memory);
                if layout.science.is_positive() {
                    self.draw_grid(ui, layout.science, &SCIENCE_KEYS, "sci");
                }
                self.draw_grid(ui, layout.basic, &BASIC_KEYS, "basic");
            });
    }

    fn draw_display(&mut self, ui: &mut Ui, area: Rect) {
        // Cartao escuro de encaixe no vidro (mesmo gradiente do app GTK).
        {
            let mut p = ui.painter();
            p.gradient(
                area,
                Corner::Radius(16.0),
                theme::BG_DISPLAY_TOP,
                theme::BG_DISPLAY_BOTTOM,
                vec2(0.35, 1.0),
            );
            p.stroke(area, Corner::Radius(16.0), 1.0, theme::ROSE.alpha(0.22));
        }

        // Selo DEG/RAD (clique alterna o modo de angulo).
        let badge =
            Rect::from_min_size(vec2(area.min.x + 12.0, area.min.y + 10.0), vec2(44.0, 20.0));
        let id = Id::new("deg-badge");
        let r = ui.interact(id, badge, Sense::Click);
        let degrees = self.calc.degrees;
        let deg_tip = if degrees {
            "Ângulo em graus (clique para radianos)"
        } else {
            "Ângulo em radianos (clique para graus)"
        };
        if let Some(n) = ui.access(id, Role::Button, badge) {
            n.label(deg_tip);
        }
        if r.hovered {
            ui.ctx.cursor = Cursor::Pointer;
        }
        let h = ui.ctx.animate_bool(id, r.hovered, Tuning::SNAP);
        let deg_st = TextStyle::new(10.0).weight(Weight::Bold).mono();
        let ldeg = ui.layout_text(if degrees { "DEG" } else { "RAD" }, &deg_st);
        {
            let mut p = ui.painter();
            p.fill(badge, Corner::Capsule, theme::ROSE.alpha(0.18 + 0.08 * h));
            p.stroke(badge, Corner::Capsule, 1.0, theme::ROSE.alpha(0.48));
            p.text_centered(badge, &ldeg, theme::ROSE_SOFT, 1.0);
        }
        if r.hovered {
            tooltip(ui.ctx, id, badge, deg_tip);
        }
        if r.clicked {
            self.calc.degrees = !degrees;
        }

        // Selo M quando a memoria tem valor.
        if let Some(memory) = self.calc.memory {
            let mem_rect =
                Rect::from_min_size(vec2(badge.max.x + 6.0, badge.min.y), vec2(24.0, 20.0));
            let mem_st = TextStyle::new(10.0).weight(Weight::Bold).mono();
            let lmem = ui.layout_text("M", &mem_st);
            {
                let mut p = ui.painter();
                p.fill(mem_rect, Corner::Capsule, theme::ROSE.alpha(0.16));
                p.text_centered(mem_rect, &lmem, theme::ROSE_SOFT, 1.0);
            }
            let tip = format!("Memória: {}", number_ui(memory));
            if ui.ctx.input.pointer.is_some_and(|p| mem_rect.contains(p)) {
                tooltip(ui.ctx, Id::new("mem-badge"), mem_rect, &tip);
            }
        }

        // Legenda "EXPRESSAO" e textos do visor.
        let inner_left = area.min.x + 14.0;
        let inner_right = area.max.x - 14.0;
        let width = (inner_right - inner_left).max(40.0);
        let caption_st = TextStyle::new(9.5).weight(Weight::Bold);
        let lcaption = ui.layout_text("EXPRESSÃO", &caption_st);
        let caption_x = inner_right - lcaption.size.x;
        let caption_y = area.min.y + 10.0 + (20.0 - lcaption.size.y) * 0.5;

        let expr_rect = Rect {
            min: vec2(inner_left, area.min.y + 33.0),
            max: vec2(inner_right, area.min.y + 71.0),
        };
        let expr_text = if self.calc.expr.trim().is_empty() {
            "0".to_string()
        } else {
            expr_ui(&self.calc.expr)
        };
        let lexpr = fit_text(
            ui,
            &expr_text,
            width,
            28.0,
            14.0,
            Weight::Semibold,
            true,
            Cut::Start,
        );

        let preview = if let Some(error) = self.calc.error.as_deref() {
            (error.to_string(), theme::CORAL)
        } else if self.calc.just_evaluated {
            match self.calc.last_equation.as_deref() {
                Some(equation) => (format!("{} =", expr_ui(equation)), theme::TEXT_2),
                None => ("Resultado".to_string(), theme::TEXT_2),
            }
        } else if self.calc.expr.trim().is_empty() {
            (
                "Use o teclado ou digite uma expressão".to_string(),
                theme::TEXT_3,
            )
        } else if let Some(value) = self.calc.preview() {
            (format!("= {}", number_ui(value)), theme::ROSE_SOFT)
        } else {
            (String::new(), theme::TEXT_3)
        };
        let lpreview = fit_text(
            ui,
            &preview.0,
            width,
            13.0,
            10.0,
            Weight::Regular,
            true,
            Cut::End,
        );

        let mut p = ui.painter();
        p.text(vec2(caption_x, caption_y), &lcaption, theme::TEXT_3);
        let expr_x = inner_right - lexpr.size.x;
        let expr_y = expr_rect.min.y + ((expr_rect.height() - lexpr.size.y) * 0.5).max(0.0);
        p.text(vec2(expr_x, expr_y), &lexpr, theme::TEXT);
        if !preview.0.is_empty() {
            let preview_rect = Rect {
                min: vec2(inner_left, area.min.y + 74.0),
                max: vec2(inner_right, area.min.y + 98.0),
            };
            let preview_x = inner_right - lpreview.size.x;
            let preview_y =
                preview_rect.min.y + ((preview_rect.height() - lpreview.size.y) * 0.5).max(0.0);
            p.text(vec2(preview_x, preview_y), &lpreview, preview.1);
        }
    }

    fn draw_memory_row(&mut self, ui: &mut Ui, area: Rect) {
        let cell_w = area.width() / MEMORY_KEYS.len() as f32;
        for (i, (label, act, tip)) in MEMORY_KEYS.iter().enumerate() {
            let cell = Rect::from_min_size(
                vec2(area.min.x + cell_w * i as f32 + 2.0, area.min.y),
                vec2(cell_w - 4.0, area.height()),
            );
            let id = Id::new(("mem-key", i));
            let r = ui.interact(id, cell, Sense::Click);
            if let Some(n) = ui.access(id, Role::Button, cell) {
                n.label(*tip);
            }
            if r.hovered {
                ui.ctx.cursor = Cursor::Pointer;
            }
            let h = ui.ctx.animate_bool(id, r.hovered, Tuning::SNAP);
            let st = TextStyle::new(10.5).weight(Weight::Bold).mono();
            let l = ui.layout_text(label, &st);
            {
                let mut p = ui.painter();
                p.fill(cell, Corner::Radius(7.0), theme::ROSE.alpha(0.12 * h));
                p.text_centered(cell, &l, theme::TEXT_3.lerp(theme::ROSE_SOFT, h), 1.0);
            }
            if r.hovered {
                tooltip(ui.ctx, id, cell, tip);
            }
            if r.clicked {
                self.apply_act(ui.ctx, *act);
            }
        }
    }

    fn draw_grid(&mut self, ui: &mut Ui, area: Rect, keys: &[KeyDef; 20], tag: &'static str) {
        for (index, def) in keys.iter().enumerate() {
            let cell = grid_cell(area, index);
            let id = Id::new(("key", tag, index));
            if draw_key(ui, id, cell, def.label, def.class, key_tooltip(def.label)) {
                self.apply_act(ui.ctx, def.act);
            }
        }
    }

    // ----- modal Sobre -----

    fn show_about(&mut self, ctx: &mut Context) {
        let mut open = self.about_open;
        let mut close = false;
        modal(ctx, Id::new("about-modal"), &mut open, 340.0, |ui| {
            ui.align = Align::Center;
            ui.spacing = 8.0;
            let mark_st = TextStyle::new(34.0).weight(Weight::Bold);
            let lmark = ui.layout_text("r", &mark_st);
            let mark_rect = ui.allocate(lmark.size);
            {
                let mut p = ui.painter();
                p.text(mark_rect.min, &lmark, theme::ROSE);
            }
            ui.heading(APP_NAME);
            ui.secondary(&format!("Roseus Linux v{VERSION}"));
            let comments = "Calculadora nativa da Roseus Linux.\n\n\
                Modo científico, histórico e memória, com vírgula decimal.\n\
                Interface de vidro com rust-glass (wgpu); fallback GTK4 quando não há GPU.";
            let mut st = TextStyle::new(12.5);
            st.align = TextAlign::Center;
            st.wrap = Some(280.0);
            let c = ui.surface.secondary_color();
            ui.styled_text(comments, st, c);
            ui.space(4.0);
            if ui
                .add(Button::new("Fechar").prominent().width(140.0))
                .clicked()
            {
                close = true;
            }
        });
        if !open || close {
            self.about_open = false;
        }
    }
}

impl App for Calculator {
    fn setup(&mut self, ctx: &mut Context) {
        theme::apply(ctx);
    }

    fn update(&mut self, ctx: &mut Context, _info: &FrameInfo) {
        // Protocolo com o launcher: o primeiro update so' roda depois de
        // janela + adapter + superficie criados (rust_glass::run -> create ->
        // setup -> frame). E' o momento de anunciar READY.
        if !self.announced {
            self.announced = true;
            self.ready.store(true, Ordering::SeqCst);
            if self.announce_ready {
                println!("{READY_LINE}");
                let _ = std::io::stdout().flush();
            }
        }

        self.handle_input(ctx);
        Self::paint_background(ctx);

        let hist_w = ctx.animate(
            Id::new("history-width"),
            if self.show_history {
                HISTORY_WIDTH
            } else {
                0.0
            },
            Tuning::SMOOTH,
        );
        let layout = compute_layout(ctx.screen, hist_w, self.show_science);

        if hist_w > 4.0 {
            self.show_history_panel(ctx, layout.history);
        }
        self.show_body(ctx, &layout);
        self.show_header(ctx, layout.header);
        self.show_about(ctx);
    }
}

// ---------------------------------------------------------------------------
// Tecla custom: preenchimento sobre o vidro + pressao do framework
// ---------------------------------------------------------------------------

fn draw_key(
    ui: &mut Ui,
    id: Id,
    cell: Rect,
    label: &str,
    class: KeyClass,
    tip: Option<&str>,
) -> bool {
    let r = ui.interact(id, cell, Sense::Click);
    if let Some(n) = ui.access(id, Role::Button, cell) {
        n.label(label);
    }
    if r.hovered {
        ui.ctx.cursor = Cursor::Pointer;
    }
    let gel = PressEffect::update(ui.ctx, &r, 1.0);
    let h = gel.hover.clamp(0.0, 1.0);
    let pressed = gel.amount.max(0.0);
    let k = (cell.height() / 48.0).clamp(0.8, 1.15);
    let (base, text_color, size, weight) = match class {
        KeyClass::Digit => (theme::BG_KEY.alpha(0.9), theme::TEXT, 17.0, Weight::Medium),
        KeyClass::Function => (
            theme::BG_KEY.lerp(theme::ROSE, 0.10).alpha(0.9),
            theme::ROSE_SOFT,
            13.5,
            Weight::Semibold,
        ),
        KeyClass::Operator => (
            theme::BG_KEY_OP.alpha(0.92),
            theme::ROSE_SOFT,
            18.0,
            Weight::Medium,
        ),
        KeyClass::Clear => (
            theme::BG_KEY.alpha(0.9),
            theme::CORAL,
            14.5,
            Weight::Semibold,
        ),
        KeyClass::Comma => (theme::BG_KEY.alpha(0.9), theme::TEXT, 20.0, Weight::Bold),
        KeyClass::Equals => (theme::ROSE, theme::INK, 20.0, Weight::Bold),
    };
    let st = TextStyle::new(size * k).weight(weight);
    let l = ui.layout_text(label, &st);
    let corner = Corner::Radius(12.0);
    {
        let mut p = ui.painter();
        p.fill(gel.rect, corner, base);
        let lift = if class == KeyClass::Equals {
            0.16
        } else {
            0.055
        };
        p.fill(
            gel.rect,
            corner,
            Color::white(lift * h + lift * 1.4 * pressed),
        );
        p.stroke(gel.rect, corner, 1.0, Color::white(0.06 + 0.05 * h));
        p.text_centered(gel.rect, &l, text_color, gel.scale);
    }
    if let Some(tip) = tip {
        if r.hovered {
            tooltip(ui.ctx, id, cell, tip);
        }
    }
    r.clicked
}

// ---------------------------------------------------------------------------
// Captura headless para QA (--capture DIR)
// ---------------------------------------------------------------------------

/// Estado de demonstracao para as capturas: historico com duas contas,
/// memoria ativa e uma expressao em edicao com previa.
fn demo_calc() -> Calc {
    let mut calc = Calc::blank(true);
    for ch in "12.5*8".chars() {
        if let Some(act) = act_for_char(ch) {
            calc.perform(act);
        }
    }
    calc.perform(Act::Equals);
    for ch in "2^10".chars() {
        if let Some(act) = act_for_char(ch) {
            calc.perform(act);
        }
    }
    calc.perform(Act::Equals);
    for ch in "3.5*2+1".chars() {
        if let Some(act) = act_for_char(ch) {
            calc.perform(act);
        }
    }
    calc.memory = Some(12.0);
    calc
}

/// Renderiza a janela sem display em estados fixos e grava BMPs em `dir`.
/// Devolve os caminhos escritos. Precisa de GPU (Headless usa wgpu).
pub fn capture_dir(dir: PathBuf) -> Result<Vec<String>, String> {
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut written = Vec::new();

    // 1) Visao principal 1000x540 (tamanho padrao).
    let mut app = Calculator::with_calc(demo_calc());
    let mut headless = Headless::new(1000, 540, 1.0)?;
    app.setup(&mut headless.ctx);
    headless.settle(&mut app, 2.0);
    let path = dir.join("principal-1000x540.bmp");
    write_bmp(&path, 1000, 540, &headless.pixels())?;
    written.push(path.display().to_string());

    // 2) Historico oculto: o corpo desliza para ocupar a largura toda.
    app.show_history = false;
    headless.settle(&mut app, 2.0);
    let path = dir.join("historico-oculto-1000x540.bmp");
    write_bmp(&path, 1000, 540, &headless.pixels())?;
    written.push(path.display().to_string());

    // 3) Sobre aberto (modal).
    app.show_history = true;
    headless.settle(&mut app, 1.5);
    app.about_open = true;
    headless.settle(&mut app, 1.5);
    let path = dir.join("sobre-1000x540.bmp");
    write_bmp(&path, 1000, 540, &headless.pixels())?;
    written.push(path.display().to_string());

    // 4) Tamanho minimo da janela: 900x500.
    let mut app_min = Calculator::with_calc(demo_calc());
    let mut headless_min = Headless::new(900, 500, 1.0)?;
    app_min.setup(&mut headless_min.ctx);
    headless_min.settle(&mut app_min, 2.0);
    let path = dir.join("principal-900x500.bmp");
    write_bmp(&path, 900, 500, &headless_min.pixels())?;
    written.push(path.display().to_string());

    Ok(written)
}

/// Grava um BMP 24 bits (bottom-up, linhas alinhadas em 4 bytes) sem
/// dependencia externa. `rgba` e' RGBA8 com `width * height * 4` bytes.
fn write_bmp(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    let expected = width as usize * height as usize * 4;
    if rgba.len() != expected {
        return Err(format!(
            "{}: pixels com {} bytes, esperado {expected}",
            path.display(),
            rgba.len()
        ));
    }
    let row_bytes = width as usize * 3;
    let pad = (4 - row_bytes % 4) % 4;
    let data_size = (row_bytes + pad) * height as usize;
    let file_size = 54 + data_size;
    let mut out = Vec::with_capacity(file_size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(file_size as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(width as i32).to_le_bytes());
    out.extend_from_slice(&(height as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(data_size as u32).to_le_bytes());
    out.extend_from_slice(&[0u8; 16]);
    for y in (0..height).rev() {
        let base = y as usize * width as usize * 4;
        for x in 0..width as usize {
            let i = base + x * 4;
            out.push(rgba[i + 2]);
            out.push(rgba[i + 1]);
            out.push(rgba[i]);
        }
        out.extend(std::iter::repeat_n(0u8, pad));
    }
    std::fs::write(path, out).map_err(|e| format!("{}: {e}", path.display()))
}

// ---------------------------------------------------------------------------
// Testes (sem GPU: Context::begin_frame/end_frame)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use rust_glass::input::{Event, Modifiers};

    fn frame(app: &mut Calculator, ctx: &mut Context, time: f64, events: &[Event]) {
        ctx.begin_frame(vec2(1000.0, 540.0), 1.0, time, events);
        let info = FrameInfo::default();
        app.update(ctx, &info);
        ctx.end_frame();
    }

    fn typed(text: &str) -> Vec<Event> {
        vec![Event::Text(text.to_string())]
    }

    fn ctrl(app: &mut Calculator, ctx: &mut Context, time: f64, key: char) {
        let events = vec![
            Event::Modifiers(Modifiers {
                ctrl: true,
                command: true,
                ..Default::default()
            }),
            Event::Key(Key::Char(key)),
        ];
        frame(app, ctx, time, &events);
    }

    #[test]
    fn layout_cabe_em_1000x540_e_900x500() {
        for (w, h) in [(1000.0, 540.0), (900.0, 500.0)] {
            let screen = Rect::from_min_size(Vec2::ZERO, vec2(w, h));
            let l = compute_layout(screen, HISTORY_WIDTH, true);
            assert_eq!(l.header.height(), HEADER_H);
            assert!(l.header.max.x <= w - MARGIN + 0.01);
            assert!(l.history.min.x >= MARGIN);
            assert_eq!(l.history.width(), HISTORY_WIDTH);
            assert!(l.history.max.y <= h - MARGIN + 0.01);
            assert!(l.main.min.x > l.history.max.x);
            assert!(l.main.max.x <= w - MARGIN + 0.01);
            assert_eq!(l.display.height(), DISPLAY_H);
            assert_eq!(l.memory.height(), MEMORY_H);
            assert!(l.science.is_positive() && l.basic.is_positive());
            assert!((l.science.width() - l.basic.width()).abs() < 0.01);
            assert!(l.science.max.x < l.basic.min.x);
            // Teclas cabem com altura confortavel no tamanho minimo.
            let cell = grid_cell(l.basic, 0);
            assert!(cell.width() >= 60.0, "{w}x{h}: tecla {:.1}pt", cell.width());
            assert!(
                cell.height() >= 40.0,
                "{w}x{h}: tecla {:.1}pt",
                cell.height()
            );
            assert!(cell.max.y <= l.basic.max.y + 0.01);
            assert!(cell.max.x <= l.basic.max.x + 0.01);
        }
    }

    #[test]
    fn sem_historico_o_corpo_ocupa_a_largura_toda() {
        let screen = Rect::from_min_size(Vec2::ZERO, vec2(1000.0, 540.0));
        let com = compute_layout(screen, HISTORY_WIDTH, true);
        let sem = compute_layout(screen, 0.0, true);
        assert!(sem.main.width() > com.main.width());
        assert_eq!(sem.main.min.x, sem.header.min.x);
    }

    #[test]
    fn modo_basico_ocupa_a_coluna_toda() {
        let screen = Rect::from_min_size(Vec2::ZERO, vec2(1000.0, 540.0));
        let l = compute_layout(screen, HISTORY_WIDTH, false);
        assert!(!l.science.is_positive());
        assert_eq!(l.basic.min.x, l.display.min.x);
        assert_eq!(l.basic.width(), l.display.width());
    }

    #[test]
    fn digitar_calcula_e_guarda_historico_sem_gpu() {
        let mut app = Calculator::headless(true);
        let mut ctx = Context::new();
        printf_frame(&mut app, &mut ctx, 0.0, &typed("2+3*4"));
        frame(&mut app, &mut ctx, 0.02, &[Event::Key(Key::Enter)]);
        assert_eq!(app.calc.ans, 14.0);
        assert_eq!(app.calc.history.len(), 1);
        assert_eq!(app.calc.history[0].expr, "2 + 3 * 4");
        assert!(app.calc.just_evaluated);
    }

    fn printf_frame(app: &mut Calculator, ctx: &mut Context, time: f64, events: &[Event]) {
        frame(app, ctx, time, events);
    }

    #[test]
    fn texto_e_enter_no_mesmo_lote_avaliam_a_conta() {
        let mut app = Calculator::headless(true);
        let mut ctx = Context::new();
        frame(
            &mut app,
            &mut ctx,
            0.0,
            &[Event::Text("6*7".into()), Event::Key(Key::Enter)],
        );
        assert_eq!(app.calc.ans, 42.0);
    }

    #[test]
    fn escape_apaga_e_backspace_remove_um() {
        let mut app = Calculator::headless(true);
        let mut ctx = Context::new();
        frame(&mut app, &mut ctx, 0.0, &typed("12+3"));
        frame(&mut app, &mut ctx, 0.02, &[Event::Key(Key::Backspace)]);
        assert_eq!(app.calc.expr, "12 +");
        frame(&mut app, &mut ctx, 0.04, &[Event::Key(Key::Escape)]);
        assert_eq!(app.calc.expr, "");
        frame(&mut app, &mut ctx, 0.06, &typed("9/3"));
        frame(&mut app, &mut ctx, 0.08, &[Event::Key(Key::Delete)]);
        assert_eq!(app.calc.expr, "");
    }

    #[test]
    fn ctrl_c_copia_c_resultado_virgula_decimal() {
        let mut app = Calculator::headless(true);
        let mut ctx = Context::new();
        frame(&mut app, &mut ctx, 0.0, &typed("7*6"));
        frame(&mut app, &mut ctx, 0.02, &[Event::Key(Key::Enter)]);
        assert_eq!(app.calc.ans, 42.0);
        ctrl(&mut app, &mut ctx, 0.04, 'c');
        assert!(
            ctx.host_commands
                .iter()
                .any(|c| matches!(c, HostCommand::Copy(t) if t == "42")),
            "esperava Copy(\"42\") em {:?}",
            ctx.host_commands
        );
    }

    #[test]
    fn ctrl_h_alterna_historico_e_ctrl_q_fecha() {
        let mut app = Calculator::headless(true);
        let mut ctx = Context::new();
        assert!(app.show_history);
        ctrl(&mut app, &mut ctx, 0.0, 'h');
        assert!(!app.show_history);
        ctrl(&mut app, &mut ctx, 0.02, 'h');
        assert!(app.show_history);
        ctrl(&mut app, &mut ctx, 0.04, 'q');
        assert!(
            ctx.host_commands
                .iter()
                .any(|c| matches!(c, HostCommand::Close))
        );
    }

    #[test]
    fn f1_abre_sobre_e_escape_fecha_sem_limpar_a_expressao() {
        let mut app = Calculator::headless(true);
        let mut ctx = Context::new();
        frame(&mut app, &mut ctx, 0.0, &typed("5+5"));
        frame(&mut app, &mut ctx, 0.02, &[Event::Key(Key::F1)]);
        assert!(app.about_open);
        // Teclado da calculadora fica bloqueado enquanto o modal esta' aberto.
        frame(&mut app, &mut ctx, 0.04, &typed("9"));
        assert_eq!(app.calc.expr, "5 + 5");
        frame(&mut app, &mut ctx, 0.06, &[Event::Key(Key::Escape)]);
        assert!(!app.about_open);
        assert_eq!(app.calc.expr, "5 + 5", "Escape do modal nao limpa a conta");
    }

    #[test]
    fn clicar_na_tecla_7_insere_7() {
        let mut app = Calculator::headless(true);
        let mut ctx = Context::new();
        frame(&mut app, &mut ctx, 0.0, &[]);
        let screen = Rect::from_min_size(Vec2::ZERO, vec2(1000.0, 540.0));
        let l = compute_layout(screen, HISTORY_WIDTH, true);
        let index = BASIC_KEYS
            .iter()
            .position(|k| k.label == "7")
            .expect("tecla 7");
        let center = grid_cell(l.basic, index).center();
        frame(&mut app, &mut ctx, 0.02, &[Event::PointerMoved(center)]);
        frame(&mut app, &mut ctx, 0.04, &[Event::PointerDown]);
        frame(&mut app, &mut ctx, 0.06, &[Event::PointerUp]);
        assert_eq!(app.calc.expr, "7");
    }

    #[test]
    fn clicar_em_deg_troca_para_radianos() {
        let mut app = Calculator::headless(true);
        let mut ctx = Context::new();
        frame(&mut app, &mut ctx, 0.0, &[]);
        let screen = Rect::from_min_size(Vec2::ZERO, vec2(1000.0, 540.0));
        let l = compute_layout(screen, HISTORY_WIDTH, true);
        let badge = Rect::from_min_size(
            vec2(l.display.min.x + 12.0, l.display.min.y + 10.0),
            vec2(44.0, 20.0),
        );
        let center = badge.center();
        frame(&mut app, &mut ctx, 0.02, &[Event::PointerMoved(center)]);
        frame(&mut app, &mut ctx, 0.04, &[Event::PointerDown]);
        frame(&mut app, &mut ctx, 0.06, &[Event::PointerUp]);
        assert!(!app.calc.degrees);
    }

    #[test]
    fn bmp_tem_cabecalho_e_tamanho_corretos() {
        let dir = std::env::temp_dir().join(format!("roseus-bmp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("teste.bmp");
        let rgba = vec![255u8; 4 * 4 * 4];
        write_bmp(&path, 4, 4, &rgba).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[0..2], b"BM");
        assert_eq!(
            u32::from_le_bytes(bytes[2..6].try_into().unwrap()),
            bytes.len() as u32
        );
        assert_eq!(u32::from_le_bytes(bytes[10..14].try_into().unwrap()), 54);
        assert_eq!(bytes.len(), 54 + 4 * 4 * 3);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
