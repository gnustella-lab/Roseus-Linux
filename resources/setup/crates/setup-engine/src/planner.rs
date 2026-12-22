//! Resolução pura de partições e validação de identidade do disco.
//!
//! Este módulo não executa comandos nem acessa o sistema de arquivos: recebe o
//! \`InstallPlan\` e os dados já coletados pelo probe e devolve os dispositivos
//! resolvidos ou um erro descritivo em português.

use std::collections::HashSet;

use setup_plan::{
    partition_device, Firmware, Filesystem, InstallMode, InstallPlan, PartitionPlan,
    PartitionRole, ProbeDisk, ProbePartition, ProbeResult,
};

/// Partição do plano já associada a um dispositivo concreto.
#[derive(Clone, Debug)]
pub struct ResolvedPartition {
    pub plan: PartitionPlan,
    pub device: String,
    pub is_new: bool,
}

/// Folga mínima, em MiB, exigida para a partição raiz que ocupa o restante do
/// disco no modo apagar disco.
const MIN_ROOT_SLACK_MIB: u64 = 1;

/// Resolve os dispositivos de todas as partições do plano.
///
/// - \`EraseDisk\`: as partições são novas, numeradas sequencialmente a partir
///   de 1 com \`setup_plan::partition_device\`.
/// - \`Alongside\`/\`Manual\`: os dispositivos já vêm em \`PartitionPlan::device\` e
///   precisam pertencer ao disco escolhido. No modo \`Alongside\` eles precisam
///   existir em \`existing\`; no modo \`Manual\`, se \`existing\` estiver vazia
///   (probe indisponível), aceita-se um dispositivo com prefixo válido do
///   disco.
pub fn resolve_partitions(
    plan: &InstallPlan,
    existing: &[ProbePartition],
) -> Result<Vec<ResolvedPartition>, String> {
    if plan.partitions.is_empty() {
        return Err("O plano deve conter ao menos uma partição.".to_string());
    }

    let disk_path = normalized_disk_path(&plan.disk.path)?;
    let root_index = validate_single_root(&plan.partitions)?;

    if plan.firmware == Firmware::Uefi
        && !plan
            .partitions
            .iter()
            .any(|part| part.role == PartitionRole::Efi)
    {
        return Err("Firmware UEFI exige uma partição EFI (efi).".to_string());
    }

    match plan.mode {
        InstallMode::EraseDisk => {
            resolve_erase_disk(plan, disk_path, root_index)
        }
        InstallMode::Alongside | InstallMode::Manual => {
            resolve_existing(plan, disk_path, existing)
        }
    }
}

fn resolve_erase_disk(
    plan: &InstallPlan,
    disk_path: &str,
    root_index: usize,
) -> Result<Vec<ResolvedPartition>, String> {
    if plan.disk.size_bytes == 0 {
        return Err("Tamanho do disco inválido: deve ser maior que zero.".to_string());
    }

    let last_index = plan.partitions.len() - 1;
    if root_index != last_index {
        return Err(
            "No modo apagar disco, a partição raiz deve ser a última partição do plano."
                .to_string(),
        );
    }
    if plan.partitions[last_index].size_mib.is_some() {
        return Err(
            "No modo apagar disco, a última partição (raiz) deve usar o restante do disco (size_mib: null)."
                .to_string(),
        );
    }

    let disk_mib = plan.disk.size_bytes / (1024 * 1024);
    let mut known_mib: u64 = 0;

    for (index, part) in plan.partitions.iter().enumerate() {
        let number = index + 1;
        if part.device.is_some() {
            return Err(format!(
                "Partição {}: o modo apagar disco não aceita dispositivo existente; use device: null.",
                number
            ));
        }
        if index != last_index && part.size_mib.is_none() {
            return Err(format!(
                "Partição {}: somente a última partição raiz pode usar o restante do disco (size_mib: null).",
                number
            ));
        }
        if let Some(size) = part.size_mib {
            known_mib = known_mib.checked_add(size).ok_or_else(|| {
                "A soma dos tamanhos das partições é excessiva.".to_string()
            })?;
        }
    }

    let needed = known_mib.checked_add(MIN_ROOT_SLACK_MIB).ok_or_else(|| {
        "A soma dos tamanhos das partições é excessiva.".to_string()
    })?;
    if needed > disk_mib {
        return Err(format!(
            "As partições conhecidas somam {} MiB e não deixam espaço para a raiz no disco de {} MiB.",
            known_mib, disk_mib
        ));
    }

    let mut resolved = Vec::with_capacity(plan.partitions.len());
    for (index, part) in plan.partitions.iter().enumerate() {
        let number = u32::try_from(index + 1)
            .map_err(|_| "Quantidade de partições excessiva para numeração.".to_string())?;
        resolved.push(ResolvedPartition {
            plan: part.clone(),
            device: partition_device(disk_path, number),
            is_new: true,
        });
    }
    Ok(resolved)
}

fn resolve_existing(
    plan: &InstallPlan,
    disk_path: &str,
    existing: &[ProbePartition],
) -> Result<Vec<ResolvedPartition>, String> {
    let using_probe = !existing.is_empty();
    if plan.mode == InstallMode::Alongside && !using_probe {
        return Err(
            "O modo ao lado exige que as partições existentes sejam confirmadas pela sonda; nenhuma partição existente foi informada."
                .to_string(),
        );
    }

    let mut seen_devices: HashSet<String> = HashSet::new();
    let mut resolved = Vec::with_capacity(plan.partitions.len());

    // Partições novas (modo ao lado) entram depois da maior já existente, a
    // mesma numeração que `disk::create_partitions_append` usa.
    let mut next_new = existing
        .iter()
        .filter_map(|part| partition_number(disk_path, part.path.trim()))
        .max()
        .unwrap_or(0);

    for (index, part) in plan.partitions.iter().enumerate() {
        let number = index + 1;
        if part.device.is_none() && plan.mode == InstallMode::Alongside {
            next_new += 1;
            resolved.push(ResolvedPartition {
                plan: part.clone(),
                device: partition_device(disk_path, next_new),
                is_new: true,
            });
            continue;
        }
        let raw_device = part.device.as_deref().ok_or_else(|| {
            format!(
                "Partição {}: os modos manual e ao lado exigem uma partição existente em device.",
                number
            )
        })?;
        let device = normalized_device(raw_device, number)?;

        if !device_belongs_to_disk(disk_path, device) {
            return Err(format!(
                "Partição {}: dispositivo '{}' não pertence ao disco '{}'.",
                number, device, disk_path
            ));
        }

        if !seen_devices.insert(device.to_string()) {
            return Err(format!(
                "Partição {}: dispositivo '{}' foi informado mais de uma vez.",
                number, device
            ));
        }

        if using_probe {
            let probed = existing
                .iter()
                .find(|candidate| candidate.path.trim() == device)
                .ok_or_else(|| {
                    format!(
                        "Partição {}: dispositivo '{}' não existe entre as partições detectadas no disco '{}'.",
                        number, device, disk_path
                    )
                })?;
            if let Some(mountpoint) = probed.mountpoint.as_deref() {
                if is_live_mountpoint(mountpoint) {
                    return Err(format!(
                        "Partição {}: dispositivo '{}' está montado na mídia ao vivo ('{}') e não pode ser usado como destino.",
                        number, device, mountpoint.trim()
                    ));
                }
            }
        }

        resolved.push(ResolvedPartition {
            plan: part.clone(),
            device: device.to_string(),
            is_new: false,
        });
    }

    Ok(resolved)
}

/// Verifica se o disco descrito no plano ainda corresponde ao disco observado
/// pelo probe: caminho, tamanho, modelo e série quando ambos os lados informam
/// esses textos.
///
/// Esta função verifica apenas identidade; elegibilidade (removível, mídia ao
/// vivo, tamanho mínimo) é responsabilidade da UI/probe.
pub fn verify_disk_identity(plan: &InstallPlan, probe: &ProbeResult) -> Result<(), String> {
    let disk = find_probe_disk(plan, probe)?;

    if plan.disk.size_bytes != disk.size_bytes {
        return Err(format!(
            "O tamanho do disco '{}' mudou: plano informa {} bytes, sonda informa {} bytes.",
            disk.path, plan.disk.size_bytes, disk.size_bytes
        ));
    }

    if disk.removable {
        return Err(format!(
            "O disco '{}' é removível e não pode ser usado como destino da instalação.",
            disk.path
        ));
    }

    if plan.disk.model.trim() != disk.model.trim() {
        return Err(format!(
            "O modelo do disco '{}' não corresponde à sonda: plano '{}', sonda '{}'.",
            disk.path, plan.disk.model, disk.model
        ));
    }
    if plan.disk.serial.trim() != disk.serial.trim() {
        return Err(format!(
            "O número de série do disco '{}' não corresponde à sonda: plano '{}', sonda '{}'.",
            disk.path, plan.disk.serial, disk.serial
        ));
    }

    Ok(())
}

/// Soma, em MiB, apenas as partições com tamanho conhecido.
pub fn required_space_mib(plan: &InstallPlan) -> u64 {
    plan.partitions
        .iter()
        .filter_map(|part| part.size_mib)
        .fold(0u64, |total, size| total.saturating_add(size))
}

/// Validação completa do plano para a camada de armazenamento.
pub fn validate_storage_plan(plan: &InstallPlan, probe: &ProbeResult) -> Result<(), String> {
    plan.validate()?;
    verify_disk_identity(plan, probe)?;

    if plan.firmware != probe.firmware {
        return Err(format!(
            "O firmware do plano ({:?}) não corresponde ao firmware detectado ({:?}).",
            plan.firmware, probe.firmware
        ));
    }

    if probe.is_live {
        match probe.live_squashfs.as_deref().map(str::trim) {
            Some(path) if !path.is_empty() => {}
            _ => {
                return Err(
                    "Imagem do sistema (filesystem.squashfs) não encontrada no ambiente ao vivo."
                        .to_string(),
                )
            }
        }
    }

    if plan.firmware == Firmware::Uefi {
        for part in &plan.partitions {
            if part.role == PartitionRole::Efi && part.filesystem != Filesystem::Vfat {
                return Err(
                    "A partição EFI deve usar o sistema de arquivos vfat.".to_string(),
                );
            }
        }
    }

    let disk = find_probe_disk(plan, probe)?;
    if plan.mode == InstallMode::Alongside {
        // O sgdisk converteria uma tabela MBR em GPT e o outro sistema
        // deixaria de iniciar.
        if disk.table.as_deref() != Some("gpt") {
            return Err(format!(
                "O disco '{}' não usa tabela GPT; não é possível instalar ao lado do outro sistema.",
                disk.path
            ));
        }
        if let Some(resize) = &plan.alongside_resize {
            if !disk.partitions.iter().any(|part| part.path == resize.partition) {
                return Err(format!(
                    "A partição '{}' a reduzir não existe no disco '{}'.",
                    resize.partition, disk.path
                ));
            }
        }
    }
    resolve_partitions(plan, &disk.partitions)?;

    Ok(())
}

fn find_probe_disk<'a>(plan: &InstallPlan, probe: &'a ProbeResult) -> Result<&'a ProbeDisk, String> {
    let wanted = plan.disk.path.trim();
    probe
        .disks
        .iter()
        .find(|disk| disk.path.trim() == wanted)
        .ok_or_else(|| {
            format!(
                "O disco '{}' informado no plano não foi encontrado na sonda.",
                plan.disk.path
            )
        })
}

fn normalized_disk_path(path: &str) -> Result<&str, String> {
    let trimmed = path.trim();
    if !trimmed.starts_with("/dev/")
        || trimmed.len() <= "/dev/".len()
        || trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(format!(
            "Caminho do disco inválido: '{}' deve começar com /dev/.",
            path
        ));
    }
    Ok(trimmed)
}

fn normalized_device(device: &str, number: usize) -> Result<&str, String> {
    let trimmed = device.trim();
    if !trimmed.starts_with("/dev/")
        || trimmed.len() <= "/dev/".len()
        || trimmed
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(format!(
            "Partição {}: dispositivo inválido '{}'; deve começar com /dev/.",
            number, device
        ));
    }
    Ok(trimmed)
}

fn validate_single_root(partitions: &[PartitionPlan]) -> Result<usize, String> {
    let mut roots = partitions
        .iter()
        .enumerate()
        .filter(|(_, part)| part.role == PartitionRole::Root)
        .map(|(index, _)| index);
    let Some(root_index) = roots.next() else {
        return Err("O plano deve conter uma partição raiz (root).".to_string());
    };
    if roots.next().is_some() {
        return Err("O plano deve conter apenas uma partição raiz (root).".to_string());
    }
    Ok(root_index)
}

fn partition_number(disk: &str, device: &str) -> Option<u32> {
    if !device_belongs_to_disk(disk, device) {
        return None;
    }
    let digits = device.strip_prefix(disk.trim_end_matches('/'))?;
    digits.trim_start_matches('p').parse().ok()
}

/// Aceita apenas dispositivos que são partições diretas do disco informado,
/// respeitando o separador \`p\` de discos cujo nome termina em dígito.
fn device_belongs_to_disk(disk: &str, device: &str) -> bool {
    let disk = disk.trim_end_matches('/');
    if !disk.starts_with("/dev/") || disk.len() <= "/dev/".len() {
        return false;
    }
    let Some(suffix) = device.strip_prefix(disk) else {
        return false;
    };
    if suffix.is_empty() {
        return false;
    }
    let disk_ends_with_digit = disk
        .chars()
        .last()
        .map(|c| c.is_ascii_digit())
        .unwrap_or(false);
    if disk_ends_with_digit {
        match suffix.strip_prefix('p') {
            Some(number) => {
                !number.is_empty() && number.chars().all(|c| c.is_ascii_digit())
            }
            None => false,
        }
    } else {
        suffix.chars().all(|c| c.is_ascii_digit())
    }
}

fn is_live_mountpoint(mountpoint: &str) -> bool {
    let mountpoint = mountpoint.trim();
    mountpoint == "/run/live"
        || mountpoint.starts_with("/run/live/")
        || mountpoint == "/rofs"
        || mountpoint.starts_with("/rofs/")
        || mountpoint == "/cow"
        || mountpoint.starts_with("/cow/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use setup_plan::{default_erase_partitions, DiskIdentity, SwapKind, PLAN_VERSION};

    fn base_disk(path: &str, size_bytes: u64) -> DiskIdentity {
        DiskIdentity {
            path: path.to_string(),
            size_bytes,
            model: "Disco de teste".to_string(),
            serial: "SN12345".to_string(),
        }
    }

    fn base_plan() -> InstallPlan {
        let firmware = Firmware::Uefi;
        let filesystem = Filesystem::Ext4;
        InstallPlan {
            version: PLAN_VERSION,
            mode: InstallMode::EraseDisk,
            disk: base_disk("/dev/sda", 100 * 1024 * 1024 * 1024),
            firmware,
            filesystem,
            encrypt: false,
            lvm: false,
            swap: SwapKind::None,
            partitions: default_erase_partitions(
                firmware,
                filesystem,
                false,
                false,
                SwapKind::None,
                8192,
            ),
            alongside_resize: None,
            locale: "pt_BR.UTF-8".to_string(),
            timezone: "America/Sao_Paulo".to_string(),
            keyboard_layout: "br".to_string(),
            keyboard_variant: String::new(),
            hostname: "roseus".to_string(),
            full_name: "Usuária Roseus".to_string(),
            username: "roseus".to_string(),
            root_policy: setup_plan::RootPolicy::SameAsUser,
        }
    }

    fn existing_part(path: &str, size_bytes: u64) -> ProbePartition {
        ProbePartition {
            path: path.to_string(),
            size_bytes,
            fstype: Some("ext4".to_string()),
            mountpoint: None,
            label: None,
            esp: false,
        }
    }

    fn sample_probe() -> ProbeResult {
        let plan = base_plan();
        ProbeResult {
            disks: vec![ProbeDisk {
                path: plan.disk.path.clone(),
                size_bytes: plan.disk.size_bytes,
                model: plan.disk.model.clone(),
                serial: plan.disk.serial.clone(),
                removable: false,
                transport: Some("sata".to_string()),
                partitions: vec![
                    existing_part("/dev/sda1", 512 * 1024 * 1024),
                    existing_part("/dev/sda2", 99 * 1024 * 1024 * 1024),
                ],
                free_bytes: 10 * 1024 * 1024 * 1024,
                table: Some("gpt".to_string()),
            }],
            firmware: Firmware::Uefi,
            total_ram_mib: 4096,
            live_squashfs: Some("/run/live/medium/live/filesystem.squashfs".to_string()),
            is_live: true,
            secure_boot: false,
        }
    }

    fn manual_plan() -> InstallPlan {
        let mut plan = base_plan();
        plan.mode = InstallMode::Manual;
        plan.disk = base_disk("/dev/nvme0n1", 100 * 1024 * 1024 * 1024);
        plan.partitions = vec![
            PartitionPlan {
                role: PartitionRole::Efi,
                device: Some("/dev/nvme0n1p1".to_string()),
                size_mib: Some(512),
                filesystem: Filesystem::Vfat,
                mount_point: Some("/boot/efi".to_string()),
                encrypted: false,
                lvm: false,
                btrfs_subvolume: None,
                format: false,
            },
            PartitionPlan {
                role: PartitionRole::Root,
                device: Some("/dev/nvme0n1p2".to_string()),
                size_mib: None,
                filesystem: Filesystem::Ext4,
                mount_point: Some("/".to_string()),
                encrypted: false,
                lvm: false,
                btrfs_subvolume: None,
                format: true,
            },
        ];
        plan
    }

    fn manual_existing() -> Vec<ProbePartition> {
        vec![
            existing_part("/dev/nvme0n1p1", 512 * 1024 * 1024),
            existing_part("/dev/nvme0n1p2", 90 * 1024 * 1024 * 1024),
        ]
    }

    fn manual_probe() -> ProbeResult {
        let plan = manual_plan();
        let mut probe = sample_probe();
        probe.disks = vec![ProbeDisk {
            path: plan.disk.path.clone(),
            size_bytes: plan.disk.size_bytes,
            model: plan.disk.model.clone(),
            serial: plan.disk.serial.clone(),
            removable: false,
            transport: Some("nvme".to_string()),
            partitions: manual_existing(),
            free_bytes: 5 * 1024 * 1024 * 1024,
            table: Some("gpt".to_string()),
        }];
        probe
    }

    #[test]
    fn erase_resolve_dispositivos_sequenciais() {
        let plan = base_plan();
        let resolved = resolve_partitions(&plan, &[]).unwrap();
        assert_eq!(resolved.len(), 2);
        assert_eq!(resolved[0].device, "/dev/sda1");
        assert_eq!(resolved[1].device, "/dev/sda2");
        assert!(resolved.iter().all(|item| item.is_new));
        assert!(resolved.iter().all(|item| item.plan.device.is_none()));
        assert_eq!(resolved[0].plan.role, PartitionRole::Efi);
        assert_eq!(resolved[1].plan.role, PartitionRole::Root);
    }

    #[test]
    fn erase_resolve_respeita_nvme_com_sufixo_p() {
        let mut plan = base_plan();
        plan.disk = base_disk("/dev/nvme0n1", 100 * 1024 * 1024 * 1024);
        plan.swap = SwapKind::Small;
        plan.partitions = default_erase_partitions(
            Firmware::Uefi,
            Filesystem::Ext4,
            false,
            false,
            SwapKind::Small,
            8192,
        );
        let resolved = resolve_partitions(&plan, &[]).unwrap();
        let devices: Vec<&str> = resolved.iter().map(|item| item.device.as_str()).collect();
        assert_eq!(devices, vec!["/dev/nvme0n1p1", "/dev/nvme0n1p2", "/dev/nvme0n1p3"]);
    }

    #[test]
    fn erase_rejeita_dispositivo_existente() {
        let mut plan = base_plan();
        plan.partitions[0].device = Some("/dev/sda1".to_string());
        let err = resolve_partitions(&plan, &[]).unwrap_err();
        assert!(err.contains("apagar disco") || err.contains("existente"), "{err}");
    }

    #[test]
    fn erase_rejeita_particoes_conhecidas_sem_espaco_para_raiz() {
        let mut plan = base_plan();
        plan.disk = base_disk("/dev/sda", 512 * 1024 * 1024);
        let err = resolve_partitions(&plan, &[]).unwrap_err();
        assert!(err.contains("espaço") || err.contains("raiz"), "{err}");

        let mut plan = base_plan();
        plan.disk = base_disk("/dev/sda", 1024 * 1024 * 1024);
        plan.partitions[0].size_mib = Some(1024);
        assert!(resolve_partitions(&plan, &[]).is_err());

        let mut plan = base_plan();
        plan.disk = base_disk("/dev/sda", 1024 * 1024 * 1024);
        plan.partitions[0].size_mib = Some(1023);
        assert!(resolve_partitions(&plan, &[]).is_ok());
    }

    #[test]
    fn erase_exige_ultima_raiz_sem_tamanho() {
        let mut plan = base_plan();
        plan.partitions[1].size_mib = Some(2000);
        let err = resolve_partitions(&plan, &[]).unwrap_err();
        assert!(err.contains("restante"), "{err}");

        let mut plan = base_plan();
        plan.partitions.reverse();
        assert!(resolve_partitions(&plan, &[]).is_err());
    }

    #[test]
    fn erase_uefi_exige_efi() {
        let mut plan = base_plan();
        plan.partitions.retain(|part| part.role == PartitionRole::Root);
        let err = resolve_partitions(&plan, &[]).unwrap_err();
        assert!(err.contains("EFI") || err.contains("UEFI"), "{err}");
    }

    #[test]
    fn erase_rejeita_raiz_ausente_ou_duplicada() {
        let mut plan = base_plan();
        plan.partitions.retain(|part| part.role != PartitionRole::Root);
        assert!(resolve_partitions(&plan, &[]).is_err());

        let mut plan = base_plan();
        let mut extra = plan.partitions[1].clone();
        extra.mount_point = Some("/data".to_string());
        plan.partitions.push(extra);
        let err = resolve_partitions(&plan, &[]).unwrap_err();
        assert!(err.contains("apenas uma partição raiz"), "{err}");
    }

    #[test]
    fn manual_com_sonda_exige_dispositivos_existentes() {
        let plan = manual_plan();
        let existing = manual_existing();
        let resolved = resolve_partitions(&plan, &existing).unwrap();
        assert_eq!(resolved.len(), 2);
        assert_eq!(resolved[0].device, "/dev/nvme0n1p1");
        assert_eq!(resolved[1].device, "/dev/nvme0n1p2");
        assert!(resolved.iter().all(|item| !item.is_new));

        let mut plan_missing = manual_plan();
        plan_missing.partitions[1].device = Some("/dev/nvme0n1p9".to_string());
        assert!(resolve_partitions(&plan_missing, &existing).is_err());
    }

    #[test]
    fn manual_sem_sonda_aceita_prefixo_do_disco() {
        let plan = manual_plan();
        let resolved = resolve_partitions(&plan, &[]).unwrap();
        assert_eq!(resolved.len(), 2);
        assert_eq!(resolved[0].device, "/dev/nvme0n1p1");
        assert_eq!(resolved[1].device, "/dev/nvme0n1p2");

        let mut wrong_disk = manual_plan();
        wrong_disk.partitions[1].device = Some("/dev/sda2".to_string());
        assert!(resolve_partitions(&wrong_disk, &[]).is_err());

        let mut wrong_sep = manual_plan();
        wrong_sep.partitions[1].device = Some("/dev/nvme0n11".to_string());
        assert!(resolve_partitions(&wrong_sep, &[]).is_err());
    }

    #[test]
    fn manual_rejeita_dispositivo_de_outro_disco_mesmo_com_sonda() {
        let plan = manual_plan();
        let existing = vec![existing_part("/dev/sda1", 1024)];
        let err = resolve_partitions(&plan, &existing).unwrap_err();
        assert!(err.contains("não pertence") || err.contains("não existe"), "{err}");
    }

    #[test]
    fn alongside_exige_dispositivos_na_sonda() {
        let mut plan = manual_plan();
        plan.mode = InstallMode::Alongside;
        assert!(resolve_partitions(&plan, &[]).is_err());

        let existing = manual_existing();
        let resolved = resolve_partitions(&plan, &existing).unwrap();
        assert_eq!(resolved.len(), 2);
        assert!(resolved.iter().all(|item| !item.is_new));
    }

    #[test]
    fn manual_rejeita_device_none_e_duplicado() {
        let mut plan = manual_plan();
        plan.partitions[1].device = None;
        assert!(resolve_partitions(&plan, &manual_existing()).is_err());

        let mut plan = manual_plan();
        plan.partitions[1].device = plan.partitions[0].device.clone();
        assert!(resolve_partitions(&plan, &manual_existing()).is_err());
    }

    #[test]
    fn rejeita_particao_montada_na_midia_ao_vivo() {
        let plan = manual_plan();
        let mut existing = manual_existing();
        existing[1].mountpoint = Some("/run/live/medium".to_string());
        let err = resolve_partitions(&plan, &existing).unwrap_err();
        assert!(err.contains("mídia ao vivo"), "{err}");
    }

    #[test]
    fn espaco_requerido_soma_apenas_tamanhos_conhecidos() {
        let plan = base_plan();
        assert_eq!(required_space_mib(&plan), 512);

        let mut plan = base_plan();
        plan.partitions = default_erase_partitions(
            Firmware::Uefi,
            Filesystem::Ext4,
            false,
            false,
            SwapKind::Small,
            8192,
        );
        assert_eq!(required_space_mib(&plan), 512 + 2048);

        let mut plan = base_plan();
        plan.partitions.clear();
        assert_eq!(required_space_mib(&plan), 0);

        let mut plan = base_plan();
        plan.partitions[0].size_mib = Some(u64::MAX);
        let extra = plan.partitions[1].clone();
        plan.partitions.push(extra);
        assert_eq!(required_space_mib(&plan), u64::MAX);
    }

    #[test]
    fn identidade_aceita_disks_correspondentes() {
        let plan = base_plan();
        let probe = sample_probe();
        assert_eq!(verify_disk_identity(&plan, &probe), Ok(()));
    }

    #[test]
    fn identidade_rejeita_disco_ausente_ou_tamanho_diferente() {
        let plan = base_plan();
        let mut probe = sample_probe();
        probe.disks.clear();
        let err = verify_disk_identity(&plan, &probe).unwrap_err();
        assert!(err.contains("não foi encontrado"), "{err}");

        let plan = base_plan();
        let mut probe = sample_probe();
        probe.disks[0].size_bytes += 1;
        let err = verify_disk_identity(&plan, &probe).unwrap_err();
        assert!(err.contains("tamanho"), "{err}");
    }

    #[test]
    fn identidade_compara_modelo_e_serial_quando_ambos_informados() {
        let plan = base_plan();

        let mut probe = sample_probe();
        probe.disks[0].model = "Outro modelo".to_string();
        assert!(verify_disk_identity(&plan, &probe).is_err());

        let mut probe = sample_probe();
        probe.disks[0].serial = "SN99999".to_string();
        assert!(verify_disk_identity(&plan, &probe).is_err());

        let mut probe = sample_probe();
        probe.disks[0].model = "  Disco de teste  ".to_string();
        probe.disks[0].serial = " SN12345 ".to_string();
        assert_eq!(verify_disk_identity(&plan, &probe), Ok(()));

        let mut probe = sample_probe();
        probe.disks[0].model.clear();
        probe.disks[0].serial.clear();
        assert!(verify_disk_identity(&plan, &probe).is_err());

        let mut plan_empty = base_plan();
        plan_empty.disk.model.clear();
        plan_empty.disk.serial.clear();
        let mut probe = sample_probe();
        probe.disks[0].model = "Qualquer".to_string();
        probe.disks[0].serial = "Outra".to_string();
        assert!(verify_disk_identity(&plan_empty, &probe).is_err());

        let mut probe = sample_probe();
        probe.disks[0].model.clear();
        probe.disks[0].serial.clear();
        assert_eq!(verify_disk_identity(&plan_empty, &probe), Ok(()));
    }

    #[test]
    fn identidade_rejeita_disco_removivel() {
        let plan = base_plan();
        let mut probe = sample_probe();
        probe.disks[0].removable = true;
        let err = verify_disk_identity(&plan, &probe).unwrap_err();
        assert!(err.contains("removível"), "{err}");
    }

    #[test]
    fn validate_storage_plan_aceita_planos_validos() {
        assert_eq!(
            validate_storage_plan(&base_plan(), &sample_probe()),
            Ok(())
        );
        assert_eq!(
            validate_storage_plan(&manual_plan(), &manual_probe()),
            Ok(())
        );
    }

    #[test]
    fn validate_storage_plan_propaga_erro_do_plano() {
        let mut plan = base_plan();
        plan.username = "Invalido".to_string();
        assert!(validate_storage_plan(&plan, &sample_probe()).is_err());
    }

    #[test]
    fn validate_storage_plan_rejeita_identidade_divergente() {
        let plan = base_plan();
        let mut probe = sample_probe();
        probe.disks[0].serial = "OUTRO".to_string();
        assert!(validate_storage_plan(&plan, &probe).is_err());
    }

    #[test]
    fn validate_storage_plan_rejeita_particao_inexistente_no_manual() {
        let mut plan = manual_plan();
        plan.partitions[1].device = Some("/dev/nvme0n1p8".to_string());
        assert!(validate_storage_plan(&plan, &manual_probe()).is_err());

    }

    /// Ao lado: reaproveita a EFI existente e cria swap e raiz.
    fn alongside_plan() -> InstallPlan {
        let mut plan = manual_plan();
        plan.mode = InstallMode::Alongside;
        plan.partitions.retain(|part| part.role == PartitionRole::Efi);
        for part in &mut plan.partitions {
            part.format = false;
        }
        plan.partitions.extend(setup_plan::swap_and_root(
            Filesystem::Btrfs,
            false,
            false,
            SwapKind::Small,
            8192,
        ));
        plan
    }

    #[test]
    fn ao_lado_numera_as_particoes_novas_depois_das_existentes() {
        let plan = alongside_plan();
        let probe = manual_probe();
        assert_eq!(validate_storage_plan(&plan, &probe), Ok(()));

        let existing = &probe.disks[0].partitions;
        let last = existing
            .iter()
            .filter_map(|part| partition_number("/dev/nvme0n1", &part.path))
            .max()
            .unwrap();
        let resolved = resolve_partitions(&plan, existing).unwrap();
        assert!(!resolved[0].is_new, "a EFI do outro sistema é reaproveitada");
        for (offset, part) in resolved[1..].iter().enumerate() {
            assert!(part.is_new);
            assert_eq!(
                part.device,
                partition_device("/dev/nvme0n1", last + 1 + offset as u32)
            );
            assert!(!existing.iter().any(|old| old.path == part.device));
        }
    }

    #[test]
    fn ao_lado_nunca_formata_o_que_existe_nem_converte_mbr() {
        // Uma raiz apontando para partição existente apagaria o outro sistema.
        let mut plan = manual_plan();
        plan.mode = InstallMode::Alongside;
        assert!(validate_storage_plan(&plan, &manual_probe()).is_err());

        let mut probe = manual_probe();
        probe.disks[0].table = Some("dos".to_string());
        let err = validate_storage_plan(&alongside_plan(), &probe).unwrap_err();
        assert!(err.contains("GPT"), "{err}");

        let mut probe_empty = manual_probe();
        probe_empty.disks[0].partitions.clear();
        assert!(validate_storage_plan(&alongside_plan(), &probe_empty).is_err());
    }

    #[test]
    fn validate_storage_plan_rejeita_firmware_diferente() {
        let mut probe = sample_probe();
        probe.firmware = Firmware::Bios;
        assert!(validate_storage_plan(&base_plan(), &probe).is_err());
    }

    #[test]
    fn validate_storage_plan_rejeita_squashfs_ausente_em_live() {
        let mut probe = sample_probe();
        probe.live_squashfs = None;
        assert!(validate_storage_plan(&base_plan(), &probe).is_err());

        let mut probe = sample_probe();
        probe.live_squashfs = Some("   ".to_string());
        assert!(validate_storage_plan(&base_plan(), &probe).is_err());

        let mut probe = sample_probe();
        probe.is_live = false;
        probe.live_squashfs = None;
        assert!(validate_storage_plan(&base_plan(), &probe).is_ok());
    }

    #[test]
    fn validate_storage_plan_rejeita_efi_sem_vfat() {
        let mut plan = base_plan();
        plan.partitions[0].filesystem = Filesystem::Ext4;
        assert_eq!(plan.validate(), Ok(()));
        let err = validate_storage_plan(&plan, &sample_probe()).unwrap_err();
        assert!(err.contains("EFI") || err.contains("vfat"), "{err}");
    }
}
