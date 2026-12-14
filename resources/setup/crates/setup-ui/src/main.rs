//! `roseus-setup` — instalador da Roseus Linux (GTK4/libadwaita).

use gtk::glib;
use gtk::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

mod app;
mod engine;
mod pages;
mod state;

const APP_ID: &str = "org.roseus.Setup";

fn help_text() -> String {
    "roseus-setup — instalador da Roseus Linux\n\n\
     Uso: roseus-setup [--version] [--help]\n\n\
     Sem argumentos, abre a interface gráfica do instalador.\n\
     O motor privilegiado é executado apenas ao confirmar a instalação."
        .to_string()
}

fn main() -> glib::ExitCode {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--version") | Some("-V") => {
            println!("roseus-setup {}", env!("CARGO_PKG_VERSION"));
            return glib::ExitCode::SUCCESS;
        }
        Some("--help") | Some("-h") => {
            println!("{}", help_text());
            return glib::ExitCode::SUCCESS;
        }
        _ => {}
    }

    let app = adw::Application::builder()
        .application_id(APP_ID)
        .build();
    app.connect_activate(app::build_ui);
    app.run()
}
