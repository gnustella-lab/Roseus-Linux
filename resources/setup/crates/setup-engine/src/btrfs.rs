//! Suporte a btrfs e subvolumes no instalador Roseus.
//!
//! Este modulo fornece apenas as operacoes de btrfs usadas pelo orquestrador:
//! criacao dos subvolumes padrao, montagem de um subvolume com as opcoes
//! esperadas (compressao zstd:1 opcional) e deteccao best-effort de suporte a
//! swapfile. Nenhum comando passa por shell; tudo usa `std::process::Command`
//! com argumentos separados.

use std::path::Path;
use std::process::Command;

/// Subvolumes padrao do Roseus e seus pontos de montagem relativos a raiz.
pub const SUBVOLS: &[(&str, &str)] = &[
    ("@", "/"),
    ("@home", "/home"),
    ("@cache", "/var/cache"),
    ("@log", "/var/log"),
    // Dados de containers e máquinas virtuais não são "o sistema": ficam fora
    // do @ para que voltar uma atualização não apague um banco de dados que
    // roda no Docker nem o disco de uma VM.
    ("@docker", "/var/lib/docker"),
    ("@libvirt", "/var/lib/libvirt/images"),
];

/// Subvolume opcional para swapfile (swap em arquivo exige subvolume proprio
/// com no-cow; criado sob demanda por `create_swap_subvolume`).
pub const SWAP_SUBVOL: &str = "@swap";

/// Executa `btrfs` com argumentos separados, sem shell.
fn run_btrfs(args: &[&str]) -> Result<String, String> {
    let output = Command::new("btrfs")
        .args(args)
        .output()
        .map_err(|e| format!("falha ao executar btrfs: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if output.status.success() {
        Ok(stdout)
    } else {
        let detail = if !stderr.is_empty() {
            stderr
        } else if !stdout.is_empty() {
            stdout
        } else {
            format!("codigo de saida {:?}", output.status.code())
        };
        Err(format!("btrfs {} falhou: {detail}", args.join(" ")))
    }
}

/// Verifica se `path` ja e um subvolume btrfs.
fn is_subvolume(path: &str) -> bool {
    Command::new("btrfs")
        .args(["subvolume", "show", path])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Cria um subvolume em `top_level_mount` + `name`. Se ja existir como
/// subvolume btrfs, considera sucesso.
fn create_one(top_level_mount: &str, name: &str) -> Result<(), String> {
    if top_level_mount.trim().is_empty() {
        return Err("ponto de montagem btrfs vazio".to_string());
    }
    if name.trim().is_empty() || name.contains('/') {
        return Err(format!("nome de subvolume btrfs invalido: {name:?}"));
    }

    let path = Path::new(top_level_mount).join(name);
    let path = path.to_string_lossy();

    let path: &str = path.as_ref();
    match run_btrfs(&["subvolume", "create", path]) {
        Ok(_) => Ok(()),
        Err(err) => {
            if is_subvolume(path) {
                Ok(())
            } else {
                Err(err)
            }
        }
    }
}

/// Cria os subvolumes padrao (`SUBVOLS`) dentro do
/// top-level btrfs montado em `top_level_mount`. Subvolumes ja existentes sao
/// ignorados; qualquer outra falha retorna erro.
pub fn create_subvolumes(top_level_mount: &str) -> Result<(), String> {
    for (name, _mount_point) in SUBVOLS {
        create_one(top_level_mount, *name)?;
    }
    Ok(())
}

/// Cria o subvolume opcional `@swap` (para swapfile em btrfs).
pub fn create_swap_subvolume(top_level_mount: &str) -> Result<(), String> {
    create_one(top_level_mount, SWAP_SUBVOL)
}

/// Opcoes de montagem para um subvolume btrfs.
///
/// `compress` adiciona `compress=zstd:1`; `noatime` e sempre incluido.
pub fn mount_options_for(subvolume: &str, compress: bool) -> String {
    if compress {
        format!("subvol={subvolume},compress=zstd:1,noatime")
    } else {
        format!("subvol={subvolume},noatime")
    }
}

/// Monta um subvolume btrfs de `device` em `target`.
///
/// Usa `mount -t btrfs -o <opcoes> device target`, sem shell. `compress`
/// controla `compress=zstd:1`.
pub fn mount_btrfs_subvolume(
    device: &str,
    target: &str,
    subvolume: &str,
    compress: bool,
) -> Result<(), String> {
    if device.trim().is_empty() {
        return Err("dispositivo btrfs vazio".to_string());
    }
    if target.trim().is_empty() {
        return Err("destino de montagem btrfs vazio".to_string());
    }
    if subvolume.trim().is_empty()
        || subvolume.contains(',')
        || subvolume.chars().any(char::is_whitespace)
    {
        return Err(format!("subvolume btrfs invalido: {subvolume:?}"));
    }

    let options = mount_options_for(subvolume, compress);
    let output = Command::new("mount")
        .args(["-t", "btrfs", "-o", options.as_str(), device, target])
        .output()
        .map_err(|e| format!("falha ao executar mount: {e}"))?;

    if output.status.success() {
        Ok(())
    } else {
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let detail = if !stderr.is_empty() {
            stderr
        } else if !stdout.is_empty() {
            stdout
        } else {
            format!("codigo de saida {:?}", output.status.code())
        };
        Err(format!(
            "mount btrfs de {device} em {target} (subvol={subvolume}) falhou: {detail}"
        ))
    }
}

/// Detecta best-effort se o kernel tem suporte a btrfs (e, portanto, o
/// swapfile em subvolume btrfs pode ser tentado). Le `/proc/filesystems`;
/// retorna `false` se nao for possivel ler ou se btrfs nao estiver listado.
pub fn btrfs_swapfile_supported() -> bool {
    match std::fs::read_to_string("/proc/filesystems") {
        Ok(contents) => contents
            .lines()
            .any(|line| line.split_whitespace().last() == Some("btrfs")),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subvols_padrao_e_pontos_de_montagem() {
        assert_eq!(SUBVOLS.len(), 6);
        assert_eq!(SUBVOLS[0], ("@", "/"));
        assert_eq!(SUBVOLS[1], ("@home", "/home"));
        assert_eq!(SUBVOLS[2], ("@cache", "/var/cache"));
        assert_eq!(SUBVOLS[3], ("@log", "/var/log"));
        assert_eq!(SUBVOLS[4], ("@docker", "/var/lib/docker"));
        assert_eq!(SUBVOLS[5], ("@libvirt", "/var/lib/libvirt/images"));
    }

    #[test]
    fn subvols_nao_tem_nomes_ou_pontos_vazios_ou_duplicados() {
        for (name, mount_point) in SUBVOLS {
            assert!(!name.is_empty());
            assert!(!mount_point.is_empty());
            assert!(mount_point.starts_with('/'));
            assert!(!name.contains('/'));
        }
        let mut names: Vec<&str> = SUBVOLS.iter().map(|(n, _)| *n).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), SUBVOLS.len());
    }

    #[test]
    fn swap_subvol_nome_esperado() {
        assert_eq!(SWAP_SUBVOL, "@swap");
    }

    #[test]
    fn opcoes_de_montagem_com_compressao() {
        assert_eq!(
            mount_options_for("@", true),
            "subvol=@,compress=zstd:1,noatime"
        );
        assert_eq!(
            mount_options_for("@home", true),
            "subvol=@home,compress=zstd:1,noatime"
        );
    }

    #[test]
    fn opcoes_de_montagem_sem_compressao() {
        assert_eq!(mount_options_for("@", false), "subvol=@,noatime");
        assert_eq!(mount_options_for("@cache", false), "subvol=@cache,noatime");
        assert_eq!(mount_options_for("@log", false), "subvol=@log,noatime");
    }

    #[test]
    fn opcoes_de_montagem_sempre_tem_subvol_e_noatime() {
        for (name, _) in SUBVOLS {
            let name = *name;
            for compress in [true, false] {
                let opts = mount_options_for(name, compress);
                assert!(opts.contains(&format!("subvol={name}")));
                assert!(opts.contains("noatime"));
                assert_eq!(opts.contains("compress=zstd:1"), compress);
            }
        }
    }

    #[test]
    fn swapfile_supported_nao_panica() {
        // Depende do ambiente; apenas garante que a funcao e total.
        let _ = btrfs_swapfile_supported();
    }

    #[test]
    fn montagem_rejeita_argumentos_invalidos() {
        assert!(mount_btrfs_subvolume("", "/target", "@", false).is_err());
        assert!(mount_btrfs_subvolume("/dev/sda2", "", "@", false).is_err());
        assert!(mount_btrfs_subvolume("/dev/sda2", "/target", "", false).is_err());
        assert!(mount_btrfs_subvolume("/dev/sda2", "/target", "@,compress", false).is_err());
        assert!(create_subvolumes("   ").is_err());
    }
}
