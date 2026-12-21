//! Orquestração do armazenamento: partições, sistemas de arquivos, LUKS,
//! LVM, subvolumes btrfs e montagem do sistema alvo em `/target`.
//!
//! Todas as operações externas passam pelos módulos de armazenamento
//! (`disk`, `fs`, `crypto`, `lvm`, `btrfs`, `mounts`), que usam
//! argumentos separados sem shell. Senhas nunca aparecem em logs, argumentos
//! ou mensagens de erro; apenas são encaminhadas aos helpers de LUKS, que as
//! enviam por stdin.

use std::path::Path;

use setup_plan::{Filesystem, InstallMode, InstallPlan, PartitionRole, ProbeResult};

use crate::btrfs;
use crate::crypto;
use crate::disk;
use crate::exec;
use crate::fs;
use crate::lvm;
use crate::mounts;
use crate::planner::{self, ResolvedPartition};

/// Diretório de montagem do sistema instalado.
pub const TARGET: &str = "/target";

/// Imagem squashfs procurada quando o probe não informa um caminho.
const DEFAULT_SQUASHFS: &str = "/run/live/medium/live/filesystem.squashfs";

/// Entrada de montagem registrada para posterior geração do `fstab`.
#[derive(Clone, Debug)]
pub struct MountEntry {
    pub source: String,
    pub mount_point: String,
    pub fstype: String,
    pub options: String,
}

/// Resultado da preparação do armazenamento, com recursos criados pelo motor
/// para permitir limpeza e posterior configuração do sistema alvo.
#[derive(Clone, Debug)]
pub struct MountedTarget {
    pub target_dir: String,
    pub root_source: String,
    pub root_fs: Filesystem,
    pub efi: Option<String>,
    /// Dispositivo de swap ativo: a partição, ou o mapper quando cifrada.
    pub swap: Option<String>,
    /// Partição física da swap cifrada (o cabeçalho LUKS), quando houver.
    pub swap_luks_source: Option<String>,
    pub btrfs: bool,
    pub encrypted: bool,
    pub lvm: bool,
    pub squashfs: String,
    pub mounts: Vec<MountEntry>,
    pub luks_mapper: Option<String>,
    /// Dispositivo físico da partição LUKS (ex.: `/dev/sda2`), não o mapper.
    pub luks_source: Option<String>,
    pub lvm_device: Option<String>,
    pub created_lvm: bool,
    pub created_luks: bool,
}

fn validate_device(device: &str) -> Result<String, String> {
    let trimmed = device.trim();
    if !trimmed.starts_with("/dev/")
        || trimmed.len() <= "/dev/".len()
        || trimmed
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
        || trimmed.contains('\0')
    {
        return Err(format!(
            "Dispositivo inválido '{}': deve ser um caminho em /dev/ sem caracteres de controle.",
            device
        ));
    }
    Ok(trimmed.to_string())
}

/// Obtém o dispositivo ativo da partição raiz resolvida.
fn active_root_device(part: &ResolvedPartition) -> Result<String, String> {
    if part.plan.role != PartitionRole::Root {
        return Err("A partição resolvida informada não é a raiz.".to_string());
    }
    validate_device(&part.device)
}

fn validate_luks_password(password: &str) -> Result<(), String> {
    if password.is_empty() {
        return Err("Criptografia LUKS ativa exige uma senha não vazia.".to_string());
    }
    if password.contains('\n') || password.contains('\r') || password.contains('\0') {
        return Err(
            "A senha de criptografia contém caracteres inválidos (quebra de linha ou NUL)."
                .to_string(),
        );
    }
    Ok(())
}

fn locate_squashfs(probe: &ProbeResult) -> Result<String, String> {
    let candidate = match probe.live_squashfs.as_deref().map(str::trim) {
        Some(path) if !path.is_empty() => path,
        _ => DEFAULT_SQUASHFS,
    };
    if !candidate.starts_with('/')
        || candidate.chars().any(|c| c.is_control())
        || candidate.split('/').any(|segment| segment == "..")
    {
        return Err(format!(
            "Caminho da imagem squashfs inválido: '{}'.",
            candidate
        ));
    }
    match std::fs::metadata(candidate) {
        Ok(meta) if meta.is_file() => Ok(candidate.to_string()),
        Ok(_) => Err(format!(
            "A imagem squashfs '{}' não é um arquivo regular.",
            candidate
        )),
        Err(err) => Err(format!(
            "Imagem do sistema (filesystem.squashfs) ausente em '{}': {err}",
            candidate
        )),
    }
}

/// Divide um ponto de montagem absoluto em componentes seguros dentro de
/// `/target`. Recusa caminhos relativos, `.`/`..`, caracteres de controle e
/// pontos reservados do sistema em execução.
fn mount_point_components(mount_point: &str) -> Result<Vec<String>, String> {
    let mp = mount_point.trim();
    if mp.is_empty()
        || !mp.starts_with('/')
        || mp.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(format!("Ponto de montagem inválido: '{}'.", mount_point));
    }
    let mut segments: Vec<String> = Vec::new();
    for raw in mp.split('/') {
        if raw.is_empty() {
            continue;
        }
        if raw == "."
            || raw == ".."
            || raw.contains("..")
            || raw.starts_with('-')
            || !raw
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        {
            return Err(format!("Ponto de montagem inválido: '{}'.", mount_point));
        }
        if segments.is_empty()
            && matches!(raw, "proc" | "sys" | "dev" | "run" | "etc" | "target")
        {
            return Err(format!(
                "Ponto de montagem '{}' usa um caminho reservado do sistema.",
                mount_point
            ));
        }
        segments.push(raw.to_string());
    }
    Ok(segments)
}

fn mount_point_depth(mount_point: &str) -> usize {
    mount_point
        .split('/')
        .filter(|segment| !segment.is_empty())
        .count()
}

fn same_mount_point(a: &str, b: &str) -> bool {
    match (mount_point_components(a), mount_point_components(b)) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

fn validate_subvolume_name(name: &str) -> Result<(), String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.len() > 255
        || trimmed == "."
        || trimmed == ".."
        || trimmed.starts_with('-')
        || trimmed.contains("..")
        || trimmed.contains('/')
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '@'))
    {
        return Err(format!("Nome de subvolume btrfs inválido: '{name}'."));
    }
    Ok(())
}

fn root_subvolume_name(part: &ResolvedPartition) -> Result<String, String> {
    let raw = part
        .plan
        .btrfs_subvolume
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("@");
    validate_subvolume_name(raw)?;
    Ok(raw.to_string())
}

fn validate_resolved(resolved: &[ResolvedPartition]) -> Result<(), String> {
    for part in resolved {
        let _ = validate_device(&part.device)?;
        if let Some(mount_point) = &part.plan.mount_point {
            let components = mount_point_components(mount_point)?;
            if part.plan.role == PartitionRole::Root {
                if !components.is_empty() {
                    return Err("A partição raiz deve ser montada em '/'.".to_string());
                }
            } else if components.is_empty() {
                return Err(format!(
                    "A partição {:?} não pode ser montada em '/'.",
                    part.plan.role
                ));
            }
        }
    }
    Ok(())
}

fn ensure_target_root() -> Result<(), String> {
    let root = Path::new("/");
    let target = mounts::ensure_dir_under(root, &["target"])?;
    if target.as_path() != Path::new(TARGET) {
        return Err(format!(
            "Destino inesperado para o sistema: '{}'.",
            target.display()
        ));
    }
    Ok(())
}

fn ensure_target_mount_point(mount_point: &str) -> Result<String, String> {
    ensure_target_root()?;
    let components = mount_point_components(mount_point)?;
    if components.is_empty() {
        return Ok(TARGET.to_string());
    }
    let refs: Vec<&str> = components.iter().map(String::as_str).collect();
    let path = mounts::ensure_dir_under(Path::new(TARGET), &refs)?;
    path.to_str()
        .map(str::to_string)
        .ok_or_else(|| "Caminho de montagem não é UTF-8 válido.".to_string())
}

/// Converte um ponto de montagem lógico em caminho sob `target_dir` para
/// desmontagem, sem tocar no sistema de arquivos.
fn target_path_for_mount(target_dir: &str, mount_point: &str) -> Result<String, String> {
    let base = target_dir.trim_end_matches('/');
    if base.is_empty() {
        return Err(format!("Diretório alvo inválido: '{target_dir}'."));
    }
    let mp = mount_point.trim();
    if mp == "/" {
        return Ok(base.to_string());
    }
    let components = mount_point_components(mp)?;
    if components.is_empty() {
        return Ok(base.to_string());
    }
    let suffix = components.join("/");
    Ok(format!("{base}/{suffix}"))
}

fn has_planned_partition_at(resolved: &[ResolvedPartition], mount_point: &str) -> bool {
    resolved.iter().any(|part| {
        part.plan.role != PartitionRole::Root
            && part
                .plan
                .mount_point
                .as_deref()
                .map(|candidate| same_mount_point(candidate, mount_point))
                .unwrap_or(false)
    })
}

fn prepare_storage_steps(
    plan: &InstallPlan,
    resolved: &[ResolvedPartition],
    password: &str,
    log: &mut dyn FnMut(String),
    mounted: &mut MountedTarget,
) -> Result<(), String> {
    let root_part = resolved
        .iter()
        .find(|part| part.plan.role == PartitionRole::Root)
        .ok_or_else(|| "O plano não contém uma partição raiz.".to_string())?;
    let root_device = active_root_device(root_part)?;
    let root_fs = root_part.plan.filesystem;
    let root_format = root_part.plan.format || root_part.is_new;
    let root_encrypted = mounted.encrypted;
    let root_lvm = mounted.lvm;

    match plan.mode {
        InstallMode::EraseDisk => {
            log(format!(
                "Apagando o disco {} e criando a tabela GPT",
                plan.disk.path
            ));
            // create_gpt_partitions valida as partições, chama wipe_disk
            // internamente e cria as partições na ordem do plano.
            let _ = disk::create_gpt_partitions(&plan.disk.path, &plan.partitions)?;
            mounts::settle_udev();
        }
        InstallMode::Alongside | InstallMode::Manual => {
            if let Some(resize) = &plan.alongside_resize {
                log(format!(
                    "Redimensionando {} para {} bytes",
                    resize.partition, resize.new_size_bytes
                ));
                disk::resize_existing_partition(plan)?;
                mounts::settle_udev();
            }
            let new: Vec<_> = resolved.iter().filter(|part| part.is_new).collect();
            if !new.is_empty() {
                log(format!(
                    "Criando {} partições no espaço livre de {}",
                    new.len(),
                    plan.disk.path
                ));
                let parts: Vec<_> = new.iter().map(|part| part.plan.clone()).collect();
                disk::ensure_contiguous_space(&plan.disk.path, &parts)?;
                let created =
                    disk::create_partitions_append(&plan.disk.path, plan.disk.size_bytes, &parts, 0)?;
                // Formatar o dispositivo errado apagaria o outro sistema.
                if !created.iter().eq(new.iter().map(|part| &part.device)) {
                    return Err(format!(
                        "As partições criadas ({}) não são as planejadas; nada foi formatado.",
                        created.join(", ")
                    ));
                }
                mounts::settle_udev();
            }
        }
    }

    // Formata as demais partições do plano; a raiz é formatada depois de
    // abrir LUKS/LVM. A partição bios_grub não tem sistema de arquivos.
    for part in resolved {
        match part.plan.role {
            PartitionRole::Root | PartitionRole::BiosGrub => continue,
            _ => {}
        }
        let device = validate_device(&part.device)?;
        let should_format = part.plan.format || part.is_new;
        if part.plan.role == PartitionRole::Efi {
            mounted.efi = Some(device.clone());
            if should_format {
                log(format!(
                    "Formatando a partição EFI {device} como {}",
                    fs::filesystem_type_name(Filesystem::Vfat)
                ));
                fs::make_filesystem(&device, Filesystem::Vfat)?;
            }
        } else if part.plan.role == PartitionRole::Swap && part.plan.encrypted {
            // A chave sai da raiz, que ainda não foi aberta; ver adiante.
            continue;
        } else if should_format {
            log(format!(
                "Formatando {device} como {}",
                fs::filesystem_type_name(part.plan.filesystem)
            ));
            fs::make_filesystem(&device, part.plan.filesystem)?;
        }
    }

    let mut fs_device = root_device.clone();
    if root_encrypted {
        if root_format {
            log(format!("Criando cabeçalho LUKS1 em {root_device}"));
            crypto::format_luks1(&root_device, password)?;
        } else if !crypto::is_luks(&root_device) {
            return Err(format!(
                "A partição raiz {root_device} não contém um cabeçalho LUKS1 existente."
            ));
        }
        log(format!(
            "Abrindo o volume LUKS1 em {}",
            crypto::LUKS_MAPPER
        ));
        let mapped = crypto::open_luks(&root_device, crypto::LUKS_MAPPER, password)?;
        mounted.luks_mapper = Some(crypto::LUKS_MAPPER.to_string());
        mounted.created_luks = true;
        fs_device = mapped;
    }

    if root_lvm {
        log(format!("Criando LVM sobre {fs_device}"));
        let logical = lvm::create_lvm(&fs_device)?;
        mounted.lvm_device = Some(logical.clone());
        mounted.created_lvm = true;
        fs_device = logical;
    }

    if root_format {
        log(format!(
            "Formatando a raiz {fs_device} como {}",
            fs::filesystem_type_name(root_fs)
        ));
        fs::make_filesystem(&fs_device, root_fs)?;
    }
    mounted.root_source = fs_device.clone();

    ensure_target_root()?;
    if mounted.btrfs {
        let root_subvolume = root_subvolume_name(root_part)?;
        log(format!(
            "Montando {fs_device} temporariamente em {TARGET} para criar os subvolumes btrfs"
        ));
        mounts::mount(&fs_device, TARGET, Some("btrfs"), None)?;
        mounted.mounts.push(MountEntry {
            source: fs_device.clone(),
            mount_point: "/".to_string(),
            fstype: "btrfs".to_string(),
            options: "subvolid=5".to_string(),
        });
        if let Err(err) = btrfs::create_subvolumes(TARGET) {
            if mounts::umount(TARGET).is_ok() {
                let _ = mounted.mounts.pop();
            }
            return Err(format!("Falha ao criar os subvolumes btrfs: {err}"));
        }
        if let Err(err) = mounts::umount(TARGET) {
            return Err(format!(
                "Falha ao desmontar o btrfs temporário em {TARGET}: {err}"
            ));
        }
        let _ = mounted.mounts.pop();

        let options = btrfs::mount_options_for(&root_subvolume, true);
        log(format!(
            "Montando o subvolume btrfs {root_subvolume} de {fs_device} em {TARGET}"
        ));
        mounts::mount(&fs_device, TARGET, Some("btrfs"), Some(options.as_str()))?;
        mounted.mounts.push(MountEntry {
            source: fs_device.clone(),
            mount_point: "/".to_string(),
            fstype: "btrfs".to_string(),
            options,
        });

        for &(name, mount_point) in btrfs::SUBVOLS {
            if name == "@" {
                continue;
            }
            if has_planned_partition_at(resolved, mount_point) {
                log(format!(
                    "Subvolume btrfs {name} não montado: {mount_point} será coberto por uma partição do plano"
                ));
                continue;
            }
            let target_dir = ensure_target_mount_point(mount_point)?;
            let options = btrfs::mount_options_for(name, true);
            log(format!(
                "Montando o subvolume btrfs {name} em {target_dir}"
            ));
            mounts::mount(
                &fs_device,
                &target_dir,
                Some("btrfs"),
                Some(options.as_str()),
            )?;
            mounted.mounts.push(MountEntry {
                source: fs_device.clone(),
                mount_point: mount_point.to_string(),
                fstype: "btrfs".to_string(),
                options,
            });
        }
    } else {
        let fstype = fs::filesystem_type_name(root_fs);
        log(format!("Montando a raiz {fs_device} em {TARGET}"));
        mounts::mount(&fs_device, TARGET, Some(fstype), None)?;
        mounted.mounts.push(MountEntry {
            source: fs_device.clone(),
            mount_point: "/".to_string(),
            fstype: fstype.to_string(),
            options: "defaults".to_string(),
        });
    }

    // Monta EFI e demais partições com ponto de montagem, dos caminhos mais
    // rasos para os mais profundos (ex.: /boot antes de /boot/efi).
    let mut extra_mounts: Vec<(String, &ResolvedPartition)> = Vec::new();
    for part in resolved {
        match part.plan.role {
            PartitionRole::Root | PartitionRole::BiosGrub | PartitionRole::Swap => continue,
            _ => {}
        }
        let mount_point = if part.plan.role == PartitionRole::Efi {
            part.plan
                .mount_point
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .unwrap_or("/boot/efi")
                .to_string()
        } else {
            match part.plan.mount_point.as_deref().map(str::trim) {
                Some(value) if !value.is_empty() => value.to_string(),
                _ => continue,
            }
        };
        let _ = mount_point_components(&mount_point)?;
        extra_mounts.push((mount_point, part));
    }
    extra_mounts.sort_by_key(|(mount_point, _)| (mount_point_depth(mount_point), mount_point.clone()));

    for (mount_point, part) in extra_mounts {
        let device = validate_device(&part.device)?;
        let (fstype, options) = if part.plan.role == PartitionRole::Efi {
            mounted.efi = Some(device.clone());
            (
                fs::filesystem_type_name(Filesystem::Vfat).to_string(),
                "umask=0077,shortname=mixed".to_string(),
            )
        } else {
            let fs_type = fs::filesystem_type_name(part.plan.filesystem).to_string();
            let opts = if fs_type == "vfat" {
                "umask=0077,shortname=mixed".to_string()
            } else {
                "defaults".to_string()
            };
            (fs_type, opts)
        };
        let target_dir = ensure_target_mount_point(&mount_point)?;
        log(format!(
            "Montando {device} em {target_dir} ({fstype})"
        ));
        mounts::mount(
            &device,
            &target_dir,
            Some(fstype.as_str()),
            Some(options.as_str()),
        )?;
        mounted.mounts.push(MountEntry {
            source: device,
            mount_point,
            fstype,
            options,
        });
    }

    if let Some(swap_part) = resolved
        .iter()
        .find(|part| part.plan.role == PartitionRole::Swap)
    {
        let mut device = validate_device(&swap_part.device)?;
        if swap_part.plan.encrypted {
            let mapper = mounted.luks_mapper.clone().ok_or_else(|| {
                "A swap cifrada precisa de uma raiz cifrada para derivar a chave.".to_string()
            })?;
            log(format!("Cifrando a swap em {device}"));
            let key = crypto::derived_key(&mapper)?;
            crypto::format_luks1(&device, &key)?;
            let mapped = crypto::open_luks(&device, crypto::SWAP_MAPPER, &key)?;
            mounted.swap_luks_source = Some(device);
            device = mapped;
            fs::make_filesystem(&device, Filesystem::Swap)?;
        }
        log(format!("Ativando swap em {device}"));
        exec::run("swapon", &[device.as_str()], None)
            .map_err(|err| format!("Falha ao ativar swap em {device}: {err}"))?;
        mounted.swap = Some(device.clone());
        mounted.mounts.push(MountEntry {
            source: device,
            mount_point: "swap".to_string(),
            fstype: "swap".to_string(),
            options: "sw".to_string(),
        });
    }

    Ok(())
}

/// Prepara o armazenamento e monta o sistema alvo em `/target`.
///
/// Em caso de falha depois de qualquer efeito (wipe, partições, LUKS, LVM,
/// montagens), tenta desfazer os recursos já criados antes de retornar o erro.
pub fn prepare_storage(
    plan: &InstallPlan,
    probe: &ProbeResult,
    password: &str,
    log: &mut dyn FnMut(String),
) -> Result<MountedTarget, String> {
    planner::validate_storage_plan(plan, probe)?;

    let squashfs = locate_squashfs(probe)?;

    let probe_disk = probe
        .disks
        .iter()
        .find(|disk| disk.path.trim() == plan.disk.path.trim())
        .ok_or_else(|| {
            format!(
                "O disco '{}' informado no plano não foi encontrado na sonda.",
                plan.disk.path
            )
        })?;
    let resolved = planner::resolve_partitions(plan, &probe_disk.partitions)?;

    let root_part = resolved
        .iter()
        .find(|part| part.plan.role == PartitionRole::Root)
        .ok_or_else(|| "O plano não contém uma partição raiz.".to_string())?;
    let root_device = active_root_device(root_part)?;
    let root_fs = root_part.plan.filesystem;
    if !fs::is_supported_root_fs(root_fs) {
        return Err(format!(
            "Sistema de arquivos não suportado para a raiz: {}.",
            fs::filesystem_type_name(root_fs)
        ));
    }

    let root_encrypted = plan.encrypt || root_part.plan.encrypted;
    let root_lvm = plan.lvm || root_part.plan.lvm;
    let root_format = root_part.plan.format || root_part.is_new;

    if root_encrypted {
        validate_luks_password(password)?;
    }
    if root_lvm && !root_format {
        return Err(
            "A raiz com LVM precisa ser formatada (format=true); não é possível reutilizar um LVM existente neste modo."
                .to_string(),
        );
    }

    validate_resolved(&resolved)?;
    if root_fs == Filesystem::Btrfs {
        let _ = root_subvolume_name(root_part)?;
    }

    let mut mounted = MountedTarget {
        target_dir: TARGET.to_string(),
        root_source: String::new(),
        root_fs,
        efi: None,
        swap: None,
        swap_luks_source: None,
        btrfs: root_fs == Filesystem::Btrfs,
        encrypted: root_encrypted,
        lvm: root_lvm,
        squashfs,
        mounts: Vec::new(),
        luks_mapper: None,
        luks_source: if root_encrypted {
            Some(root_device)
        } else {
            None
        },
        lvm_device: None,
        created_lvm: false,
        created_luks: false,
    };

    match prepare_storage_steps(plan, &resolved, password, &mut *log, &mut mounted) {
        Ok(()) => Ok(mounted),
        Err(err) => {
            log(format!("Falha na preparação do armazenamento: {err}"));
            cleanup_storage(&mounted, &mut *log);
            Err(err)
        }
    }
}

/// Limpa os recursos criados por [`prepare_storage`]: bind mounts do chroot,
/// montagens em ordem inversa, swap ativado, LVM criado e mapper LUKS aberto.
/// É best-effort e idempotente; falhas são registradas no log, sem destruir
/// sistemas de arquivos.
pub fn cleanup_storage(mounted: &MountedTarget, log: &mut dyn FnMut(String)) {
    cleanup_storage_inner(mounted, false, log);
}

/// Desmonta tudo após uma instalação **bem-sucedida**: o VG LVM criado é
/// apenas desativado (nunca removido), pois o sistema instalado depende dele.
pub fn finish_storage(mounted: &MountedTarget, log: &mut dyn FnMut(String)) {
    cleanup_storage_inner(mounted, true, log);
}

fn cleanup_storage_inner(mounted: &MountedTarget, keep_lvm: bool, log: &mut dyn FnMut(String)) {
    mounts::unmount_chroot_binds(Path::new(&mounted.target_dir));

    for entry in mounted.mounts.iter().rev() {
        if entry.fstype == "swap" {
            continue;
        }
        let path = match target_path_for_mount(&mounted.target_dir, &entry.mount_point) {
            Ok(path) => path,
            Err(err) => {
                log(format!("Limpeza: entrada ignorada ({err})"));
                continue;
            }
        };
        match mounts::umount(&path) {
            Ok(()) => log(format!("Limpeza: desmontado {path}")),
            Err(err) => {
                log(format!("Limpeza: {err}"));
                match mounts::umount_lazy(&path) {
                    Ok(()) => log(format!("Limpeza: desmontado (lazy) {path}")),
                    Err(lazy_err) => log(format!("Limpeza: {lazy_err}")),
                }
            }
        }
    }

    if let Some(swap_device) = &mounted.swap {
        match exec::run("swapoff", &[swap_device.as_str()], None) {
            Ok(_) => log(format!("Limpeza: swap desativado em {swap_device}")),
            Err(err) => log(format!("Limpeza: falha ao desativar swap {swap_device}: {err}")),
        }
    }

    if mounted.swap_luks_source.is_some() {
        match crypto::close_luks(crypto::SWAP_MAPPER) {
            Ok(()) => log("Limpeza: swap cifrada fechada".to_string()),
            Err(err) => log(format!("Limpeza: falha ao fechar a swap cifrada: {err}")),
        }
    }

    if mounted.created_lvm {
        // Em instalação concluída, apenas desativa o VG para preservar os
        // metadados LVM necessários ao boot; em falha, remove o que foi criado.
        if keep_lvm {
            match exec::run("vgchange", &["-an", lvm::VG_NAME], None) {
                Ok(_) => log(format!("Limpeza: LVM {} desativado", lvm::VG_NAME)),
                Err(err) => log(format!("Limpeza: falha ao desativar LVM: {err}")),
            }
        } else {
            match lvm::remove_lvm() {
                Ok(()) => log("Limpeza: LVM criado removido".to_string()),
                Err(err) => log(format!("Limpeza: falha ao remover LVM: {err}")),
            }
        }
    }

    if mounted.created_luks {
        let mapper = mounted
            .luks_mapper
            .as_deref()
            .unwrap_or(crypto::LUKS_MAPPER);
        let source = mounted
            .luks_source
            .as_deref()
            .unwrap_or("origem LUKS desconhecida");
        match crypto::close_luks(mapper) {
            Ok(()) => log(format!(
                "Limpeza: LUKS fechado ({mapper}, partição {source})"
            )),
            Err(err) => log(format!(
                "Limpeza: falha ao fechar LUKS {mapper} (partição {source}): {err}"
            )),
        }
    }
}
