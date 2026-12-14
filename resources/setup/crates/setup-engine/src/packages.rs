//! Remoção segura de pacotes exclusivos do ambiente live no sistema alvo.
//!
//! A lista de pacotes é fixa neste módulo (allowlist) e nunca vem do plano ou
//! da UI. Cada pacote é consultado com `dpkg-query` dentro de `chroot /target`;
//! apenas os que estão realmente instalados são passados ao `apt-get purge`
//! como argumentos separados. Não há remoção automática de dependências órfãs
//! nem shell intermediário.

use std::path::Path;

use crate::configure::{run_in_chroot, run_in_chroot_env};

/// Pacotes presentes apenas no live/instalador e que devem sair do target.
pub const LIVE_ONLY_PACKAGES: &[&str] = &[
    "calamares",
    "calamares-settings-debian",
    "roseus-setup",
    "live-boot",
    "live-boot-initramfs-tools",
    "live-config",
    "live-config-systemd",
    "live-tools",
];

/// Pacotes essenciais que precisam continuar instalados no sistema alvo.
pub const PROTECTED_PACKAGES: &[&str] = &[
    "roseus-installer",
    "linux-image-amd64",
    "grub-common",
    "grub2-common",
    "grub-pc-bin",
    "grub-efi-amd64-bin",
    "shim-signed",
    "efibootmgr",
    "parted",
    "lvm2",
    "sudo",
    "cryptsetup",
];

const DPKG_QUERY: &str = "/usr/bin/dpkg-query";
const APT_GET: &str = "/usr/bin/apt-get";
const STATUS_FORMAT: &str = "-f=${Status}";

/// Interpreta a saída de `dpkg-query -W -f='${Status}'`.
///
/// Considera instalado somente o estado `install ok installed`. Estados como
/// `deinstall ok config-files` (pacote removido, com configuração remanescente)
/// contam como não instalado, conforme o contrato de remoção segura.
pub fn parse_dpkg_installed(status_output: &str) -> bool {
    status_output.contains("install ok installed")
}

/// Filtra a lista de status consultados, devolvendo apenas nomes da allowlist
/// marcados como instalados, na ordem recebida e sem duplicatas.
pub fn installed_packages_to_purge(statuses: &[(String, bool)]) -> Vec<String> {
    let mut selected: Vec<String> = Vec::new();
    for (name, installed) in statuses {
        if *installed
            && LIVE_ONLY_PACKAGES.contains(&name.as_str())
            && !selected.iter().any(|existing| existing == name)
        {
            selected.push(name.clone());
        }
    }
    selected
}

/// Garante que o alvo é um diretório real e não um symlink antes de
/// consultar ou executar comandos dentro dele.
fn validate_target_dir(target: &Path) -> Result<(), String> {
    match std::fs::symlink_metadata(target) {
        Ok(meta) if !meta.file_type().is_symlink() && meta.is_dir() => Ok(()),
        Ok(_) => Err(format!(
            "Diretório do sistema alvo inválido (symlink ou não diretório): {}",
            target.display()
        )),
        Err(err) => Err(format!(
            "Diretório do sistema alvo inacessível '{}': {err}",
            target.display()
        )),
    }
}

/// Consulta um pacote no target via chroot. Retorna `true` apenas quando o
/// `dpkg-query` sai com código 0 e informa `install ok installed`.
fn query_installed(target: &Path, package: &str) -> bool {
    let args = ["-W", STATUS_FORMAT, package];
    match run_in_chroot(target, DPKG_QUERY, &args, None) {
        Ok(output) => parse_dpkg_installed(&output),
        Err(_) => false,
    }
}

/// Remove do sistema alvo os pacotes exclusivos do live que estiverem
/// instalados e confere que nenhum deles permaneceu instalado.
pub fn purge_live_packages(
    target: &Path,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    validate_target_dir(target)?;
    let mut statuses: Vec<(String, bool)> = Vec::with_capacity(LIVE_ONLY_PACKAGES.len());
    for package in LIVE_ONLY_PACKAGES {
        let installed = query_installed(target, package);
        statuses.push(((*package).to_string(), installed));
    }

    let to_purge = installed_packages_to_purge(&statuses);
    if to_purge.is_empty() {
        log("Nenhum pacote exclusivo do live instalado no target.".to_string());
    } else {
        log(format!(
            "Removendo pacotes exclusivos do live do target: {}",
            to_purge.join(", ")
        ));

        let mut args: Vec<&str> = Vec::with_capacity(to_purge.len() + 2);
        args.push("purge");
        args.push("-y");
        for package in &to_purge {
            args.push(package.as_str());
        }

        let env = [("DEBIAN_FRONTEND", "noninteractive")];
        if let Err(err) = run_in_chroot_env(target, APT_GET, &args, None, &env) {
            let message = format!("Falha ao remover pacotes exclusivos do live: {err}");
            log(message.clone());
            return Err(message);
        }

        log(format!(
            "Pacotes exclusivos do live removidos do target: {}",
            to_purge.join(", ")
        ));
    }

    let mut still_installed: Vec<&str> = Vec::new();
    for package in LIVE_ONLY_PACKAGES {
        if query_installed(target, package) {
            still_installed.push(package);
        }
    }
    if still_installed.is_empty() {
        log("Verificação concluída: nenhum pacote exclusivo do live instalado no target.".to_string());
        Ok(())
    } else {
        let message = format!(
            "Pacotes exclusivos do live ainda instalados no target: {}",
            still_installed.join(", ")
        );
        log(message.clone());
        Err(message)
    }
}

/// Verifica se todos os pacotes protegidos continuam instalados no target.
pub fn verify_protected_packages(
    target: &Path,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    validate_target_dir(target)?;
    let mut missing: Vec<&str> = Vec::new();
    for package in PROTECTED_PACKAGES {
        if !query_installed(target, package) {
            missing.push(package);
        }
    }

    if missing.is_empty() {
        log(format!(
            "Pacotes protegidos presentes no target: {}",
            PROTECTED_PACKAGES.join(", ")
        ));
        Ok(())
    } else {
        let message = format!(
            "Pacotes protegidos ausentes ou não instalados no target: {}",
            missing.join(", ")
        );
        log(message.clone());
        Err(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_dpkg_installed_recognizes_installed_status() {
        assert!(parse_dpkg_installed("install ok installed"));
        assert!(parse_dpkg_installed("install ok installed\n"));
    }

    #[test]
    fn parse_dpkg_installed_rejects_removed_and_other_states() {
        assert!(!parse_dpkg_installed(""));
        assert!(!parse_dpkg_installed("deinstall ok config-files\n"));
        assert!(!parse_dpkg_installed("unknown ok not-installed\n"));
        assert!(!parse_dpkg_installed("install ok unpacked\n"));
        assert!(!parse_dpkg_installed("install ok half-configured\n"));
    }

    #[test]
    fn installed_packages_to_purge_filters_installed_live_packages() {
        let statuses = vec![
            ("calamares".to_string(), true),
            ("live-boot".to_string(), false),
            ("live-tools".to_string(), true),
            ("roseus-setup".to_string(), false),
        ];
        assert_eq!(
            installed_packages_to_purge(&statuses),
            vec!["calamares".to_string(), "live-tools".to_string()]
        );
    }

    #[test]
    fn installed_packages_to_purge_ignores_unknown_packages_and_duplicates() {
        let statuses = vec![
            ("calamares".to_string(), true),
            ("pacote-fora-da-allowlist".to_string(), true),
            ("calamares".to_string(), true),
            ("live-config".to_string(), true),
        ];
        assert_eq!(
            installed_packages_to_purge(&statuses),
            vec!["calamares".to_string(), "live-config".to_string()]
        );
    }

    #[test]
    fn installed_packages_to_purge_returns_empty_when_none_installed() {
        let statuses = vec![
            ("calamares".to_string(), false),
            ("live-boot".to_string(), false),
        ];
        assert!(installed_packages_to_purge(&statuses).is_empty());
    }
}
