//! Stub da Onda 0 da interface do instalador Roseus.
//!
//! A UI GTK4/libadwaita completa entra na Onda 4. Por enquanto o binario so
//! compila sem GTK e responde a `--version`, permitindo validar workspace,
//! empacotamento e integracao antes das telas.

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--version") | Some("-V") => {
            println!("roseus-setup {}", env!("CARGO_PKG_VERSION"));
        }
        _ => {
            eprintln!("roseus-setup: stub da Onda 0 (use --version)");
            std::process::exit(1);
        }
    }
}
