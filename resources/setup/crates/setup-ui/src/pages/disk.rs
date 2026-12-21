//! Página de escolha do disco e do modo de instalação (T4-04).

use gtk::prelude::*;
use setup_plan::{Firmware, InstallMode, ProbeDisk, ProbePartition};
use setup_ui_kit::widgets::{secondary_button, titled_card, Callout, Page};

use crate::app::AppContext;
use crate::state::{
    alongside_blocker, shrinkable_partitions, PageId, MIN_ALONGSIDE_GIB, MIN_LEFT_GIB,
};

const GIB: u64 = 1024 * 1024 * 1024;
const MIN_DISK_BYTES: u64 = 12 * GIB;

fn pick(pt: bool, pt_text: &str, en_text: &str) -> String {
    if pt {
        pt_text.to_string()
    } else {
        en_text.to_string()
    }
}

fn format_size(bytes: u64) -> String {
    if bytes >= GIB {
        let gib = bytes as f64 / GIB as f64;
        let rounded = (gib * 10.0).round() / 10.0;
        if (rounded.fract()).abs() < 0.001 {
            format!("{rounded:.0} GiB")
        } else {
            format!("{rounded:.1} GiB")
        }
    } else {
        let mib = (bytes as f64 / (1024.0 * 1024.0)).round() as u64;
        format!("{mib} MiB")
    }
}

fn model_display(pt: bool, model: &str) -> String {
    let trimmed = model.trim();
    if trimmed.is_empty() {
        pick(pt, "Sem modelo informado", "No model reported")
    } else {
        trimmed.to_string()
    }
}

fn firmware_name(firmware: Firmware) -> &'static str {
    match firmware {
        Firmware::Uefi => "UEFI",
        Firmware::Bios => "BIOS",
    }
}

fn is_vfat_partition(partition: &ProbePartition) -> bool {
    let fstype = partition
        .fstype
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    fstype == "vfat" || fstype.contains("fat")
}

fn is_efi_partition(partition: &ProbePartition) -> bool {
    let fstype = partition
        .fstype
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let mountpoint = partition
        .mountpoint
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    is_vfat_partition(partition)
        || fstype == "efi"
        || mountpoint == "/boot/efi"
        || mountpoint == "/efi"
}

fn partition_fstype(pt: bool, partition: &ProbePartition) -> String {
    partition
        .fstype
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| pick(pt, "sem sistema de arquivos", "no file system"))
}

fn partition_mountpoint(pt: bool, partition: &ProbePartition) -> String {
    partition
        .mountpoint
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| pick(pt, "não montada", "not mounted"))
}

fn partition_line(pt: bool, partition: &ProbePartition) -> String {
    format!(
        "{} — {} — {} — {}",
        partition.path,
        format_size(partition.size_bytes),
        partition_fstype(pt, partition),
        partition_mountpoint(pt, partition)
    )
}

fn partition_option(pt: bool, partition: &ProbePartition) -> String {
    format!(
        "{} — {} — {}",
        partition.path,
        format_size(partition.size_bytes),
        partition_fstype(pt, partition)
    )
}

fn info_label(text: &str, mono: bool) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_hexpand(true);
    label.set_wrap(true);
    label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    if mono {
        label.add_css_class("setup-mono");
    }
    label
}

fn hint_label(text: &str, subtle: bool) -> gtk::Label {
    let label = info_label(text, false);
    if subtle {
        label.add_css_class("setup-card-subtitle");
    }
    label
}

fn field_label<T: IsA<gtk::Widget>>(text: &str, control: &T) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("setup-field-label");
    label.set_xalign(0.0);
    label.set_hexpand(true);
    label.set_wrap(true);
    label.set_use_underline(true);
    label.set_mnemonic_widget(Some(control));
    label
}

fn validate_disk_page(ctx: &AppContext) -> Result<(), String> {
    let pt = ctx.is_pt();
    let state = ctx.state();
    let Some(probe) = state.probe.as_ref() else {
        return Err(pick(
            pt,
            "Os dados do sistema ainda não foram carregados.",
            "System data has not been loaded yet.",
        ));
    };
    let Some(disk_index) = state.selected_disk else {
        return Err(pick(
            pt,
            "Selecione um disco de destino.",
            "Select a destination disk.",
        ));
    };
    let Some(disk) = probe.disks.get(disk_index) else {
        return Err(pick(
            pt,
            "O disco selecionado não está mais disponível. Atualize a lista de discos.",
            "The selected disk is no longer available. Refresh the disk list.",
        ));
    };
    if disk.removable || disk.size_bytes < MIN_DISK_BYTES {
        return Err(pick(
            pt,
            "Escolha um disco interno compatível com pelo menos 12 GiB.",
            "Choose a compatible internal disk with at least 12 GiB.",
        ));
    }

    match state.mode {
        InstallMode::Alongside => {
            alongside_blocker(disk, probe.firmware)?;
            // O plano confere os tamanhos; a conta ainda não foi preenchida,
            // então só interessam os erros de disco.
            if state.alongside_partition.is_none() && disk.free_bytes < MIN_ALONGSIDE_GIB * GIB {
                return Err(pick(
                    pt,
                    "Escolha a partição que vai ceder espaço.",
                    "Choose the partition that will give up space.",
                ));
            }
        }
        InstallMode::EraseDisk => {}
        InstallMode::Manual => {
            let root = state.manual_root.as_deref().map(str::trim).unwrap_or("");
            if root.is_empty() || !disk.partitions.iter().any(|p| p.path == root) {
                return Err(pick(
                    pt,
                    "Escolha a partição raiz do disco selecionado.",
                    "Choose the root partition on the selected disk.",
                ));
            }
            if probe.firmware == Firmware::Uefi {
                let efi = state.manual_efi.as_deref().map(str::trim).unwrap_or("");
                if efi.is_empty() || !disk.partitions.iter().any(|p| p.path == efi) {
                    return Err(pick(
                        pt,
                        "Escolha a partição EFI do disco selecionado.",
                        "Choose the EFI partition on the selected disk.",
                    ));
                }
            }
        }
    }

    Ok(())
}

/// De onde vem o espaço do Roseus e quanto, no modo ao lado.
fn alongside_card(ctx: &AppContext, disk: &ProbeDisk, pt: bool) -> gtk::Widget {
    let body = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let shrinkable: Vec<ProbePartition> =
        shrinkable_partitions(disk).into_iter().cloned().collect();

    let mut sources: Vec<(Option<String>, String)> = Vec::new();
    if disk.free_bytes >= MIN_ALONGSIDE_GIB * GIB {
        sources.push((
            None,
            format!(
                "{} ({})",
                pick(pt, "Usar o espaço já livre", "Use the space already free"),
                format_size(disk.free_bytes)
            ),
        ));
    }
    for part in &shrinkable {
        sources.push((
            Some(part.path.clone()),
            format!(
                "{} {}",
                pick(pt, "Reduzir", "Shrink"),
                partition_option(pt, part)
            ),
        ));
    }

    let current = ctx.state().alongside_partition;
    let position = sources
        .iter()
        .position(|(path, _)| *path == current)
        .unwrap_or(0);
    let selected = sources.get(position).and_then(|(path, _)| path.clone());
    if selected != current {
        let value = selected.clone();
        ctx.update(|state| state.alongside_partition = value);
    }

    let labels: Vec<&str> = sources.iter().map(|(_, label)| label.as_str()).collect();
    let dropdown = gtk::DropDown::from_strings(&labels);
    dropdown.set_selected(position as u32);
    dropdown.set_hexpand(true);
    body.append(&field_label(
        &pick(pt, "De onde vem o _espaço", "Where the _space comes from"),
        &dropdown,
    ));
    body.append(&dropdown);

    if let Some(part) = shrinkable
        .iter()
        .find(|part| Some(&part.path) == selected.as_ref())
    {
        let max = part.size_bytes / GIB - MIN_LEFT_GIB;
        let value = ctx.state().alongside_gib.clamp(MIN_ALONGSIDE_GIB, max);
        ctx.update(|state| state.alongside_gib = value);
        let spin = gtk::SpinButton::with_range(MIN_ALONGSIDE_GIB as f64, max as f64, 1.0);
        spin.set_value(value as f64);
        body.append(&field_label(
            &pick(pt, "Espaço para o _Roseus (GiB)", "Space for _Roseus (GiB)"),
            &spin,
        ));
        body.append(&spin);
        let ctx_spin = ctx.clone();
        spin.connect_value_changed(move |spin| {
            let gib = spin.value() as u64;
            ctx_spin.update(|state| state.alongside_gib = gib);
        });
    }

    let ctx_source = ctx.clone();
    dropdown.connect_selected_notify(move |dropdown| {
        let Some((path, _)) = sources.get(dropdown.selected() as usize) else {
            return;
        };
        if ctx_source.state().alongside_partition == *path {
            return;
        }
        let path = path.clone();
        ctx_source.update(|state| state.alongside_partition = path);
        ctx_source.navigate(PageId::Disk);
    });

    titled_card(
        &pick(pt, "Dividir o disco", "Share the disk"),
        None,
        &body,
    )
    .upcast()
}

pub fn build(ctx: &AppContext) -> gtk::Widget {
    let pt = ctx.is_pt();
    let title = pick(pt, "Escolha o disco", "Choose the disk");
    let subtitle = pick(
        pt,
        "Selecione onde o Roseus Linux será instalado e como o espaço será usado.",
        "Select where Roseus Linux will be installed and how space will be used.",
    );
    let page = Page::new(&title, &subtitle);
    page.set_back_label(&ctx.tr("nav.back"));
    page.set_next_label(&ctx.tr("nav.continue"));

    let back = page.back_button();
    let ctx_back = ctx.clone();
    back.connect_clicked(move |_| ctx_back.navigate(PageId::Locale));

    let mut state = ctx.state();
    let probe = match state.probe.clone() {
        Some(probe) => probe,
        None => {
            let error_title = pick(pt, "Não foi possível ler os discos", "Could not read the disks");
            let error_body = state
                .probe_error
                .clone()
                .filter(|text| !text.trim().is_empty())
                .unwrap_or_else(|| {
                    pick(
                        pt,
                        "O motor do instalador retornou um erro ao inspecionar o armazenamento.",
                        "The installer engine returned an error while inspecting storage.",
                    )
                });
            let callout = Callout::danger(&error_title, &error_body);
            page.content().append(&callout.widget());

            let action = hint_label(
                &pick(
                    pt,
                    "Verifique conexões e discos em uso por outro sistema e tente novamente.",
                    "Check connections and disks in use by another system, then try again.",
                ),
                false,
            );
            page.content().append(&action);

            let retry = secondary_button(&pick(pt, "Verificar discos", "Check disks"));
            let ctx_retry = ctx.clone();
            retry.connect_clicked(move |_| {
                let _ = ctx_retry.refresh_probe();
                ctx_retry.navigate(PageId::Disk);
            });
            page.content().append(&retry);
            page.set_next_sensitive(false);
            return page.widget().upcast();
        }
    };

    let eligible: Vec<usize> = probe
        .disks
        .iter()
        .enumerate()
        .filter(|(_, disk)| !disk.removable && disk.size_bytes >= MIN_DISK_BYTES)
        .map(|(index, _)| index)
        .collect();

    if eligible.is_empty() {
        let callout_title = pick(
            pt,
            "Nenhum disco compatível encontrado",
            "No compatible disk found",
        );
        let callout_body = pick(
            pt,
            "O instalador precisa de um disco interno com pelo menos 12 GiB que não seja removível. A mídia ao vivo e discos removíveis não são oferecidos como destino.",
            "The installer needs an internal disk of at least 12 GiB that is not removable. The live medium and removable disks are not offered as a destination.",
        );
        let callout = Callout::danger(&callout_title, &callout_body);
        page.content().append(&callout.widget());

        let retry = secondary_button(&ctx.tr("disk.refresh"));
        let ctx_retry = ctx.clone();
        retry.connect_clicked(move |_| {
            let _ = ctx_retry.refresh_probe();
            ctx_retry.navigate(PageId::Disk);
        });
        page.content().append(&retry);
        page.set_next_sensitive(false);
        return page.widget().upcast();
    }

    let selected_index = match state.selected_disk {
        Some(index) if eligible.contains(&index) => index,
        _ => {
            let first = eligible[0];
            ctx.update(|current| {
                if current.selected_disk != Some(first) {
                    current.manual_root = None;
                    current.manual_efi = None;
                }
                current.selected_disk = Some(first);
            });
            state = ctx.state();
            first
        }
    };

    let selected_disk = probe.disks[selected_index].clone();
    let alongside = alongside_blocker(&selected_disk, probe.firmware);
    if state.mode == InstallMode::Alongside && alongside.is_err() {
        ctx.update(|current| current.mode = InstallMode::EraseDisk);
        state = ctx.state();
    }
    let model_text = model_display(pt, &selected_disk.model);
    let size_text = format_size(selected_disk.size_bytes);

    let error_title = pick(pt, "Não foi possível continuar", "Could not continue");
    let error_callout = Callout::danger(&error_title, "");
    error_callout.set_visible(false);
    page.content().append(&error_callout.widget());

    // Seleção de disco.
    let disk_labels: Vec<String> = eligible
        .iter()
        .map(|&index| {
            let disk = &probe.disks[index];
            format!(
                "{} — {} — {}",
                model_display(pt, &disk.model),
                disk.path,
                format_size(disk.size_bytes)
            )
        })
        .collect();
    let disk_label_refs: Vec<&str> = disk_labels.iter().map(String::as_str).collect();
    let disk_dropdown = gtk::DropDown::from_strings(&disk_label_refs);
    let disk_position = eligible
        .iter()
        .position(|&index| index == selected_index)
        .unwrap_or(0) as u32;
    disk_dropdown.set_selected(disk_position);
    disk_dropdown.set_hexpand(true);

    let disk_body = gtk::Box::new(gtk::Orientation::Vertical, 6);
    disk_body.append(&field_label(
        &pick(pt, "_Disco de destino", "_Destination disk"),
        &disk_dropdown,
    ));
    disk_body.append(&disk_dropdown);
    let disk_card = titled_card(
        &pick(pt, "Discos disponíveis", "Available disks"),
        None,
        &disk_body,
    );
    page.content().append(&disk_card);

    let ctx_disk = ctx.clone();
    let disk_map = eligible.clone();
    disk_dropdown.connect_selected_notify(move |dropdown| {
        let position = dropdown.selected() as usize;
        let Some(&disk_index) = disk_map.get(position) else {
            return;
        };
        let current = ctx_disk.state();
        if current.selected_disk == Some(disk_index) {
            return;
        }
        ctx_disk.update(|state| {
            state.selected_disk = Some(disk_index);
            state.manual_root = None;
            state.manual_efi = None;
            state.alongside_partition = None;
        });
        ctx_disk.navigate(PageId::Disk);
    });

    // Dados do disco selecionado.
    let details_body = gtk::Box::new(gtk::Orientation::Vertical, 6);
    details_body.append(&info_label(
        &format!(
            "{}: {}",
            pick(pt, "Modelo", "Model"),
            model_text.as_str()
        ),
        false,
    ));
    details_body.append(&info_label(
        &format!(
            "{}: {}",
            pick(pt, "Caminho", "Path"),
            selected_disk.path.as_str()
        ),
        true,
    ));
    details_body.append(&info_label(
        &format!(
            "{}: {}",
            pick(pt, "Tamanho", "Size"),
            size_text.as_str()
        ),
        true,
    ));
    details_body.append(&info_label(
        &format!(
            "{}: {}",
            pick(pt, "Firmware", "Firmware"),
            firmware_name(probe.firmware)
        ),
        false,
    ));

    let partitions_heading = gtk::Label::new(Some(&pick(
        pt,
        "Partições existentes",
        "Existing partitions",
    )));
    partitions_heading.add_css_class("setup-field-label");
    partitions_heading.set_xalign(0.0);
    details_body.append(&partitions_heading);
    if selected_disk.partitions.is_empty() {
        details_body.append(&info_label(
            &pick(pt, "Sem partições", "No partitions"),
            false,
        ));
    } else {
        for partition in &selected_disk.partitions {
            details_body.append(&info_label(&partition_line(pt, partition), true));
        }
    }
    let details_card = titled_card(
        &pick(pt, "Disco selecionado", "Selected disk"),
        None,
        &details_body,
    );
    page.content().append(&details_card);

    // Modo de instalação.
    let mut modes = vec![(
        InstallMode::EraseDisk,
        pick(pt, "Usar o disco inteiro", "Use the entire disk"),
    )];
    if alongside.is_ok() {
        modes.push((
            InstallMode::Alongside,
            pick(
                pt,
                "Instalar ao lado do sistema atual",
                "Install alongside the current system",
            ),
        ));
    }
    modes.push((
        InstallMode::Manual,
        pick(pt, "Usar partições existentes", "Use existing partitions"),
    ));
    let mode_labels: Vec<String> = modes.iter().map(|(_, label)| label.clone()).collect();
    let mode_label_refs: Vec<&str> = mode_labels.iter().map(String::as_str).collect();
    let mode_dropdown = gtk::DropDown::from_strings(&mode_label_refs);
    let mode_position = modes
        .iter()
        .position(|(mode, _)| *mode == state.mode)
        .unwrap_or(0) as u32;
    mode_dropdown.set_selected(mode_position);
    mode_dropdown.set_hexpand(true);

    let mode_body = gtk::Box::new(gtk::Orientation::Vertical, 6);
    mode_body.append(&field_label(
        &pick(pt, "_Modo de instalação", "_Installation mode"),
        &mode_dropdown,
    ));
    mode_body.append(&mode_dropdown);
    let mode_description = if state.mode == InstallMode::Manual {
        pick(
            pt,
            "Formata apenas a partição raiz escolhida e reaproveita a partição EFI existente em UEFI.",
            "Formats only the chosen root partition and reuses the existing EFI partition on UEFI.",
        )
    } else if state.mode == InstallMode::Alongside {
        pick(
            pt,
            "Mantém o sistema e os arquivos que já estão no disco. Ao ligar o computador, um menu pergunta qual sistema abrir.",
            "Keeps the system and files already on the disk. When the computer starts, a menu asks which system to open.",
        )
    } else {
        pick(
            pt,
            "Remove todas as partições e os dados do disco escolhido e instala o Roseus Linux nele.",
            "Removes all partitions and data from the chosen disk and installs Roseus Linux on it.",
        )
    };
    mode_body.append(&hint_label(&mode_description, false));
    if let (Err(reason), false) = (&alongside, selected_disk.partitions.is_empty()) {
        mode_body.append(&hint_label(
            &format!(
                "{} {reason}",
                pick(
                    pt,
                    "Instalar ao lado não está disponível neste disco:",
                    "Installing alongside is not available on this disk:",
                )
            ),
            true,
        ));
    }
    let mode_card = titled_card(
        &pick(pt, "Como usar o disco", "How to use the disk"),
        None,
        &mode_body,
    );
    page.content().append(&mode_card);

    let ctx_mode = ctx.clone();
    mode_dropdown.connect_selected_notify(move |dropdown| {
        let Some((new_mode, _)) = modes.get(dropdown.selected() as usize) else {
            return;
        };
        let new_mode = new_mode.clone();
        let current = ctx_mode.state();
        if current.mode == new_mode {
            return;
        }
        ctx_mode.update(|state| state.mode = new_mode);
        ctx_mode.navigate(PageId::Disk);
    });

    if state.mode == InstallMode::Alongside {
        page.content()
            .append(&alongside_card(ctx, &selected_disk, pt));
    }

    // Partições no modo manual.
    if state.mode == InstallMode::Manual {
        let manual_body = gtk::Box::new(gtk::Orientation::Vertical, 10);
        manual_body.append(&hint_label(
            &pick(
                pt,
                "Escolha a partição raiz que será formatada e, em UEFI, a partição EFI que será reutilizada.",
                "Choose the root partition that will be formatted and, on UEFI, the EFI partition that will be reused.",
            ),
            false,
        ));

        if selected_disk.partitions.is_empty() {
            let empty_callout = Callout::danger(
                &pick(pt, "Sem partições disponíveis", "No partitions available"),
                &pick(
                    pt,
                    "Este disco não tem partições que possam ser reutilizadas. Escolha outro disco ou use o disco inteiro.",
                    "This disk has no partitions that can be reused. Choose another disk or use the entire disk.",
                ),
            );
            manual_body.append(&empty_callout.widget());
        } else {
            let partition_paths: Vec<String> = selected_disk
                .partitions
                .iter()
                .map(|partition| partition.path.clone())
                .collect();

            let root_valid = state
                .manual_root
                .as_deref()
                .map(|path| partition_paths.iter().any(|candidate| candidate.as_str() == path))
                .unwrap_or(false);
            let default_root = selected_disk
                .partitions
                .iter()
                .find(|partition| !is_efi_partition(partition))
                .or_else(|| selected_disk.partitions.first())
                .map(|partition| partition.path.clone());
            let desired_root = if root_valid {
                state.manual_root.clone()
            } else {
                default_root
            };
            if desired_root != state.manual_root {
                let value = desired_root.clone();
                ctx.update(|state| state.manual_root = value);
                state.manual_root = desired_root.clone();
            }

            let root_labels: Vec<String> = selected_disk
                .partitions
                .iter()
                .map(|partition| partition_option(pt, partition))
                .collect();
            let root_label_refs: Vec<&str> = root_labels.iter().map(String::as_str).collect();
            let root_dropdown = gtk::DropDown::from_strings(&root_label_refs);
            let root_position = desired_root
                .as_deref()
                .and_then(|path| partition_paths.iter().position(|candidate| candidate == path))
                .unwrap_or(0) as u32;
            root_dropdown.set_selected(root_position);
            root_dropdown.set_hexpand(true);
            manual_body.append(&field_label(
                &pick(
                    pt,
                    "_Partição raiz (será formatada)",
                    "_Root partition (will be formatted)",
                ),
                &root_dropdown,
            ));
            manual_body.append(&root_dropdown);

            let ctx_root = ctx.clone();
            let root_paths = partition_paths.clone();
            let error_root = error_callout.clone();
            root_dropdown.connect_selected_notify(move |dropdown| {
                let position = dropdown.selected() as usize;
                let Some(path) = root_paths.get(position).cloned() else {
                    return;
                };
                let current = ctx_root.state();
                if current.manual_root.as_deref() == Some(path.as_str()) {
                    return;
                }
                ctx_root.update(|state| state.manual_root = Some(path));
                error_root.set_visible(false);
            });

            if probe.firmware == Firmware::Uefi {
                let efi_valid = state
                    .manual_efi
                    .as_deref()
                    .map(|path| partition_paths.iter().any(|candidate| candidate.as_str() == path))
                    .unwrap_or(false);
                let default_efi = selected_disk
                    .partitions
                    .iter()
                    .find(|partition| is_vfat_partition(partition))
                    .or_else(|| selected_disk.partitions.first())
                    .map(|partition| partition.path.clone());
                let desired_efi = if efi_valid {
                    state.manual_efi.clone()
                } else {
                    default_efi
                };
                if desired_efi != state.manual_efi {
                    let value = desired_efi.clone();
                    ctx.update(|state| state.manual_efi = value);
                    state.manual_efi = desired_efi.clone();
                }

                let efi_labels: Vec<String> = selected_disk
                    .partitions
                    .iter()
                    .map(|partition| partition_option(pt, partition))
                    .collect();
                let efi_label_refs: Vec<&str> = efi_labels.iter().map(String::as_str).collect();
                let efi_dropdown = gtk::DropDown::from_strings(&efi_label_refs);
                let efi_position = desired_efi
                    .as_deref()
                    .and_then(|path| partition_paths.iter().position(|candidate| candidate == path))
                    .unwrap_or(0) as u32;
                efi_dropdown.set_selected(efi_position);
                efi_dropdown.set_hexpand(true);
                manual_body.append(&field_label(
                    &pick(pt, "Partição _EFI (reutilizada)", "_EFI partition (reused)"),
                    &efi_dropdown,
                ));
                manual_body.append(&efi_dropdown);

                let ctx_efi = ctx.clone();
                let efi_paths = partition_paths.clone();
                let error_efi = error_callout.clone();
                efi_dropdown.connect_selected_notify(move |dropdown| {
                    let position = dropdown.selected() as usize;
                    let Some(path) = efi_paths.get(position).cloned() else {
                        return;
                    };
                    let current = ctx_efi.state();
                    if current.manual_efi.as_deref() == Some(path.as_str()) {
                        return;
                    }
                    ctx_efi.update(|state| state.manual_efi = Some(path));
                    error_efi.set_visible(false);
                });
            }
        }

        let manual_card = titled_card(
            &pick(pt, "Particionamento manual", "Manual partitioning"),
            None,
            &manual_body,
        );
        page.content().append(&manual_card);
    }

    // Avisos de segurança.
    if state.mode == InstallMode::Manual {
        let manual_warning_body = if probe.firmware == Firmware::Uefi {
            pick(
                pt,
                "A partição raiz escolhida será formatada. As demais partições não serão alteradas e a partição EFI será reaproveitada.",
                "The chosen root partition will be formatted. Other partitions will not be changed and the EFI partition will be reused.",
            )
        } else {
            pick(
                pt,
                "A partição raiz escolhida será formatada. As demais partições não serão alteradas.",
                "The chosen root partition will be formatted. Other partitions will not be changed.",
            )
        };
        let manual_warning = Callout::warn(
            &pick(
                pt,
                "A partição raiz será formatada",
                "The root partition will be formatted",
            ),
            &manual_warning_body,
        );
        page.content().append(&manual_warning.widget());
    } else if state.mode == InstallMode::Alongside {
        let warning = Callout::warn(
            &pick(pt, "Faça uma cópia dos seus arquivos", "Back up your files"),
            &pick(
                pt,
                "Reduzir uma partição é seguro na maioria das vezes, mas uma queda de energia no meio pode causar perda de dados. No Windows, desligue por completo (sem Inicialização Rápida) antes de continuar.",
                "Shrinking a partition is safe in most cases, but a power cut halfway through can cause data loss. On Windows, shut down fully (without Fast Startup) before continuing.",
            ),
        );
        page.content().append(&warning.widget());
    } else {
        let erase_body = pick(
            pt,
            &format!(
                "Todos os dados de {} ({}, {}) serão apagados. Esta ação não pode ser desfeita.",
                model_text.as_str(),
                selected_disk.path.as_str(),
                size_text.as_str()
            ),
            &format!(
                "All data on {} ({}, {}) will be erased. This action cannot be undone.",
                model_text.as_str(),
                selected_disk.path.as_str(),
                size_text.as_str()
            ),
        );
        let erase_warning = Callout::danger(
            &pick(pt, "Os dados serão apagados", "Data will be erased"),
            &erase_body,
        );
        page.content().append(&erase_warning.widget());
    }

    if probe.firmware == Firmware::Uefi && probe.secure_boot {
        let secure_hint = ctx.tr("disk.secure_boot_hint");
        let secure_warning = Callout::warn("Secure Boot", &secure_hint);
        page.content().append(&secure_warning.widget());
    }

    // Rodapé extra: atualizar discos e opções avançadas.
    let footer = page.footer_extra();
    let refresh_button = secondary_button(&ctx.tr("disk.refresh"));
    let ctx_refresh = ctx.clone();
    refresh_button.connect_clicked(move |_| {
        let _ = ctx_refresh.refresh_probe();
        ctx_refresh.navigate(PageId::Disk);
    });
    footer.append(&refresh_button);

    let advanced_button = secondary_button(&ctx.tr("disk.advanced"));
    let ctx_advanced = ctx.clone();
    advanced_button.connect_clicked(move |_| ctx_advanced.navigate(PageId::Advanced));
    footer.append(&advanced_button);

    // Validação e avanço para a conta.
    let next = page.next_button();
    let ctx_next = ctx.clone();
    let error_next = error_callout.clone();
    next.connect_clicked(move |_| match validate_disk_page(&ctx_next) {
        Ok(()) => {
            error_next.set_visible(false);
            ctx_next.navigate(PageId::Account);
        }
        Err(message) => {
            let pt_next = ctx_next.is_pt();
            error_next.set_title(&pick(
                pt_next,
                "Não foi possível continuar",
                "Could not continue",
            ));
            error_next.set_body(&message);
            error_next.set_visible(true);
        }
    });

    page.widget().upcast()
}
