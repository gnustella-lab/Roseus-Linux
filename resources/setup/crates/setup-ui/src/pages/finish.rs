//! Página final: sucesso da instalação, falha e estado sem resultado.

use gtk::gdk;
use gtk::prelude::*;
use setup_ui_kit::widgets::{
    primary_button, secondary_button, titled_card, Callout, LogView, Page,
};

use crate::app::AppContext;
use crate::state::{InstallOutcome, PageId};

fn pick(pt: bool, pt_text: &'static str, en_text: &'static str) -> &'static str {
    if pt {
        pt_text
    } else {
        en_text
    }
}

pub fn build(ctx: &AppContext) -> gtk::Widget {
    let state = ctx.state();
    let pt = ctx.is_pt();
    let outcome = state.install_outcome.clone();
    let log_lines = state.log_lines.clone();

    let (title, subtitle) = match &outcome {
        InstallOutcome::Success(_) => (ctx.tr("finish.title"), ctx.tr("finish.subtitle")),
        InstallOutcome::Failed { .. } => (
            pick(
                pt,
                "A instalação não foi concluída",
                "Installation did not finish",
            )
            .to_string(),
            pick(
                pt,
                "O instalador encontrou um problema durante a instalação.",
                "The installer encountered a problem during installation.",
            )
            .to_string(),
        ),
        InstallOutcome::Running | InstallOutcome::None => (
            pick(pt, "Instalação", "Installation").to_string(),
            String::new(),
        ),
    };

    let page = Page::new(&title, &subtitle);
    page.set_back_visible(false);
    page.set_next_visible(false);

    match outcome {
        InstallOutcome::Success(message) => {
            build_success(ctx, &page, pt, &message, &log_lines);
        }
        InstallOutcome::Failed {
            step,
            message,
            detail,
        } => {
            build_failed(ctx, &page, pt, &log_lines, step, &message, detail);
        }
        InstallOutcome::Running | InstallOutcome::None => {
            build_idle(ctx, &page, pt);
        }
    }

    page.widget().upcast()
}

fn build_success(
    ctx: &AppContext,
    page: &Page,
    pt: bool,
    message: &str,
    log_lines: &[String],
) {
    let default_body = pick(
        pt,
        "A instalação do Roseus Linux foi concluída.",
        "Roseus Linux installation is complete.",
    );
    let body = if message.trim().is_empty() {
        default_body.to_string()
    } else {
        message.to_string()
    };
    let callout = Callout::success(pick(pt, "Roseus instalada", "Roseus is installed"), &body);
    page.content().append(&callout.widget());

    let steps_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
    steps_box.set_hexpand(true);

    let medium = gtk::Label::new(Some(pick(
        pt,
        "Remova a mídia de instalação quando o computador reiniciar.",
        "Remove the installation medium when the computer restarts.",
    )));
    medium.set_xalign(0.0);
    medium.set_wrap(true);
    steps_box.append(&medium);

    let secure_boot = gtk::Label::new(Some(pick(
        pt,
        "Se o Secure Boot estiver ativo, desative no firmware antes de iniciar o sistema instalado.",
        "If Secure Boot is enabled, disable it in the firmware before booting the installed system.",
    )));
    secure_boot.set_xalign(0.0);
    secure_boot.set_wrap(true);
    steps_box.append(&secure_boot);

    let steps_card = titled_card(
        pick(pt, "Próximos passos", "Next steps"),
        None,
        &steps_box,
    );
    page.content().append(&steps_card);

    if !log_lines.is_empty() {
        let log = LogView::new(120, 220);
        for line in log_lines {
            log.append_line(line);
        }
        let log_card = titled_card(
            pick(pt, "Log da instalação", "Installation log"),
            None,
            &log.widget(),
        );
        page.content().append(&log_card);
    }

    let footer = page.footer_extra();
    let continue_button = secondary_button(pick(pt, "Continuar no live", "Continue in live"));
    let restart_label = ctx.tr("common.restart");
    let restart_button = primary_button(&restart_label);
    footer.append(&continue_button);
    footer.append(&restart_button);

    let ctx_continue = ctx.clone();
    continue_button.connect_clicked(move |_| ctx_continue.close_window());

    let ctx_restart = ctx.clone();
    restart_button.connect_clicked(move |_| ctx_restart.restart_system());
}

fn build_failed(
    ctx: &AppContext,
    page: &Page,
    pt: bool,
    log_lines: &[String],
    step: Option<String>,
    message: &str,
    detail: Option<String>,
) {
    let default_body = pick(
        pt,
        "Ocorreu um erro inesperado no instalador.",
        "An unexpected installer error occurred.",
    );
    let body = if message.trim().is_empty() {
        default_body.to_string()
    } else {
        message.to_string()
    };
    let callout = Callout::danger(
        pick(
            pt,
            "A instalação não foi concluída",
            "Installation did not finish",
        ),
        &body,
    );
    page.content().append(&callout.widget());

    if let Some(step) = step.as_deref().map(str::trim).filter(|text| !text.is_empty()) {
        let step_text = if pt {
            format!("Etapa: {step}")
        } else {
            format!("Step: {step}")
        };
        let step_label = gtk::Label::new(Some(&step_text));
        step_label.add_css_class("setup-mono");
        step_label.set_xalign(0.0);
        step_label.set_hexpand(true);
        step_label.set_wrap(true);
        step_label.set_selectable(true);
        page.content().append(&step_label);
    }

    let safety = gtk::Label::new(Some(pick(
        pt,
        "Se o disco foi alterado, reinicie o computador antes de tentar novamente.",
        "If the disk was changed, restart the computer before trying again.",
    )));
    safety.set_xalign(0.0);
    safety.set_wrap(true);
    page.content().append(&safety);

    let details_text = detail
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            pick(
                pt,
                "Sem detalhes técnicos adicionais.",
                "No additional technical details.",
            )
            .to_string()
        });
    let details_label = gtk::Label::new(Some(&details_text));
    details_label.add_css_class("setup-mono");
    details_label.set_xalign(0.0);
    details_label.set_hexpand(true);
    details_label.set_wrap(true);
    details_label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    details_label.set_selectable(true);
    let details_title = ctx.tr("finish.error_detail");
    let details_expander = gtk::Expander::new(Some(details_title.as_str()));
    details_expander.set_child(Some(&details_label));
    page.content().append(&details_expander);

    let log = LogView::new(140, 260);
    if log_lines.is_empty() {
        log.append_line(pick(pt, "Sem linhas de log.", "No log lines."));
    } else {
        for line in log_lines {
            log.append_line(line);
        }
    }
    let log_card = titled_card(
        pick(pt, "Log da instalação", "Installation log"),
        None,
        &log.widget(),
    );
    page.content().append(&log_card);

    let copy_status = gtk::Label::new(None);
    copy_status.set_xalign(0.0);
    copy_status.set_wrap(true);
    copy_status.set_visible(false);
    page.content().append(&copy_status);

    let footer = page.footer_extra();
    let copy_label = ctx.tr("common.copy_log");
    let copy_button = secondary_button(&copy_label);
    let close_button = primary_button(pick(pt, "Fechar", "Close"));
    footer.append(&copy_button);
    footer.append(&close_button);

    let log_text = log_lines.join("\n");
    let copied_label = pick(pt, "Log copiado", "Log copied").to_string();
    let failed_label = pick(
        pt,
        "Não foi possível copiar o log. Abra os detalhes e selecione o texto manualmente.",
        "Could not copy the log. Open the details and select the text manually.",
    )
    .to_string();
    let copy_button_click = copy_button.clone();
    let copy_status_click = copy_status.clone();
    copy_button.connect_clicked(move |_| match gdk::Display::default() {
        Some(display) => {
            display.clipboard().set_text(&log_text);
            copy_button_click.set_label(&copied_label);
            copy_status_click.set_text(&copied_label);
            copy_status_click.set_visible(true);
        }
        None => {
            copy_status_click.set_text(&failed_label);
            copy_status_click.set_visible(true);
        }
    });

    let ctx_close = ctx.clone();
    close_button.connect_clicked(move |_| ctx_close.close_window());
}

fn build_idle(ctx: &AppContext, page: &Page, pt: bool) {
    let callout = Callout::info(
        pick(
            pt,
            "Nenhuma instalação em andamento.",
            "No installation in progress.",
        ),
        pick(
            pt,
            "Inicie uma instalação pela tela Resumo para acompanhar o progresso.",
            "Start an installation from the Summary screen to follow progress.",
        ),
    );
    page.content().append(&callout.widget());

    let footer = page.footer_extra();
    let start_button = secondary_button(pick(pt, "Voltar ao início", "Return to start"));
    let close_button = primary_button(pick(pt, "Fechar", "Close"));
    footer.append(&start_button);
    footer.append(&close_button);

    let ctx_start = ctx.clone();
    start_button.connect_clicked(move |_| {
        ctx_start.clear_install();
        let _ = ctx_start.refresh_probe();
        ctx_start.navigate(PageId::Welcome);
    });

    let ctx_close = ctx.clone();
    close_button.connect_clicked(move |_| ctx_close.close_window());
}
