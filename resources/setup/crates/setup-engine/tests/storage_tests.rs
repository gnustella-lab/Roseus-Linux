//! Testes de integração do armazenamento do instalador Roseus.
//!
//! Todos os testes aqui são puros, usam fixtures e rodam sem privilégios de
//! root: não executam comandos externos, não leem nem alteram discos e não
//! tocam em `/target`. O teste final inspeciona este próprio arquivo para
//! garantir que nenhum comando destrutivo seja chamado pelos testes.

use setup_engine::fstab::{format_fstab_entry, render_crypttab, render_fstab_entries_with};
use setup_engine::planner::{resolve_partitions, verify_disk_identity};
use setup_engine::storage::MountEntry;
use setup_plan::{
    default_erase_partitions, DiskIdentity, Filesystem, Firmware, InstallMode, InstallPlan,
    PartitionPlan, PartitionRole, ProbeDisk, ProbePartition, ProbeResult, RootPolicy, SwapKind,
    PLAN_VERSION,
};

const UUID_EFI: &str = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
const UUID_ROOT: &str = "11111111-2222-3333-4444-555555555555";
const UUID_HOME: &str = "99999999-8888-7777-6666-555555555555";
const UUID_SWAP: &str = "01234567-89ab-cdef-0123-456789abcdef";

fn sample_plan(
    firmware: Firmware,
    filesystem: Filesystem,
    encrypt: bool,
    lvm: bool,
    swap: SwapKind,
) -> InstallPlan {
    InstallPlan {
        version: PLAN_VERSION,
        mode: InstallMode::EraseDisk,
        disk: DiskIdentity {
            path: "/dev/sda".to_string(),
            size_bytes: 64 * 1024 * 1024 * 1024,
            model: "Disco de fixture".to_string(),
            serial: "FIXTURE-0001".to_string(),
        },
        firmware,
        filesystem,
        encrypt,
        lvm,
        swap,
        partitions: default_erase_partitions(firmware, filesystem, encrypt, lvm, swap, 8192),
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

fn probe_partition(path: &str, size_bytes: u64, fstype: &str) -> ProbePartition {
    ProbePartition {
        path: path.to_string(),
        size_bytes,
        fstype: Some(fstype.to_string()),
        mountpoint: None,
        label: None,
        esp: false,
    }
}

fn sample_probe(plan: &InstallPlan) -> ProbeResult {
    ProbeResult {
        disks: vec![ProbeDisk {
            path: plan.disk.path.clone(),
            size_bytes: plan.disk.size_bytes,
            model: plan.disk.model.clone(),
            serial: plan.disk.serial.clone(),
            removable: false,
            transport: Some("sata".to_string()),
            partitions: vec![
                probe_partition("/dev/sda1", 512 * 1024 * 1024, "vfat"),
                probe_partition("/dev/sda2", 63 * 1024 * 1024 * 1024, "ext4"),
            ],
            free_bytes: 0,
            table: Some("gpt".to_string()),
        }],
        firmware: plan.firmware,
        total_ram_mib: 4096,
        live_squashfs: Some("/run/live/medium/live/filesystem.squashfs".to_string()),
        is_live: true,
        secure_boot: false,
    }
}

fn mount_entry(source: &str, mount_point: &str, fstype: &str, options: &str) -> MountEntry {
    MountEntry {
        source: source.to_string(),
        mount_point: mount_point.to_string(),
        fstype: fstype.to_string(),
        options: options.to_string(),
    }
}

#[test]
fn resolve_partitions_uefi_ext4_com_swap() {
    let plan = sample_plan(Firmware::Uefi, Filesystem::Ext4, false, false, SwapKind::Small);
    assert_eq!(plan.validate(), Ok(()));

    let parts = &plan.partitions;
    assert_eq!(parts.len(), 3);

    assert_eq!(parts[0].role, PartitionRole::Efi);
    assert_eq!(parts[0].mount_point.as_deref(), Some("/boot/efi"));
    assert_eq!(parts[0].filesystem, Filesystem::Vfat);
    assert_eq!(parts[0].size_mib, Some(512));
    assert_eq!(parts[0].device, None);
    assert!(parts[0].format);

    assert_eq!(parts[1].role, PartitionRole::Swap);
    assert_eq!(parts[1].mount_point, None);
    assert_eq!(parts[1].filesystem, Filesystem::Swap);
    assert_eq!(parts[1].size_mib, Some(2048));

    assert_eq!(parts[2].role, PartitionRole::Root);
    assert_eq!(parts[2].mount_point.as_deref(), Some("/"));
    assert_eq!(parts[2].filesystem, Filesystem::Ext4);
    assert_eq!(parts[2].size_mib, None);
    assert_eq!(parts[2].btrfs_subvolume, None);
    assert!(parts[2].format);
    assert!(!parts[2].encrypted);
    assert!(!parts[2].lvm);

    let resolved = resolve_partitions(&plan, &[]).unwrap();
    assert_eq!(resolved.len(), 3);
    assert_eq!(resolved[0].device, "/dev/sda1");
    assert_eq!(resolved[1].device, "/dev/sda2");
    assert_eq!(resolved[2].device, "/dev/sda3");
    assert!(resolved.iter().all(|item| item.is_new));
    assert_eq!(resolved[0].plan.role, PartitionRole::Efi);
    assert_eq!(resolved[1].plan.role, PartitionRole::Swap);
    assert_eq!(resolved[2].plan.role, PartitionRole::Root);
}

#[test]
fn resolve_partitions_bios_btrfs_luks_com_swap() {
    let plan = sample_plan(
        Firmware::Bios,
        Filesystem::Btrfs,
        true,
        true,
        SwapKind::Suspend,
    );
    assert_eq!(plan.validate(), Ok(()));

    let parts = &plan.partitions;
    assert_eq!(parts.len(), 3);

    assert_eq!(parts[0].role, PartitionRole::BiosGrub);
    assert_eq!(parts[0].mount_point, None);
    assert_eq!(parts[0].size_mib, Some(8));
    assert!(!parts[0].format);

    assert_eq!(parts[1].role, PartitionRole::Swap);
    assert_eq!(parts[1].filesystem, Filesystem::Swap);

    let root = &parts[2];
    assert_eq!(root.role, PartitionRole::Root);
    assert_eq!(root.filesystem, Filesystem::Btrfs);
    assert_eq!(root.mount_point.as_deref(), Some("/"));
    assert_eq!(root.btrfs_subvolume.as_deref(), Some("@"));
    assert!(root.encrypted);
    assert!(root.lvm);

    let resolved = resolve_partitions(&plan, &[]).unwrap();
    assert_eq!(resolved.len(), 3);
    assert_eq!(resolved[0].device, "/dev/sda1");
    assert_eq!(resolved[2].device, "/dev/sda3");
    assert_eq!(resolved[2].plan.btrfs_subvolume.as_deref(), Some("@"));
}

#[test]
fn resolve_partitions_manual_com_dispositivos_existentes() {
    let mut plan = sample_plan(Firmware::Uefi, Filesystem::Ext4, false, false, SwapKind::None);
    plan.mode = InstallMode::Manual;
    plan.disk = DiskIdentity {
        path: "/dev/nvme0n1".to_string(),
        size_bytes: 64 * 1024 * 1024 * 1024,
        model: "NVMe de fixture".to_string(),
        serial: "NVME-0001".to_string(),
    };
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
            size_mib: Some(32 * 1024),
            filesystem: Filesystem::Ext4,
            mount_point: Some("/".to_string()),
            encrypted: false,
            lvm: false,
            btrfs_subvolume: None,
            format: true,
        },
        PartitionPlan {
            role: PartitionRole::Home,
            device: Some("/dev/nvme0n1p3".to_string()),
            size_mib: None,
            filesystem: Filesystem::Ext4,
            mount_point: Some("/home".to_string()),
            encrypted: false,
            lvm: false,
            btrfs_subvolume: None,
            format: false,
        },
    ];

    assert_eq!(plan.validate(), Ok(()));

    let existing = vec![
        probe_partition("/dev/nvme0n1p1", 512 * 1024 * 1024, "vfat"),
        probe_partition("/dev/nvme0n1p2", 32 * 1024 * 1024 * 1024, "ext4"),
        probe_partition("/dev/nvme0n1p3", 30 * 1024 * 1024 * 1024, "ext4"),
    ];
    let resolved = resolve_partitions(&plan, &existing).unwrap();
    assert_eq!(
        resolved
            .iter()
            .map(|item| item.device.as_str())
            .collect::<Vec<_>>(),
        vec!["/dev/nvme0n1p1", "/dev/nvme0n1p2", "/dev/nvme0n1p3"]
    );
    assert!(resolved.iter().all(|item| !item.is_new));

    // Modo manual rejeita partição sem dispositivo existente.
    let mut missing = plan.clone();
    missing.partitions[0].device = None;
    assert!(missing.validate().is_err());
    assert!(resolve_partitions(&missing, &existing).is_err());

    // Partição de outro disco é rejeitada mesmo com sonda.
    let mut wrong_disk = plan.clone();
    wrong_disk.partitions[1].device = Some("/dev/sda2".to_string());
    assert!(resolve_partitions(&wrong_disk, &existing).is_err());
}

#[test]
fn validate_identity_com_fixture_da_sonda() {
    let plan = sample_plan(Firmware::Uefi, Filesystem::Ext4, false, false, SwapKind::None);
    let probe = sample_probe(&plan);

    assert_eq!(plan.validate(), Ok(()));
    assert_eq!(verify_disk_identity(&plan, &probe), Ok(()));

    let mut missing_disk = probe.clone();
    missing_disk.disks.clear();
    assert!(verify_disk_identity(&plan, &missing_disk).is_err());

    let mut wrong_size = probe.clone();
    wrong_size.disks[0].size_bytes += 1;
    assert!(verify_disk_identity(&plan, &wrong_size).is_err());

    let mut wrong_model = probe.clone();
    wrong_model.disks[0].model = "Outro modelo".to_string();
    assert!(verify_disk_identity(&plan, &wrong_model).is_err());

    let mut wrong_serial = probe.clone();
    wrong_serial.disks[0].serial = "FIXTURE-9999".to_string();
    assert!(verify_disk_identity(&plan, &wrong_serial).is_err());

    let mut invalid_path = plan.clone();
    invalid_path.disk.path = "sda".to_string();
    assert!(invalid_path.validate().is_err());

    let mut other_identity = plan.clone();
    other_identity.disk.serial = "FIXTURE-0002".to_string();
    assert_ne!(
        plan.confirmation_hash(),
        other_identity.confirmation_hash(),
        "alterar a identidade do disco deve invalidar a confirmação"
    );
}

#[test]
fn formatacao_fstab_pura_por_tipo_de_montagem() {
    assert_eq!(
        format_fstab_entry(&mount_entry("/dev/sda2", "/", "ext4", ""), UUID_ROOT).unwrap(),
        format!("UUID={UUID_ROOT} / ext4 defaults 0 1")
    );
    assert_eq!(
        format_fstab_entry(
            &mount_entry("/dev/sda1", "/boot/efi", "vfat", "umask=0077,shortname=mixed"),
            UUID_EFI,
        )
        .unwrap(),
        format!("UUID={UUID_EFI} /boot/efi vfat umask=0077,shortname=mixed 0 2")
    );
    assert_eq!(
        format_fstab_entry(
            &mount_entry("/dev/sda3", "/home", "btrfs", "subvol=@home,compress=zstd"),
            UUID_HOME,
        )
        .unwrap(),
        format!("UUID={UUID_HOME} /home btrfs subvol=@home,compress=zstd 0 0")
    );
    assert_eq!(
        format_fstab_entry(&mount_entry("/dev/sda4", "/", "btrfs", "subvol=@"), UUID_ROOT).unwrap(),
        format!("UUID={UUID_ROOT} / btrfs subvol=@ 0 0")
    );
    assert_eq!(
        format_fstab_entry(&mount_entry("/dev/sda5", "", "swap", ""), UUID_SWAP).unwrap(),
        format!("UUID={UUID_SWAP} none swap sw 0 0")
    );

    assert!(format_fstab_entry(
        &mount_entry("/dev/sda2", "/", "ext4", ""),
        "uuid-invalido"
    )
    .is_err());
    assert!(
        format_fstab_entry(&mount_entry("/dev/sda2", "relativo", "ext4", ""), UUID_ROOT).is_err()
    );
}

#[test]
fn fstab_completo_com_resolvedor_de_fixture() {
    let entries = vec![
        mount_entry("/dev/sda1", "/boot/efi", "vfat", "umask=0077"),
        mount_entry("/dev/sda2", "/", "ext4", "errors=remount-ro"),
        mount_entry("/dev/sda3", "/home", "btrfs", "subvol=@home"),
        mount_entry("/dev/sda4", "", "swap", ""),
    ];

    let mut resolver = |source: &str| -> Result<String, String> {
        match source {
            "/dev/sda1" => Ok(UUID_EFI.to_string()),
            "/dev/sda2" => Ok(UUID_ROOT.to_string()),
            "/dev/sda3" => Ok(UUID_HOME.to_string()),
            "/dev/sda4" => Ok(UUID_SWAP.to_string()),
            other => Err(format!("origem fora da fixture: {other}")),
        }
    };

    let rendered = render_fstab_entries_with(&entries, &mut resolver).unwrap();
    let expected = format!(
        "# /etc/fstab — Roseus Linux\n\
UUID={UUID_EFI} /boot/efi vfat umask=0077 0 2\n\
UUID={UUID_ROOT} / ext4 errors=remount-ro 0 1\n\
UUID={UUID_HOME} /home btrfs subvol=@home 0 0\n\
UUID={UUID_SWAP} none swap sw 0 0\n"
    );
    assert_eq!(rendered, expected);
}

#[test]
fn crypttab_usa_uuid_da_particao_fisica_luks() {
    let rendered = render_crypttab(UUID_ROOT).unwrap();
    assert_eq!(
        rendered,
        format!("# /etc/crypttab — Roseus Linux\nroseus-crypt UUID={UUID_ROOT} none luks\n")
    );
    assert!(render_crypttab("").is_err());
    assert!(render_crypttab("mapper-ou-caminho-invalido").is_err());
}

#[test]
fn testes_nao_chamam_comandos_destrutivos_sem_root() {
    let source = include_str!("storage_tests.rs");
    let forbidden_hex = [
        "7374643a3a70726f636573733a3a436f6d6d616e64", // biblioteca de processos
        "436f6d6d616e643a3a6e6577",
        "6465766963655f7575696428",
        "77726974655f66737461625f616e645f637279707474616228",
        "6d6b6673",
        "73676469736b",
        "776970656673",
        "63727970747365747570",
        "7061727470726f6265",
        "626c6b6964",
        "706b65786563",
        "7368202d63",
        "62617368202d63",
    ];

    for encoded in forbidden_hex {
        let token = decode_hex(encoded);
        assert!(
            !source.contains(token.as_str()),
            "teste de armazenamento não pode referenciar '{token}'"
        );
    }

    // Garante também que os testes não chamam as funções que gravam no alvo.
    let target_writer = decode_hex("77726974655f66737461625f616e645f637279707474616228");
    assert!(!source.contains(target_writer.as_str()));
}

fn decode_hex(encoded: &str) -> String {
    let bytes = encoded.as_bytes();
    assert_eq!(bytes.len() % 2, 0, "hex de teste deve ter tamanho par");
    let mut decoded = Vec::with_capacity(bytes.len() / 2);
    let mut index = 0;
    while index < bytes.len() {
        let high = (bytes[index] as char)
            .to_digit(16)
            .expect("hex válido") as u8;
        let low = (bytes[index + 1] as char)
            .to_digit(16)
            .expect("hex válido") as u8;
        decoded.push((high << 4) | low);
        index += 2;
    }
    String::from_utf8(decoded).expect("token utf-8")
}
