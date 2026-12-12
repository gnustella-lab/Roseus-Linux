// Estrutura comum das páginas. Cada página é construída uma vez e empilhada
// num adw::ViewStack; a navegação responsiva do cabeçalho troca de página.
use std::rc::Rc;

use gtk::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::system::{Machine, OsRelease};

pub mod aplicativos;
pub mod atalhos;
pub mod drivers;
pub mod inicio;
pub mod sobre;

/// Ordem fixa das seções. Os ids são contrato público: --page=<id>, os
/// atalhos Alt+1..5 e os links internos dependem deles.
pub const SECTIONS: &[(&str, &str, &str)] = &[
    ("inicio", "Início", "go-home-symbolic"),
    ("drivers", "Drivers", "video-display-symbolic"),
    ("aplicativos", "Aplicativos", "view-app-grid-symbolic"),
    ("atalhos", "Atalhos", "preferences-desktop-keyboard-symbolic"),
    ("sobre", "Sobre", "help-about-symbolic"),
];

pub const PAGE_IDS: &[&str] = &["inicio", "drivers", "aplicativos", "atalhos", "sobre"];

/// Aceita o id exato, com espaços acidentais ou maiúsculas; devolve o id
/// canônico que o ViewStack usa.
pub fn normalize_page(id: &str) -> Option<&'static str> {
    let id = id.trim();
    PAGE_IDS
        .iter()
        .copied()
        .find(|page| page.eq_ignore_ascii_case(id))
}

#[derive(Clone)]
pub struct Ctx {
    pub window: adw::ApplicationWindow,
    pub stack: adw::ViewStack,
    pub toasts: adw::ToastOverlay,
    pub os: Option<OsRelease>,
    pub machine: Machine,
    pub live: bool,
}

impl Ctx {
    /// Troca a página. O ViewSwitcher e a barra inferior acompanham o stack.
    pub fn go(&self, id: &str) {
        if self.stack.child_by_name(id).is_none() {
            return;
        }
        self.stack.set_visible_child_name(id);
    }

    pub fn toast(&self, message: &str) {
        let toast = adw::Toast::new(message);
        toast.set_timeout(5);
        self.toasts.add_toast(toast);
    }
}

/// Corpo padrão de uma página: margens consistentes e espaçamento vertical.
pub fn page_body() -> gtk::Box {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 18);
    body.set_margin_top(28);
    body.set_margin_bottom(34);
    body.set_margin_start(28);
    body.set_margin_end(28);
    body
}

/// Cabeçalho padrão: etiqueta curta, título grande e subtítulo.
pub fn page_header(eyebrow: &str, title: &str, subtitle: &str) -> gtk::Box {
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 4);

    if !eyebrow.is_empty() {
        let label = gtk::Label::new(Some(eyebrow));
        label.add_css_class("eyebrow");
        label.set_xalign(0.0);
        box_.append(&label);
    }

    let title_label = gtk::Label::new(Some(title));
    title_label.add_css_class("page-title");
    title_label.set_xalign(0.0);
    title_label.set_wrap(true);
    box_.append(&title_label);

    if !subtitle.is_empty() {
        let subtitle_label = gtk::Label::new(Some(subtitle));
        subtitle_label.add_css_class("page-subtitle");
        subtitle_label.set_xalign(0.0);
        subtitle_label.set_wrap(true);
        subtitle_label.set_max_width_chars(76);
        box_.append(&subtitle_label);
    }
    box_
}

/// Wordmark: minúsculo, sem ponto, e só a inicial em rosa.
pub fn wordmark_markup() -> &'static str {
    "<span foreground=\"#e978a0\">r</span>oseus"
}

pub fn wordmark(class: &str) -> gtk::Label {
    let label = gtk::Label::new(None);
    label.set_markup(wordmark_markup());
    label.add_css_class("wordmark");
    label.add_css_class(class);
    label.set_xalign(0.0);
    label
}

/// Marca compacta para o cabeçalho: quadrado grafite com o r rosa.
pub fn brand_mark() -> gtk::Box {
    let box_ = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    box_.add_css_class("brand-mark");
    box_.set_valign(gtk::Align::Center);

    let letter = gtk::Label::new(Some("r"));
    letter.add_css_class("brand-mark-letter");
    letter.set_halign(gtk::Align::Center);
    letter.set_valign(gtk::Align::Center);
    letter.set_hexpand(true);
    letter.set_vexpand(true);
    box_.append(&letter);
    box_
}

/// Emblema grande da marca, usado no hero e no Sobre.
pub fn emblem() -> gtk::Box {
    let box_ = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    box_.add_css_class("emblem");
    box_.set_valign(gtk::Align::Start);

    let letter = gtk::Label::new(Some("r"));
    letter.add_css_class("emblem-letter");
    letter.set_halign(gtk::Align::Center);
    letter.set_valign(gtk::Align::Center);
    letter.set_hexpand(true);
    letter.set_vexpand(true);
    box_.append(&letter);
    box_
}

/// Pílula curta. A classe extra pode ser "ok", "warn" ou "muted".
pub fn pill(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("pill");
    if !class.is_empty() {
        label.add_css_class(class);
    }
    label.set_valign(gtk::Align::Center);
    label
}

/// Corpo rolável com clamp: nada de texto esticando em telas largas.
pub fn scrollable(child: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    let clamp = adw::Clamp::new();
    clamp.set_maximum_size(900);
    clamp.set_tightening_threshold(740);
    clamp.set_child(Some(child));

    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_hscrollbar_policy(gtk::PolicyType::Never);
    scrolled.set_vexpand(true);
    scrolled.set_child(Some(&clamp));
    scrolled
}

/// Grupo de preferências com título e descrição opcional.
pub fn group(title: &str, description: &str) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::new();
    group.set_title(title);
    if !description.is_empty() {
        group.set_description(Some(description));
    }
    group
}

/// Linha de ação com título e subtítulo que quebra em vez de elidir.
pub fn action_row(title: &str, subtitle: &str) -> adw::ActionRow {
    let row = adw::ActionRow::new();
    row.set_title(title);
    if !subtitle.is_empty() {
        row.set_subtitle(subtitle);
        row.set_subtitle_lines(0);
    }
    row
}

/// Aviso informativo com ícone — para dicas e limites do diagnóstico.
pub fn notice(icon: &str, text: &str) -> gtk::Box {
    let box_ = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    box_.add_css_class("notice");

    let image = gtk::Image::from_icon_name(icon);
    image.add_css_class("notice-icon");
    image.set_pixel_size(16);
    image.set_valign(gtk::Align::Start);
    box_.append(&image);

    let label = gtk::Label::new(Some(text));
    label.add_css_class("notice-text");
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_hexpand(true);
    box_.append(&label);
    box_
}

/// Caixa de texto somente-leitura com a saída de um comando.
pub fn output_view(text: &str, min_height: i32) -> gtk::Frame {
    let view = gtk::TextView::new();
    view.add_css_class("diag");
    view.set_editable(false);
    view.set_cursor_visible(false);
    view.set_monospace(true);
    view.set_wrap_mode(gtk::WrapMode::WordChar);
    view.set_top_margin(8);
    view.set_bottom_margin(8);
    view.set_left_margin(10);
    view.set_right_margin(10);
    view.buffer().set_text(text);

    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_child(Some(&view));
    scrolled.set_min_content_height(min_height);
    scrolled.set_max_content_height(360);
    scrolled.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);

    let frame = gtk::Frame::new(None);
    frame.add_css_class("diag-frame");
    frame.set_child(Some(&scrolled));
    frame
}

/// Botão que copia um diagnóstico e avisa por toast.
pub fn copy_button(ctx: &Ctx, text: Rc<str>, label: &str) -> gtk::Button {
    let button = gtk::Button::with_label(label);
    button.add_css_class("flat");
    button.set_tooltip_text(Some("Copiar para a área de transferência"));

    let ctx = ctx.clone();
    button.connect_clicked(move |button| {
        if let Some(display) = gtk::gdk::Display::default() {
            display.clipboard().set_text(text.as_ref());
            ctx.toast("Diagnóstico copiado para a área de transferência.");
            button.set_label("Copiado");
        } else {
            ctx.toast("Não foi possível acessar a área de transferência.");
        }
    });
    button
}

/// Abre um link no navegador padrão pelo GtkUriLauncher (sem shell).
pub fn open_uri(ctx: &Ctx, url: &str) {
    let launcher = gtk::UriLauncher::new(url);
    let window = ctx.window.clone();
    let ctx = ctx.clone();
    launcher.launch(Some(&window), gtk::gio::Cancellable::NONE, move |result| {
        if let Err(error) = result {
            ctx.toast(&format!("Não foi possível abrir o link: {error}"));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_ids_are_the_public_contract() {
        assert_eq!(
            PAGE_IDS,
            &["inicio", "drivers", "aplicativos", "atalhos", "sobre"]
        );
        assert_eq!(SECTIONS.len(), PAGE_IDS.len());
        for (index, (id, _, _)) in SECTIONS.iter().enumerate() {
            assert_eq!(*id, PAGE_IDS[index]);
        }
    }

    #[test]
    fn normalize_page_accepts_case_and_spaces() {
        assert_eq!(normalize_page("inicio"), Some("inicio"));
        assert_eq!(normalize_page("  DRIVERS "), Some("drivers"));
        assert_eq!(normalize_page("Sobre"), Some("sobre"));
        assert_eq!(normalize_page("sistema"), None);
        assert_eq!(normalize_page(""), None);
    }

    #[test]
    fn wordmark_is_lowercase_rose_without_dot() {
        let markup = wordmark_markup();
        assert!(markup.starts_with("<span foreground=\"#e978a0\">r</span>"));
        assert!(markup.ends_with("oseus"));
        assert!(!markup.ends_with('.'));
        assert!(!markup.contains("Roseus"));
    }
}