// Página Drivers: diagnóstico somente leitura e sem bloquear a interface.
//
// A varredura roda numa thread e envia um retrato por etapa (lspci, dkms,
// fwupd); o spinner some quando o último chega. A leitura não usa privilégio. A
// única ação é o driver da NVIDIA, que abre um terminal e pede a senha lá.
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use gtk::glib;
use gtk::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::system::{self, DriverReport, Stage};

use super::{
    action_row, copy_button, group, notice, open_uri, output_view, page_body, page_header,
    scrollable, Ctx,
};

const WAITING_PCI: &str = "Consultando lspci -k…";
const WAITING_DKMS: &str = "Consultando o dkms…";
const WAITING_FWUPD: &str = "Consultando o fwupd…";

#[derive(Clone)]
struct Ui {
    ctx: Ctx,
    loading: gtk::Box,
    spinner: gtk::Spinner,
    gpu: adw::ActionRow,
    network: adw::ActionRow,
    dkms: adw::ActionRow,
    firmware: adw::ActionRow,
    detail: gtk::Box,
}

pub fn build(ctx: &Ctx) -> gtk::Widget {
    let body = page_body();

    let header = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    let titles = page_header(
        "HARDWARE",
        "Drivers",
        "O que a máquina tem e qual driver está em uso. A leitura roda em \
         segundo plano, sem root e sem travar a janela.",
    );
    titles.set_hexpand(true);
    header.append(&titles);

    let refresh = gtk::Button::from_icon_name("view-refresh-symbolic");
    refresh.add_css_class("flat");
    refresh.set_valign(gtk::Align::Center);
    refresh.set_tooltip_text(Some("Ler o hardware novamente"));
    header.append(&refresh);
    body.append(&header);

    let banner = adw::Banner::new(
        "A leitura não muda nada. Um driver só é instalado se você pedir.",
    );
    banner.set_revealed(true);
    body.append(&banner);

    let loading = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let spinner = gtk::Spinner::new();
    spinner.start();
    loading.append(&spinner);
    let loading_label = gtk::Label::new(Some(
        "Lendo vídeo, rede, módulos do kernel e firmware…",
    ));
    loading_label.add_css_class("dim");
    loading.append(&loading_label);
    body.append(&loading);

    let summary = group(
        "Resumo",
        "Lê lspci -k, dkms status e fwupdmgr get-devices como o seu usuário.",
    );
    let gpu = action_row("Vídeo", WAITING_PCI);
    let network = action_row("Rede", WAITING_PCI);
    let dkms = action_row("Módulos de terceiros", WAITING_DKMS);
    let firmware = action_row("Firmware", WAITING_FWUPD);
    summary.add(&gpu);
    summary.add(&network);
    summary.add(&dkms);
    summary.add(&firmware);

    if system::which("gnome-software").is_some() {
        let updates = gtk::Button::with_label("Atualizações");
        updates.add_css_class("flat");
        updates.set_valign(gtk::Align::Center);
        updates.set_tooltip_text(Some("Abrir o app de atualizações (fwupd)"));
        let ctx = ctx.clone();
        updates.connect_clicked(move |_| {
            open_uri(&ctx, "appstream://org.gnome.Software.desktop");
        });
        firmware.add_suffix(&updates);
    }
    body.append(&summary);

    let detail = gtk::Box::new(gtk::Orientation::Vertical, 14);
    body.append(&detail);

    body.append(&notice(
        "dialog-information-symbolic",
        "Placas Intel e AMD já funcionam com o driver do kernel. Os comandos \
         sugeridos são para você revisar e executar no terminal.",
    ));

    let ui = Rc::new(Ui {
        ctx: ctx.clone(),
        loading,
        spinner,
        gpu,
        network,
        dkms,
        firmware,
        detail,
    });

    let pending: Rc<RefCell<Option<Receiver<DriverReport>>>> = Rc::new(RefCell::new(None));
    let poll: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));

    let start = {
        let ui = ui.clone();
        let pending = pending.clone();
        let poll = poll.clone();
        Rc::new(move || {
            reset(&ui);
            if let Some(source) = poll.borrow_mut().take() {
                source.remove();
            }
            let (sender, receiver) = mpsc::channel();
            *pending.borrow_mut() = Some(receiver);
            system::spawn_driver_scan(sender);
            *poll.borrow_mut() = Some(install_poll(ui.clone(), pending.clone()));
        })
    };

    {
        let start = start.clone();
        refresh.connect_clicked(move |_| start());
    }

    // A leitura de hardware (lspci/dkms/fwupdmgr) só começa quando a página
    // Drivers fica visível. Antes ela disparava em toda abertura do app, mesmo
    // com a janela em Início; em máquinas com fwupd isso custa I/O e CPU sem
    // que ninguém esteja olhando o diagnóstico.
    let started = Rc::new(Cell::new(false));
    let trigger = start.clone();
    ctx.stack.connect_visible_child_name_notify(move |stack| {
        if stack
            .visible_child_name()
            .map(|name| name.as_str() == "drivers")
            .unwrap_or(false)
            && !started.replace(true)
        {
            trigger();
        }
    });

    scrollable(&body).upcast()
}

fn install_poll(
    ui: Rc<Ui>,
    pending: Rc<RefCell<Option<Receiver<DriverReport>>>>,
) -> glib::SourceId {
    glib::timeout_add_local(Duration::from_millis(180), move || {
        let event = {
            let slot = pending.borrow();
            let Some(receiver) = slot.as_ref() else {
                return glib::ControlFlow::Break;
            };
            receiver.try_recv()
        };

        match event {
            Ok(report) => {
                let ready = report.stage == Stage::Ready;
                apply(&ui, &report);
                if ready {
                    *pending.borrow_mut() = None;
                    return glib::ControlFlow::Break;
                }
                glib::ControlFlow::Continue
            }
            Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(TryRecvError::Disconnected) => {
                *pending.borrow_mut() = None;
                ui.spinner.stop();
                ui.loading.set_visible(false);
                clear(&ui.detail);
                ui.detail.append(&notice(
                    "dialog-warning-symbolic",
                    "A leitura foi interrompida antes de terminar. Use o botão \
                     de atualizar para tentar de novo.",
                ));
                glib::ControlFlow::Break
            }
        }
    })
}

fn reset(ui: &Ui) {
    ui.spinner.start();
    ui.loading.set_visible(true);
    ui.gpu.set_subtitle(WAITING_PCI);
    ui.network.set_subtitle(WAITING_PCI);
    ui.dkms.set_subtitle(WAITING_DKMS);
    ui.firmware.set_subtitle(WAITING_FWUPD);
    clear(&ui.detail);
}

fn clear(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn apply(ui: &Ui, report: &DriverReport) {
    if report.pci.is_some() {
        match report.gpu() {
            Some(device) => ui.gpu.set_subtitle(&device.label()),
            None => ui.gpu.set_subtitle(
                "Nenhuma placa de vídeo PCI encontrada. A máquina pode ser virtual \
                 ou o lspci pode ter falhado.",
            ),
        }
        match report.network() {
            Some(device) => ui.network.set_subtitle(&device.label()),
            None => ui.network.set_subtitle(
                "Nenhuma placa de rede PCI encontrada (Wi-Fi USB e modems não \
                 aparecem no lspci).",
            ),
        }
    }

    if report.dkms.is_some() {
        ui.dkms.set_subtitle(&report.dkms_summary());
    }

    if report.stage == Stage::Firmware || report.stage == Stage::Ready {
        ui.firmware.set_subtitle(&report.firmware_summary());
    }

    if report.stage != Stage::Ready {
        return;
    }

    ui.spinner.stop();
    ui.loading.set_visible(false);
    clear(&ui.detail);

    if !report.hints.is_empty() {
        let suggestions = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let title = gtk::Label::new(Some("Sugestões"));
        title.add_css_class("section-title");
        title.set_xalign(0.0);
        suggestions.append(&title);
        for hint in &report.hints {
            suggestions.append(&notice("dialog-information-symbolic", hint));
        }
        ui.detail.append(&suggestions);
    }

    if report.nvidia() && !report.nvidia_proprietary() && system::nvidia_installer_available() {
        let nvidia = group(
            "Driver da NVIDIA",
            "Escolhe a versão certa para a placa e cuida do Secure Boot. Exige internet \
             e um reinício.",
        );
        let row = action_row(
            "Instalar o driver proprietário",
            "Abre um terminal com o andamento e pede a sua senha.",
        );
        let install = gtk::Button::with_label("Instalar");
        install.add_css_class("suggested-action");
        install.set_valign(gtk::Align::Center);
        let ctx = ui.ctx.clone();
        install.connect_clicked(move |_| {
            if let Err(error) = system::launch_nvidia_installer() {
                ctx.toast(&error);
            }
        });
        row.add_suffix(&install);
        nvidia.add(&row);
        ui.detail.append(&nvidia);
    }

    if !ui.ctx.live && system::kernel_helper_available() {
        let enabled = system::newer_kernel_enabled();
        let kernel = group(
            "Kernel mais novo",
            "Para placas lançadas depois do Debian 13, como Wi-Fi ou vídeo que não \
             funcionam. Se está tudo bem, fique com o padrão.",
        );
        let row = if enabled {
            action_row(
                "Voltar ao kernel padrão",
                "O kernel do Debian backports está instalado.",
            )
        } else {
            action_row(
                "Instalar o kernel do Debian backports",
                "O atual continua no menu do GRUB. Exige internet e um reinício.",
            )
        };
        let change = gtk::Button::with_label(if enabled { "Voltar" } else { "Instalar" });
        change.set_valign(gtk::Align::Center);
        let ctx = ui.ctx.clone();
        change.connect_clicked(move |_| {
            if let Err(error) = system::launch_kernel_helper(enabled) {
                ctx.toast(&error);
            }
        });
        row.add_suffix(&change);
        kernel.add(&row);
        ui.detail.append(&kernel);
    }

    let diagnostic = report.diagnostic();
    let section = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let title = gtk::Label::new(Some("Diagnóstico completo"));
    title.add_css_class("section-title");
    title.set_xalign(0.0);
    section.append(&title);

    let description = gtk::Label::new(Some(
        "Saída exata dos comandos de consulta. O fwupdmgr aparece truncado em \
         40 linhas; os detalhes por dispositivo estão no app Atualizações.",
    ));
    description.add_css_class("dim");
    description.set_xalign(0.0);
    description.set_wrap(true);
    section.append(&description);

    section.append(&output_view(&diagnostic, 190));

    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    bar.set_halign(gtk::Align::End);
    bar.append(&copy_button(
        &ui.ctx,
        Rc::from(diagnostic.as_str()),
        "Copiar diagnóstico",
    ));
    if let Some(pci) = &report.pci {
        bar.append(&copy_button(
            &ui.ctx,
            Rc::from(pci.render().as_str()),
            "Copiar lspci -k",
        ));
    }
    section.append(&bar);
    ui.detail.append(&section);
}