//! Página Resumo e confirmação (T4-07).

use gtk::prelude::*;
use setup_plan::{
    Filesystem, Firmware, InstallMode, InstallPlan, PartitionPlan, PartitionRole, RootPolicy,
    SwapKind,
};
use setup_ui_kit::widgets::{titled_card, ButtonKind, Callout, Page};

use crate::app::AppContext;
use crate::state::PageId;

pub fn build(ctx: &AppContext) -> gtk::Widget {
    let state = ctx.state();
    let pt = ctx.is_pt();

    let page = Page::new(&ctx.tr("summary.title"), &ctx.tr("summary.subtitle"));
    page.set_back_label(&ctx.tr("nav.back"));
    page.set_next_label(&t(pt, "Instalar Roseus", "Install Roseus"));
    page.set_next_kind(ButtonKind::Primary);
    page.set_next_sensitive(false);

    let back = page.back_button();
    let ctx_back = ctx.clone();
    back.connect_clicked(move |_| ctx_back.navigate(PageId::Account));

    let next = page.next_button();

    let plan = match state.build_plan() {
        Ok(plan) => plan,
        Err(message) => {
            let error = Callout::danger(
                &t(
                    pt,
                    "Não foi possível montar o plano",
                    "Could not build the plan",
                ),
                &message,
            );
            page.content().append(&error.widget());
            return page.widget().upcast();
        }
    };

    let model = model_label(&plan, pt);
    let path = plan.disk.path.as_str();

    match plan.mode {
        InstallMode::EraseDisk => {
            let body = if pt {
                format!(
                    "Todos os dados de {model} ({path}) serão apagados e não poderão ser recuperados."
                )
            } else {
                format!(
                    "All data on {model} ({path}) will be erased and cannot be recovered."
                )
            };
            let warning = Callout::danger(
                &t(
                    pt,
                    "Atenção: os dados deste disco serão apagados",
                    "Warning: data on this disk will be erased",
                ),
                &body,
            );
            page.content().append(&warning.widget());
        }
        InstallMode::Manual => {
            let root_device = plan
                .partitions
                .iter()
                .find(|part| part.role == PartitionRole::Root)
                .and_then(|part| part.device.as_deref())
                .or(state.manual_root.as_deref())
                .unwrap_or("?");
            let body = if pt {
                format!("A partição raiz {root_device} será formatada.")
            } else {
                format!("The root partition {root_device} will be formatted.")
            };
            let warning = Callout::warn(
                &t(pt, "Partição raiz", "Root partition"),
                &body,
            );
            page.content().append(&warning.widget());
        }
        InstallMode::Alongside => {
            let body = match &plan.alongside_resize {
                Some(resize) => {
                    let size = format_size(resize.new_size_bytes);
                    let device = &resize.partition;
                    if pt {
                        format!("A partição {device} será reduzida para {size}. Nenhuma partição existente será formatada.")
                    } else {
                        format!("Partition {device} will be shrunk to {size}. No existing partition will be formatted.")
                    }
                }
                None => t(
                    pt,
                    "O Roseus usará só o espaço livre. Nenhuma partição existente será alterada.",
                    "Roseus will only use the free space. No existing partition will be changed.",
                ),
            };
            let warning = Callout::warn(
                &t(pt, "O outro sistema será mantido", "The other system will be kept"),
                &body,
            );
            page.content().append(&warning.widget());
        }
    }

    let secure_boot = plan.firmware == Firmware::Uefi
        && state
            .probe
            .as_ref()
            .map(|probe| probe.secure_boot)
            .unwrap_or(false);
    if secure_boot {
        let warning = Callout::warn(
            &t(pt, "Secure Boot está ativo", "Secure Boot is enabled"),
            &t(
                pt,
                "O sistema instalado não é compatível com Secure Boot nesta versão. Para iniciar o Roseus Linux após a instalação, pode ser necessário desativar o Secure Boot no firmware. Veja docs/SECURE-BOOT.md.",
                "The installed system is not compatible with Secure Boot in this version. To boot Roseus Linux after installation, you may need to disable Secure Boot in the firmware. See docs/SECURE-BOOT.md.",
            ),
        );
        page.content().append(&warning.widget());
    }

    let disk_grid = details_grid(vec![
        (
            t(pt, "Modelo", "Model"),
            model.clone(),
            false,
        ),
        (
            t(pt, "Caminho", "Path"),
            plan.disk.path.clone(),
            true,
        ),
        (
            t(pt, "Tamanho", "Size"),
            format_size(plan.disk.size_bytes),
            true,
        ),
        (
            t(pt, "Modo", "Mode"),
            mode_label(&plan.mode, pt),
            false,
        ),
    ]);

    let disk_body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    disk_body.set_hexpand(true);
    disk_body.append(&disk_grid);
    if !plan.partitions.is_empty() {
        let heading = gtk::Label::new(Some(&t(pt, "Partições", "Partitions")));
        heading.add_css_class("setup-card-subtitle");
        heading.set_xalign(0.0);
        heading.set_hexpand(true);
        heading.set_wrap(true);
        disk_body.append(&heading);

        for part in &plan.partitions {
            let line = gtk::Label::new(Some(&partition_line(part, pt)));
            line.set_xalign(0.0);
            line.set_hexpand(true);
            line.set_wrap(true);
            line.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            line.set_selectable(true);
            disk_body.append(&line);
        }
    }
    page.content().append(&titled_card(
        &t(pt, "Disco e partições", "Disk and partitions"),
        None,
        &disk_body,
    ));

    let system_card = details_card(
        &t(pt, "Sistema", "System"),
        vec![
            (
                t(pt, "Firmware", "Firmware"),
                firmware_label(plan.firmware, pt),
                true,
            ),
            (
                t(pt, "Sistema de arquivos", "File system"),
                filesystem_name(plan.filesystem).to_string(),
                true,
            ),
            (
                t(pt, "Criptografia", "Encryption"),
                if plan.encrypt {
                    t(pt, "Ativada (LUKS1)", "Enabled (LUKS1)")
                } else {
                    t(pt, "Desativada", "Disabled")
                },
                false,
            ),
            (
                t(pt, "LVM", "LVM"),
                if plan.lvm {
                    t(pt, "Ativado", "Enabled")
                } else {
                    t(pt, "Desativado", "Disabled")
                },
                false,
            ),
            (
                t(pt, "Swap", "Swap"),
                swap_label(plan.swap, pt),
                false,
            ),
        ],
    );
    page.content().append(&system_card);

    let keyboard = if plan.keyboard_variant.trim().is_empty() {
        plan.keyboard_layout.clone()
    } else {
        format!("{} ({})", plan.keyboard_layout, plan.keyboard_variant)
    };
    let locale_card = details_card(
        &t(pt, "Idioma e região", "Language and region"),
        vec![
            (
                t(pt, "Idioma do sistema", "System language"),
                plan.locale.clone(),
                true,
            ),
            (
                t(pt, "Fuso horário", "Time zone"),
                plan.timezone.clone(),
                true,
            ),
            (
                t(pt, "Teclado", "Keyboard"),
                keyboard,
                true,
            ),
        ],
    );
    page.content().append(&locale_card);

    let full_name = if plan.full_name.trim().is_empty() {
        t(pt, "Não informado", "Not provided")
    } else {
        plan.full_name.clone()
    };
    let account_card = details_card(
        &t(pt, "Conta", "Account"),
        vec![
            (
                t(pt, "Nome completo", "Full name"),
                full_name,
                false,
            ),
            (
                t(pt, "Usuário", "Username"),
                plan.username.clone(),
                true,
            ),
            (
                t(pt, "Computador", "Computer name"),
                plan.hostname.clone(),
                true,
            ),
            (
                t(pt, "Política de root", "Root policy"),
                root_policy_label(plan.root_policy, pt),
                false,
            ),
        ],
    );
    page.content().append(&account_card);

    let full_hash = plan.confirmation_hash();
    let short_hash: String = full_hash.chars().take(12).collect();
    let hash_label = gtk::Label::new(Some(&short_hash));
    hash_label.add_css_class("setup-mono");
    hash_label.set_xalign(0.0);
    hash_label.set_hexpand(true);
    hash_label.set_selectable(true);
    page.content().append(&titled_card(
        &t(pt, "Identificador do plano", "Plan identifier"),
        None,
        &hash_label,
    ));

    let confirm_text = match plan.mode {
        InstallMode::EraseDisk => t(
            pt,
            "Entendo que o disco será apagado e que isso é irreversível.",
            "I understand that the disk will be erased and that this is irreversible.",
        ),
        InstallMode::Manual => t(
            pt,
            "Entendo que a partição raiz será formatada e que os dados nela serão perdidos.",
            "I understand that the root partition will be formatted and that data on it will be lost.",
        ),
        InstallMode::Alongside => t(
            pt,
            "Entendo que a alteração no disco não poderá ser desfeita.",
            "I understand that the disk change cannot be undone.",
        ),
    };
    let confirm = gtk::CheckButton::with_label(&confirm_text);
    confirm.set_halign(gtk::Align::Start);
    confirm.set_hexpand(true);

    let hint = gtk::Label::new(Some(&t(
        pt,
        "Marque a confirmação para liberar a instalação.",
        "Check the confirmation to enable installation.",
    )));
    hint.add_css_class("setup-card-subtitle");
    hint.set_xalign(0.0);
    hint.set_hexpand(true);
    hint.set_wrap(true);

    let confirm_body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    confirm_body.set_hexpand(true);
    confirm_body.append(&confirm);
    confirm_body.append(&hint);
    page.content().append(&titled_card(
        &t(pt, "Confirmação", "Confirmation"),
        None,
        &confirm_body,
    ));

    let install_error = Callout::danger("", "");
    install_error.set_visible(false);
    page.content().append(&install_error.widget());

    let next_toggle = page.next_button();
    confirm.connect_toggled(move |button| {
        next_toggle.set_sensitive(button.is_active());
    });

    let ctx_install = ctx.clone();
    let next_click = page.next_button();
    let confirm_click = confirm.clone();
    let error_click = install_error.clone();
    next.connect_clicked(move |_| {
        if !confirm_click.is_active() {
            return;
        }
        next_click.set_sensitive(false);
        if let Err(message) = ctx_install.begin_install() {
            error_click.set_title(&t(
                pt,
                "Não foi possível iniciar a instalação",
                "Could not start the installation",
            ));
            error_click.set_body(&message);
            error_click.set_visible(true);
            next_click.set_sensitive(confirm_click.is_active());
        }
    });

    page.widget().upcast()
}

fn t(pt: bool, pt_text: &str, en_text: &str) -> String {
    if pt {
        pt_text.to_string()
    } else {
        en_text.to_string()
    }
}

fn format_size(bytes: u64) -> String {
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    if bytes as f64 >= GIB {
        format!("{:.1} GiB", bytes as f64 / GIB)
    } else {
        format!("{:.0} MiB", bytes as f64 / MIB)
    }
}

fn model_label(plan: &InstallPlan, pt: bool) -> String {
    let model = plan.disk.model.trim();
    if model.is_empty() {
        t(pt, "Sem modelo informado", "No model provided")
    } else {
        model.to_string()
    }
}

fn mode_label(mode: &InstallMode, pt: bool) -> String {
    match mode {
        InstallMode::EraseDisk => t(pt, "Apagar o disco inteiro", "Erase the entire disk"),
        InstallMode::Alongside => t(
            pt,
            "Instalar ao lado de outro sistema",
            "Install alongside another system",
        ),
        InstallMode::Manual => t(pt, "Usar partições existentes", "Use existing partitions"),
    }
}

fn firmware_label(firmware: Firmware, _pt: bool) -> String {
    match firmware {
        Firmware::Uefi => "UEFI".to_string(),
        Firmware::Bios => "BIOS".to_string(),
    }
}

fn filesystem_name(filesystem: Filesystem) -> &'static str {
    match filesystem {
        Filesystem::Ext4 => "ext4",
        Filesystem::Btrfs => "btrfs",
        Filesystem::Xfs => "xfs",
        Filesystem::F2fs => "f2fs",
        Filesystem::Swap => "swap",
        Filesystem::Vfat => "vfat",
    }
}

fn swap_label(swap: SwapKind, pt: bool) -> String {
    match swap {
        SwapKind::None => t(pt, "Sem swap", "No swap"),
        SwapKind::Small => t(pt, "Swap pequeno", "Small swap"),
        SwapKind::Suspend => t(pt, "Swap para hibernar", "Swap for hibernation"),
        SwapKind::File => t(pt, "Arquivo de swap", "Swap file"),
    }
}

fn root_policy_label(policy: RootPolicy, pt: bool) -> String {
    match policy {
        RootPolicy::Locked => t(pt, "Bloqueada (sudo)", "Locked (sudo)"),
        RootPolicy::SameAsUser => t(
            pt,
            "Mesma senha do usuário",
            "Same as user password",
        ),
    }
}

fn role_label(role: PartitionRole, pt: bool) -> String {
    match role {
        PartitionRole::Efi => "EFI".to_string(),
        PartitionRole::BiosGrub => t(pt, "BIOS GRUB", "BIOS GRUB"),
        PartitionRole::Boot => "Boot".to_string(),
        PartitionRole::Root => t(pt, "Raiz (/)", "Root (/)"),
        PartitionRole::Home => "Home".to_string(),
        PartitionRole::Swap => "Swap".to_string(),
        PartitionRole::Data => t(pt, "Dados", "Data"),
    }
}

fn partition_line(part: &PartitionPlan, pt: bool) -> String {
    let role = role_label(part.role, pt);
    let device = match part.device.as_deref() {
        Some(path) => path.to_string(),
        None => t(pt, "nova partição", "new partition"),
    };
    let size = match part.size_mib {
        Some(mib) => format_size(mib.saturating_mul(1024 * 1024)),
        None => t(pt, "restante do disco", "remaining disk space"),
    };
    let mount = match part.mount_point.as_deref() {
        Some(point) => point.to_string(),
        None => t(pt, "sem ponto de montagem", "no mount point"),
    };

    let mut line = format!(
        "{role} — {device} — {size} — {} — {mount}",
        filesystem_name(part.filesystem)
    );
    if part.encrypted {
        line.push_str(&format!(" — {}", t(pt, "criptografada", "encrypted")));
    }
    if part.lvm {
        line.push_str(&format!(" — {}", t(pt, "LVM", "LVM")));
    }
    if part.format {
        line.push_str(&format!(" — {}", t(pt, "formatar", "format")));
    }
    if let Some(subvolume) = part.btrfs_subvolume.as_deref() {
        line.push_str(&format!(" — subvolume {subvolume}"));
    }
    line
}

fn details_grid(rows: Vec<(String, String, bool)>) -> gtk::Grid {
    let grid = gtk::Grid::new();
    grid.set_column_spacing(18);
    grid.set_row_spacing(8);
    grid.set_hexpand(true);

    for (row_index, (label, value, mono)) in rows.into_iter().enumerate() {
        let key = gtk::Label::new(Some(&label));
        key.add_css_class("setup-field-label");
        key.set_xalign(0.0);
        key.set_valign(gtk::Align::Start);

        let val = gtk::Label::new(Some(&value));
        val.set_xalign(0.0);
        val.set_hexpand(true);
        val.set_wrap(true);
        val.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        val.set_selectable(true);
        if mono {
            val.add_css_class("setup-mono");
        }

        grid.attach(&key, 0, row_index as i32, 1, 1);
        grid.attach(&val, 1, row_index as i32, 1, 1);
    }

    grid
}

fn details_card(title: &str, rows: Vec<(String, String, bool)>) -> gtk::Box {
    titled_card(title, None, &details_grid(rows))
}
