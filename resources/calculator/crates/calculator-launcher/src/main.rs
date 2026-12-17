// roseus-calculator — launcher e CLI da calculadora nativa da Roseus Linux.
//
// Trata a linha de comando sem tocar em GPU/GTK (--solve, --version, --help e
// o modo console compatível com gcalccmd). Para abrir a janela, escolhe entre
// a UI de vidro (roseus-calculator-glass, rust-glass/wgpu) e a UI GTK de
// fallback (roseus-calculator-gtk); ver crates/calculator-launcher/src/lib.rs
// e resources/calculator/README.md.
//
// O binário gcalccmd é um symlink para roseus-calculator criado pelo pacote;
// o argv[0] continua sendo respeitado.
use std::env;

use calc_core::{gcalccmd, parse_launch, print_help, print_version, solve, Launch};
use calculator_launcher::{launch_gui, resolve_ui, split_ui_flag, UI_ENV};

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

    // --ui e' do launcher, nao do calculo: sai antes do parse_launch.
    let (flag, args) = match split_ui_flag(&args) {
        Ok(pair) => pair,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let env_value = env::var(UI_ENV).ok();
    let (pref, warning) = resolve_ui(flag, env_value.as_deref());
    if let Some(warning) = warning {
        eprintln!("{warning}");
    }

    match parse_launch(&args, invoked_as_cli) {
        Launch::Gui { degrees, ignored } => {
            if !ignored.is_empty() {
                eprintln!(
                    "roseus-calculator: argumento ignorado: {}",
                    ignored.join(" ")
                );
            }
            std::process::exit(launch_gui(pref, degrees));
        }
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
