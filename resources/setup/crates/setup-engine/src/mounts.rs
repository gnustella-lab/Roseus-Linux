//! Operações de montagem e desmontagem usadas pelo motor.
//!
//! Todas as chamadas externas usam [`crate::exec::run`] com argumentos
//! separados; nunca há shell. Caminhos de origem e destino são validados
//! antes de virarem argumentos para não serem interpretados como opções.
//! Os bind mounts do chroot são rastreados em um registro próprio para que
//! [`unmount_chroot_binds`] desmonte apenas o que este processo montou, em
//! ordem inversa.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

fn validate_value(label: &str, value: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err(format!("{label} vazio."));
    }
    if value.contains('\0') || value.contains('\n') || value.contains('\r') {
        return Err(format!("{label} contém caractere de controle."));
    }
    if value.chars().any(|c| c.is_control()) {
        return Err(format!("{label} contém caractere de controle."));
    }
    if value.starts_with('-') {
        return Err(format!(
            "{label} não pode começar com '-': '{value}'."
        ));
    }
    Ok(())
}

fn validate_target(label: &str, target: &str) -> Result<(), String> {
    validate_value(label, target)?;
    if !target.starts_with('/') {
        return Err(format!(
            "{label} '{target}' deve ser um caminho absoluto."
        ));
    }
    Ok(())
}

fn validate_options(options: &str) -> Result<(), String> {
    if options.is_empty() {
        return Ok(());
    }
    if options
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, ',' | '=' | ':' | '.' | '_' | '-' | '@' | '+'))
    {
        Ok(())
    } else {
        Err(format!("Opções de montagem inválidas: '{options}'."))
    }
}

fn validate_fstype(fstype: &str) -> Result<(), String> {
    if !fstype.is_empty()
        && fstype
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        Ok(())
    } else {
        Err(format!("Tipo de sistema de arquivos inválido: '{fstype}'."))
    }
}

/// Monta `source` em `target`, opcionalmente com tipo e opções separadas.
pub fn mount(
    source: &str,
    target: &str,
    fstype: Option<&str>,
    options: Option<&str>,
) -> Result<(), String> {
    validate_value("Origem da montagem", source)?;
    validate_target("Destino da montagem", target)?;

    let mut args: Vec<String> = Vec::new();
    if let Some(fstype) = fstype {
        validate_fstype(fstype)?;
        args.push("-t".to_string());
        args.push(fstype.to_string());
    }
    if let Some(options) = options {
        validate_options(options)?;
        if !options.is_empty() {
            args.push("-o".to_string());
            args.push(options.to_string());
        }
    }
    args.push("--".to_string());
    args.push(source.to_string());
    args.push(target.to_string());

    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    crate::exec::run("mount", &arg_refs, None)
        .map(|_| ())
        .map_err(|e| format!("Falha ao montar {source} em {target}: {e}"))
}

/// Desmonta `target`.
pub fn umount(target: &str) -> Result<(), String> {
    validate_target("Destino da desmontagem", target)?;
    crate::exec::run("umount", &[target], None)
        .map(|_| ())
        .map_err(|e| format!("Falha ao desmontar {target}: {e}"))
}

/// Desmontagem preguiçosa (`umount -l`), usada como fallback na limpeza.
pub fn umount_lazy(target: &str) -> Result<(), String> {
    validate_target("Destino da desmontagem", target)?;
    crate::exec::run("umount", &["-l", "--", target], None)
        .map(|_| ())
        .map_err(|e| format!("Falha ao desmontar (lazy) {target}: {e}"))
}

/// Monta `source` sobre `target` com `mount --bind`.
pub fn bind_mount(source: &str, target: &str) -> Result<(), String> {
    bind_mount_with(source, target, "--bind")
}

/// Como [`bind_mount`], mas recursivo (`--rbind`): leva junto submontagens
/// como `/sys/firmware/efi/efivars`, necessárias ao `grub-install` em UEFI.
pub fn rbind_mount(source: &str, target: &str) -> Result<(), String> {
    bind_mount_with(source, target, "--rbind")
}

fn bind_mount_with(source: &str, target: &str, flag: &str) -> Result<(), String> {
    validate_target("Origem do bind mount", source)?;
    validate_target("Destino do bind mount", target)?;
    crate::exec::run("mount", &[flag, "--", source, target], None)
        .map(|_| ())
        .map_err(|e| format!("Falha no bind mount de {source} em {target}: {e}"))
}

fn chroot_mount_registry() -> &'static Mutex<Vec<(PathBuf, String)>> {
    static REGISTRY: OnceLock<Mutex<Vec<(PathBuf, String)>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(Vec::new()))
}

/// Garante um diretório sob `root`, percorrendo cada componente e recusando
/// symlinks (mesmo princípio de `symlink_metadata` por componente).
pub(crate) fn ensure_dir_under(root: &Path, relative: &[&str]) -> Result<PathBuf, String> {
    match fs::symlink_metadata(root) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(format!(
                    "Destino '{}' não é um diretório real.",
                    root.display()
                ));
            }
        }
        Err(_) => {
            fs::create_dir(root).map_err(|e| {
                format!("Não foi possível criar '{}': {e}", root.display())
            })?;
        }
    }

    let mut current = root.to_path_buf();
    for component in relative {
        let component = *component;
        if component.is_empty() || component == "." || component == ".." || component.contains('/') {
            return Err(format!("Componente de diretório inválido: '{component}'."));
        }
        current.push(component);
        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                if meta.file_type().is_symlink() || !meta.is_dir() {
                    return Err(format!(
                        "Caminho '{}' não é um diretório real (symlink ou arquivo).",
                        current.display()
                    ));
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                match fs::create_dir(&current) {
                    Ok(()) => {}
                    Err(create_err) if create_err.kind() == std::io::ErrorKind::AlreadyExists => {
                        let meta = fs::symlink_metadata(&current).map_err(|e| {
                            format!("Não foi possível verificar '{}': {e}", current.display())
                        })?;
                        if meta.file_type().is_symlink() || !meta.is_dir() {
                            return Err(format!(
                                "Caminho '{}' não é um diretório real.",
                                current.display()
                            ));
                        }
                    }
                    Err(create_err) => {
                        return Err(format!(
                            "Não foi possível criar '{}': {create_err}",
                            current.display()
                        ));
                    }
                }
            }
            Err(err) => {
                return Err(format!(
                    "Não foi possível verificar '{}': {err}",
                    current.display()
                ));
            }
        }
    }
    Ok(current)
}

/// Prepara os pontos de bind e monta `/dev`, `/dev/pts`, `/proc`, `/sys`
/// e `/run` dentro de `target` (o alvo do chroot).
///
/// O que for montado fica registrado; em falha parcial, o que já foi montado é
/// desmontado em ordem inversa antes de retornar o erro.
pub fn mount_chroot_binds(target: &Path) -> Result<(), String> {
    let target_str = target
        .to_str()
        .ok_or_else(|| "Caminho do alvo não é UTF-8 válido.".to_string())?;
    validate_target("Alvo do chroot", target_str)?;

    let target_root = target.to_path_buf();
    // Cria os diretórios antes de montar /dev para que /dev/pts exista no
    // sistema de arquivos do alvo.
    for rel in [
        vec!["dev"],
        vec!["dev", "pts"],
        vec!["proc"],
        vec!["sys"],
        vec!["run"],
    ] {
        ensure_dir_under(&target_root, &rel)?;
    }

    let plan: Vec<(&str, Vec<&str>)> = vec![
        ("/dev", vec!["dev"]),
        ("/dev/pts", vec!["dev", "pts"]),
        ("/proc", vec!["proc"]),
        ("/sys", vec!["sys"]),
        ("/run", vec!["run"]),
    ];

    let mut mounted_here: Vec<String> = Vec::new();
    for (source, rel) in plan {
        let destination = target_root.join(rel.join("/"));
        let destination_str = destination
            .to_str()
            .ok_or_else(|| "Destino do bind não é UTF-8 válido.".to_string())?
            .to_string();
        // /dev/pts é opcional: se a origem não existir, ignora.
        if source == "/dev/pts" && !Path::new(source).exists() {
            continue;
        }
        let result = if source == "/sys" {
            rbind_mount(source, &destination_str)
        } else {
            bind_mount(source, &destination_str)
        };
        match result {
            Ok(()) => {
                mounted_here.push(destination_str.clone());
                if let Ok(mut registry) = chroot_mount_registry().lock() {
                    registry.push((target_root.clone(), destination_str));
                }
            }
            Err(err) => {
                for path in mounted_here.iter().rev() {
                    if umount(path).is_err() {
                        let _ = umount_lazy(path);
                    }
                }
                if let Ok(mut registry) = chroot_mount_registry().lock() {
                    registry.retain(|(root, mp)| {
                        !(root == &target_root && mounted_here.contains(mp))
                    });
                }
                return Err(err);
            }
        }
    }
    Ok(())
}

/// Desmonta, em ordem inversa, os bind mounts criados por
/// [`mount_chroot_binds`] para `target`. É tolerante a falhas: tenta a
/// desmontagem normal e, se necessário, a preguiçosa.
pub fn unmount_chroot_binds(target: &Path) {
    let mut to_unmount: Vec<String> = Vec::new();
    if let Ok(mut registry) = chroot_mount_registry().lock() {
        let mut remaining = Vec::new();
        for (root, mount_point) in registry.drain(..) {
            if root.as_path() == target {
                to_unmount.push(mount_point);
            } else {
                remaining.push((root, mount_point));
            }
        }
        *registry = remaining;
    }
    for mount_point in to_unmount.into_iter().rev() {
        if umount(&mount_point).is_err() {
            let _ = umount_lazy(&mount_point);
        }
    }
}

/// Aguarda o udev processar eventos pendentes após mexer em partições.
/// Falhas são ignoradas: o settle é uma conveniência de sincronização.
pub fn settle_udev() {
    let _ = crate::exec::run("udevadm", &["settle", "--timeout=30"], None);
}
