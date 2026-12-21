//! Tipos do plano de instalação do Roseus e funções puras de apoio.
//!
//! Este crate não faz I/O: apenas representa o plano, calcula sua forma
//! canônica/hash de confirmação e valida as regras de negócio.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

mod validate;

pub const PLAN_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallMode {
    EraseDisk,
    Alongside,
    Manual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Firmware {
    Uefi,
    Bios,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Filesystem {
    Ext4,
    Btrfs,
    Xfs,
    F2fs,
    Swap,
    /// Sistema de arquivos da partição EFI. Extensão necessária para
    /// representar o formato vfat exigido pelo contrato para /boot/efi.
    Vfat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SwapKind {
    None,
    Small,
    Suspend,
    File,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RootPolicy {
    SameAsUser,
    Locked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartitionRole {
    Efi,
    BiosGrub,
    Boot,
    Root,
    Home,
    Swap,
    Data,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskIdentity {
    pub path: String,
    pub size_bytes: u64,
    pub model: String,
    pub serial: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartitionPlan {
    pub role: PartitionRole,
    /// Some = partição existente (manual/alongside); None = criar.
    pub device: Option<String>,
    /// None = usar o restante (erase) / padrão.
    pub size_mib: Option<u64>,
    pub filesystem: Filesystem,
    pub mount_point: Option<String>,
    /// Raiz: LUKS com a senha da pessoa. Swap: LUKS com chave derivada da raiz.
    pub encrypted: bool,
    /// Só root; cria PV/VG/LV.
    pub lvm: bool,
    pub btrfs_subvolume: Option<String>,
    /// Manual: formatar a partição existente.
    pub format: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResizePlan {
    pub partition: String,
    pub new_size_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallPlan {
    pub version: u32,
    pub mode: InstallMode,
    pub disk: DiskIdentity,
    pub firmware: Firmware,
    pub filesystem: Filesystem,
    pub encrypt: bool,
    pub lvm: bool,
    pub swap: SwapKind,
    pub partitions: Vec<PartitionPlan>,
    pub alongside_resize: Option<ResizePlan>,
    pub locale: String,
    pub timezone: String,
    pub keyboard_layout: String,
    pub keyboard_variant: String,
    pub hostname: String,
    pub full_name: String,
    pub username: String,
    pub root_policy: RootPolicy,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbePartition {
    pub path: String,
    pub size_bytes: u64,
    pub fstype: Option<String>,
    pub mountpoint: Option<String>,
    pub label: Option<String>,
    /// Partição do sistema EFI, pelo tipo GPT (e não por ser só FAT).
    #[serde(default)]
    pub esp: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbeDisk {
    pub path: String,
    pub size_bytes: u64,
    pub model: String,
    pub serial: String,
    pub removable: bool,
    pub transport: Option<String>,
    pub partitions: Vec<ProbePartition>,
    pub free_bytes: u64,
    /// Tipo da tabela de partições ("gpt", "dos"), quando houver.
    #[serde(default)]
    pub table: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbeResult {
    pub disks: Vec<ProbeDisk>,
    pub firmware: Firmware,
    pub total_ram_mib: u64,
    pub live_squashfs: Option<String>,
    pub is_live: bool,
    pub secure_boot: bool,
}

impl InstallPlan {
    /// JSON compacto e determinístico: ordem dos campos fixada pela
    /// declaração da struct e sem espaços extras.
    pub fn canonical_json(&self) -> Result<String, String> {
        serde_json::to_string(self)
            .map_err(|e| format!("Não foi possível serializar o plano: {e}"))
    }

    /// SHA-256 (hex minúsculo) do JSON canônico do plano, usado na
    /// confirmação exibida antes de apagar o disco.
    pub fn confirmation_hash(&self) -> String {
        let canonical = self.canonical_json().unwrap_or_default();
        let digest = Sha256::digest(canonical.as_bytes());
        let mut out = String::with_capacity(digest.len() * 2);
        for byte in digest {
            use std::fmt::Write as _;
            let _ = write!(&mut out, "{byte:02x}");
        }
        out
    }

    /// Valida o plano por completo, retornando mensagens em português.
    pub fn validate(&self) -> Result<(), String> {
        validate::validate_plan(self)
    }
}

/// Partições padrão do modo "apagar disco".
///
/// - BIOS: partição BiosGrub de 8 MiB.
/// - UEFI: partição EFI de 512 MiB (vfat), montada em /boot/efi.
/// - SwapKind::Small e SwapKind::Suspend: partição Swap com o tamanho de
///   `swap_partition_mib`. SwapKind::None e SwapKind::File não criam partição.
///   Com `encrypt`, a swap também é cifrada: sem isso, a memória (senhas e
///   documentos abertos) iria em claro para o disco.
/// - Root ocupa o restante (size_mib: None), herda o sistema de arquivos
///   informado, encrypt, lvm e recebe o subvolume @ quando btrfs.
pub fn default_erase_partitions(
    firmware: Firmware,
    filesystem: Filesystem,
    encrypt: bool,
    lvm: bool,
    swap: SwapKind,
    total_ram_mib: u64,
) -> Vec<PartitionPlan> {
    let mut partitions = Vec::with_capacity(4);

    match firmware {
        Firmware::Bios => {
            partitions.push(PartitionPlan {
                role: PartitionRole::BiosGrub,
                device: None,
                size_mib: Some(8),
                // A partição bios_grub não recebe sistema de arquivos; o
                // valor é apenas um marcador estrutural (format = false).
                filesystem: Filesystem::Ext4,
                mount_point: None,
                encrypted: false,
                lvm: false,
                btrfs_subvolume: None,
                format: false,
            });
        }
        Firmware::Uefi => {
            partitions.push(PartitionPlan {
                role: PartitionRole::Efi,
                device: None,
                size_mib: Some(512),
                filesystem: Filesystem::Vfat,
                mount_point: Some("/boot/efi".to_string()),
                encrypted: false,
                lvm: false,
                btrfs_subvolume: None,
                format: true,
            });
        }
    }

    partitions.extend(swap_and_root(filesystem, encrypt, lvm, swap, total_ram_mib));
    partitions
}

/// Tamanho da partição de swap: 2 GiB no modo pequeno; na hibernação, a RAM
/// arredondada para cima em GiB mais 1 GiB de folga, para a imagem da memória
/// caber mesmo com a swap já em uso.
pub fn swap_partition_mib(swap: SwapKind, total_ram_mib: u64) -> Option<u64> {
    match swap {
        SwapKind::Small => Some(2048),
        SwapKind::Suspend => Some((total_ram_mib.div_ceil(1024) * 1024 + 1024).max(2048)),
        SwapKind::None | SwapKind::File => None,
    }
}

/// Partições novas de swap (quando houver) e raiz, nesta ordem: a raiz fica
/// com o restante do espaço e precisa ser a última.
pub fn swap_and_root(
    filesystem: Filesystem,
    encrypt: bool,
    lvm: bool,
    swap: SwapKind,
    total_ram_mib: u64,
) -> Vec<PartitionPlan> {
    let mut partitions = Vec::with_capacity(2);
    if let Some(size) = swap_partition_mib(swap, total_ram_mib) {
        partitions.push(PartitionPlan {
            role: PartitionRole::Swap,
            device: None,
            size_mib: Some(size),
            filesystem: Filesystem::Swap,
            mount_point: None,
            encrypted: encrypt,
            lvm: false,
            btrfs_subvolume: None,
            format: true,
        });
    }

    partitions.push(PartitionPlan {
        role: PartitionRole::Root,
        device: None,
        size_mib: None,
        filesystem,
        mount_point: Some("/".to_string()),
        encrypted: encrypt,
        lvm,
        btrfs_subvolume: if filesystem == Filesystem::Btrfs {
            Some("@".to_string())
        } else {
            None
        },
        format: true,
    });

    partitions
}

/// Nome do dispositivo de uma partição no disco informado.
///
/// Discos cujo nome termina em dígito (NVMe, MMC, loop) usam o separador p:
/// /dev/nvme0n1 + 1 -> /dev/nvme0n1p1; /dev/sda + 1 -> /dev/sda1.
pub fn partition_device(disk: &str, index: u32) -> String {
    let base = disk.trim_end_matches('/');
    let ends_with_digit = base
        .chars()
        .last()
        .map(|c| c.is_ascii_digit())
        .unwrap_or(false);
    if ends_with_digit {
        format!("{base}p{index}")
    } else {
        format!("{base}{index}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_plan() -> InstallPlan {
        let firmware = Firmware::Uefi;
        let filesystem = Filesystem::Ext4;
        InstallPlan {
            version: PLAN_VERSION,
            mode: InstallMode::EraseDisk,
            disk: DiskIdentity {
                path: "/dev/sda".to_string(),
                size_bytes: 100 * 1024 * 1024 * 1024,
                model: "Disco de teste".to_string(),
                serial: "SN12345".to_string(),
            },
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
            root_policy: RootPolicy::SameAsUser,
        }
    }

    fn sample_manual_plan() -> InstallPlan {
        let mut plan = sample_plan();
        plan.mode = InstallMode::Manual;
        plan.disk.path = "/dev/nvme0n1".to_string();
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

    #[test]
    fn hash_de_confirmacao_e_deterministico() {
        let plan = sample_plan();
        let first = plan.confirmation_hash();
        let second = plan.confirmation_hash();
        assert_eq!(first, second);
        assert_eq!(first.len(), 64);
        assert!(first.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(
            first,
            sample_plan().confirmation_hash(),
            "planos iguais devem gerar o mesmo hash"
        );
        assert_eq!(
            plan.canonical_json().unwrap(),
            serde_json::to_string(&plan).unwrap()
        );

        let mut altered = plan.clone();
        altered.encrypt = true;
        assert_ne!(first, altered.confirmation_hash());
    }

    #[test]
    fn nomes_de_dispositivo_de_particao() {
        assert_eq!(partition_device("/dev/nvme0n1", 1), "/dev/nvme0n1p1");
        assert_eq!(partition_device("/dev/mmcblk0", 2), "/dev/mmcblk0p2");
        assert_eq!(partition_device("/dev/loop0", 3), "/dev/loop0p3");
        assert_eq!(partition_device("/dev/sda", 1), "/dev/sda1");
        assert_eq!(partition_device("/dev/vda", 12), "/dev/vda12");
    }

    #[test]
    fn particoes_padrao_uefi_ext4() {
        let parts = default_erase_partitions(
            Firmware::Uefi,
            Filesystem::Ext4,
            false,
            false,
            SwapKind::None,
            8192,
        );
        assert_eq!(parts.len(), 2);

        let efi = &parts[0];
        assert_eq!(efi.role, PartitionRole::Efi);
        assert_eq!(efi.device, None);
        assert_eq!(efi.size_mib, Some(512));
        assert_eq!(efi.filesystem, Filesystem::Vfat);
        assert_eq!(efi.mount_point.as_deref(), Some("/boot/efi"));
        assert!(efi.format);
        assert!(!efi.encrypted);
        assert!(!efi.lvm);
        assert_eq!(efi.btrfs_subvolume, None);

        let root = &parts[1];
        assert_eq!(root.role, PartitionRole::Root);
        assert_eq!(root.device, None);
        assert_eq!(root.size_mib, None);
        assert_eq!(root.filesystem, Filesystem::Ext4);
        assert_eq!(root.mount_point.as_deref(), Some("/"));
        assert!(!root.encrypted);
        assert!(!root.lvm);
        assert_eq!(root.btrfs_subvolume, None);
        assert!(root.format);
    }

    #[test]
    fn tamanho_da_swap_acompanha_a_ram_so_na_hibernacao() {
        assert_eq!(swap_partition_mib(SwapKind::Small, 65536), Some(2048));
        // MemTotal vem sempre um pouco abaixo do módulo instalado.
        assert_eq!(swap_partition_mib(SwapKind::Suspend, 15_800), Some(17_408));
        assert_eq!(swap_partition_mib(SwapKind::Suspend, 0), Some(2048));
        assert_eq!(swap_partition_mib(SwapKind::None, 8192), None);
        assert_eq!(swap_partition_mib(SwapKind::File, 8192), None);
    }

    #[test]
    fn particoes_padrao_bios_btrfs_luks_com_swap() {
        let parts = default_erase_partitions(
            Firmware::Bios,
            Filesystem::Btrfs,
            true,
            true,
            SwapKind::Suspend,
            8192,
        );
        assert_eq!(parts.len(), 3);

        let bios = &parts[0];
        assert_eq!(bios.role, PartitionRole::BiosGrub);
        assert_eq!(bios.size_mib, Some(8));
        assert_eq!(bios.mount_point, None);
        assert!(!bios.format);

        let swap = &parts[1];
        assert_eq!(swap.role, PartitionRole::Swap);
        // Hibernar grava a RAM inteira: 8 GiB de memória + 1 GiB de folga.
        assert_eq!(swap.size_mib, Some(9216));
        assert_eq!(swap.filesystem, Filesystem::Swap);
        assert_eq!(swap.mount_point, None);
        assert!(swap.encrypted, "swap em claro ao lado de uma raiz cifrada");

        let root = &parts[2];
        assert_eq!(root.role, PartitionRole::Root);
        assert_eq!(root.size_mib, None);
        assert_eq!(root.filesystem, Filesystem::Btrfs);
        assert!(root.encrypted);
        assert!(root.lvm);
        assert_eq!(root.btrfs_subvolume.as_deref(), Some("@"));
        assert_eq!(root.mount_point.as_deref(), Some("/"));
    }

    #[test]
    fn swap_pequeno_cria_particao_e_swap_file_nao_cria() {
        let small = default_erase_partitions(
            Firmware::Uefi,
            Filesystem::Ext4,
            false,
            false,
            SwapKind::Small,
            8192,
        );
        assert_eq!(
            small
                .iter()
                .filter(|p| p.role == PartitionRole::Swap)
                .count(),
            1
        );
        assert!(small
            .iter()
            .any(|p| p.role == PartitionRole::Swap && p.size_mib == Some(2048)));

        let file = default_erase_partitions(
            Firmware::Uefi,
            Filesystem::Ext4,
            false,
            false,
            SwapKind::File,
            8192,
        );
        assert!(!file.iter().any(|p| p.role == PartitionRole::Swap));
        assert_eq!(file.len(), 2);
    }

    #[test]
    fn plano_uefi_valido_passa() {
        assert_eq!(sample_plan().validate(), Ok(()));
    }

    #[test]
    fn plano_bios_valido_passa() {
        let mut plan = sample_plan();
        plan.firmware = Firmware::Bios;
        plan.partitions = default_erase_partitions(
            Firmware::Bios,
            Filesystem::Ext4,
            false,
            false,
            SwapKind::Small,
            8192,
        );
        assert_eq!(plan.validate(), Ok(()));
    }

    #[test]
    fn plano_manual_com_dispositivos_existentes_passa() {
        assert_eq!(sample_manual_plan().validate(), Ok(()));
    }

    #[test]
    fn swap_file_sem_particao_swap_passa() {
        let mut plan = sample_plan();
        plan.swap = SwapKind::File;
        plan.partitions = default_erase_partitions(
            Firmware::Uefi,
            Filesystem::Ext4,
            false,
            false,
            SwapKind::File,
            8192,
        );
        assert!(!plan
            .partitions
            .iter()
            .any(|p| p.role == PartitionRole::Swap));
        assert_eq!(plan.validate(), Ok(()));
    }

    #[test]
    fn rejeita_versao_incorreta() {
        let mut plan = sample_plan();
        plan.version = PLAN_VERSION + 1;
        let err = plan.validate().unwrap_err();
        assert!(err.contains("Versão"), "mensagem inesperada: {err}");
    }

    #[test]
    fn rejeita_campos_vazios_e_invalidos() {
        let mut plan = sample_plan();
        plan.full_name = "   ".to_string();
        assert!(plan.validate().is_err());

        let mut plan = sample_plan();
        plan.username = "Roseus".to_string();
        let err = plan.validate().unwrap_err();
        assert!(err.contains("Usuário") || err.contains("username"), "{err}");

        let mut plan = sample_plan();
        plan.username = "1roseus".to_string();
        assert!(plan.validate().is_err());

        let mut plan = sample_plan();
        plan.username = "a".repeat(33);
        assert!(plan.validate().is_err());

        let mut plan = sample_plan();
        plan.username = "_ok-user_1".to_string();
        assert_eq!(plan.validate(), Ok(()));

        let mut plan = sample_plan();
        plan.hostname = "host inválido".to_string();
        assert!(plan.validate().is_err());

        let mut plan = sample_plan();
        plan.hostname = "-host".to_string();
        assert!(plan.validate().is_err());

        let mut plan = sample_plan();
        plan.hostname = "host-roseus".to_string();
        assert_eq!(plan.validate(), Ok(()));
    }

    #[test]
    fn rejeita_locale_e_timezone_invalidos() {
        let mut plan = sample_plan();
        plan.locale = "portugues".to_string();
        assert!(plan.validate().is_err());

        let mut plan = sample_plan();
        plan.locale = String::new();
        assert!(plan.validate().is_err());

        let mut plan = sample_plan();
        plan.locale = "en_US.UTF-8".to_string();
        assert_eq!(plan.validate(), Ok(()));

        let mut plan = sample_plan();
        plan.locale = "C.UTF-8".to_string();
        assert_eq!(plan.validate(), Ok(()));

        let mut plan = sample_plan();
        plan.timezone = String::new();
        assert!(plan.validate().is_err());

        let mut plan = sample_plan();
        plan.timezone = "../etc/passwd".to_string();
        assert!(plan.validate().is_err());

        let mut plan = sample_plan();
        plan.timezone = "UTC".to_string();
        assert_eq!(plan.validate(), Ok(()));
    }

    #[test]
    fn rejeita_caminho_de_disco_invalido() {
        let mut plan = sample_plan();
        plan.disk.path = "sda".to_string();
        assert!(plan.validate().is_err());

        let mut plan = sample_plan();
        plan.disk.path = "/dev/".to_string();
        assert!(plan.validate().is_err());

        let mut plan = sample_plan();
        plan.disk.size_bytes = 0;
        assert!(plan.validate().is_err());
    }

    #[test]
    fn erase_disk_rejeita_dispositivo_existente() {
        let mut plan = sample_plan();
        plan.partitions[0].device = Some("/dev/sda1".to_string());
        let err = plan.validate().unwrap_err();
        assert!(err.contains("apagar") || err.contains("existente"), "{err}");
    }

    #[test]
    fn manual_exige_dispositivo_existente_e_alongside_so_cria() {
        let mut plan = sample_manual_plan();
        plan.partitions[1].device = None;
        assert!(plan.validate().is_err());

        // Ao lado, a raiz é sempre nova; reaproveitar uma existente a apagaria.
        plan.mode = InstallMode::Alongside;
        plan.partitions[0].format = false;
        plan.partitions[1].size_mib = None;
        assert_eq!(plan.validate(), Ok(()));
        plan.partitions[0].format = true;
        assert!(plan.validate().is_err());
        assert!(sample_alongside_with_existing_root().validate().is_err());

        let mut plan = sample_manual_plan();
        plan.partitions[0].device = Some("nvme0n1p1".to_string());
        assert!(plan.validate().is_err());
    }

    #[test]
    fn uefi_exige_particao_efi() {
        let mut plan = sample_plan();
        plan.firmware = Firmware::Uefi;
        plan.partitions = default_erase_partitions(
            Firmware::Bios,
            Filesystem::Ext4,
            false,
            false,
            SwapKind::None,
            8192,
        );
        let err = plan.validate().unwrap_err();
        assert!(err.contains("EFI") || err.contains("UEFI"), "{err}");
    }

    #[test]
    fn rejeita_soma_de_tamanhos_maior_que_o_disco() {
        let mut plan = sample_plan();
        plan.disk.size_bytes = 10 * 1024 * 1024 * 1024; // 10 GiB
        plan.partitions[1].size_mib = Some(2_000_000);
        let err = plan.validate().unwrap_err();
        assert!(err.contains("tamanho") || err.contains("excede"), "{err}");
    }

    #[test]
    fn rejeita_pontos_de_montagem_relativos_ou_duplicados() {
        let mut plan = sample_plan();
        plan.partitions[0].mount_point = Some("boot/efi".to_string());
        assert!(plan.validate().is_err());

        let mut plan = sample_plan();
        plan.partitions[0].mount_point = Some("/".to_string());
        assert!(plan.validate().is_err());

        let mut plan = sample_plan();
        plan.partitions[0].mount_point = Some(String::new());
        assert!(plan.validate().is_err());
    }

    #[test]
    fn rejeita_plano_sem_raiz_ou_com_raiz_duplicada() {
        let mut plan = sample_plan();
        plan.partitions.retain(|p| p.role != PartitionRole::Root);
        assert!(plan.validate().is_err());

        let mut plan = sample_plan();
        let mut extra = plan.partitions[1].clone();
        extra.device = None;
        extra.mount_point = Some("/mnt/root2".to_string());
        plan.partitions.push(extra);
        assert!(plan.validate().is_err());
    }

    #[test]
    fn rejeita_swap_com_sistema_de_arquivos_errado() {
        let mut plan = sample_plan();
        plan.swap = SwapKind::Small;
        plan.partitions = default_erase_partitions(
            Firmware::Uefi,
            Filesystem::Ext4,
            false,
            false,
            SwapKind::Small,
            8192,
        );
        for part in &mut plan.partitions {
            if part.role == PartitionRole::Swap {
                part.filesystem = Filesystem::Ext4;
            }
        }
        assert!(plan.validate().is_err());
    }

    #[test]
    fn erase_disk_rejeita_redimensionamento() {
        let mut plan = sample_plan();
        plan.alongside_resize = Some(ResizePlan {
            partition: "/dev/sda2".to_string(),
            new_size_bytes: 50 * 1024 * 1024 * 1024,
        });
        assert!(plan.validate().is_err());
    }

    fn sample_alongside_with_existing_root() -> InstallPlan {
        let mut plan = sample_manual_plan();
        plan.mode = InstallMode::Alongside;
        plan.partitions[0].format = false;
        plan
    }

    #[test]
    fn alongside_valida_redimensionamento() {
        let mut plan = sample_alongside_with_existing_root();
        plan.partitions[1].device = None;
        plan.partitions[1].size_mib = None;
        plan.alongside_resize = Some(ResizePlan {
            partition: "/dev/nvme0n1p2".to_string(),
            new_size_bytes: 50 * 1024 * 1024 * 1024,
        });
        assert_eq!(plan.validate(), Ok(()));

        plan.alongside_resize = Some(ResizePlan {
            partition: "nvme0n1p2".to_string(),
            new_size_bytes: 50 * 1024 * 1024 * 1024,
        });
        assert!(plan.validate().is_err());
    }
}
