// Página Início: apresentação da distro, instalação na sessão ao vivo,
// resumo real da máquina e o caminho para as outras seções. O instalador é o
// único caminho do app para o instalador roseus-setup e só abre depois de confirmação.
use gtk::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::system;

use super::{
    action_row, emblem, group, notice, page_body, pill, scrollable, wordmark, Ctx,
};

pub fn build(ctx: &Ctx) -> gtk::Widget {
    let body = page_body();
    body.append(&hero(ctx));
    body.append(&install_card(ctx));
    body.append(&machine_card(ctx));
    body.append(&next_steps(ctx));

    let footer = gtk::Label::new(Some(
        "Roseus Linux é software livre sob a licença MIT, feita sobre o Debian \
         sem fork de pacotes. Este app não instala nem remove nada sozinho.",
    ));
    footer.add_css_class("footer");
    footer.set_xalign(0.0);
    footer.set_wrap(true);
    footer.set_margin_top(4);
    body.append(&footer);

    scrollable(&body).upcast()
}

fn hero(ctx: &Ctx) -> gtk::Box {
    let hero = gtk::Box::new(gtk::Orientation::Vertical, 0);
    hero.add_css_class("hero");

    let row = gtk::Box::new(gtk::Orientation::Horizontal, 26);
    let column = gtk::Box::new(gtk::Orientation::Vertical, 8);
    column.set_hexpand(true);

    let eyebrow = gtk::Label::new(Some("ROSEUS LINUX · EDIÇÃO CENTIFOLIA"));
    eyebrow.add_css_class("eyebrow");
    eyebrow.set_xalign(0.0);
    column.append(&eyebrow);

    let word = wordmark("wordmark-hero");
    column.append(&word);

    let title = gtk::Label::new(Some("Sua área de trabalho, pronta para usar."));
    title.add_css_class("hero-title");
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.set_max_width_chars(42);
    column.append(&title);

    let subtitle = gtk::Label::new(Some(&format!(
        "Debian 13 trixie com Cinnamon e kernel {}. Interface em português do \
         Brasil, drivers detectados sem root e tudo o que a distro inclui \
         explicado sem rodeios.",
        ctx.machine.kernel
    )));
    subtitle.add_css_class("hero-sub");
    subtitle.set_xalign(0.0);
    subtitle.set_wrap(true);
    subtitle.set_max_width_chars(64);
    column.append(&subtitle);

    let pills = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    pills.set_margin_top(4);
    pills.append(&pill(
        &format!("v{} · {}", system::VERSION, system::EDITION),
        "",
    ));
    if ctx.live {
        pills.append(&pill("Sessão ao vivo", "warn"));
    } else {
        pills.append(&pill("Sistema instalado", "ok"));
    }
    pills.append(&pill(&ctx.machine.session, "muted"));
    pills.append(&pill(&ctx.machine.arch, "muted"));
    column.append(&pills);

    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    actions.set_margin_top(10);
    let install = gtk::Button::with_label(if ctx.live {
        "Instalar a Roseus"
    } else {
        "Abrir o instalador"
    });
    install.add_css_class("suggested-action");
    {
        let ctx = ctx.clone();
        install.connect_clicked(move |_| confirm_install(&ctx));
    }
    actions.append(&install);

    let drivers = gtk::Button::with_label("Ver drivers");
    drivers.add_css_class("flat");
    {
        let ctx = ctx.clone();
        drivers.connect_clicked(move |_| ctx.go("drivers"));
    }
    actions.append(&drivers);
    column.append(&actions);

    row.append(&column);
    row.append(&emblem());
    hero.append(&row);
    hero
}

fn install_card(ctx: &Ctx) -> gtk::Box {
    let wrap = gtk::Box::new(gtk::Orientation::Vertical, 10);

    let section = group(
        "Instalação",
        if ctx.live {
            "Você está na sessão ao vivo: nada do que fizer aqui é mantido até instalar."
        } else {
            "A Roseus já está instalada neste disco. Reabrir o instalador só é \
             necessário para reinstalar ou trocar o sistema."
        },
    );

    let session = action_row(
        if ctx.live {
            "Sessão ao vivo"
        } else {
            "Sistema instalado"
        },
        if ctx.live {
            "A memória e os arquivos criados agora ficam apenas na RAM. Instale para \
             manter seus dados, aplicativos e configurações."
        } else {
            "O sistema em execução veio do disco. A instalação não é necessária para \
             usar a Roseus."
        },
    );
    session.add_suffix(&pill(
        if ctx.live { "ao vivo" } else { "no disco" },
        if ctx.live { "warn" } else { "ok" },
    ));
    section.add(&session);

    let cta = action_row(
        "Instalar a Roseus no disco",
        "Abre o instalador Roseus. A senha de administrador é pedida ao iniciar \
         a instalação. O instalador pode apagar partições: faça backup antes.",
    );
    let button = gtk::Button::with_label(if ctx.live {
        "Instalar agora"
    } else {
        "Reabrir instalador"
    });
    button.add_css_class("suggested-action");
    button.set_valign(gtk::Align::Center);
    {
        let ctx = ctx.clone();
        button.connect_clicked(move |_| confirm_install(&ctx));
    }
    cta.add_suffix(&button);
    section.add(&cta);

    let requirements = action_row(
        "Antes de começar",
        "O instalador Roseus mostra o disco, o que será apagado e um resumo \
         antes de gravar. Tenha um backup dos arquivos importantes e, em \
         notebooks, o carregador conectado.",
    );
    section.add(&requirements);

    wrap.append(&section);
    wrap.append(&notice(
        "dialog-password-symbolic",
        "Nenhuma senha é pedida ao abrir esta janela. A elevação de privilégio \
         acontece só quando você confirma a abertura do instalador.",
    ));
    wrap
}

fn machine_card(ctx: &Ctx) -> gtk::Box {
    let wrap = gtk::Box::new(gtk::Orientation::Vertical, 12);

    let metrics = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    metrics.set_homogeneous(true);
    metrics.append(&metric("Distro", &format!("v{}", system::VERSION)));
    metrics.append(&metric("Kernel", &ctx.machine.kernel));
    metrics.append(&metric("Memória", &ctx.machine.memory_label()));
    metrics.append(&metric("Sessão", &ctx.machine.session));
    wrap.append(&metrics);

    let section = group(
        "Resumo do sistema",
        "Dados lidos agora de /usr/lib/os-release, /proc e das variáveis da sessão.",
    );

    if let Some(os) = &ctx.os {
        let row = action_row("Distribuição", &os.pretty);
        row.add_suffix(&pill(
            if os.is_roseus() { "Roseus" } else { "detectado" },
            if os.is_roseus() { "ok" } else { "muted" },
        ));
        section.add(&row);
        section.add(&action_row("Base", &os.base_line()));
    } else {
        section.add(&action_row(
            "Distribuição",
            "Roseus Linux (os-release ilegível; exibindo a identidade do pacote)",
        ));
        section.add(&action_row("Base", "Debian 13 trixie"));
    }

    section.add(&action_row("Ambiente", &ctx.machine.desktop_label()));
    section.add(&action_row(
        "Processador",
        &format!("{} · {}", ctx.machine.cpu, ctx.machine.cores_label()),
    ));
    section.add(&action_row(
        "Máquina",
        &format!("{} · arquitetura {}", ctx.machine.hostname, ctx.machine.arch),
    ));
    wrap.append(&section);
    wrap
}

fn metric(label: &str, value: &str) -> gtk::Box {
    let box_ = gtk::Box::new(gtk::Orientation::Vertical, 2);
    box_.add_css_class("metric");
    box_.set_hexpand(true);

    let value_label = gtk::Label::new(Some(value));
    value_label.add_css_class("metric-value");
    value_label.set_xalign(0.0);
    value_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
    box_.append(&value_label);

    let name = gtk::Label::new(Some(label));
    name.add_css_class("metric-label");
    name.set_xalign(0.0);
    box_.append(&name);
    box_
}

fn next_steps(ctx: &Ctx) -> gtk::Box {
    let wrap = gtk::Box::new(gtk::Orientation::Vertical, 10);
    let heading = gtk::Label::new(Some("Por onde continuar"));
    heading.add_css_class("section-title");
    heading.set_xalign(0.0);
    wrap.append(&heading);

    let flow = gtk::FlowBox::new();
    flow.set_selection_mode(gtk::SelectionMode::None);
    flow.set_homogeneous(true);
    flow.set_max_children_per_line(3);
    flow.set_min_children_per_line(1);
    flow.set_column_spacing(12);
    flow.set_row_spacing(12);
    flow.insert(
        &quick_button(
            ctx,
            "video-display-symbolic",
            "Drivers",
            "Veja a placa de vídeo, a rede, o DKMS e o firmware sem pedir senha.",
            "drivers",
        ),
        -1,
    );
    flow.insert(
        &quick_button(
            ctx,
            "view-app-grid-symbolic",
            "Aplicativos",
            "O que já vem na imagem, o que abrir e como instalar mais pela loja.",
            "aplicativos",
        ),
        -1,
    );
    flow.insert(
        &quick_button(
            ctx,
            "preferences-desktop-keyboard-symbolic",
            "Atalhos",
            "Os atalhos do Cinnamon que economizam tempo, com busca por função.",
            "atalhos",
        ),
        -1,
    );
    wrap.append(&flow);
    wrap
}

fn quick_button(
    ctx: &Ctx,
    icon: &str,
    title: &str,
    description: &str,
    target: &str,
) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("quick");
    button.set_hexpand(true);
    button.set_tooltip_text(Some(&format!("Abrir {title}")));

    let content = gtk::Box::new(gtk::Orientation::Vertical, 7);
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 9);
    let image = gtk::Image::from_icon_name(icon);
    image.set_pixel_size(18);
    head.append(&image);
    let title_label = gtk::Label::new(Some(title));
    title_label.add_css_class("quick-title");
    title_label.set_xalign(0.0);
    head.append(&title_label);
    content.append(&head);

    let description_label = gtk::Label::new(Some(description));
    description_label.add_css_class("quick-desc");
    description_label.set_xalign(0.0);
    description_label.set_wrap(true);
    description_label.set_max_width_chars(30);
    content.append(&description_label);
    button.set_child(Some(&content));

    let ctx = ctx.clone();
    let target = target.to_string();
    button.connect_clicked(move |_| ctx.go(&target));
    button
}

/// Confirmação antes de abrir o instalador Roseus. Nada roda como root antes daqui.
pub fn confirm_install(ctx: &Ctx) {
    if !system::installer_available() {
        ctx.toast("O instalador Roseus não está instalado nesta imagem.");
        return;
    }

    let (heading, body) = if ctx.live {
        (
            "Instalar a Roseus no disco?",
            "A sessão ao vivo continua aberta durante a instalação. O instalador \
             Roseus pode apagar partições; faça backup dos arquivos importantes. \
             A senha de administrador será pedida ao iniciar a instalação.",
        )
    } else {
        (
            "Reabrir o instalador da Roseus?",
            "A Roseus já está instalada neste disco. Reabrir o instalador pode \
             alterar o sistema atual. Faça backup antes de continuar.",
        )
    };

    let dialog = adw::MessageDialog::new(Some(&ctx.window), Some(heading), Some(body));
    dialog.add_response("cancel", "Cancelar");
    dialog.add_response("install", "Abrir instalador");
    dialog.set_response_appearance("install", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");

    let ctx = ctx.clone();
    dialog.connect_response(None, move |dialog, response| {
        dialog.close();
        if response != "install" {
            return;
        }
        match system::launch_installer() {
            Ok(()) => ctx.toast("Instalador iniciado. Siga as telas do instalador Roseus."),
            Err(error) => ctx.toast(&format!("Não foi possível abrir o instalador: {error}")),
        }
    });
    dialog.present();
}