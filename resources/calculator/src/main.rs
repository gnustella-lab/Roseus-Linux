// roseus-calculator — calculadora nativa da Roseus Linux.
//
// Interface GTK4 + libadwaita em grafite e rosa. O motor matemático vive em
// engine (parser próprio, sem dependências externas); este arquivo cuida da
// janela, do teclado, do histórico persistente, da memória e dos modos de
// ângulo. A vírgula é o separador decimal da interface; o motor recebe a
// expressão como ela foi digitada e já aceita ponto e vírgula.
//
// Linha de comando:
//   roseus-calculator                     abre a janela
//   roseus-calculator --solve "2 + 3*4"   imprime o resultado e sai
//   roseus-calculator --version
//   gcalccmd                              modo console compatível (argv[0])
//   roseus-calculator --gcalccmd          idem, sem precisar do symlink
//
// O binário gcalccmd é um symlink para roseus-calculator criado pelo pacote.
use std::cell::{Cell, RefCell};
use std::env;
use std::fs;
use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use std::rc::Rc;

use gtk::gdk;
use gtk::pango;
use gtk::prelude::*;
use gtk::{gio, glib};
use libadwaita as adw;
use libadwaita::prelude::*;

mod engine;
mod theme;

const APP_ID: &str = "org.roseus.Calculator";
const APP_NAME: &str = "Calculadora";
/// Versão da distro exibida na marca e no Sobre.
const ROSEUS_VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_HISTORY: usize = 40;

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
        Launch::Gui { degrees } => run_gui(degrees),
        Launch::Exit(code) => std::process::exit(code),
        Launch::Solve { expr, degrees } => std::process::exit(solve(&expr, degrees)),
        Launch::Cli { degrees, initial } => std::process::exit(gcalccmd(degrees, initial)),
    }
}

enum Launch {
    Gui { degrees: bool },
    Cli { degrees: bool, initial: Option<String> },
    Solve { expr: String, degrees: bool },
    Exit(i32),
}

fn parse_launch(args: &[String], invoked_as_cli: bool) -> Launch {
    // Procura o modo console antes de tudo para que --version saia com o nome
    // certo mesmo quando o symlink gcalccmd vem antes do argumento.
    let cli = invoked_as_cli || args.iter().any(|arg| arg == "--gcalccmd");
    let mut degrees = true;
    let mut solve: Option<String> = None;
    let mut extras: Vec<String> = Vec::new();
    let mut after_dashdash = false;

    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if after_dashdash {
            extras.push(arg.to_string());
            index += 1;
            continue;
        }
        match arg {
            "--gcalccmd" => {}
            "--" => after_dashdash = true,
            "--version" | "-v" => {
                if cli {
                    println!("gcalccmd {} (Roseus Calculator)", env!("CARGO_PKG_VERSION"));
                } else {
                    println!("roseus-calculator {}", env!("CARGO_PKG_VERSION"));
                }
                return Launch::Exit(0);
            }
            "--help" | "-h" => {
                print_help(cli);
                return Launch::Exit(0);
            }
            "--degrees" | "--deg" => degrees = true,
            "--radians" | "--rad" => degrees = false,
            "--solve" => {
                if index + 1 >= args.len() {
                    eprintln!("roseus-calculator: --solve exige uma expressão");
                    return Launch::Exit(2);
                }
                index += 1;
                solve = Some(args[index].clone());
            }
            other if other.starts_with("--solve=") => {
                solve = Some(other["--solve=".len()..].to_string());
            }
            other if other.starts_with('-') && other != "-" => {
                if cli {
                    extras.push(other.to_string());
                } else {
                    eprintln!("roseus-calculator: opção desconhecida: {other}");
                    return Launch::Exit(2);
                }
            }
            other => extras.push(other.to_string()),
        }
        index += 1;
    }

    if let Some(expr) = solve {
        return Launch::Solve { expr, degrees };
    }

    if cli {
        let initial = if extras.is_empty() {
            None
        } else {
            Some(extras.join(" "))
        };
        return Launch::Cli { degrees, initial };
    }

    if !extras.is_empty() {
        eprintln!(
            "roseus-calculator: argumento ignorado: {}",
            extras.join(" ")
        );
    }
    Launch::Gui { degrees }
}

fn print_help(cli: bool) {
    if cli {
        println!(
            "gcalccmd — console compatível com a Calculadora Roseus\n\n\
             Uso: gcalccmd [--degrees|--radians] [EXPRESSÃO]\n\n\
             Sem EXPRESSÃO, lê uma expressão por linha da entrada padrão.\n\
             Comandos: help, version, clear, ans, degrees, radians, quit.\n\n\
             Exemplos:\n  \
             printf '2 + 3 * 4\\n' | gcalccmd\n  \
             gcalccmd 'sqrt(2)'\n\n\
             As funções disponíveis são sin cos tan asin acos atan ln log\n\
             sqrt abs exp, além de pi, ans, ^, ! e %."
        );
        return;
    }

    println!(
        "roseus-calculator — calculadora da Roseus Linux\n\n\
         Uso:\n  \
         roseus-calculator\n  \
         roseus-calculator --solve \"2 + 3 * 4\"\n  \
         roseus-calculator --version\n\n\
         Opções:\n  \
         --solve EXPR    calcula EXPR e imprime o resultado (ponto decimal)\n  \
         --degrees       ângulos em graus (padrão)\n  \
         --radians       ângulos em radianos\n  \
         --gcalccmd      inicia o modo console compatível com gcalccmd\n  \
         --version, -v   mostra a versão\n  \
         --help, -h      mostra esta ajuda\n\n\
         Na janela: vírgula decimal, histórico, memória, modo científico,\n\
         cópia do resultado e atalhos de teclado (F1 abre o Sobre)."
    );
}

fn solve(expr: &str, degrees: bool) -> i32 {
    let expr = expr.trim().trim_end_matches('=').trim();
    match engine::evaluate(expr, 0.0, degrees) {
        Ok(value) => {
            println!("{}", engine::format_number(value));
            0
        }
        Err(error) => {
            eprintln!("roseus-calculator: {error}");
            1
        }
    }
}

fn gcalccmd(mut degrees: bool, initial: Option<String>) -> i32 {
    if let Some(expr) = initial {
        let expr = expr.trim().trim_end_matches('=').trim();
        return match engine::evaluate(expr, 0.0, degrees) {
            Ok(value) => {
                println!("{}", engine::format_number(value));
                0
            }
            Err(error) => {
                eprintln!("erro: {error}");
                1
            }
        };
    }

    let stdin = io::stdin();
    let interactive = stdin.is_terminal();
    if interactive {
        println!(
            "gcalccmd {} — Roseus Calculator",
            env!("CARGO_PKG_VERSION")
        );
        println!("Digite help para os comandos; quit para sair.");
    }

    let mut ans = 0.0_f64;
    loop {
        if interactive {
            print!("> ");
            let _ = io::stdout().flush();
        }

        let mut line = String::new();
        match stdin.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => break,
        }

        let raw = line.trim();
        if raw.is_empty() {
            continue;
        }

        let command = raw.to_ascii_lowercase();
        match command.as_str() {
            "quit" | "exit" | "q" => break,
            "help" | "?" => {
                print_cli_help();
                continue;
            }
            "version" => {
                println!(
                    "gcalccmd {} (Roseus Calculator)",
                    env!("CARGO_PKG_VERSION")
                );
                continue;
            }
            "clear" | "c" | "ac" => {
                ans = 0.0;
                continue;
            }
            "ans" => {
                println!("{}", engine::format_number(ans));
                continue;
            }
            "degrees" | "deg" => {
                degrees = true;
                println!("graus");
                continue;
            }
            "radians" | "rad" => {
                degrees = false;
                println!("radianos");
                continue;
            }
            "base" | "store" => {
                eprintln!("gcalccmd: comando '{raw}' não é suportado");
                continue;
            }
            other if other.starts_with("base ") || other.starts_with("store ") => {
                eprintln!("gcalccmd: comando '{raw}' não é suportado");
                continue;
            }
            _ => {}
        }

        let expr = raw.trim_end_matches('=').trim();
        match engine::evaluate(expr, ans, degrees) {
            Ok(value) => {
                ans = value;
                println!("{}", engine::format_number(value));
            }
            Err(error) => eprintln!("erro: {error}"),
        }
    }

    if interactive {
        println!();
    }
    0
}

fn print_cli_help() {
    println!(
        "Expressões: 2 + 3 * 4 · sqrt(2) · sin(30) · 5! · 20% · 2^10\n\
         Funções: sin cos tan asin acos atan ln log sqrt abs exp\n\
         Constantes: pi, ans\n\n\
         Comandos:\n  \
         ans              mostra o último resultado\n  \
         clear            zera o valor de ans\n  \
         degrees          ângulos em graus (padrão)\n  \
         radians          ângulos em radianos\n  \
         version          versão do aplicativo\n  \
         help, ?          esta ajuda\n  \
         quit, exit       encerra o console"
    );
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
    deg_badge.set_tooltip_text(Some("Ângulo em graus — clique para radianos"));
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
            let entry = calc.borrow().history.get(index as usize).cloned();
            if let Some(entry) = entry {
                {
                    let mut calc = calc.borrow_mut();
                    calc.expr = entry.expr;
                    calc.ans = entry.ans_before;
                    calc.just_evaluated = false;
                    calc.last_equation = None;
                    calc.error = None;
                }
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

#[derive(Clone, Copy)]
enum Act {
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

#[derive(Clone, Copy)]
enum MemOp {
    Clear,
    Recall,
    Add,
    Subtract,
    Store,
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
struct Entry {
    expr: String,
    result: f64,
    ans_before: f64,
}

struct Calc {
    expr: String,
    ans: f64,
    memory: Option<f64>,
    degrees: bool,
    just_evaluated: bool,
    last_equation: Option<String>,
    error: Option<String>,
    history: Vec<Entry>,
}

impl Calc {
    fn new(degrees: bool) -> Self {
        Self {
            expr: String::new(),
            ans: 0.0,
            memory: None,
            degrees,
            just_evaluated: false,
            last_equation: None,
            error: None,
            history: load_history(),
        }
    }

    fn begin_new(&mut self) {
        self.expr.clear();
        self.just_evaluated = false;
        self.last_equation = None;
        self.error = None;
    }

    fn digit(&mut self, digit: char) {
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
        if ends_value(&self.expr)
            && (!last_char_is_digit(&self.expr) || has_exponent)
        {
            self.expr.push('*');
        }
        self.expr.push(digit);
    }

    fn comma(&mut self) {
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

    fn operator(&mut self, op: char) {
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
        if op == '-'
            && matches!(
                trimmed.chars().last(),
                Some('*') | Some('/') | Some('^')
            )
        {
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

    fn backspace(&mut self) {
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

    fn clear(&mut self) {
        self.expr.clear();
        self.just_evaluated = false;
        self.last_equation = None;
        self.error = None;
    }

    fn insert_token(&mut self, token: &str) {
        if self.just_evaluated {
            self.begin_new();
        }
        self.error = None;
        if ends_value(&self.expr) {
            self.expr.push('*');
        }
        self.expr.push_str(token);
    }

    fn insert_number(&mut self, value: f64) {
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

    fn percent(&mut self) {
        if self.just_evaluated {
            self.just_evaluated = false;
            self.last_equation = None;
        }
        self.error = None;
        if ends_value(&self.expr) {
            self.expr.push('%');
        }
    }

    fn factorial(&mut self) {
        if self.just_evaluated {
            self.just_evaluated = false;
            self.last_equation = None;
        }
        self.error = None;
        if ends_value(&self.expr) {
            self.expr.push('!');
        }
    }

    fn open_paren(&mut self) {
        if self.just_evaluated {
            self.begin_new();
        }
        self.error = None;
        if ends_value(&self.expr) {
            self.expr.push('*');
        }
        self.expr.push('(');
    }

    fn close_paren(&mut self) {
        let opens = self.expr.chars().filter(|c| *c == '(').count();
        let closes = self.expr.chars().filter(|c| *c == ')').count();
        if opens > closes && ends_value(&self.expr) {
            self.expr.push(')');
            self.error = None;
        }
    }

    fn toggle_sign(&mut self) {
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

    fn square(&mut self) {
        if self.just_evaluated {
            self.just_evaluated = false;
            self.last_equation = None;
        }
        self.error = None;
        if ends_value(&self.expr) {
            self.expr.push_str("^2");
        }
    }

    fn inverse(&mut self) {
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

    fn preview(&self) -> Option<f64> {
        let raw = self.expr.trim();
        if raw.is_empty() || self.just_evaluated {
            return None;
        }
        engine::evaluate(raw, self.ans, self.degrees).ok()
    }

    fn live_value(&self) -> Option<f64> {
        let raw = self.expr.trim();
        if raw.is_empty() {
            return Some(self.ans);
        }
        engine::evaluate(raw, self.ans, self.degrees).ok()
    }

    fn equals(&mut self) -> Result<f64, String> {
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
                save_history(&self.history);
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
    match act {
        Act::Equals => {
            evaluate(ui, calc);
            return;
        }
        Act::MemoryClear => {
            memory(ui, calc, MemOp::Clear);
            return;
        }
        Act::MemoryRecall => {
            memory(ui, calc, MemOp::Recall);
            return;
        }
        Act::MemoryAdd => {
            memory(ui, calc, MemOp::Add);
            return;
        }
        Act::MemorySubtract => {
            memory(ui, calc, MemOp::Subtract);
            return;
        }
        Act::MemoryStore => {
            memory(ui, calc, MemOp::Store);
            return;
        }
        _ => {}
    }

    {
        let mut calc = calc.borrow_mut();
        match act {
            Act::Digit(digit) => calc.digit(digit),
            Act::Comma => calc.comma(),
            Act::Operator(op) => calc.operator(op),
            Act::Clear => calc.clear(),
            Act::Backspace => calc.backspace(),
            Act::Percent => calc.percent(),
            Act::Factorial => calc.factorial(),
            Act::OpenParen => calc.open_paren(),
            Act::CloseParen => calc.close_paren(),
            Act::ToggleSign => calc.toggle_sign(),
            Act::Token(token) => calc.insert_token(token),
            Act::Square => calc.square(),
            Act::Inverse => calc.inverse(),
            Act::Equals
            | Act::MemoryClear
            | Act::MemoryRecall
            | Act::MemoryAdd
            | Act::MemorySubtract
            | Act::MemoryStore => {}
        }
    }
    refresh(ui, calc);
}

fn evaluate(ui: &Rc<Ui>, calc: &Shared) {
    let outcome = { calc.borrow_mut().equals() };
    match outcome {
        Ok(_) => ui.history_dirty.set(true),
        Err(_) => toast(ui, "Não foi possível calcular"),
    }
    refresh(ui, calc);
}

fn memory(ui: &Rc<Ui>, calc: &Shared, op: MemOp) {
    match op {
        MemOp::Clear => {
            calc.borrow_mut().memory = None;
            toast(ui, "Memória limpa");
        }
        MemOp::Recall => {
            let value = calc.borrow().memory;
            if let Some(value) = value {
                calc.borrow_mut().insert_number(value);
            } else {
                toast(ui, "Memória vazia");
            }
        }
        MemOp::Store | MemOp::Add | MemOp::Subtract => {
            let value = calc.borrow().live_value();
            if let Some(value) = value {
                let total = {
                    let mut calc = calc.borrow_mut();
                    match op {
                        MemOp::Store => calc.memory = Some(value),
                        MemOp::Add => {
                            let current = calc.memory.unwrap_or(0.0);
                            calc.memory = Some(current + value);
                        }
                        MemOp::Subtract => {
                            let current = calc.memory.unwrap_or(0.0);
                            calc.memory = Some(current - value);
                        }
                        MemOp::Clear | MemOp::Recall => {}
                    }
                    calc.memory
                };
                if let Some(total) = total {
                    toast(ui, &format!("Memória: {}", number_ui(total)));
                }
            } else {
                toast(ui, "Nada para guardar");
            }
        }
    }
    refresh(ui, calc);
}

fn copy_value(ui: &Rc<Ui>, calc: &Shared) {
    let value = calc.borrow().live_value();
    let text = match value {
        Some(value) => number_ui(value),
        None => {
            let calc = calc.borrow();
            if calc.expr.trim().is_empty() {
                String::new()
            } else {
                expr_ui(&calc.expr)
            }
        }
    };

    if text.trim().is_empty() {
        toast(ui, "Nada para copiar");
        return;
    }

    if let Some(display) = gdk::Display::default() {
        display.clipboard().set_text(&text);
    }
    toast(
        ui,
        if value.is_some() {
            "Resultado copiado"
        } else {
            "Expressão copiada"
        },
    );
}

fn clear_history(ui: &Rc<Ui>, calc: &Shared) {
    {
        let mut calc = calc.borrow_mut();
        calc.history.clear();
        save_history(&calc.history);
    }
    ui.history_dirty.set(true);
    refresh(ui, calc);
    toast(ui, "Histórico limpo");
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
            evaluate(ui, calc);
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
                let act = match character {
                    '0'..='9' => Some(Act::Digit(character)),
                    ',' | '.' => Some(Act::Comma),
                    '+' | '-' | '*' | '/' | '^' => Some(Act::Operator(character)),
                    '%' => Some(Act::Percent),
                    '!' => Some(Act::Factorial),
                    '(' => Some(Act::OpenParen),
                    ')' => Some(Act::CloseParen),
                    '=' => Some(Act::Equals),
                    _ => None,
                };
                if let Some(act) = act {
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
            "Ângulo em graus — clique para radianos"
        } else {
            "Ângulo em radianos — clique para graus"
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

fn history_path() -> Option<PathBuf> {
    let base = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))?;
    Some(base.join("roseus-calculator").join("history.tsv"))
}

fn load_history() -> Vec<Entry> {
    let Some(path) = history_path() else {
        return Vec::new();
    };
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

fn save_history(history: &[Entry]) {
    let Some(path) = history_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut text = String::new();
    for entry in history.iter().take(MAX_HISTORY) {
        text.push_str(&entry.expr.replace(
            |character| matches!(character, '\n' | '\r' | '\t'),
            " ",
        ));
        text.push('\t');
        text.push_str(&engine::format_number(entry.result));
        text.push('\t');
        text.push_str(&engine::format_number(entry.ans_before));
        text.push('\n');
    }
    let _ = fs::write(path, text);
}

const FUNCTION_NAMES: [&str; 11] = [
    "asin", "acos", "atan", "sqrt", "exp", "sin", "cos", "tan", "log", "ln", "abs",
];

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
    expr.replace('*', "×")
        .replace('/', "÷")
        .replace('-', "−")
}

fn ui_number_text(text: &str) -> String {
    text.replace('.', ",")
}

fn expr_ui(expr: &str) -> String {
    ui_number_text(&pretty_expr(expr))
}

fn number_ui(value: f64) -> String {
    ui_number_text(&engine::format_number(value))
}
