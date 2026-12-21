//! Estado compartilhado do instalador Roseus.
//!
//! `AppState` é a única fonte de verdade das escolhas da pessoa usuária.
//! As páginas leem e atualizam o estado pelo `AppContext`; o plano enviado ao
//! motor é sempre derivado deste estado por `build_plan`.

use setup_plan::{
    default_erase_partitions, swap_and_root, swap_partition_mib, DiskIdentity, Filesystem,
    Firmware, InstallMode, InstallPlan, PartitionPlan, PartitionRole, ProbeDisk, ProbePartition,
    ProbeResult, ResizePlan, RootPolicy, SwapKind, PLAN_VERSION,
};

/// Página atual do fluxo linear do instalador.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageId {
    Welcome,
    Locale,
    Disk,
    Advanced,
    Account,
    Summary,
    Progress,
    Finish,
}

/// Resultado da última execução do motor de instalação.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallOutcome {
    None,
    Running,
    Success(String),
    Failed {
        step: Option<String>,
        message: String,
        detail: Option<String>,
    },
}

/// Estado completo da sessão de instalação.
///
/// Os valores padrão seguem o live da Roseus Linux: interface em `pt_BR`,
/// sistema em `pt_BR.UTF-8`, fuso `America/Sao_Paulo`, teclado `br/abnt2`,
/// apagar o disco com ext4 e swap pequeno, e root bloqueado (sudo).
#[derive(Clone, Debug)]
pub struct AppState {
    /// Locale da interface: `pt_BR` ou `en_US`.
    pub locale: String,
    /// Locale do sistema instalado, ex.: `pt_BR.UTF-8`.
    pub target_locale: String,
    /// Fuso horário IANA, ex.: `America/Sao_Paulo`.
    pub timezone: String,
    /// Layout de teclado, ex.: `br`.
    pub keyboard_layout: String,
    /// Variante do layout, ex.: `abnt2`.
    pub keyboard_variant: String,
    /// Dados do `--probe` do motor, quando disponíveis.
    pub probe: Option<ProbeResult>,
    /// Mensagem de erro da última tentativa de probe.
    pub probe_error: Option<String>,
    /// Índice do disco escolhido em `probe.disks`.
    pub selected_disk: Option<usize>,
    /// Modo de particionamento selecionado.
    pub mode: InstallMode,
    /// Sistema de arquivos da raiz.
    pub filesystem: Filesystem,
    /// Criptografia LUKS na raiz.
    pub encrypt: bool,
    /// LVM na raiz.
    pub lvm: bool,
    /// Tipo de swap.
    pub swap: SwapKind,
    /// Partição existente escolhida para a raiz no modo manual.
    pub manual_root: Option<String>,
    /// Partição existente escolhida para a EFI no modo manual (UEFI).
    pub manual_efi: Option<String>,
    /// Ao lado: partição a reduzir. `None` usa o espaço já livre.
    pub alongside_partition: Option<String>,
    /// Ao lado: quanto espaço, em GiB, vai para o Roseus.
    pub alongside_gib: u64,
    /// Nome completo da pessoa usuária.
    pub full_name: String,
    /// Nome de usuário Linux.
    pub username: String,
    /// Nome do computador.
    pub hostname: String,
    /// Senha do usuário (também usada no LUKS quando criptografia está ativa).
    pub password: String,
    /// Confirmação da senha.
    pub confirm_password: String,
    /// Política da senha de root.
    pub root_policy: RootPolicy,
    /// Linhas de log acumuladas do motor.
    pub log_lines: Vec<String>,
    /// Resultado da instalação em andamento ou concluída.
    pub install_outcome: InstallOutcome,
    /// Página atualmente exibida.
    pub page: PageId,
}

const MIB: u64 = 1024 * 1024;
const GIB: u64 = 1024 * MIB;
/// Menor raiz que comporta a imagem e as primeiras atualizações.
const MIN_ROOT_GIB: u64 = 12;
/// Espaço mínimo da raiz ao lado de outro sistema (igual ao do motor), mais
/// 1 GiB de folga para o alinhamento das partições.
pub const MIN_ALONGSIDE_GIB: u64 = 21;
/// Espaço que sobra, no mínimo, para o sistema que já está no disco.
pub const MIN_LEFT_GIB: u64 = 20;
pub const DEFAULT_ALONGSIDE_GIB: u64 = 60;

/// Partições que o motor sabe reduzir e que têm espaço para dividir.
pub fn shrinkable_partitions(disk: &ProbeDisk) -> Vec<&ProbePartition> {
    disk.partitions
        .iter()
        .filter(|part| {
            matches!(part.fstype.as_deref(), Some("ext4" | "ntfs"))
                && part.mountpoint.is_none()
                && part.size_bytes >= (MIN_ALONGSIDE_GIB + MIN_LEFT_GIB) * GIB
        })
        .collect()
}

/// Por que este disco não aceita uma instalação ao lado (`Ok` se aceita).
pub fn alongside_blocker(disk: &ProbeDisk, firmware: Firmware) -> Result<(), String> {
    let reason = if disk.partitions.is_empty() {
        "Não há outro sistema neste disco."
    } else if firmware != Firmware::Uefi {
        "Instalar ao lado exige que o computador tenha iniciado em modo UEFI."
    } else if disk.table.as_deref() != Some("gpt") {
        "O disco usa uma tabela de partições antiga (MBR)."
    } else if !disk.partitions.iter().any(|part| part.esp) {
        "O disco não tem partição EFI."
    } else if disk.partitions.iter().any(|part| part.fstype.as_deref() == Some("BitLocker"))
        && shrinkable_partitions(disk).is_empty()
        && disk.free_bytes < MIN_ALONGSIDE_GIB * GIB
    {
        "O Windows está protegido pelo BitLocker. Reduza a partição pelo próprio Windows e volte aqui."
    } else if shrinkable_partitions(disk).is_empty() && disk.free_bytes < MIN_ALONGSIDE_GIB * GIB {
        "Não há espaço livre nem partição que possa ser reduzida."
    } else {
        return Ok(());
    };
    Err(reason.to_string())
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            locale: "pt_BR".to_string(),
            target_locale: "pt_BR.UTF-8".to_string(),
            timezone: "America/Sao_Paulo".to_string(),
            keyboard_layout: "br".to_string(),
            keyboard_variant: "abnt2".to_string(),
            probe: None,
            probe_error: None,
            selected_disk: None,
            mode: InstallMode::EraseDisk,
            // btrfs é o que permite ao Roseus Voltar desfazer uma atualização.
            filesystem: Filesystem::Btrfs,
            encrypt: false,
            lvm: false,
            swap: SwapKind::Small,
            manual_root: None,
            manual_efi: None,
            alongside_partition: None,
            alongside_gib: DEFAULT_ALONGSIDE_GIB,
            full_name: String::new(),
            username: String::new(),
            hostname: String::new(),
            password: String::new(),
            confirm_password: String::new(),
            root_policy: RootPolicy::Locked,
            log_lines: Vec::new(),
            install_outcome: InstallOutcome::None,
            page: PageId::Welcome,
        }
    }
}

impl AppState {
    /// Monta e valida o `InstallPlan` a partir das escolhas atuais.
    ///
    /// Exige probe carregado e um disco selecionado. No modo `Manual`, exige
    /// `manual_root` e, em UEFI, `manual_efi`, ambos presentes entre as
    /// partições do disco selecionado. Gera apenas as partições EFI (quando
    /// UEFI, sem formatar) e raiz (formatando).
    pub fn build_plan(&self) -> Result<InstallPlan, String> {
        let probe = self
            .probe
            .as_ref()
            .ok_or_else(|| "Os dados do sistema ainda não foram carregados.".to_string())?;
        let selected = self
            .selected_disk
            .ok_or_else(|| "Selecione um disco de destino.".to_string())?;
        let disk = probe.disks.get(selected).ok_or_else(|| {
            "O disco selecionado não está mais disponível. Atualize a lista de discos."
                .to_string()
        })?;

        let disk_identity = DiskIdentity {
            path: disk.path.clone(),
            size_bytes: disk.size_bytes,
            model: disk.model.clone(),
            serial: disk.serial.clone(),
        };

        let partitions = match self.mode {
            InstallMode::EraseDisk => default_erase_partitions(
                probe.firmware,
                self.filesystem,
                self.encrypt,
                self.lvm,
                self.swap,
                probe.total_ram_mib,
            ),
            InstallMode::Alongside => {
                alongside_blocker(disk, probe.firmware)?;
                let efi = disk.partitions.iter().find(|part| part.esp);
                let mut partitions = Vec::with_capacity(3);
                partitions.push(PartitionPlan {
                    role: PartitionRole::Efi,
                    device: efi.map(|part| part.path.clone()),
                    size_mib: None,
                    filesystem: Filesystem::Vfat,
                    mount_point: Some("/boot/efi".to_string()),
                    encrypted: false,
                    lvm: false,
                    btrfs_subvolume: None,
                    format: false,
                });
                partitions.extend(swap_and_root(
                    self.filesystem,
                    self.encrypt,
                    self.lvm,
                    self.swap,
                    probe.total_ram_mib,
                ));
                partitions
            }
            InstallMode::Manual => {
                let root_path = self
                    .manual_root
                    .as_deref()
                    .map(str::trim)
                    .filter(|path| !path.is_empty())
                    .ok_or_else(|| "Escolha a partição de destino da raiz.".to_string())?;
                if !disk
                    .partitions
                    .iter()
                    .any(|partition| partition.path.as_str() == root_path)
                {
                    return Err(format!(
                        "A partição raiz '{root_path}' não pertence ao disco selecionado."
                    ));
                }

                let mut partitions = Vec::with_capacity(2);
                if probe.firmware == Firmware::Uefi {
                    let efi_path = self
                        .manual_efi
                        .as_deref()
                        .map(str::trim)
                        .filter(|path| !path.is_empty())
                        .ok_or_else(|| {
                            "Escolha a partição EFI do disco selecionado.".to_string()
                        })?;
                    if !disk
                        .partitions
                        .iter()
                        .any(|partition| partition.path.as_str() == efi_path)
                    {
                        return Err(format!(
                            "A partição EFI '{efi_path}' não pertence ao disco selecionado."
                        ));
                    }
                    partitions.push(PartitionPlan {
                        role: PartitionRole::Efi,
                        device: Some(efi_path.to_string()),
                        size_mib: None,
                        filesystem: Filesystem::Vfat,
                        mount_point: Some("/boot/efi".to_string()),
                        encrypted: false,
                        lvm: false,
                        btrfs_subvolume: None,
                        format: false,
                    });
                }

                partitions.push(PartitionPlan {
                    role: PartitionRole::Root,
                    device: Some(root_path.to_string()),
                    size_mib: None,
                    filesystem: self.filesystem,
                    mount_point: Some("/".to_string()),
                    encrypted: self.encrypt,
                    lvm: self.lvm,
                    btrfs_subvolume: if self.filesystem == Filesystem::Btrfs {
                        Some("@".to_string())
                    } else {
                        None
                    },
                    format: true,
                });
                partitions
            }
        };

        let swap_mib = swap_partition_mib(self.swap, probe.total_ram_mib).unwrap_or(0);
        if self.mode == InstallMode::EraseDisk
            && disk.size_bytes / MIB < swap_mib + MIN_ROOT_GIB * 1024
        {
            return Err(format!(
                "O disco é pequeno demais para hibernar: a swap ocuparia {} GiB. \
                 Escolha outra opção de swap nas opções avançadas.",
                swap_mib / 1024
            ));
        }

        if self.swap == SwapKind::File && self.filesystem == Filesystem::Btrfs {
            return Err(
                "Arquivo de swap não é suportado em btrfs. Escolha outra opção de swap."
                    .to_string(),
            );
        }

        let alongside_resize = match (&self.mode, self.alongside_partition.as_deref()) {
            (InstallMode::Alongside, Some(path)) => {
                let part = shrinkable_partitions(disk)
                    .into_iter()
                    .find(|part| part.path == path)
                    .ok_or_else(|| format!("A partição '{path}' não pode ser reduzida."))?;
                if self.alongside_gib * 1024 < swap_mib + MIN_ALONGSIDE_GIB * 1024 {
                    return Err(format!(
                        "Reserve pelo menos {} GiB para o Roseus.",
                        MIN_ALONGSIDE_GIB + swap_mib.div_ceil(1024)
                    ));
                }
                let new_size_bytes = part
                    .size_bytes
                    .checked_sub(self.alongside_gib * GIB)
                    .filter(|size| *size >= MIN_LEFT_GIB * GIB)
                    .ok_or_else(|| {
                        format!("Deixe pelo menos {MIN_LEFT_GIB} GiB para o outro sistema.")
                    })?;
                Some(ResizePlan {
                    partition: path.to_string(),
                    new_size_bytes,
                })
            }
            _ => None,
        };

        let plan = InstallPlan {
            version: PLAN_VERSION,
            mode: self.mode.clone(),
            disk: disk_identity,
            firmware: probe.firmware,
            filesystem: self.filesystem,
            encrypt: self.encrypt,
            lvm: self.lvm,
            swap: self.swap,
            partitions,
            alongside_resize,
            locale: self.target_locale.clone(),
            timezone: self.timezone.clone(),
            keyboard_layout: self.keyboard_layout.clone(),
            keyboard_variant: self.keyboard_variant.clone(),
            hostname: self.hostname.clone(),
            full_name: self.full_name.clone(),
            username: self.username.clone(),
            root_policy: self.root_policy,
        };
        plan.validate()?;
        Ok(plan)
    }

    /// Disco selecionado no probe atual, quando houver.
    pub fn selected_disk_info(&self) -> Option<&ProbeDisk> {
        let probe = self.probe.as_ref()?;
        let index = self.selected_disk?;
        probe.disks.get(index)
    }

    /// Locale efetivo do sistema instalado (usa `locale` como fallback).
    pub fn effective_locale(&self) -> &str {
        if self.target_locale.trim().is_empty() {
            &self.locale
        } else {
            &self.target_locale
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(path: &str, gib: u64, fstype: &str, esp: bool) -> ProbePartition {
        ProbePartition {
            path: path.to_string(),
            size_bytes: gib * GIB,
            fstype: Some(fstype.to_string()),
            mountpoint: None,
            label: None,
            esp,
        }
    }

    fn windows_state() -> AppState {
        AppState {
            probe: Some(ProbeResult {
                disks: vec![ProbeDisk {
                    path: "/dev/nvme0n1".to_string(),
                    size_bytes: 500 * GIB,
                    model: "Disco".to_string(),
                    serial: "S1".to_string(),
                    removable: false,
                    transport: None,
                    partitions: vec![
                        part("/dev/nvme0n1p1", 1, "vfat", true),
                        part("/dev/nvme0n1p3", 498, "ntfs", false),
                    ],
                    free_bytes: GIB,
                    table: Some("gpt".to_string()),
                }],
                firmware: Firmware::Uefi,
                total_ram_mib: 8192,
                live_squashfs: None,
                is_live: true,
                secure_boot: false,
            }),
            selected_disk: Some(0),
            mode: InstallMode::Alongside,
            alongside_partition: Some("/dev/nvme0n1p3".to_string()),
            alongside_gib: 100,
            hostname: "roseus".to_string(),
            full_name: "Pessoa".to_string(),
            username: "pessoa".to_string(),
            ..AppState::default()
        }
    }

    #[test]
    fn ao_lado_reduz_o_windows_e_nao_formata_nada_existente() {
        let plan = windows_state().build_plan().unwrap();
        let resize = plan.alongside_resize.unwrap();
        assert_eq!(resize.partition, "/dev/nvme0n1p3");
        assert_eq!(resize.new_size_bytes, 398 * GIB);
        assert!(plan
            .partitions
            .iter()
            .all(|part| part.device.is_none() || !part.format));
        assert_eq!(plan.partitions[0].device.as_deref(), Some("/dev/nvme0n1p1"));
        assert_eq!(plan.partitions.last().unwrap().role, PartitionRole::Root);
    }

    #[test]
    fn ao_lado_recusa_divisao_apertada_mbr_e_bitlocker() {
        let mut state = windows_state();
        state.alongside_gib = 10;
        assert!(state.build_plan().is_err());
        state.alongside_gib = 490;
        assert!(state.build_plan().is_err());

        let mut disk = windows_state().probe.unwrap().disks.remove(0);
        assert_eq!(alongside_blocker(&disk, Firmware::Uefi), Ok(()));
        assert!(alongside_blocker(&disk, Firmware::Bios).is_err());
        disk.partitions[1].fstype = Some("BitLocker".to_string());
        assert!(alongside_blocker(&disk, Firmware::Uefi)
            .unwrap_err()
            .contains("BitLocker"));
        disk.table = Some("dos".to_string());
        assert!(alongside_blocker(&disk, Firmware::Uefi).unwrap_err().contains("MBR"));
    }

    #[test]
    fn hibernacao_nao_pode_deixar_a_raiz_sem_espaco() {
        let mut state = windows_state();
        state.mode = InstallMode::EraseDisk;
        state.swap = SwapKind::Suspend;
        assert!(state.build_plan().is_ok());
        state.probe.as_mut().unwrap().disks[0].size_bytes = 20 * GIB;
        assert!(state.build_plan().unwrap_err().contains("hibernar"));
    }
}
