//! Geração do initramfs, verificação do crypttab e criação do swapfile
//! (T3-05).
//!
//! `apply_swapfile` deve ser chamado antes de `apply_initramfs`, para que o
//! initramfs seja regenerado depois das alterações de swap e criptografia.
//! Todas as ferramentas externas são executadas com argumentos explícitos em
//! vetor, sem shell; nenhuma senha é usada, registrada em log ou passada por
//! argv/ambiente.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use setup_plan::{Filesystem, InstallPlan, PartitionRole, SwapKind};

use crate::configure::{run_in_chroot, write_file};
use crate::exec;
use crate::storage::MountedTarget;

/// Nome do mapeamento LUKS que deve aparecer no `crypttab`.
pub const CRYPTTAB_ROOT_NAME: &str = "roseus-crypt";

/// Linha de swap em arquivo adicionada ao `fstab`.
const SWAPFILE_FSTAB_LINE: &str = "/swapfile none swap sw 0 0";

/// Retorna a linha de `fstab` para o swap em arquivo.
pub fn swapfile_fstab_line() -> &'static str {
    SWAPFILE_FSTAB_LINE
}

/// Verifica se o conteúdo de um `crypttab` possui uma linha ativa para a
/// raiz criptografada: linha não comentada cujo primeiro campo é
/// `roseus-crypt` e que contém `luks`.
pub fn crypttab_has_root(content: &str) -> bool {
    content.lines().any(|line| {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return false;
        }
        let mut fields = trimmed.split_whitespace();
        match fields.next() {
            Some(name) if name == CRYPTTAB_ROOT_NAME => trimmed.contains("luks"),
            _ => false,
        }
    })
}

fn plan_uses_btrfs(plan: &InstallPlan) -> bool {
    plan.filesystem == Filesystem::Btrfs
        || plan.partitions.iter().any(|part| {
            part.role == PartitionRole::Root && part.filesystem == Filesystem::Btrfs
        })
}

fn fstab_has_swapfile(content: &str) -> bool {
    content.lines().any(|line| {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return false;
        }
        trimmed.split_whitespace().next() == Some("/swapfile")
    })
}

/// Verifica `crypttab`/`fstab` (quando criptografado) e regenera o initramfs
/// do sistema alvo com `update-initramfs -u -k all`.
///
/// Em instalação criptografada exige que `/target/etc/crypttab` exista e
/// contenha a linha ativa de `roseus-crypt` com `luks`, e que
/// `/target/etc/fstab` exista como arquivo regular. Sem criptografia, apenas
/// regenera o initramfs.
pub fn apply_initramfs(
    target: &Path,
    plan: &InstallPlan,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    if plan.encrypt {
        let crypttab_path = target.join("etc/crypttab");
        let crypttab = std::fs::read_to_string(&crypttab_path).map_err(|err| {
            format!(
                "Instalação criptografada exige {} legível: {err}",
                crypttab_path.display()
            )
        })?;
        if !crypttab_has_root(&crypttab) {
            return Err(format!(
                "{} não contém uma linha ativa de '{}' com 'luks'.",
                crypttab_path.display(),
                CRYPTTAB_ROOT_NAME
            ));
        }

        let fstab_path = target.join("etc/fstab");
        match std::fs::symlink_metadata(&fstab_path) {
            Ok(meta) if meta.file_type().is_file() => {}
            Ok(_) => {
                return Err(format!(
                    "{} não é um arquivo regular.",
                    fstab_path.display()
                ));
            }
            Err(err) => {
                return Err(format!(
                    "Arquivo {} ausente: {err}",
                    fstab_path.display()
                ));
            }
        }

        log(format!(
            "initramfs: crypttab e fstab verificados em {}",
            target.display()
        ));
    }

    log(format!(
        "initramfs: update-initramfs -u -k all em {}",
        target.display()
    ));
    run_in_chroot(target, "/usr/sbin/update-initramfs", &["-u", "-k", "all"], None)
        .map_err(|err| format!("Falha ao atualizar o initramfs: {err}"))?;
    log("initramfs atualizado com sucesso".to_string());
    Ok(())
}

/// Conteúdo de `conf.d/resume` e, na hibernação, do trecho do GRUB.
///
/// Fora da hibernação grava `RESUME=none`: sem isso o initramfs-tools escolhe
/// a maior swap sozinho e o boot procura uma imagem que nunca vai existir.
pub fn resume_files(swap: SwapKind, swap_uuid: Option<&str>) -> (String, Option<String>) {
    match (swap, swap_uuid) {
        (SwapKind::Suspend, Some(uuid)) => (
            format!("RESUME=UUID={uuid}\n"),
            Some(format!(
                "# Roseus Linux — partição de onde a hibernação é retomada.\n\
                 GRUB_CMDLINE_LINUX=\"$GRUB_CMDLINE_LINUX resume=UUID={uuid}\"\n"
            )),
        ),
        _ => ("RESUME=none\n".to_string(), None),
    }
}

/// Configura a retomada da hibernação. Precisa rodar antes do `grub-mkconfig`
/// e do `update-initramfs`, que leem estes arquivos.
pub fn apply_resume(
    target: &Path,
    plan: &InstallPlan,
    mounted: &MountedTarget,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    let uuid = match (plan.swap, mounted.swap.as_deref()) {
        (SwapKind::Suspend, Some(device)) => Some(crate::fstab::device_uuid(device)?),
        _ => None,
    };
    let (initramfs, grub) = resume_files(plan.swap, uuid.as_deref());
    write_file(
        target,
        "etc/initramfs-tools/conf.d/resume",
        &initramfs,
        Some(0o644),
    )?;
    if let Some(grub) = grub {
        write_file(
            target,
            "etc/default/grub.d/20-roseus-resume.cfg",
            &grub,
            Some(0o644),
        )?;
        log("hibernação: retomada configurada no initramfs e no GRUB".to_string());
    }
    Ok(())
}

/// Cria e registra o swap em arquivo (`/swapfile`) quando
/// `plan.swap == SwapKind::File`.
///
/// Em btrfs ou quando o `fstab` já contém `/swapfile`, apenas registra um
/// aviso e retorna sucesso. Deve ser chamado antes de `apply_initramfs`.
pub fn apply_swapfile(
    target: &Path,
    plan: &InstallPlan,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    if plan.swap != SwapKind::File {
        return Ok(());
    }

    if plan_uses_btrfs(plan) {
        log(
            "aviso: swap em arquivo não é suportado em btrfs; /swapfile não foi criado"
                .to_string(),
        );
        return Ok(());
    }

    let fstab_path = target.join("etc/fstab");
    let fstab = std::fs::read_to_string(&fstab_path).map_err(|err| {
        format!(
            "Não foi possível ler {} para adicionar o swapfile: {err}",
            fstab_path.display()
        )
    })?;
    if fstab_has_swapfile(&fstab) {
        log(format!(
            "aviso: /swapfile já está registrado em {}; nada a fazer",
            fstab_path.display()
        ));
        return Ok(());
    }

    let swapfile_path: PathBuf = target.join("swapfile");
    let swapfile = swapfile_path.to_string_lossy().into_owned();

    log(format!("swapfile: criando {} (1G)", swapfile_path.display()));
    exec::run("fallocate", &["-l", "1G", &swapfile], None)
        .map_err(|err| format!("Falha ao criar o swapfile {}: {err}", swapfile_path.display()))?;

    let permissions = std::fs::Permissions::from_mode(0o600);
    std::fs::set_permissions(&swapfile_path, permissions).map_err(|err| {
        format!(
            "Falha ao ajustar permissões de {} para 0600: {err}",
            swapfile_path.display()
        )
    })?;

    run_in_chroot(target, "/usr/sbin/mkswap", &["/swapfile"], None)
        .map_err(|err| format!("Falha ao formatar /swapfile como swap: {err}"))?;

    let mut updated = fstab;
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    updated.push_str(swapfile_fstab_line());
    updated.push('\n');

    write_file(target, "etc/fstab", &updated, Some(0o644)).map_err(|err| {
        format!(
            "Falha ao gravar {} com a entrada do swapfile: {err}",
            fstab_path.display()
        )
    })?;

    log(format!(
        "swapfile: /swapfile criado e registrado em {}",
        fstab_path.display()
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crypttab_has_root_aceita_linha_ativa() {
        let content = "# /etc/crypttab — Roseus Linux\nroseus-crypt UUID=11111111-2222-3333-4444-555555555555 none luks\n";
        assert!(crypttab_has_root(content));
    }

    #[test]
    fn crypttab_has_root_aceita_espacos_e_tabulacoes() {
        assert!(crypttab_has_root(
            "  roseus-crypt\tUUID=abc none luks\n"
        ));
    }

    #[test]
    fn crypttab_has_root_rejeita_comentario() {
        let content = "# roseus-crypt UUID=11111111-2222-3333-4444-555555555555 none luks\n";
        assert!(!crypttab_has_root(content));
    }

    #[test]
    fn crypttab_has_root_rejeita_sem_luks() {
        assert!(!crypttab_has_root(
            "roseus-crypt UUID=11111111-2222-3333-4444-555555555555 none\n"
        ));
    }

    #[test]
    fn crypttab_has_root_rejeita_outro_nome_ou_vazio() {
        assert!(!crypttab_has_root(""));
        assert!(!crypttab_has_root(
            "outro-crypt UUID=11111111-2222-3333-4444-555555555555 none luks\n"
        ));
        assert!(!crypttab_has_root(
            "roseus-crypt-extra UUID=11111111-2222-3333-4444-555555555555 none luks\n"
        ));
    }

    #[test]
    fn retomada_so_e_configurada_para_hibernacao() {
        let uuid = "11111111-2222-3333-4444-555555555555";
        let (initramfs, grub) = resume_files(SwapKind::Suspend, Some(uuid));
        assert_eq!(initramfs, format!("RESUME=UUID={uuid}\n"));
        assert!(grub.unwrap().contains(&format!("resume=UUID={uuid}")));
        for swap in [SwapKind::None, SwapKind::Small, SwapKind::File] {
            assert_eq!(resume_files(swap, Some(uuid)), ("RESUME=none\n".to_string(), None));
        }
    }

    #[test]
    fn swapfile_fstab_line_exata() {
        assert_eq!(swapfile_fstab_line(), "/swapfile none swap sw 0 0");
    }

    #[test]
    fn detecta_swapfile_no_fstab_ignorando_comentarios() {
        assert!(!fstab_has_swapfile("# /swapfile none swap sw 0 0\n"));
        assert!(fstab_has_swapfile(
            "# fstab\n/swapfile none swap sw 0 0\n"
        ));
    }
}
