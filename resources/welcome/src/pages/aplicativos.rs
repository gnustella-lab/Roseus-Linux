// Página Aplicativos: o catálogo real da imagem, com o que está instalado e o
// caminho para a loja (GNOME Software + Flathub). Não inventa uma loja própria.
use std::rc::Rc;

use gtk::gio;
use gtk::prelude::*;
use libadwaita::prelude::*;

use crate::system;

use super::{action_row, group, open_uri, page_body, page_header, pill, scrollable, Ctx};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatalogApp {
    pub name: &'static str,
    pub summary: &'static str,
    pub desktop: &'static str,
    pub binary: &'static str,
    pub icon: &'static str,
    pub tag: &'static str,
}

pub const APPS: &[CatalogApp] = &[
    CatalogApp {
        name: "Roseus Calculator",
        summary: "Calculadora científica em Rust, no lugar do gnome-calculator.",
        desktop: "org.roseus.Calculator.desktop",
        binary: "roseus-calculator",
        icon: "accessories-calculator",
        tag: "padrão da distro",
    },
    CatalogApp {
        name: "Monitor do sistema",
        summary: "CPU, memória, rede e processos em um app Rust próprio da Roseus.",
        desktop: "",
        binary: "roseus-monitor",
        icon: "utilities-system-monitor",
        tag: "padrão da distro",
    },
    CatalogApp {
        name: "Uso de disco",
        summary: "Mostra quais pastas ocupam espaço, com varredura cancelável.",
        desktop: "",
        binary: "roseus-disk",
        icon: "drive-harddisk",
        tag: "padrão da distro",
    },
    CatalogApp {
        name: "Roseus Voltar",
        summary: "Desfaz uma atualização que deu errado. Um ponto é criado antes de cada uma.",
        desktop: "org.roseus.Voltar.desktop",
        binary: "roseus-voltar-gui",
        icon: "org.roseus.Voltar",
        tag: "padrão da distro",
    },
    CatalogApp {
        name: "Flectar Mail",
        summary: "Cliente de e-mail nativo da distro, no lugar do Thunderbird.",
        desktop: "com.flectar.mail.desktop",
        binary: "flectar-mail",
        icon: "internet-mail",
        tag: "padrão da distro",
    },
    CatalogApp {
        name: "Helium",
        summary: "Navegador configurado como padrão na imagem.",
        desktop: "helium.desktop",
        binary: "helium",
        icon: "web-browser",
        tag: "padrão da distro",
    },
    CatalogApp {
        name: "GNOME Terminal",
        summary: "Terminal padrão do Cinnamon, com perfil em português.",
        desktop: "org.gnome.Terminal.desktop",
        binary: "gnome-terminal",
        icon: "utilities-terminal",
        tag: "já vem na imagem",
    },
    CatalogApp {
        name: "Nemo",
        summary: "Gerenciador de arquivos do Cinnamon.",
        desktop: "nemo.desktop",
        binary: "nemo",
        icon: "system-file-manager",
        tag: "já vem na imagem",
    },
    CatalogApp {
        name: "Timeshift",
        summary: "Snapshots do sistema antes de grandes mudanças.",
        desktop: "timeshift-gtk.desktop",
        binary: "timeshift-gtk",
        icon: "document-open-recent",
        tag: "já vem na imagem",
    },
    CatalogApp {
        name: "LibreOffice",
        summary: "Suíte de escritório com interface em português do Brasil.",
        desktop: "libreoffice-startcenter.desktop",
        binary: "libreoffice",
        icon: "libreoffice-startcenter",
        tag: "da loja",
    },
    CatalogApp {
        name: "VLC",
        summary: "Reprodutor de vídeo com codecs para a maioria dos formatos.",
        desktop: "vlc.desktop",
        binary: "vlc",
        icon: "vlc",
        tag: "da loja",
    },
    CatalogApp {
        name: "mpv",
        summary: "Reprodutor leve para vídeo local e streaming.",
        desktop: "mpv.desktop",
        binary: "mpv",
        icon: "mpv",
        tag: "da loja",
    },
];

/// Busca por nome, descrição ou etiqueta; vazia devolve o catálogo inteiro.
pub fn filter_apps<'a>(apps: &'a [CatalogApp], query: &str) -> Vec<&'a CatalogApp> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return apps.iter().collect();
    }
    apps.iter()
        .filter(|app| {
            app.name.to_lowercase().contains(&query)
                || app.summary.to_lowercase().contains(&query)
                || app.tag.to_lowercase().contains(&query)
        })
        .collect()
}

pub fn build(ctx: &Ctx) -> gtk::Widget {
    let body = page_body();
    body.append(&page_header(
        "CATÁLOGO",
        "Aplicativos",
        "O que já vem na Roseus e o que abrir pela loja. Os aplicativos \
         próprios são Rust com GTK4; o resto vem do Debian e do Flathub.",
    ));

    let store = group(
        "Loja de aplicativos",
        "A Roseus usa o GNOME Software com o Flathub: um catálogo para o Debian \
         e para os Flatpaks, sem duplicar a origem dos pacotes.",
    );
    let store_row = action_row(
        "GNOME Software",
        "Instala, atualiza e remove aplicativos do Debian e do Flathub.",
    );
    let open = gtk::Button::with_label("Abrir a loja");
    open.add_css_class("suggested-action");
    open.set_valign(gtk::Align::Center);
    {
        let ctx = ctx.clone();
        open.connect_clicked(move |_| open_store(&ctx));
    }
    store_row.add_suffix(&open);
    store.add(&store_row);

    store.add(&action_row(
        "Flathub",
        if system::which("flatpak").is_some() {
            "Flatpak instalado: os apps Flatpak podem aparecer na mesma loja."
        } else {
            "O flatpak não está instalado nesta imagem; a loja ainda cobre o Debian."
        },
    ));
    body.append(&store);

    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some("Buscar por nome ou função…"));
    search.set_size_request(320, -1);
    search.set_halign(gtk::Align::Start);
    search.set_margin_top(2);
    body.append(&search);

    let flow = gtk::FlowBox::new();
    flow.set_selection_mode(gtk::SelectionMode::None);
    flow.set_homogeneous(true);
    flow.set_max_children_per_line(3);
    flow.set_min_children_per_line(1);
    flow.set_column_spacing(12);
    flow.set_row_spacing(12);
    flow.set_valign(gtk::Align::Start);
    body.append(&flow);

    let empty = gtk::Label::new(Some("Nenhum aplicativo corresponde à busca."));
    empty.add_css_class("dim");
    empty.set_xalign(0.0);
    empty.set_visible(false);
    body.append(&empty);

    let rebuild = {
        let flow = flow.clone();
        let empty = empty.clone();
        let ctx = ctx.clone();
        Rc::new(move |query: &str| {
            clear_flow(&flow);
            let matches = filter_apps(APPS, query);
            let is_empty = matches.is_empty();
            for app in matches {
                flow.insert(&app_card(app, &ctx), -1);
            }
            empty.set_visible(is_empty);
        })
    };
    rebuild("");

    {
        let rebuild = rebuild.clone();
        search.connect_search_changed(move |entry| {
            rebuild(entry.text().as_str());
        });
    }

    let sources = group("Fontes", "");
    sources.add(&action_row(
        "Repositório Debian",
        "trixie (stable). É de onde vêm o sistema, o Cinnamon e a maior parte dos apps.",
    ));
    if system::which("flatpak").is_some() {
        sources.add(&action_row(
            "Flathub",
            "O Flathub pode ser configurado como fonte adicional de aplicativos.",
        ));
    }
    body.append(&sources);

    let note = action_row(
        "Sem loja própria",
        "Um segundo catálogo só duplicaria a origem dos pacotes. O GNOME Software já \
         fala com o Debian e com o Flathub, e o menu do Cinnamon lista o que está \
         instalado.",
    );
    note.add_css_class("dim");
    body.append(&note);

    scrollable(&body).upcast()
}

fn clear_flow(flow: &gtk::FlowBox) {
    while let Some(child) = flow.first_child() {
        flow.remove(&child);
    }
}

fn app_installed(app: &CatalogApp) -> bool {
    system::which(app.binary).is_some()
        || (!app.desktop.is_empty() && gio::DesktopAppInfo::new(app.desktop).is_some())
}

fn app_card(app: &CatalogApp, ctx: &Ctx) -> gtk::Box {
    let installed = app_installed(app);

    let card = gtk::Box::new(gtk::Orientation::Vertical, 9);
    card.add_css_class("app-card");
    card.set_hexpand(true);
    card.set_size_request(250, -1);

    let head = gtk::Box::new(gtk::Orientation::Horizontal, 11);
    head.append(&app_icon(app));

    let titles = gtk::Box::new(gtk::Orientation::Vertical, 2);
    titles.set_hexpand(true);
    let name = gtk::Label::new(Some(app.name));
    name.add_css_class("app-name");
    name.set_xalign(0.0);
    name.set_ellipsize(gtk::pango::EllipsizeMode::End);
    titles.append(&name);
    titles.append(&pill(
        if installed { "instalado" } else { app.tag },
        if installed { "ok" } else { "muted" },
    ));
    head.append(&titles);
    card.append(&head);

    let description = gtk::Label::new(Some(app.summary));
    description.add_css_class("app-desc");
    description.set_xalign(0.0);
    description.set_wrap(true);
    description.set_max_width_chars(34);
    card.append(&description);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_halign(gtk::Align::End);
    let action = gtk::Button::with_label(if installed { "Abrir" } else { "Ver na loja" });
    action.add_css_class("flat");
    action.set_tooltip_text(Some(if installed {
        "Abrir este aplicativo"
    } else {
        "Abrir o GNOME Software"
    }));
    if installed {
        let ctx = ctx.clone();
        let app = *app;
        action.connect_clicked(move |_| launch_app(&ctx, &app));
    } else {
        let ctx = ctx.clone();
        action.connect_clicked(move |_| open_store(&ctx));
    }
    footer.append(&action);
    card.append(&footer);
    card
}

fn app_icon(app: &CatalogApp) -> gtk::Widget {
    let has_icon = gtk::gdk::Display::default()
        .map(|display| gtk::IconTheme::for_display(&display).has_icon(app.icon))
        .unwrap_or(false);
    if has_icon {
        let image = gtk::Image::from_icon_name(app.icon);
        image.set_pixel_size(38);
        image.set_valign(gtk::Align::Start);
        return image.upcast();
    }

    let fallback = gtk::Label::new(Some(&initials(app.name)));
    fallback.add_css_class("app-avatar");
    fallback.set_size_request(40, 40);
    fallback.set_valign(gtk::Align::Start);
    fallback.set_halign(gtk::Align::Center);
    fallback.upcast()
}

fn initials(name: &str) -> String {
    let mut out = String::new();
    for word in name.split_whitespace().take(2) {
        if let Some(first) = word.chars().next() {
            out.extend(first.to_uppercase());
        }
    }
    if out.is_empty() {
        "?".to_string()
    } else {
        out
    }
}

fn launch_app(ctx: &Ctx, app: &CatalogApp) {
    if !app.desktop.is_empty() {
        if let Some(info) = gio::DesktopAppInfo::new(app.desktop) {
            if info.launch(&[], gio::AppLaunchContext::NONE).is_ok() {
                ctx.toast(&format!("Abrindo {}.", app.name));
                return;
            }
        }
    }
    match system::launch_program(&[app.binary]) {
        Ok(()) => ctx.toast(&format!("Abrindo {}.", app.name)),
        Err(error) => ctx.toast(&format!(
            "Não foi possível abrir {}: {error}",
            app.name
        )),
    }
}

fn open_store(ctx: &Ctx) {
    if system::which("gnome-software").is_some() {
        match system::launch_program(&["gnome-software"]) {
            Ok(()) => {
                ctx.toast("Loja aberta.");
                return;
            }
            Err(error) => {
                ctx.toast(&format!("A loja falhou ao abrir: {error}"));
                return;
            }
        }
    }
    open_uri(ctx, "appstream://org.gnome.Software.desktop");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_query_returns_the_whole_catalog() {
        assert_eq!(filter_apps(APPS, "").len(), APPS.len());
        assert_eq!(filter_apps(APPS, "   ").len(), APPS.len());
    }

    #[test]
    fn filters_by_name_summary_and_tag_ignoring_case() {
        let calc = filter_apps(APPS, "CALC");
        assert!(calc.iter().any(|app| app.name == "Roseus Calculator"));

        let rust = filter_apps(APPS, "rust");
        assert!(rust.iter().any(|app| app.name == "Roseus Calculator"));
        assert!(rust.iter().any(|app| app.name == "Monitor do sistema"));

        let store = filter_apps(APPS, "da loja");
        assert!(store.iter().any(|app| app.name == "VLC"));

        assert!(filter_apps(APPS, "zzz-inexistente").is_empty());
    }

    #[test]
    fn initials_use_two_visible_words() {
        assert_eq!(initials("Roseus Calculator"), "RC");
        assert_eq!(initials("mpv"), "M");
        assert_eq!(initials(""), "?");
    }
}