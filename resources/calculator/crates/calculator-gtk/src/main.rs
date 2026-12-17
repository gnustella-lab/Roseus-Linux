// roseus-calculator-gtk — janela GTK4 + libadwaita da Calculadora Roseus.
//
// UI de fallback, congelada: o binario principal e' o launcher
// roseus-calculator, que abre a UI de vidro (rust-glass/wgpu) quando ha GPU
// utilizavel e cai nesta janela quando nao ha. Aqui ficam so' a janela, o
// teclado, o historico exibido e a memoria visual; o motor, o estado (Calc),
// a persistencia e a CLI vivem em calc-core, compartilhados com a UI de vidro.
//
// Linha de comando (quando invocado direto; o launcher repassa --degrees ou
// --radians): --solve, --version, --help, --gcalccmd e modo console continuam
// funcionando via calc-core.
use std::cell::{Cell, RefCell};
use std::env;
use std::rc::Rc;

use calc_core::{
    act_for_char, expr_ui, gcalccmd, number_ui, parse_launch, print_help, print_version, solve,
    Act, Calc, Launch, APP_ID, APP_NAME, VERSION,
};
use gtk::gdk;
use gtk::pango;
use gtk::prelude::*;
use gtk::{gio, glib};
use libadwaita as adw;
use libadwaita::prelude::*;

mod theme;

/// Versão da distro exibida na marca e no Sobre.
const ROSEUS_VERSION: &str = VERSION;
/// Tipo compartilhado entre os callbacks GTK.
type Shared = Rc<RefCell<Calc>>;

fn main() {
    let mut args: Vec<String> = env::args().collect();
    let invoked_as_cli = args
        .first()
        .map(|arg0| {
            std::path::Path::new(arg0)
                .file_name()
                .and_then(|name| name.to_str())
                .map(|name| name == "gcalccmd")
                .unwrap_or(false)
        })
        .unwrap_or(false);
    if !args.is_empty() {
        args.remove(0);
    }

    match parse_launch(&args, invoked_as_cli) {
        Launch::Gui { degrees, ignored: _ } => run_gui(degrees),
        Launch::Solve { expr, degrees } => std::process::exit(solve(&expr, degrees)),
        Launch::Cli { degrees, initial } => std::process::exit(gcalccmd(degrees, initial)),
        Launch::Version { cli } => {
            print_version(cli);
            std::process::exit(0);
        }
        Launch::Help { cli } => {
            print_help(cli);
            std::process::exit(0);
        }
        Launch::Error(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    }
}

fn run_gui(degrees: bool) {
    if let Err(error) = gtk::init() {
        eprintln!("roseus-calculator: não foi possível iniciar o GTK: {error}");
        std::process::exit(1);
    }

    let app = adw::Application::builder()
        .application_id(APP_ID)
        // Cada invocação abre a própria janela: um --solve em outra instância
        // não deve trazer para a frente uma janela alheia.
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_activate(move |app| build_ui(app, degrees));
    let code = app.run_with_args(&["roseus-calculator"]);
    std::process::exit(code.get() as i32);
}

fn build_ui(app: &adw::Application, degrees: bool) {
    theme::install();
    let calc: Shared = Rc::new(RefCell::new(Calc::new(degrees)));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(APP_NAME)
        .default_width(1000)
        .default_height(540)
        .build();
    window.set_size_request(900, 500);
    window.set_icon_name(Some(APP_ID));
    window.add_css_class("calculator-window");

    // ---- cabeçalho -------------------------------------------------------
    let header = gtk::HeaderBar::new();
    header.add_css_class("calc-header");
    // Sem title-widget o GtkHeaderBar repetiria o título da janela ao centro;
    // um label vazio deixa a marca à esquerda e os controles à direita.
    let empty_title = gtk::Label::new(None);
    header.set_title_widget(Some(&empty_title));
    header.pack_start(&brand_widget());

    let science_button = gtk::ToggleButton::new();
    science_button.set_label("fx");
    science_button.add_css_class("fx-toggle");
    science_button.set_tooltip_text(Some("Modo científico"));
    science_button.set_active(true);

    let history_button = gtk::ToggleButton::new();
    history_button.set_icon_name("document-open-recent-symbolic");
    history_button.set_tooltip_text(Some("Histórico (Ctrl+H)"));
    history_button.set_active(true);

    let copy_button = gtk::Button::from_icon_name("edit-copy-symbolic");
    copy_button.set_tooltip_text(Some("Copiar resultado (Ctrl+C)"));

    let menu = gio::Menu::new();
    menu.append(Some("Copiar resultado"), Some("win.copy"));
    menu.append(Some("Limpar histórico"), Some("win.clear-history"));
    menu.append(Some("Sobre a Calculadora"), Some("win.about"));
    menu.append(Some("Sair"), Some("win.quit"));
    let menu_button = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .menu_model(&menu)
        .tooltip_text("Menu")
        .build();

    header.pack_end(&menu_button);
    header.pack_end(&science_button);
    header.pack_end(&history_button);
    header.pack_end(&copy_button);

    // ---- visor -----------------------------------------------------------
    let display_box = gtk::Box::new(gtk::Orientation::Vertical, 3);
    display_box.add_css_class("calc-display");

    let info_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    info_row.set_valign(gtk::Align::Center);

    let deg_badge = gtk::ToggleButton::new();
    deg_badge.set_label("DEG");
    deg_badge.add_css_class("mode-badge");
    deg_badge.set_tooltip_text(Some("Ângulo em graus (clique para radianos)"));
    deg_badge.set_active(true);

    let mem_badge = gtk::Label::new(Some("M"));
    mem_badge.add_css_class("mem-badge");
    mem_badge.set_visible(false);
    mem_badge.set_tooltip_text(Some("Memória"));

    let caption = gtk::Label::new(Some("EXPRESSÃO"));
    caption.add_css_class("calc-caption");
    caption.set_xalign(1.0);
    caption.set_hexpand(true);

    info_row.append(&deg_badge);
    info_row.append(&mem_badge);
    info_row.append(&caption);

    let entry = gtk::Label::new(Some("0"));
    entry.add_css_class("calc-entry");
    entry.set_xalign(1.0);
    entry.set_ellipsize(pango::EllipsizeMode::Start);
    entry.set_max_width_chars(32);

    let preview = gtk::Label::new(Some("Use o teclado ou digite uma expressão"));
    preview.add_css_class("calc-preview");
    preview.add_css_class("dim");
    preview.set_xalign(1.0);
    preview.set_ellipsize(pango::EllipsizeMode::End);
    preview.set_max_width_chars(56);

    display_box.append(&info_row);
    display_box.append(&entry);
    display_box.append(&preview);

    // ---- memória ---------------------------------------------------------
    let mut actions: Vec<(gtk::Button, Act)> = Vec::new();

    let memory_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    memory_row.set_homogeneous(true);
    memory_row.set_halign(gtk::Align::Center);
    memory_row.set_size_request(648, -1);
    add_memory_button(
        &memory_row,
        &mut actions,
        "MC",
        "Limpar memória",
        Act::MemoryClear,
    );
    add_memory_button(
        &memory_row,
        &mut actions,
        "MR",
        "Inserir o valor da memória",
        Act::MemoryRecall,
    );
    add_memory_button(
        &memory_row,
        &mut actions,
        "M+",
        "Somar à memória",
        Act::MemoryAdd,
    );
    add_memory_button(
        &memory_row,
        &mut actions,
        "M−",
        "Subtrair da memória",
        Act::MemorySubtract,
    );
    add_memory_button(
        &memory_row,
        &mut actions,
        "MS",
        "Guardar na memória",
        Act::MemoryStore,
    );

    // ---- teclado científico ---------------------------------------------
    let science_grid = gtk::Grid::builder()
        .column_homogeneous(true)
        .row_homogeneous(true)
        .column_spacing(6)
        .row_spacing(6)
        .width_request(320)
        .vexpand(true)
        .build();
    add_key(&science_grid, &mut actions, 0, 0, "sin", "calc-fn", Act::Token("sin("));
    add_key(&science_grid, &mut actions, 1, 0, "cos", "calc-fn", Act::Token("cos("));
    add_key(&science_grid, &mut actions, 2, 0, "tan", "calc-fn", Act::Token("tan("));
    add_key(&science_grid, &mut actions, 3, 0, "√", "calc-fn", Act::Token("sqrt("));
    add_key(&science_grid, &mut actions, 0, 1, "asin", "calc-fn", Act::Token("asin("));
    add_key(&science_grid, &mut actions, 1, 1, "acos", "calc-fn", Act::Token("acos("));
    add_key(&science_grid, &mut actions, 2, 1, "atan", "calc-fn", Act::Token("atan("));
    add_key(&science_grid, &mut actions, 3, 1, "^", "calc-op", Act::Operator('^'));
    add_key(&science_grid, &mut actions, 0, 2, "ln", "calc-fn", Act::Token("ln("));
    add_key(&science_grid, &mut actions, 1, 2, "log", "calc-fn", Act::Token("log("));
    add_key(&science_grid, &mut actions, 2, 2, "abs", "calc-fn", Act::Token("abs("));
    add_key(&science_grid, &mut actions, 3, 2, "!", "calc-fn", Act::Factorial);
    add_key(&science_grid, &mut actions, 0, 3, "π", "calc-fn", Act::Token("pi"));
    add_key(&science_grid, &mut actions, 1, 3, "ans", "calc-fn", Act::Token("ans"));
    add_key(&science_grid, &mut actions, 2, 3, "(", "calc-op", Act::OpenParen);
    add_key(&science_grid, &mut actions, 3, 3, ")", "calc-op", Act::CloseParen);
    add_key(&science_grid, &mut actions, 0, 4, "exp", "calc-fn", Act::Token("exp("));
    add_key(&science_grid, &mut actions, 1, 4, "%", "calc-fn", Act::Percent);
    add_key(&science_grid, &mut actions, 2, 4, "x²", "calc-fn", Act::Square);
    add_key(&science_grid, &mut actions, 3, 4, "1/x", "calc-fn", Act::Inverse);
    science_grid.set_visible(true);

    // ---- teclado básico --------------------------------------------------
    let basic_grid = gtk::Grid::builder()
        .column_homogeneous(true)
        .row_homogeneous(true)
        .column_spacing(6)
        .row_spacing(6)
        .width_request(320)
        .vexpand(true)
        .build();
    add_key(&basic_grid, &mut actions, 0, 0, "AC", "calc-clear", Act::Clear);
    add_key(&basic_grid, &mut actions, 1, 0, "⌫", "calc-fn", Act::Backspace);
    add_key(&basic_grid, &mut actions, 2, 0, "%", "calc-fn", Act::Percent);
    add_key(&basic_grid, &mut actions, 3, 0, "÷", "calc-op", Act::Operator('/'));
    add_key(&basic_grid, &mut actions, 0, 1, "7", "", Act::Digit('7'));
    add_key(&basic_grid, &mut actions, 1, 1, "8", "", Act::Digit('8'));
    add_key(&basic_grid, &mut actions, 2, 1, "9", "", Act::Digit('9'));
    add_key(&basic_grid, &mut actions, 3, 1, "×", "calc-op", Act::Operator('*'));
    add_key(&basic_grid, &mut actions, 0, 2, "4", "", Act::Digit('4'));
    add_key(&basic_grid, &mut actions, 1, 2, "5", "", Act::Digit('5'));
    add_key(&basic_grid, &mut actions, 2, 2, "6", "", Act::Digit('6'));
    add_key(&basic_grid, &mut actions, 3, 2, "−", "calc-op", Act::Operator('-'));
    add_key(&basic_grid, &mut actions, 0, 3, "1", "", Act::Digit('1'));
    add_key(&basic_grid, &mut actions, 1, 3, "2", "", Act::Digit('2'));
    add_key(&basic_grid, &mut actions, 2, 3, "3", "", Act::Digit('3'));
    add_key(&basic_grid, &mut actions, 3, 3, "+", "calc-op", Act::Operator('+'));
    add_key(&basic_grid, &mut actions, 0, 4, "±", "calc-fn", Act::ToggleSign);
    add_key(&basic_grid, &mut actions, 1, 4, "0", "", Act::Digit('0'));
    add_key(&basic_grid, &mut actions, 2, 4, ",", "calc-comma", Act::Comma);
    add_key(&basic_grid, &mut actions, 3, 4, "=", "calc-eq", Act::Equals);

    let pad = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    pad.set_halign(gtk::Align::Center);
    pad.set_hexpand(true);
    pad.set_vexpand(true);
    pad.append(&science_grid);
    pad.append(&basic_grid);

    // ---- histórico -------------------------------------------------------
    let history_list = gtk::ListBox::new();
    history_list.add_css_class("history-list");
    history_list.set_selection_mode(gtk::SelectionMode::Single);
    history_list.set_show_separators(false);

    let history_scroll = gtk::ScrolledWindow::new();
    history_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    history_scroll.set_vexpand(true);
    history_scroll.set_child(Some(&history_list));

    let empty_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
    empty_box.set_valign(gtk::Align::Center);
    empty_box.set_halign(gtk::Align::Center);
    empty_box.set_margin_top(24);
    empty_box.set_margin_bottom(24);
    empty_box.set_margin_start(14);
    empty_box.set_margin_end(14);
    let empty_icon = gtk::Image::from_icon_name("document-open-recent-symbolic");
    empty_icon.set_pixel_size(28);
    empty_icon.add_css_class("history-empty-icon");
    let empty_title = gtk::Label::new(Some("Sem cálculos"));
    empty_title.add_css_class("history-empty-title");
    let empty_sub = gtk::Label::new(Some("Os cálculos aparecem aqui\npara serem reutilizados."));
    empty_sub.add_css_class("history-empty-sub");
    empty_sub.set_justify(gtk::Justification::Center);
    empty_box.append(&empty_icon);
    empty_box.append(&empty_title);
    empty_box.append(&empty_sub);

    let history_stack = gtk::Stack::new();
    history_stack.set_vexpand(true);
    history_stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    history_stack.add_named(&empty_box, Some("empty"));
    history_stack.add_named(&history_scroll, Some("list"));
    history_stack.set_visible_child_name("empty");

    let history_head = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    history_head.set_margin_top(13);
    history_head.set_margin_bottom(9);
    history_head.set_margin_start(14);
    history_head.set_margin_end(8);
    let history_title = gtk::Label::new(Some("Histórico"));
    history_title.add_css_class("history-title");
    history_title.set_xalign(0.0);
    history_title.set_hexpand(true);
    let clear_button = gtk::Button::from_icon_name("user-trash-symbolic");
    clear_button.add_css_class("flat");
    clear_button.add_css_class("history-clear");
    clear_button.set_tooltip_text(Some("Limpar histórico"));
    history_head.append(&history_title);
    history_head.append(&clear_button);

    let history_sep = gtk::Separator::new(gtk::Orientation::Horizontal);
    history_sep.add_css_class("history-sep");

    let history_hint = gtk::Label::new(Some("Clique para reutilizar"));
    history_hint.add_css_class("history-hint");
    history_hint.set_xalign(0.0);
    history_hint.set_margin_top(8);
    history_hint.set_margin_bottom(9);
    history_hint.set_margin_start(14);

    let history_panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
    history_panel.add_css_class("history-panel");
    history_panel.set_width_request(216);
    history_panel.set_vexpand(true);
    history_panel.append(&history_head);
    history_panel.append(&history_sep);
    history_panel.append(&history_stack);
    history_panel.append(&history_hint);

    let history_revealer = gtk::Revealer::new();
    history_revealer.set_transition_type(gtk::RevealerTransitionType::SlideRight);
    history_revealer.set_transition_duration(180);
    history_revealer.set_reveal_child(true);
    history_revealer.set_child(Some(&history_panel));
    history_revealer.set_vexpand(true);

    // ---- composição ------------------------------------------------------
    let calc_area = gtk::Box::new(gtk::Orientation::Vertical, 0);
    calc_area.set_hexpand(true);
    calc_area.set_vexpand(true);
    calc_area.set_margin_top(12);
    calc_area.set_margin_bottom(12);
    calc_area.set_margin_start(14);
    calc_area.set_margin_end(14);

    // Coluna de 648 px: o visor, a memória e os dois teclados ficam alinhados
    // mesmo quando o histórico é ocultado ou a janela cresce.
    let calc_column = gtk::Box::new(gtk::Orientation::Vertical, 8);
    calc_column.set_halign(gtk::Align::Center);
    calc_column.set_size_request(648, -1);
    calc_column.set_vexpand(true);
    calc_column.append(&display_box);
    calc_column.append(&memory_row);
    calc_column.append(&pad);
    calc_area.append(&calc_column);

    let content = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    content.set_vexpand(true);
    content.append(&history_revealer);
    content.append(&calc_area);

    let toast = adw::ToastOverlay::new();
    toast.set_child(Some(&content));

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&toast));
    window.set_content(Some(&toolbar));

    let ui = Rc::new(Ui {
        window: window.clone(),
        entry,
        preview,
        mem_badge,
        deg_badge,
        memory_row: memory_row.clone(),
        history_list,
        history_stack,
        history_scroll,
        science_grid,
        history_revealer,
        history_button: history_button.clone(),
        science_button: science_button.clone(),
        toast,
        history_dirty: Cell::new(true),
    });

    // ---- ações dos botões ------------------------------------------------
    for (button, act) in actions {
        let ui = ui.clone();
        let calc = calc.clone();
        button.connect_clicked(move |_| apply(&ui, &calc, act));
    }

    {
        let ui = ui.clone();
        let calc = calc.clone();
        let history_list = ui.history_list.clone();
        history_list.connect_row_activated(move |_, row| {
            let index = row.index();
            if index < 0 {
                return;
            }
            if calc.borrow_mut().restore_history(index as usize) {
                refresh(&ui, &calc);
            }
        });
    }

    {
        let ui = ui.clone();
        let calc = calc.clone();
        clear_button.connect_clicked(move |_| clear_history(&ui, &calc));
    }

    {
        let ui = ui.clone();
        let calc = calc.clone();
        let deg_badge = ui.deg_badge.clone();
        deg_badge.connect_toggled(move |button| {
            calc.borrow_mut().degrees = button.is_active();
            refresh(&ui, &calc);
        });
    }

    {
        let ui = ui.clone();
        let science_button = ui.science_button.clone();
        science_button.connect_toggled(move |button| {
            let active = button.is_active();
            ui.science_grid.set_visible(active);
            ui.memory_row
                .set_size_request(if active { 648 } else { 320 }, -1);
        });
    }

    {
        let ui = ui.clone();
        let history_button = ui.history_button.clone();
        history_button.connect_toggled(move |button| {
            ui.history_revealer.set_reveal_child(button.is_active());
        });
    }

    {
        let ui = ui.clone();
        let calc = calc.clone();
        copy_button.connect_clicked(move |_| copy_value(&ui, &calc));
    }

    // ---- ações de janela -------------------------------------------------
    {
        let action = gio::SimpleAction::new("copy", None);
        let ui = ui.clone();
        let calc = calc.clone();
        action.connect_activate(move |_, _| copy_value(&ui, &calc));
        window.add_action(&action);
    }
    {
        let action = gio::SimpleAction::new("clear-history", None);
        let ui = ui.clone();
        let calc = calc.clone();
        action.connect_activate(move |_, _| clear_history(&ui, &calc));
        window.add_action(&action);
    }
    {
        let action = gio::SimpleAction::new("about", None);
        let ui = ui.clone();
        action.connect_activate(move |_, _| {
            show_about(&ui.window);
        });
        window.add_action(&action);
    }
    {
        let action = gio::SimpleAction::new("quit", None);
        let quit_window = window.clone();
        action.connect_activate(move |_, _| quit_window.close());
        window.add_action(&action);
    }

    app.set_accels_for_action("win.copy", &["<Primary>c"]);
    app.set_accels_for_action("win.quit", &["<Primary>q"]);
    app.set_accels_for_action("win.about", &["F1"]);

    // ---- teclado ---------------------------------------------------------
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let ui = ui.clone();
        let calc = calc.clone();
        keys.connect_key_pressed(move |_, key, _, state| handle_key(&ui, &calc, key, state));
    }
    window.add_controller(keys);

    refresh(&ui, &calc);
    window.present();
}

fn brand_widget() -> gtk::Box {
    let brand = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    brand.add_css_class("calc-brand");

    // O wordmark é só o "r" rosa, sem ponto.
    let mark = gtk::Label::new(Some("r"));
    mark.add_css_class("wordmark-r");
    mark.set_valign(gtk::Align::Center);
    brand.append(&mark);

    let names = gtk::Box::new(gtk::Orientation::Vertical, 0);
    names.set_valign(gtk::Align::Center);
    let name = gtk::Label::new(Some(APP_NAME));
    name.add_css_class("brand-name");
    name.set_xalign(0.0);
    let sub = gtk::Label::new(Some(&format!("Roseus Linux v{}", ROSEUS_VERSION)));
    sub.add_css_class("brand-sub");
    sub.set_xalign(0.0);
    names.append(&name);
    names.append(&sub);
    brand.append(&names);
    brand
}

fn add_key(
    grid: &gtk::Grid,
    actions: &mut Vec<(gtk::Button, Act)>,
    column: i32,
    row: i32,
    label: &str,
    class: &str,
    act: Act,
) {
    let button = gtk::Button::with_label(label);
    button.add_css_class("calc-key");
    if !class.is_empty() {
        button.add_css_class(class);
    }
    if let Some(tooltip) = key_tooltip(label) {
        button.set_tooltip_text(Some(tooltip));
    }
    button.set_focus_on_click(false);
    button.set_hexpand(true);
    button.set_vexpand(true);
    grid.attach(&button, column, row, 1, 1);
    actions.push((button, act));
}

fn add_memory_button(
    row: &gtk::Box,
    actions: &mut Vec<(gtk::Button, Act)>,
    label: &str,
    tooltip: &str,
    act: Act,
) {
    let button = gtk::Button::with_label(label);
    button.add_css_class("calc-mem");
    button.set_tooltip_text(Some(tooltip));
    button.set_focus_on_click(false);
    button.set_hexpand(true);
    row.append(&button);
    actions.push((button, act));
}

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

#[derive(Clone)]
struct Ui {
    window: adw::ApplicationWindow,
    entry: gtk::Label,
    preview: gtk::Label,
    mem_badge: gtk::Label,
    deg_badge: gtk::ToggleButton,
    memory_row: gtk::Box,
    history_list: gtk::ListBox,
    history_stack: gtk::Stack,
    history_scroll: gtk::ScrolledWindow,
    science_grid: gtk::Grid,
    history_revealer: gtk::Revealer,
    history_button: gtk::ToggleButton,
    science_button: gtk::ToggleButton,
    toast: adw::ToastOverlay,
    history_dirty: Cell<bool>,
}

fn apply(ui: &Rc<Ui>, calc: &Shared, act: Act) {
    let outcome = { calc.borrow_mut().perform(act) };
    if let Some(message) = outcome.toast {
        toast(ui, &message);
    }
    if outcome.history_changed {
        ui.history_dirty.set(true);
    }
    refresh(ui, calc);
}

fn copy_value(ui: &Rc<Ui>, calc: &Shared) {
    let payload = calc.borrow().copy_payload();
    let Some((text, is_result)) = payload else {
        toast(ui, "Nada para copiar");
        return;
    };

    if let Some(display) = gdk::Display::default() {
        display.clipboard().set_text(&text);
    }
    toast(
        ui,
        if is_result {
            "Resultado copiado"
        } else {
            "Expressão copiada"
        },
    );
}

fn clear_history(ui: &Rc<Ui>, calc: &Shared) {
    let outcome = { calc.borrow_mut().clear_history() };
    if let Some(message) = outcome.toast {
        toast(ui, &message);
    }
    if outcome.history_changed {
        ui.history_dirty.set(true);
    }
    refresh(ui, calc);
}

fn handle_key(
    ui: &Rc<Ui>,
    calc: &Shared,
    key: gdk::Key,
    state: gdk::ModifierType,
) -> glib::Propagation {
    if state.contains(gdk::ModifierType::CONTROL_MASK) {
        if let Some(character) = key.to_unicode() {
            match character.to_ascii_lowercase() {
                'c' => {
                    copy_value(ui, calc);
                    return glib::Propagation::Stop;
                }
                'q' => {
                    ui.window.close();
                    return glib::Propagation::Stop;
                }
                'h' => {
                    ui.history_button
                        .set_active(!ui.history_button.is_active());
                    return glib::Propagation::Stop;
                }
                _ => {}
            }
        }
    }
    if state.contains(gdk::ModifierType::CONTROL_MASK) {
        return glib::Propagation::Proceed;
    }

    match key {
        gdk::Key::Return | gdk::Key::KP_Enter => {
            apply(ui, calc, Act::Equals);
            glib::Propagation::Stop
        }
        gdk::Key::Escape => {
            apply(ui, calc, Act::Clear);
            glib::Propagation::Stop
        }
        gdk::Key::BackSpace => {
            apply(ui, calc, Act::Backspace);
            glib::Propagation::Stop
        }
        gdk::Key::Delete => {
            apply(ui, calc, Act::Clear);
            glib::Propagation::Stop
        }
        _ => {
            if let Some(character) = key.to_unicode() {
                if let Some(act) = act_for_char(character) {
                    apply(ui, calc, act);
                    return glib::Propagation::Stop;
                }
            }
            glib::Propagation::Proceed
        }
    }
}

fn refresh(ui: &Rc<Ui>, calc: &Shared) {
    let rebuild = {
        let calc = calc.borrow();

        let entry = if calc.expr.trim().is_empty() {
            "0".to_string()
        } else {
            expr_ui(&calc.expr)
        };
        ui.entry.set_text(&entry);

        if let Some(error) = calc.error.as_deref() {
            ui.preview.set_text(error);
            ui.preview
                .set_css_classes(&["calc-preview", "calc-error"]);
        } else if calc.just_evaluated {
            if let Some(equation) = calc.last_equation.as_deref() {
                ui.preview.set_text(&format!("{} =", expr_ui(equation)));
            } else {
                ui.preview.set_text("Resultado");
            }
            ui.preview
                .set_css_classes(&["calc-preview", "calc-done"]);
        } else if calc.expr.trim().is_empty() {
            ui.preview
                .set_text("Use o teclado ou digite uma expressão");
            ui.preview.set_css_classes(&["calc-preview", "dim"]);
        } else if let Some(value) = calc.preview() {
            ui.preview.set_text(&format!("= {}", number_ui(value)));
            ui.preview.set_css_classes(&["calc-preview"]);
        } else {
            ui.preview.set_text("");
            ui.preview.set_css_classes(&["calc-preview", "dim"]);
        }

        if let Some(memory) = calc.memory {
            ui.mem_badge.set_visible(true);
            ui.mem_badge
                .set_tooltip_text(Some(&format!("Memória: {}", number_ui(memory))));
        } else {
            ui.mem_badge.set_visible(false);
        }

        ui.deg_badge
            .set_label(if calc.degrees { "DEG" } else { "RAD" });
        ui.deg_badge.set_tooltip_text(Some(if calc.degrees {
            "Ângulo em graus (clique para radianos)"
        } else {
            "Ângulo em radianos (clique para graus)"
        }));

        ui.history_dirty.get()
    };

    if rebuild {
        rebuild_history(ui, calc);
        ui.history_dirty.set(false);
    }
}

fn rebuild_history(ui: &Rc<Ui>, calc: &Shared) {
    let history = calc.borrow().history.clone();
    while let Some(child) = ui.history_list.first_child() {
        ui.history_list.remove(&child);
    }

    if history.is_empty() {
        ui.history_stack.set_visible_child_name("empty");
        return;
    }

    for entry in &history {
        let row = gtk::ListBoxRow::new();
        let content = gtk::Box::new(gtk::Orientation::Vertical, 1);
        content.set_margin_top(6);
        content.set_margin_bottom(6);
        content.set_margin_start(8);
        content.set_margin_end(8);

        let expr = gtk::Label::new(Some(&expr_ui(&entry.expr)));
        expr.add_css_class("history-expr");
        expr.set_xalign(0.0);
        expr.set_ellipsize(pango::EllipsizeMode::End);
        expr.set_max_width_chars(26);
        expr.set_tooltip_text(Some(&expr_ui(&entry.expr)));

        let result = gtk::Label::new(Some(&format!("= {}", number_ui(entry.result))));
        result.add_css_class("history-result");
        result.set_xalign(0.0);
        result.set_ellipsize(pango::EllipsizeMode::End);
        result.set_max_width_chars(24);

        content.append(&expr);
        content.append(&result);
        row.set_child(Some(&content));
        ui.history_list.append(&row);
    }

    ui.history_stack.set_visible_child_name("list");
    ui.history_scroll.vadjustment().set_value(0.0);
}

fn toast(ui: &Rc<Ui>, message: &str) {
    ui.toast.add_toast(adw::Toast::new(message));
}

fn show_about(parent: &adw::ApplicationWindow) {
    let comments = format!(
        "Calculadora nativa da Roseus Linux.\n\n\
         Modo científico, histórico e memória, com vírgula decimal.\n\
         Roseus Linux v{}.",
        ROSEUS_VERSION
    );
    let about = adw::AboutWindow::builder()
        .application_name(APP_NAME)
        .application_icon(APP_ID)
        .developer_name("Roseus Linux")
        .version(env!("CARGO_PKG_VERSION"))
        .comments(comments.as_str())
        .build();
    about.set_transient_for(Some(parent));
    about.set_modal(true);
    about.present();
}
