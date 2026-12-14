//! Página de boas-vindas do instalador Roseus (T4-02).

use gtk::prelude::*;
use setup_plan::{Firmware, ProbeDisk};
use setup_ui_kit::widgets::{
    button, card, titled_card, ButtonKind, Callout, CalloutKind, Page,
};

use crate::app::AppContext;
use crate::state::PageId;

const MIN_RAM_MIB: u64 = 2048;
const MIN_DISK_BYTES: u64 = 12 * 1024 * 1024 * 1024;

fn pick<'a>(pt: bool, pt_text: &'a str, en_text: &'a str) -> &'a str {
    if pt {
        pt_text
    } else {
        en_text
    }
}

fn format_gib_value(value: f64, pt: bool) -> String {
    let number = if value >= 10.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    };
    let number = if pt {
        number.replace('.', ",")
    } else {
        number
    };
    format!("{number} GiB")
}

fn format_mib(mib: u64, pt: bool) -> String {
    format_gib_value(mib as f64 / 1024.0, pt)
}

fn format_bytes(bytes: u64, pt: bool) -> String {
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    format_gib_value(bytes as f64 / GIB, pt)
}

fn state_row(title: &str, state: &str) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 2);

    let title_label = gtk::Label::new(Some(title));
    title_label.add_css_class("setup-card-title");
    title_label.set_xalign(0.0);
    title_label.set_hexpand(true);
    title_label.set_wrap(true);

    let state_label = gtk::Label::new(Some(state));
    state_label.set_xalign(0.0);
    state_label.set_hexpand(true);
    state_label.set_wrap(true);
    state_label.set_wrap_mode(gtk::pango::WrapMode::WordChar);

    row.append(&title_label);
    row.append(&state_label);
    row
}

/// Monta a página Boas-vindas com o resumo de requisitos do probe.
pub fn build(ctx: &AppContext) -> gtk::Widget {
    let pt = ctx.is_pt();
    let title = ctx.tr("welcome.title");
    let subtitle = pick(
        pt,
        "Vamos preparar a instalação no seu computador. Nada no disco será alterado até você confirmar no resumo.",
        "Let us prepare the installation on your computer. Nothing on the disk will be changed until you confirm on the summary.",
    );

    let page = Page::new(&title, subtitle);
    page.set_back_label(&ctx.tr("nav.back"));
    page.set_next_label(pick(pt, "Começar", "Get started"));
    page.set_back_visible(false);

    // Card de marca, calmo e curto.
    let hero = card();
    let brand = gtk::Label::new(Some("roseus."));
    brand.add_css_class("setup-title");
    brand.set_xalign(0.0);
    brand.set_hexpand(true);
    brand.set_wrap(true);
    hero.append(&brand);

    let motto = gtk::Label::new(Some(pick(
        pt,
        "Seu computador, tranquilo de novo.",
        "Your computer, calm again.",
    )));
    motto.add_css_class("setup-card-title");
    motto.set_xalign(0.0);
    motto.set_hexpand(true);
    motto.set_wrap(true);
    hero.append(&motto);

    let intro = gtk::Label::new(Some(pick(
        pt,
        "A instalação é guiada e usa os arquivos desta mídia, sem precisar de internet. Nada no disco será alterado até você confirmar no resumo.",
        "Installation is guided and uses the files on this medium, without needing internet. Nothing on the disk will be changed until you confirm on the summary.",
    )));
    intro.set_xalign(0.0);
    intro.set_hexpand(true);
    intro.set_wrap(true);
    intro.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    hero.append(&intro);
    page.content().append(&hero);

    let checks = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let state = ctx.state();
    let mut can_continue = false;

    if let Some(probe) = state.probe.as_ref() {
        let ram_ok = probe.total_ram_mib >= MIN_RAM_MIB;
        let ram_text = format_mib(probe.total_ram_mib, pt);
        let ram_state = if ram_ok {
            if pt {
                format!("{ram_text} disponíveis, mínimo de 2 GiB atendido")
            } else {
                format!("{ram_text} available, meets the 2 GiB minimum")
            }
        } else if pt {
            format!("Abaixo do mínimo: {ram_text} encontrados, mínimo de 2 GiB")
        } else {
            format!("Below minimum: {ram_text} found, 2 GiB minimum")
        };
        checks.append(&state_row(
            pick(pt, "Memória RAM", "Memory (RAM)"),
            &ram_state,
        ));

        let squashfs_ok = probe
            .live_squashfs
            .as_deref()
            .map(|path| !path.trim().is_empty())
            .unwrap_or(false);
        let live_ok = probe.is_live && squashfs_ok;
        let live_state = if live_ok {
            pick(pt, "Mídia ao vivo detectada", "Live medium detected")
        } else if !probe.is_live {
            pick(pt, "Mídia ao vivo não detectada", "Live medium not detected")
        } else {
            pick(pt, "Imagem do sistema ausente", "System image missing")
        };
        checks.append(&state_row(
            pick(pt, "Mídia ao vivo", "Live medium"),
            live_state,
        ));

        let eligible: Vec<&ProbeDisk> = probe
            .disks
            .iter()
            .filter(|disk| !disk.removable && disk.size_bytes >= MIN_DISK_BYTES)
            .collect();
        let disk_ok = !eligible.is_empty();
        let eligible_total = eligible
            .iter()
            .fold(0u64, |total, disk| total.saturating_add(disk.size_bytes));
        let disk_state = if disk_ok {
            let count = eligible.len();
            let size = format_bytes(eligible_total, pt);
            if pt {
                format!("Discos elegíveis: {count}. Espaço total elegível: {size}.")
            } else {
                format!("Eligible disks: {count}. Total eligible space: {size}.")
            }
        } else {
            pick(
                pt,
                "Nenhum disco não removível com pelo menos 12 GiB",
                "No non-removable disk with at least 12 GiB",
            ).to_string()
        };
        checks.append(&state_row(
            pick(pt, "Disco de destino", "Destination disk"),
            &disk_state,
        ));

        let firmware_state = match probe.firmware {
            Firmware::Uefi => pick(pt, "UEFI", "UEFI"),
            Firmware::Bios => pick(pt, "BIOS (modo legado)", "BIOS (legacy mode)"),
        };
        checks.append(&state_row(
            pick(pt, "Firmware", "Firmware"),
            firmware_state,
        ));

        let secure_boot_state = if probe.secure_boot {
            pick(pt, "Ativado", "Enabled")
        } else {
            pick(pt, "Desativado", "Disabled")
        };
        checks.append(&state_row(
            pick(pt, "Secure Boot", "Secure Boot"),
            secure_boot_state,
        ));

        let requirements_title = pick(pt, "O que você precisa", "What you need");
        let requirements_subtitle = pick(
            pt,
            "Verificações feitas neste computador.",
            "Checks run on this computer.",
        );
        let requirements = titled_card(requirements_title, Some(requirements_subtitle), &checks);
        page.content().append(&requirements);

        can_continue = disk_ok;

        if !ram_ok {
            let body = if pt {
                format!(
                    "Este computador tem {ram_text} de RAM; o mínimo é 2 GiB. A instalação pode continuar, mas feche aplicativos ou use um computador com mais memória se possível."
                )
            } else {
                format!(
                    "This computer has {ram_text} of RAM; the minimum is 2 GiB. You can continue, but close applications or use a computer with more memory if possible."
                )
            };
            let warning = Callout::new(
                CalloutKind::Warn,
                pick(pt, "Memória insuficiente", "Not enough memory"),
                &body,
            );
            page.content().append(&warning.widget());
        }

        if !live_ok {
            let (warn_title, warn_body) = if !probe.is_live {
                (
                    pick(pt, "Modo live não detectado", "Live mode not detected"),
                    pick(
                        pt,
                        "A instalação precisa ser iniciada pela mídia ao vivo do Roseus. Reinicie pelo ISO e abra o instalador novamente.",
                        "Installation must be started from the Roseus live medium. Reboot from the ISO and open the installer again.",
                    ),
                )
            } else {
                (
                    pick(
                        pt,
                        "Imagem do sistema não encontrada",
                        "System image not found",
                    ),
                    pick(
                        pt,
                        "O arquivo squashfs da mídia ao vivo não foi encontrado. Verifique a integridade da mídia e reinicie.",
                        "The live medium squashfs image was not found. Check the medium integrity and restart.",
                    ),
                )
            };
            let warning = Callout::new(CalloutKind::Warn, warn_title, warn_body);
            page.content().append(&warning.widget());
        }

        if !disk_ok {
            let danger = Callout::new(
                CalloutKind::Danger,
                pick(
                    pt,
                    "Nenhum disco elegível encontrado",
                    "No eligible disk found",
                ),
                pick(
                    pt,
                    "O instalador não encontrou um disco não removível com pelo menos 12 GiB para usar como destino. Discos removíveis e a mídia ao vivo não são oferecidos como destino.",
                    "The installer found no non-removable disk with at least 12 GiB to use as the destination. Removable disks and the live medium are not offered as a destination.",
                ),
            );
            page.content().append(&danger.widget());
        }

        if probe.secure_boot {
            let warning = Callout::new(
                CalloutKind::Warn,
                pick(pt, "Secure Boot ativo", "Secure Boot enabled"),
                pick(
                    pt,
                    "O sistema instalado não é compatível com Secure Boot nesta versão. Para iniciar o Roseus Linux depois de instalar, desative o Secure Boot no firmware. Se possível, desative antes de reiniciar.",
                    "The installed system does not support Secure Boot in this version. To boot Roseus Linux after installation, disable Secure Boot in the firmware. If possible, disable it before restarting.",
                ),
            );
            page.content().append(&warning.widget());
        }

        if ram_ok && live_ok && disk_ok {
            let ready = Callout::new(
                CalloutKind::Success,
                pick(
                    pt,
                    "O computador atende aos requisitos.",
                    "This computer meets the requirements.",
                ),
                pick(
                    pt,
                    "Memória, mídia ao vivo e disco de destino estão prontos. Nada no disco será alterado até você confirmar no resumo.",
                    "Memory, live medium and destination disk are ready. Nothing on the disk will be changed until you confirm on the summary.",
                ),
            );
            page.content().append(&ready.widget());
        }
    } else {
        let requirements_title = pick(pt, "O que você precisa", "What you need");
        let checks = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let idle = gtk::Label::new(Some(pick(
            pt,
            "Os requisitos aparecem depois da verificação do sistema.",
            "Requirements appear after the system check.",
        )));
        idle.set_xalign(0.0);
        idle.set_hexpand(true);
        idle.set_wrap(true);
        idle.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        checks.append(&idle);
        let requirements = titled_card(requirements_title, None, &checks);
        page.content().append(&requirements);

        if let Some(error) = state
            .probe_error
            .as_deref()
            .map(str::trim)
            .filter(|error| !error.is_empty())
        {
            let failure = Callout::new(
                CalloutKind::Danger,
                pick(
                    pt,
                    "Não foi possível verificar os requisitos",
                    "Could not check the requirements",
                ),
                error,
            );
            page.content().append(&failure.widget());
        } else {
            let loading = Callout::new(
                CalloutKind::Info,
                pick(pt, "Verificando os requisitos...", "Checking requirements..."),
                pick(
                    pt,
                    "Aguarde enquanto o instalador lê a memória, a mídia e os discos.",
                    "Wait while the installer reads memory, the medium and the disks.",
                ),
            );
            page.content().append(&loading.widget());
        }
    }

    // Verificação novamente: atualiza o probe e reconstrói a página. Em erro,
    // refresh_probe guarda a mensagem em probe_error e o Callout danger aparece.
    let check_again = button(
        pick(pt, "Verificar novamente", "Check again"),
        ButtonKind::Secondary,
    );
    let ctx_check = ctx.clone();
    check_again.connect_clicked(move |_| {
        let _ = ctx_check.refresh_probe();
        ctx_check.navigate(PageId::Welcome);
    });
    page.footer_extra().append(&check_again);

    let next = page.next_button();
    next.set_sensitive(can_continue);
    next.connect_map(|button| {
        button.grab_focus();
    });
    let ctx_next = ctx.clone();
    next.connect_clicked(move |_| {
        ctx_next.navigate(PageId::Locale);
    });

    page.widget().upcast()
}
