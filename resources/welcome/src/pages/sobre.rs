// Página Sobre: marca, versão real do pacote, links do projeto e licença.
// Os links abrem no navegador padrão pelo GtkUriLauncher, sem shell.
use gtk::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::system;

use super::{
    action_row, emblem, group, open_uri, page_body, pill, scrollable, wordmark, Ctx,
};

const URL_SITE: &str = "https://roseus.stella404.tech/";
const URL_REPO: &str = "https://github.com/gnustella-lab/Linux-Roseus";
const URL_ISSUES: &str = "https://github.com/gnustella-lab/Linux-Roseus/issues";

pub fn build(ctx: &Ctx) -> gtk::Widget {
    let body = page_body();

    let head = gtk::Box::new(gtk::Orientation::Horizontal, 20);
    head.append(&emblem());

    let column = gtk::Box::new(gtk::Orientation::Vertical, 5);
    column.set_hexpand(true);
    let name = wordmark("wordmark-about");
    column.append(&name);

    let tagline = gtk::Label::new(Some(&format!(
        "{} v{} · edição {}",
        system::DISTRO,
        system::VERSION,
        system::EDITION
    )));
    tagline.add_css_class("about-tag");
    tagline.set_xalign(0.0);
    tagline.set_wrap(true);
    column.append(&tagline);

    let description = gtk::Label::new(Some(
        "Debian trixie com Cinnamon, tema e aplicativos próprios. Um sistema \
         feito para funcionar em português do Brasil, com os dados do hardware \
         à vista e sem pedir senha para olhar.",
    ));
    description.add_css_class("dim");
    description.set_xalign(0.0);
    description.set_wrap(true);
    description.set_max_width_chars(64);
    column.append(&description);

    let pills = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    pills.set_margin_top(3);
    pills.append(&pill(&format!("v{}", system::VERSION), ""));
    pills.append(&pill("Debian 13 trixie", "muted"));
    pills.append(&pill("Cinnamon", "muted"));
    column.append(&pills);
    head.append(&column);
    body.append(&head);

    let links = group("Links", "Abre no navegador padrão desta sessão.");
    for (title, subtitle, icon, url) in [
        (
            "Site da Roseus",
            "roseus.stella404.tech",
            "web-browser-symbolic",
            URL_SITE,
        ),
        (
            "Código-fonte",
            "github.com/gnustella-lab/Linux-Roseus",
            "insert-text-symbolic",
            URL_REPO,
        ),
        (
            "Relatar um problema",
            "github.com/gnustella-lab/Linux-Roseus/issues",
            "dialog-warning-symbolic",
            URL_ISSUES,
        ),
    ] {
        let row = action_row(title, subtitle);
        let image = gtk::Image::from_icon_name(icon);
        image.set_pixel_size(16);
        row.add_prefix(&image);

        let open = gtk::Button::with_label("Abrir");
        open.add_css_class("flat");
        open.set_valign(gtk::Align::Center);
        let ctx = ctx.clone();
        let url = url.to_string();
        open.connect_clicked(move |_| open_uri(&ctx, &url));
        row.add_suffix(&open);
        links.add(&row);
    }
    body.append(&links);

    let details = group("Detalhes técnicos", "");
    details.add(&action_row(
        "Versão",
        &format!("v{} · {}", system::VERSION, system::EDITION),
    ));
    details.add(&action_row(
        "Pacote",
        concat!(
            "roseus-welcome ",
            env!("CARGO_PKG_VERSION"),
            " (amd64)"
        ),
    ));
    details.add(&action_row(
        "Em execução",
        &format!(
            "GTK {}.{}.{} · libadwaita {}.{}",
            gtk::major_version(),
            gtk::minor_version(),
            gtk::micro_version(),
            adw::major_version(),
            adw::minor_version()
        ),
    ));
    if let Some(os) = &ctx.os {
        details.add(&action_row("Sistema detectado", &os.pretty));
        details.add(&action_row("Versão do sistema", &os.version_line()));
        details.add(&action_row("Base", &os.base_line()));
    } else {
        details.add(&action_row("Sistema detectado", "os-release ilegível"));
        details.add(&action_row("Base", "Debian 13 trixie"));
    }
    details.add(&action_row("Kernel", &ctx.machine.kernel));
    details.add(&action_row(
        "Licença",
        "MIT, o mesmo texto do arquivo LICENSE na raiz do projeto.",
    ));
    body.append(&details);

    body.append(&license_expander());

    let thanks = gtk::Label::new(Some(
        "Feita sobre o Debian. Obrigado a quem mantém o Debian, o GNOME, o \
         Cinnamon, o Rust e o GTK.",
    ));
    thanks.add_css_class("footer");
    thanks.set_xalign(0.0);
    thanks.set_wrap(true);
    thanks.set_margin_top(4);
    body.append(&thanks);

    scrollable(&body).upcast()
}

fn license_expander() -> gtk::Expander {
    let expander = gtk::Expander::new(Some("Licença MIT"));
    expander.set_expanded(false);

    let text = gtk::Label::new(Some(
        "Copyright (c) 2026 gnustella-lab\n\n\
         Permission is hereby granted, free of charge, to any person obtaining a copy \
         of this software and associated documentation files (the \"Software\"), to deal \
         in the Software without restriction, including without limitation the rights \
         to use, copy, modify, merge, publish, distribute, sublicense, and/or sell \
         copies of the Software, and to permit persons to whom the Software is \
         furnished to do so, subject to the following conditions:\n\n\
         The above copyright notice and this permission notice shall be included in all \
         copies or substantial portions of the Software.\n\n\
         THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR \
         IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, \
         FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE \
         AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER \
         LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, \
         OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE \
         SOFTWARE.",
    ));
    text.add_css_class("license-text");
    text.set_xalign(0.0);
    text.set_wrap(true);
    text.set_selectable(true);
    text.set_margin_top(8);
    text.set_margin_bottom(10);
    text.set_margin_start(10);
    text.set_margin_end(10);
    expander.set_child(Some(&text));
    expander
}