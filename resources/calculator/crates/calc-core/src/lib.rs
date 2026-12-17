//! Núcleo sem GUI da Calculadora Roseus Linux.
//!
//! Aqui vivem o motor matemático ([`engine`]), o estado e as ações da
//! calculadora ([`state`]) e a interface de linha de comando ([`cli`]). É a
//! única dependência interna das duas interfaces — a GTK4/libadwaita
//! (fallback) e a `rust-glass` (wgpu) — e não puxa toolkit nenhum: compila
//! tanto no `rustc` 1.85 do Debian trixie quanto na toolchain 1.90 usada pela
//! UI de vidro.
//!
//! A regra é simples: nada aqui conhece GTK, wgpu, clipboard ou janela. As
//! UIs chamam os mesmos métodos, por isso o comportamento (vírgula decimal,
//! histórico, memória, mensagens) é idêntico nas duas janelas.

#![forbid(unsafe_code)]

pub mod cli;
pub mod engine;
pub mod state;

/// Identificador freedesktop do aplicativo.
pub const APP_ID: &str = "org.roseus.Calculator";
/// Nome exibido na janela e no Sobre.
pub const APP_NAME: &str = "Calculadora";
/// Versão do aplicativo, alinhada a `VERSION` da distro (workspace.package).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub use cli::{gcalccmd, parse_launch, print_help, print_version, solve, Launch};
pub use state::{act_for_char, expr_ui, number_ui, Act, Calc, Entry, Outcome, MAX_HISTORY};

/// Protocolo entre o launcher leve e a UI de vidro, compartilhado pelas duas
/// pontas (std-only, sem toolkit). O launcher dispara `roseus-calculator-glass`
/// com [`LAUNCHER_ENV`]; a UI de vidro só imprime [`READY_LINE`] quando o
/// primeiro quadro já foi desenhado, e sai com [`EXIT_NO_GPU`] quando não há
/// GPU utilizável antes disso. O `verify` confere que os dois binários usam
/// estas mesmas constantes.
pub mod protocol {
    /// Código de saída da UI de vidro quando não há GPU utilizável e a janela
    /// não chegou a existir. O launcher também usa esse código no caminho
    /// contrário: se `rust_glass::run` falhar antes do primeiro quadro.
    pub const EXIT_NO_GPU: i32 = 42;
    /// Linha impressa no stdout ao pintar o primeiro quadro.
    pub const READY_LINE: &str = "ROSEUS_CALCULATOR_GLASS_READY";
    /// Marca no ambiente do filho glass de que há um launcher esperando a
    /// linha de READY. Sem ela a linha não é impressa.
    pub const LAUNCHER_ENV: &str = "ROSEUS_CALCULATOR_LAUNCHER";
}
