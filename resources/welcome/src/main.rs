// roseus-welcome — aplicativo de boas-vindas da Roseus Linux 0.8.0.
//
// Janela GTK4/libadwaita com navegação responsiva: as abas ficam no cabeçalho
// em telas largas e descem para uma barra inferior quando a janela estreita.
// As cinco páginas são Início, Drivers, Aplicativos, Atalhos e Sobre.
//
// Nada aqui roda como root sem um clique confirmado: a detecção de drivers usa
// subprocessos de leitura (lspci, dkms, fwupd) e o instalador só sobe depois
// do botão e do diálogo de confirmação.
//
// Opções de linha de comando (usadas também pelo teste gráfico em Xephyr):
//   --page=<inicio|drivers|aplicativos|atalhos|sobre>  abre direto na página
//   --os-release=<caminho>                             lê outro os-release
//   --version / --help
use gtk::gio;
use gtk::prelude::*;
use gtk::glib::prelude::ToValue;
use libadwaita as adw;
use libadwaita::prelude::*;

mod pages;
mod system;
mod theme;

use pages::Ctx;

const APP_ID: &str = "org.roseus.Welcome";

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Options {
    pub page: Option<String>,
    pub os_release: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Run(Options),
    Version,
    Help,
}

/// Parser puro: sem GTK, sem display, testável em qualquer máquina.
pub fn parse_args<I: IntoIterator<Item = String>>(args: I) -> (Command, Vec<String>) {
    let mut options = Options::default();
    let mut command: Option<Command> = None;
    let mut warnings = Vec::new();
    let mut iter = args.into_iter().peekable();

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--version" | "-v" => command = Some(Command::Version),
            "--help" | "-h" => command = Some(Command::Help),
            "--page" => {
                let next = iter.peek().cloned();
                match next {
                    Some(value) if !value.is_empty() && !value.starts_with('-') => {
                        iter.next();
                        options.page = Some(value);
                    }
                    Some(value) => warnings.push(format!(
                        "--page exige o id de uma página (recebeu '{value}')"
                    )),
                    None => warnings.push("--page exige o id de uma página".to_string()),
                }
            }
            "--os-release" => {
                let next = iter.peek().cloned();
                match next {
                    Some(value) if !value.is_empty() && !value.starts_with('-') => {
                        iter.next();
                        options.os_release = Some(value);
                    }
                    Some(value) => warnings.push(format!(
                        "--os-release exige o caminho de um arquivo (recebeu '{value}')"
                    )),
                    None => warnings.push("--os-release exige o caminho de um arquivo".to_string()),
                }
            }
            other => {
                if let Some(value) = other.strip_prefix("--page=") {
                    options.page = Some(value.to_string());
                } else if let Some(value) = other.strip_prefix("--os-release=") {
                    options.os_release = Some(value.to_string());
                } else if other.starts_with('-') {
                    warnings.push(format!("argumento desconhecido: {other}"));
                } else {
                    warnings.push(format!("argumento ignorado: {other}"));
                }
            }
        }
    }

    (command.unwrap_or(Command::Run(options)), warnings)
}

fn version_text() -> String {
    format!(
        "roseus-welcome {}\n{} v{} · edição {} · Debian 13 trixie · Cinnamon",
        system::VERSION,
        system::DISTRO,
        system::VERSION,
        system::EDITION
    )
}

fn help_text() -> String {
    let pages = pages::PAGE_IDS.join(", ");
    format!(
        "roseus-welcome — boas-vindas à Roseus Linux\n\n\
         Uso: roseus-welcome [--page=<página>] [--os-release=<arquivo>]\n\
              [--version] [--help]\n\n\
         Páginas: {pages}\n\n\
         Sem --page, abre em 'inicio'. As páginas também podem ser trocadas\n\
         pelos atalhos Alt+1 a Alt+5. O app não altera o sistema ao abrir;\n\
         o instalador só é executado depois de confirmação."
    )
}

fn main() {
    let (command, warnings) = parse_args(std::env::args().skip(1));
    for warning in &warnings {
        eprintln!("roseus-welcome: {warning}");
    }

    match command {
        Command::Version => {
            println!("{}", version_text());
            return;
        }
        Command::Help => {
            println!("{}", help_text());
            return;
        }
        Command::Run(options) => run(options),
    }
}

fn run(options: Options) {
    let app = adw::Application::builder()
        .application_id(APP_ID)
        // NON_UNIQUE: cada invocação é uma janela própria. Sem isso, um
        // `roseus-welcome --page=sobre` com outra instância aberta só traria a
        // janela existente para a frente e a página pedida seria ignorada.
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();

    app.connect_activate(move |app| build_ui(app, &options));

    // run_with_args com só o argv[0]: as opções próprias (--page, --os-release)
    // já foram lidas acima. Se passarmos o argv completo, o GOption do
    // GtkApplication tenta interpretá-las e aborta com "Opção desconhecida".
    let code = app.run_with_args(&["roseus-welcome"]);
    std::process::exit(code.get() as i32);
}

fn build_ui(app: &adw::Application, options: &Options) {
    theme::install();

    let os = system::OsRelease::load(options.os_release.as_deref());
    let machine = system::Machine::collect();
    let live = system::live_session();

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Boas-vindas à Roseus Linux")
        .default_width(1000)
        .default_height(600)
        .build();
    window.set_size_request(720, 480);

    let stack = adw::ViewStack::new();
    stack.set_vexpand(true);
    stack.set_hexpand(true);

    let overlay = adw::ToastOverlay::new();

    let ctx = Ctx {
        window: window.clone(),
        stack: stack.clone(),
        toasts: overlay.clone(),
        os: os.clone(),
        machine,
        live,
    };

    for &(id, title, icon) in pages::SECTIONS {
        let _ = stack.add_titled_with_icon(&build_page(id, &ctx), Some(id), title, icon);
    }

    let header = gtk::HeaderBar::new();
    header.pack_start(&header_brand());

    let top_switcher = adw::ViewSwitcher::new();
    top_switcher.set_policy(adw::ViewSwitcherPolicy::Wide);
    top_switcher.set_stack(Some(&stack));
    header.set_title_widget(Some(&top_switcher));
    header.pack_end(&header_menu());

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);

    let bottom_switcher = adw::ViewSwitcher::new();
    bottom_switcher.set_policy(adw::ViewSwitcherPolicy::Narrow);
    bottom_switcher.set_stack(Some(&stack));
    bottom_switcher.set_halign(gtk::Align::Center);
    bottom_switcher.set_margin_top(3);
    bottom_switcher.set_margin_bottom(3);

    let bottom_bar = gtk::Box::new(gtk::Orientation::Vertical, 0);
    bottom_bar.add_css_class("bottom-bar");
    bottom_bar.append(&bottom_switcher);

    let revealer = gtk::Revealer::new();
    // Crossfade reservaria a altura da barra mesmo escondida: uma faixa vazia.
    revealer.set_transition_type(gtk::RevealerTransitionType::SlideUp);
    revealer.set_transition_duration(160);
    revealer.set_reveal_child(false);
    revealer.set_child(Some(&bottom_bar));
    toolbar.add_bottom_bar(&revealer);

    toolbar.set_content(Some(&stack));
    overlay.set_child(Some(&toolbar));
    window.set_content(Some(&overlay));

    // Navegação responsiva: abaixo de 900px o switcher do cabeçalho sai e a
    // barra inferior entra, sem cortar rótulos nem empurrar o conteúdo.
    let breakpoint = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        900.0,
        adw::LengthUnit::Px,
    ));
    breakpoint.add_setter(&top_switcher, "visible", Some(&false.to_value()));
    breakpoint.add_setter(&revealer, "reveal-child", Some(&true.to_value()));
    window.add_breakpoint(breakpoint);

    connect_actions(app, &window, &ctx);

    let wanted = options.page.as_deref().unwrap_or("inicio");
    let start = match pages::normalize_page(wanted) {
        Some(id) => id,
        None => {
            eprintln!(
                "roseus-welcome: página '{}' não existe; abrindo em 'inicio'",
                wanted
            );
            "inicio"
        }
    };
    ctx.go(start);

    println!(
        "roseus-welcome {} — página inicial: {} — sistema: {} — sessão: {}",
        system::VERSION,
        start,
        os.as_ref()
            .map(|release| release.pretty.as_str())
            .unwrap_or("os-release ilegível"),
        if live { "ao vivo" } else { "instalada" }
    );

    window.present();
}

fn build_page(id: &str, ctx: &Ctx) -> gtk::Widget {
    match id {
        "inicio" => pages::inicio::build(ctx),
        "drivers" => pages::drivers::build(ctx),
        "aplicativos" => pages::aplicativos::build(ctx),
        "atalhos" => pages::atalhos::build(ctx),
        "sobre" => pages::sobre::build(ctx),
        _ => pages::inicio::build(ctx),
    }
}

fn header_brand() -> gtk::Box {
    let brand = gtk::Box::new(gtk::Orientation::Horizontal, 9);
    brand.add_css_class("header-brand");
    brand.set_valign(gtk::Align::Center);
    brand.append(&pages::brand_mark());

    let names = gtk::Box::new(gtk::Orientation::Vertical, 0);
    names.set_valign(gtk::Align::Center);
    names.append(&pages::wordmark("wordmark-header"));

    let tagline = gtk::Label::new(Some(&format!(
        "Linux {} · {}",
        system::VERSION,
        system::EDITION
    )));
    tagline.add_css_class("brand-tagline");
    tagline.set_xalign(0.0);
    names.append(&tagline);

    brand.append(&names);
    brand
}

fn header_menu() -> gtk::MenuButton {
    let menu = gio::Menu::new();
    menu.append(Some("Instalar a Roseus…"), Some("win.install"));
    menu.append(Some("Atalhos"), Some("win.go-atalhos"));
    menu.append(Some("Sobre"), Some("win.go-sobre"));
    menu.append(Some("Fechar a janela"), Some("win.quit"));

    let button = gtk::MenuButton::new();
    button.set_icon_name("open-menu-symbolic");
    button.set_menu_model(Some(&menu));
    button.set_tooltip_text(Some("Menu"));
    button.add_css_class("flat");
    button
}

fn connect_actions(app: &adw::Application, window: &adw::ApplicationWindow, ctx: &Ctx) {
    for (index, &(id, _, _)) in pages::SECTIONS.iter().enumerate() {
        let action = gio::SimpleAction::new(&format!("go-{id}"), None);
        let ctx = ctx.clone();
        let target = id.to_string();
        action.connect_activate(move |_, _| ctx.go(&target));
        window.add_action(&action);

        let accel = format!("<Alt>{}", index + 1);
        app.set_accels_for_action(&format!("win.go-{id}"), &[accel.as_str()]);
    }

    let install = gio::SimpleAction::new("install", None);
    let ctx_install = ctx.clone();
    install.connect_activate(move |_, _| pages::inicio::confirm_install(&ctx_install));
    window.add_action(&install);
    app.set_accels_for_action("win.install", &["<Control>i"]);

    let quit = gio::SimpleAction::new("quit", None);
    let window_quit = window.clone();
    quit.connect_activate(move |_, _| window_quit.close());
    window.add_action(&quit);
    app.set_accels_for_action("win.quit", &["<Control>q"]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn parses_page_with_equals_and_space() {
        let (command, warnings) = parse_args(args(&["--page=drivers"]));
        assert!(warnings.is_empty());
        assert_eq!(
            command,
            Command::Run(Options {
                page: Some("drivers".into()),
                os_release: None,
            })
        );

        let (command, warnings) = parse_args(args(&["--page", "sobre"]));
        assert!(warnings.is_empty());
        match command {
            Command::Run(options) => assert_eq!(options.page.as_deref(), Some("sobre")),
            other => panic!("esperava Run, veio {other:?}"),
        }
    }

    #[test]
    fn parses_os_release_and_ignores_unknown_arguments() {
        let (command, warnings) = parse_args(args(&[
            "--os-release=/tmp/os-release",
            "--qualquer",
            "sobra",
        ]));
        assert_eq!(warnings.len(), 2);
        match command {
            Command::Run(options) => {
                assert_eq!(options.os_release.as_deref(), Some("/tmp/os-release"));
            }
            other => panic!("esperava Run, veio {other:?}"),
        }
    }

    #[test]
    fn page_without_value_warns_and_keeps_running() {
        let (command, warnings) = parse_args(args(&["--page"]));
        assert_eq!(warnings.len(), 1);
        assert_eq!(command, Command::Run(Options::default()));
    }

    #[test]
    fn version_and_help_short_circuit() {
        assert_eq!(parse_args(args(&["--version"])).0, Command::Version);
        assert_eq!(parse_args(args(&["-h"])).0, Command::Help);
        assert!(version_text().contains(system::VERSION));
        assert!(version_text().contains("Roseus Linux"));
        assert!(version_text().contains(system::VERSION));

        let help = help_text();
        for page in pages::PAGE_IDS {
            assert!(help.contains(*page));
        }
        assert!(help.contains("--os-release"));
    }
}