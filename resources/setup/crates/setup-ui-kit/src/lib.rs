//! Kit visual do instalador Roseus (`roseus-setup`).
//!
//! Reúne o tema (tokens de cor e CSS base, em `theme`) e os widgets
//! reutilizáveis do fluxo de instalação (em `widgets`). O aplicativo T4 chama
//! `setup_ui_kit::theme::install()` (reexportado como `install`) e
//! `widgets::install_css()` uma vez, depois que o display GTK existe.
//!
//! Também existe `install_kit()`, que faz as duas chamadas na ordem correta.

pub mod theme;
pub mod widgets;

pub use theme::install;

/// Instala o tema Roseus e o CSS dos widgets do kit.
///
/// Atalho para `theme::install(); widgets::install_css();`. Requer um
/// `gdk::Display` padrão já inicializado (dentro de `connect_activate` do
/// `adw::Application`).
pub fn install_kit() {
    theme::install();
    widgets::install_css();
}
