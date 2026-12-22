//! Janela do Roseus Voltar.
//!
//! Só lê a lista pública em `/run`; tudo o que muda o sistema passa pelo
//! `roseus-voltar` com `pkexec`, que pede a senha.

use std::path::Path;
use std::process::Command;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};
use voltar::{check_support, current_mount, local_date, point_of_subvolume, read_public_list, Kind, Point};

mod theme;

const TOOL: &str = "/usr/bin/roseus-voltar";

struct Ui {
    window: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    stack: gtk::Stack,
    list: gtk::Box,
    create: gtk::Button,
    spinner: gtk::Spinner,
}

fn main() -> glib::ExitCode {
    if std::env::args().any(|arg| arg == "--version") {
        println!("roseus-voltar-gui {}", env!("CARGO_PKG_VERSION"));
        return glib::ExitCode::SUCCESS;
    }
    let app = adw::Application::builder()
        .application_id("org.roseus.Voltar")
        .build();
    app.connect_activate(|app| {
        if let Some(window) = app.active_window() {
            window.present();
            return;
        }
        theme::install();
        build(app);
    });
    app.run()
}

fn build(app: &adw::Application) {
    let create = gtk::Button::with_label("Criar ponto");
    create.set_tooltip_text(Some("Guardar o sistema como está agora"));
    let spinner = gtk::Spinner::new();
    let header = adw::HeaderBar::new();
    header.pack_start(&create);
    header.pack_end(&spinner);

    let list = gtk::Box::new(gtk::Orientation::Vertical, 18);
    list.set_margin_top(24);
    list.set_margin_bottom(24);
    list.set_margin_start(12);
    list.set_margin_end(12);
    let clamp = adw::Clamp::builder().maximum_size(640).child(&list).build();
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&clamp)
        .build();

    let stack = gtk::Stack::new();
    stack.add_named(&scroll, Some("pontos"));
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&stack));

    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&toasts));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Roseus Voltar")
        .default_width(680)
        .default_height(560)
        .content(&view)
        .build();

    let ui = Rc::new(Ui { window, toasts, stack, list, create, spinner });
    match check_support(current_mount(Path::new("/")).as_ref()) {
        Ok(()) => {
            let clicked = ui.clone();
            ui.create.connect_clicked(move |_| {
                run(&clicked, &["criar"], "Ponto de volta criado.");
            });
            refresh(&ui);
        }
        Err(reason) => {
            ui.create.set_visible(false);
            let page = adw::StatusPage::builder()
                .icon_name("org.roseus.Voltar")
                .title("Pontos de volta indisponíveis")
                .description(reason)
                .build();
            ui.stack.add_named(&page, Some("indisponivel"));
            ui.stack.set_visible_child_name("indisponivel");
        }
    }
    ui.window.present();
}

fn refresh(ui: &Rc<Ui>) {
    while let Some(child) = ui.list.first_child() {
        ui.list.remove(&child);
    }

    let booted = current_mount(Path::new("/"))
        .and_then(|mount| point_of_subvolume(&mount.subvolume).map(str::to_string));
    if booted.is_some() {
        // Vale tanto para quem escolheu um ponto no GRUB quanto para quem
        // acabou de voltar e ainda não reiniciou.
        let banner = adw::Banner::new(
            "Este não é o sistema do próximo boot. Reinicie, ou volte para um ponto para torná-lo definitivo.",
        );
        banner.set_revealed(true);
        ui.list.append(&banner);
    }

    let group = adw::PreferencesGroup::builder()
        .title("Pontos de volta")
        .description(
            "Um ponto é criado antes de cada atualização. Voltar desfaz programas e \
             configurações do sistema; seus arquivos pessoais não mudam.",
        )
        .build();
    let points = read_public_list().unwrap_or_default();
    if points.is_empty() {
        let row = adw::ActionRow::builder()
            .title("Nenhum ponto ainda")
            .subtitle("O primeiro aparece na próxima atualização, ou crie um agora.")
            .build();
        group.add(&row);
    }
    for point in points {
        group.add(&point_row(ui, point, booted.as_deref()));
    }
    ui.list.append(&group);
}

fn point_row(ui: &Rc<Ui>, point: Point, booted: Option<&str>) -> adw::ActionRow {
    let origin = match point.kind {
        Kind::Auto => "automático",
        Kind::Manual => "criado por você, nunca é apagado sozinho",
        Kind::Return => "o sistema de antes da última volta",
    };
    let row = adw::ActionRow::builder()
        .title(glib::markup_escape_text(&point.label))
        .subtitle(format!("{} · {origin}", local_date(point.created)))
        .build();

    let restore = gtk::Button::with_label("Voltar");
    restore.set_valign(gtk::Align::Center);
    let clicked = ui.clone();
    let target = point.clone();
    restore.connect_clicked(move |_| confirm_restore(&clicked, &target));
    row.add_suffix(&restore);

    let delete = gtk::Button::from_icon_name("user-trash-symbolic");
    delete.set_valign(gtk::Align::Center);
    delete.add_css_class("flat");
    delete.set_tooltip_text(Some("Apagar este ponto"));
    delete.update_property(&[gtk::accessible::Property::Label("Apagar este ponto")]);
    delete.set_sensitive(booted != Some(point.id.as_str()));
    let clicked = ui.clone();
    delete.connect_clicked(move |_| confirm_delete(&clicked, &point));
    row.add_suffix(&delete);
    row
}

fn ask(
    ui: &Rc<Ui>,
    heading: &str,
    body: &str,
    action: &str,
    look: adw::ResponseAppearance,
    on_yes: impl Fn() + 'static,
) {
    let dialog = adw::MessageDialog::new(Some(&ui.window), Some(heading), Some(body));
    dialog.add_responses(&[("nao", "Cancelar"), ("sim", action)]);
    dialog.set_response_appearance("sim", look);
    dialog.set_default_response(Some("nao"));
    dialog.set_close_response("nao");
    dialog.connect_response(None, move |_, response| {
        if response == "sim" {
            on_yes();
        }
    });
    dialog.present();
}

fn confirm_restore(ui: &Rc<Ui>, point: &Point) {
    let next = ui.clone();
    let id = point.id.clone();
    ask(
        ui,
        "Voltar para este ponto?",
        &format!(
            "O sistema volta a ser o de {}. Programas instalados depois disso somem; seus \
             arquivos pessoais ficam. O sistema de agora também é guardado, então dá para \
             desfazer.",
            local_date(point.created)
        ),
        "Voltar",
        adw::ResponseAppearance::Suggested,
        move || {
            let done = next.clone();
            run_then(&next, &["voltar", &id], move || offer_restart(&done));
        },
    );
}

fn offer_restart(ui: &Rc<Ui>) {
    let toasts = ui.toasts.clone();
    ask(
        ui,
        "Reinicie para concluir",
        "O ponto escolhido entra em uso no próximo boot. Salve o que estiver aberto antes.",
        "Reiniciar agora",
        adw::ResponseAppearance::Suggested,
        move || {
            if Command::new("systemctl").arg("reboot").spawn().is_err() {
                toasts.add_toast(adw::Toast::new("Não foi possível reiniciar. Use o menu do sistema."));
            }
        },
    );
}

fn confirm_delete(ui: &Rc<Ui>, point: &Point) {
    let next = ui.clone();
    let id = point.id.clone();
    ask(
        ui,
        "Apagar este ponto?",
        &format!(
            "Não será mais possível voltar para {}. O sistema em uso não muda.",
            local_date(point.created)
        ),
        "Apagar",
        adw::ResponseAppearance::Destructive,
        move || run(&next, &["apagar", &id], "Ponto apagado."),
    );
}

fn run(ui: &Rc<Ui>, args: &[&str], done: &'static str) {
    let toasts = ui.toasts.clone();
    run_then(ui, args, move || toasts.add_toast(adw::Toast::new(done)));
}

/// Executa o `roseus-voltar` como root sem travar a janela.
fn run_then(ui: &Rc<Ui>, args: &[&str], on_success: impl FnOnce() + 'static) {
    ui.stack.set_sensitive(false);
    ui.create.set_sensitive(false);
    ui.spinner.start();

    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let result = gio::spawn_blocking(move || {
            Command::new("pkexec").arg(TOOL).args(&args).output()
        })
        .await;
        ui.spinner.stop();
        ui.stack.set_sensitive(true);
        ui.create.set_sensitive(true);
        match result {
            Ok(Ok(output)) if output.status.success() => {
                refresh(&ui);
                on_success();
            }
            // 126: a pessoa fechou o pedido de senha. Não é erro.
            Ok(Ok(output)) if output.status.code() == Some(126) => {}
            // 127: não houve autorização, ou nada na sessão pôde pedir a senha.
            Ok(Ok(output)) if output.status.code() == Some(127) => show_error(
                &ui,
                "Sem autorização de administrador. Confira a senha; se ela nem foi pedida, saia \
                 da sessão e entre de novo.",
            ),
            Ok(Ok(output)) => {
                let text = String::from_utf8_lossy(&output.stderr);
                let text = text.trim().trim_start_matches("roseus-voltar: ");
                show_error(&ui, text);
            }
            _ => show_error(&ui, "Não foi possível executar o roseus-voltar."),
        }
    });
}

fn show_error(ui: &Rc<Ui>, text: &str) {
    let dialog = adw::MessageDialog::new(Some(&ui.window), Some("Não deu certo"), Some(text));
    dialog.add_response("ok", "Fechar");
    dialog.present();
}
