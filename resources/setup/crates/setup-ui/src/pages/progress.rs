//! Página de progresso da instalação (T4-08).

use std::cell::Cell;
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::*;
use setup_ipc::EngineMessage;
use setup_ui_kit::widgets::{
    button, ButtonKind, Callout, CalloutKind, LogView, Page, ProgressPanel,
};

use crate::app::AppContext;
use crate::engine::EngineEvent;
use crate::state::{InstallOutcome, PageId};

fn pick(pt: bool, pt_text: &str, en_text: &str) -> String {
    if pt {
        pt_text.to_string()
    } else {
        en_text.to_string()
    }
}

fn is_destructive_step(step: &str) -> bool {
    matches!(
        step,
        "unpack"
            | "copy"
            | "format"
            | "mkfs"
            | "encrypt"
            | "luks"
            | "lvm"
            | "swap"
            | "configure"
            | "bootloader"
            | "install_bootloader"
            | "cleanup"
    )
}

pub fn build(ctx: &AppContext) -> gtk::Widget {
    let pt = ctx.is_pt();
    let title = pick(pt, "Instalando o Roseus Linux", "Installing Roseus Linux");
    let subtitle = pick(
        pt,
        "Não desligue o computador e não remova a mídia enquanto a instalação estiver em andamento.",
        "Do not turn off the computer or remove the medium while installation is in progress.",
    );
    let page = Page::new(&title, &subtitle);
    page.set_back_visible(false);
    page.set_next_visible(false);

    let Some(rx) = ctx.install_events() else {
        let missing = Callout::danger(
            &pick(pt, "Instalação não encontrada", "Installation not found"),
            &pick(
                pt,
                "Nenhuma instalação em andamento.",
                "No installation is in progress.",
            ),
        );
        page.content().append(&missing.widget());

        let back = button(
            &pick(pt, "Voltar ao resumo", "Return to summary"),
            ButtonKind::Primary,
        );
        let ctx_back = ctx.clone();
        back.connect_clicked(move |_| {
            ctx_back.navigate(PageId::Summary);
        });
        page.content().append(&back);

        return page.widget().upcast();
    };

    let progress = ProgressPanel::new(&pick(
        pt,
        "Iniciando a instalação…",
        "Starting installation…",
    ));
    page.content().append(&progress.widget());

    let detail_label = gtk::Label::new(Some(&pick(
        pt,
        "Aguardando o início do motor de instalação.",
        "Waiting for the installation engine to start.",
    )));
    detail_label.add_css_class("setup-page-subtitle");
    detail_label.set_xalign(0.0);
    detail_label.set_hexpand(true);
    detail_label.set_wrap(true);
    page.content().append(&detail_label);

    let callout = Callout::warn(
        &pick(pt, "Instalação em andamento", "Installation in progress"),
        &pick(
            pt,
            "Não desligue o computador durante a instalação.",
            "Do not turn off the computer during installation.",
        ),
    );
    page.content().append(&callout.widget());

    let log_title = gtk::Label::new(Some(&pick(
        pt,
        "Log da instalação",
        "Installation log",
    )));
    log_title.add_css_class("setup-card-title");
    log_title.set_xalign(0.0);
    log_title.set_hexpand(true);
    log_title.set_wrap(true);
    page.content().append(&log_title);

    let log = LogView::new(140, 240);
    page.content().append(&log.widget());

    let cancel_button = button(
        &pick(pt, "Cancelar instalação", "Cancel installation"),
        ButtonKind::Destructive,
    );
    page.footer_extra().append(&cancel_button);

    let committed = Rc::new(Cell::new(false));

    cancel_button.connect_clicked({
        let ctx_cancel = ctx.clone();
        let progress_cancel = progress.clone();
        let log_cancel = log.clone();
        let committed_cancel = committed.clone();
        move |button| {
            if !button.is_sensitive() || committed_cancel.get() {
                return;
            }
            ctx_cancel.cancel_install();
            button.set_sensitive(false);
            progress_cancel.set_label(&pick(
                pt,
                "Cancelamento solicitado…",
                "Cancellation requested…",
            ));
            let line = pick(
                pt,
                "Cancelamento solicitado. Aguardando o motor encerrar.",
                "Cancellation requested. Waiting for the engine to stop.",
            );
            log_cancel.append_line(&line);
            ctx_cancel.update(|state| {
                state.log_lines.push(line.clone());
            });
        }
    });

    let progress_events = progress.clone();
    let detail_events = detail_label.clone();
    let callout_events = callout.clone();
    let log_events = log.clone();
    let cancel_events = cancel_button.clone();
    let committed_events = committed.clone();
    let ctx_events = ctx.clone();

    let _ = glib::spawn_future_local(async move {
        while let Ok(event) = rx.recv().await {
            match event {
                EngineEvent::Message(EngineMessage::Started { steps }) => {
                    let steps_line = if steps.is_empty() {
                        pick(
                            pt,
                            "Etapas: nenhuma etapa informada.",
                            "Steps: none reported.",
                        )
                    } else if pt {
                        format!("Etapas: {}", steps.join(", "))
                    } else {
                        format!("Steps: {}", steps.join(", "))
                    };
                    log_events.append_line(&steps_line);
                    let steps_line_state = steps_line.clone();
                    ctx_events.update(move |state| {
                        state.log_lines.push(steps_line_state);
                    });
                    progress_events.set_label(&pick(
                        pt,
                        "Etapas recebidas, aguardando o início.",
                        "Steps received, waiting to start.",
                    ));
                    detail_events.set_text(&pick(
                        pt,
                        "O motor iniciou e informou a sequência de etapas.",
                        "The engine started and reported the step sequence.",
                    ));
                }
                EngineEvent::Message(EngineMessage::Step {
                    step,
                    title,
                    percent,
                    message,
                }) => {
                    progress_events.set_percent(percent);
                    progress_events.set_label(&title);
                    detail_events.set_text(&message);
                    let line = format!("[{percent}%] {title} — {message}");
                    log_events.append_line(&line);
                    ctx_events.update(|state| {
                        state.log_lines.push(line.clone());
                    });

                    if step == "partition" || is_destructive_step(&step) {
                        let first_commit = !committed_events.get();
                        committed_events.set(true);
                        cancel_events.set_sensitive(false);
                        callout_events.set_kind(CalloutKind::Danger);
                        callout_events.set_title(&pick(
                            pt,
                            "Gravação no disco em andamento",
                            "Writing to disk in progress",
                        ));
                        callout_events.set_body(&pick(
                            pt,
                            "A instalação já começou a gravar no disco. Não desligue o computador.",
                            "Installation has started writing to the disk. Do not turn off the computer.",
                        ));
                        if first_commit {
                            let warning = pick(
                                pt,
                                "A gravação no disco começou. O cancelamento não está mais disponível.",
                                "Writing to the disk has started. Cancellation is no longer available.",
                            );
                            log_events.append_line(&warning);
                            ctx_events.update(move |state| {
                                state.log_lines.push(warning);
                            });
                        }
                    }
                }
                EngineEvent::Message(EngineMessage::Log { line }) => {
                    log_events.append_line(&line);
                    ctx_events.update(move |state| {
                        state.log_lines.push(line);
                    });
                }
                EngineEvent::Message(EngineMessage::Finished { message }) => {
                    let summary = if message.is_empty() {
                        pick(pt, "Instalação concluída.", "Installation completed.")
                    } else {
                        message.clone()
                    };
                    log_events.append_line(&summary);
                    let summary_state = summary.clone();
                    ctx_events.update(move |state| {
                        state.log_lines.push(summary_state);
                        state.install_outcome = InstallOutcome::Success(message);
                    });
                    ctx_events.navigate(PageId::Finish);
                    return;
                }
                EngineEvent::Message(EngineMessage::Error {
                    step,
                    message,
                    detail,
                }) => {
                    let prefix = pick(pt, "Erro", "Error");
                    let detail_text = detail
                        .as_deref()
                        .map(str::trim)
                        .filter(|text| !text.is_empty());
                    let log_entry = match (step.as_deref(), detail_text) {
                        (Some(step_id), Some(extra)) => {
                            format!("{prefix} ({step_id}): {message} — {extra}")
                        }
                        (Some(step_id), None) => format!("{prefix} ({step_id}): {message}"),
                        (None, Some(extra)) => format!("{prefix}: {message} — {extra}"),
                        (None, None) => format!("{prefix}: {message}"),
                    };
                    log_events.append_line(&log_entry);
                    let log_entry_state = log_entry.clone();
                    ctx_events.update(move |state| {
                        state.log_lines.push(log_entry_state);
                        state.install_outcome = InstallOutcome::Failed {
                            step,
                            message,
                            detail,
                        };
                    });
                    ctx_events.navigate(PageId::Finish);
                    return;
                }
                EngineEvent::Failed(detail) => {
                    let message = pick(
                        pt,
                        "O motor encerrou inesperadamente.",
                        "The engine stopped unexpectedly.",
                    );
                    let line = format!(
                        "{}: {detail}",
                        pick(pt, "Falha inesperada", "Unexpected failure")
                    );
                    log_events.append_line(&line);
                    let line_state = line.clone();
                    let message_state = message.clone();
                    ctx_events.update(move |state| {
                        state.log_lines.push(line_state);
                        state.install_outcome = InstallOutcome::Failed {
                            step: None,
                            message: message_state,
                            detail: Some(detail),
                        };
                    });
                    ctx_events.navigate(PageId::Finish);
                    return;
                }
            }
        }
    });

    page.widget().upcast()
}
