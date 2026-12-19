//! Binario da UI de vidro da Calculadora Roseus (`roseus-calculator-glass`).
//!
//! Nao e' o ponto de entrada do usuario: o launcher `/usr/bin/roseus-calculator`
//! trata a CLI e decide entre este binario (vidro, rust-glass/wgpu) e o
//! `roseus-calculator-gtk` (fallback). Invocado direto, este binario tambem
//! aceita `--solve`, `--gcalccmd`, `--version` e `--help` (via calc-core, sem
//! tocar em GPU), `--degrees`/`--radians`, e dois modos internos de QA:
//!
//! - `--probe-gpu`: imprime o adapter encontrado e sai 0; sem GPU (ou so'
//!   adapter de CPU) sai 42 com o motivo no stderr. Nao abre janela.
//! - `--capture DIR`: renderiza a janela sem display (Headless do rust-glass)
//!   em estados fixos e grava BMPs em DIR (visao geral 1000x540, minimo
//!   900x500, historico oculto, Sobre aberto). Precisa de GPU; nao abre janela.
//!
//! Protocolo com o launcher (constantes em calc_core::protocol):
//! - quando `ROSEUS_CALCULATOR_LAUNCHER` esta no ambiente, imprime
//!   `ROSEUS_CALCULATOR_GLASS_READY` no stdout ao pintar o primeiro quadro
//!   (depois de `setup`/primeiro `update`, com janela criada e visivel no
//!   caminho) e so' aceita adapter que nao seja de CPU;
//! - sem GPU utilizavel, ou se `rust_glass::run` falhar antes do primeiro
//!   quadro, sai com codigo 42; o launcher cai no GTK.
//! - invocado com `--ui=glass` (forcado) ou direto, aceita ate' adapter de
//!   CPU e nao imprime READY.
//!
//! A toolchain e' Rust 1.90+ (edition 2024) — ver docs/RUST-MIGRATION.md.

mod app;
mod probe;
mod theme;

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use calc_core::protocol::{EXIT_NO_GPU, LAUNCHER_ENV};
use calc_core::{Launch, gcalccmd, parse_launch, print_help, print_version, solve};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();

    // Modos internos de QA primeiro: nao passam pelo parse_launch.
    if args.iter().any(|arg| arg == "--probe-gpu") {
        return probe_command();
    }
    if let Some(position) = args.iter().position(|arg| arg == "--capture") {
        let Some(dir) = args.get(position + 1) else {
            eprintln!("roseus-calculator-glass: --capture exige um diretorio de destino");
            return ExitCode::from(2);
        };
        return match app::capture_dir(PathBuf::from(dir)) {
            Ok(files) => {
                for file in files {
                    println!("{file}");
                }
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("roseus-calculator-glass: captura falhou: {error}");
                ExitCode::from(1)
            }
        };
    }

    // CLI de console antes de qualquer GPU: --solve/--version/--help nunca
    // dependem da UI de vidro.
    match parse_launch(&args, false) {
        Launch::Gui { degrees, ignored } => run_gui(degrees, ignored),
        Launch::Solve { expr, degrees } => ExitCode::from(solve(&expr, degrees) as u8),
        Launch::Cli {
            degrees,
            initial: Some(initial),
        } => ExitCode::from(gcalccmd(degrees, Some(initial)) as u8),
        Launch::Cli {
            degrees,
            initial: None,
        } => ExitCode::from(gcalccmd(degrees, None) as u8),
        Launch::Version { cli } => {
            print_version(cli);
            ExitCode::SUCCESS
        }
        Launch::Help { cli } => {
            print_help(cli);
            ExitCode::SUCCESS
        }
        Launch::Error(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}

/// `--probe-gpu`: diagnostico para scripts e QA.
fn probe_command() -> ExitCode {
    match probe::probe_adapter() {
        Ok(info) if info.cpu => {
            eprintln!(
                "roseus-calculator-glass: sem GPU dedicada/utilizavel (apenas adapter de CPU: {})",
                info.description
            );
            ExitCode::from(EXIT_NO_GPU as u8)
        }
        Ok(info) => {
            println!("{}", info.description);
            ExitCode::SUCCESS
        }
        Err(reason) => {
            eprintln!("roseus-calculator-glass: sem GPU utilizavel: {reason}");
            ExitCode::from(EXIT_NO_GPU as u8)
        }
    }
}

fn run_gui(degrees: bool, ignored: Vec<String>) -> ExitCode {
    if !ignored.is_empty() {
        eprintln!(
            "roseus-calculator: argumento ignorado: {}",
            ignored.join(" ")
        );
    }

    let launched_by_launcher = env::var_os(LAUNCHER_ENV).is_some();

    // Sonda antes de abrir janela: em VM/driver quebrado o erro e' limpo e
    // rapido, e no modo auto (chamado pelo launcher) adapter de CPU recusa.
    match probe::probe_adapter() {
        Ok(info) if info.cpu && launched_by_launcher => {
            eprintln!(
                "roseus-calculator-glass: apenas adapter de CPU ({}); deixando o fallback GTK abrir.",
                info.description
            );
            return ExitCode::from(EXIT_NO_GPU as u8);
        }
        Ok(_) => {}
        Err(reason) => {
            eprintln!("roseus-calculator-glass: sem GPU utilizavel: {reason}");
            return ExitCode::from(EXIT_NO_GPU as u8);
        }
    }

    let ready = Arc::new(AtomicBool::new(false));
    let app = app::Calculator::new(degrees, ready.clone());
    let options = theme::window_options();
    match rust_glass::run(options, app) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("roseus-calculator-glass: {error}");
            // Se o primeiro update nunca rodou, a janela nao chegou a existir:
            // o launcher em modo auto deve cair no GTK (codigo 42). Depois do
            // primeiro quadro, uma falha e' do glass e nao reabre nada.
            if !ready.load(Ordering::SeqCst) && launched_by_launcher {
                ExitCode::from(EXIT_NO_GPU as u8)
            } else {
                ExitCode::from(1)
            }
        }
    }
}
