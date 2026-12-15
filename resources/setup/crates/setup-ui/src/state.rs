//! Estado compartilhado do instalador Roseus.
//!
//! `AppState` é a única fonte de verdade das escolhas da pessoa usuária.
//! As páginas leem e atualizam o estado pelo `AppContext`; o plano enviado ao
//! motor é sempre derivado deste estado por `build_plan`.

use setup_plan::{
    default_erase_partitions, DiskIdentity, Filesystem, Firmware, InstallMode, InstallPlan,
    PartitionPlan, PartitionRole, ProbeDisk, ProbeResult, RootPolicy, SwapKind, PLAN_VERSION,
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
            filesystem: Filesystem::Ext4,
            encrypt: false,
            lvm: false,
            swap: SwapKind::Small,
            manual_root: None,
            manual_efi: None,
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
            ),
            InstallMode::Alongside => {
                return Err("O modo ao lado ainda não está disponível.".to_string());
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
            alongside_resize: None,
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
