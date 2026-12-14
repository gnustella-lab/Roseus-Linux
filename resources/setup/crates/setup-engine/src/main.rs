//! Stub da Onda 0 do motor do instalador Roseus.
//!
//! A implementacao real (probe, particionamento, copia do squashfs, configuracao
//! e orquestracao) entra nas ondas 2 e 3. Aqui so existe o minimo para o
//! workspace compilar sem GTK e responder a `--version`, que e o que o pacote
//! `roseus-setup` valida no build.

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--version") | Some("-V") => {
            println!("roseus-setup-engine {}", env!("CARGO_PKG_VERSION"));
        }
        _ => {
            eprintln!("roseus-setup-engine: stub da Onda 0 (use --version)");
            std::process::exit(1);
        }
    }
}
