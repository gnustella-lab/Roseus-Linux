//! LVM sobre uma particao ou mapper (ex.: particao LUKS aberta).
//!
//! Cria PV, VG e um unico LV de raiz consumindo todo o espaco livre do VG.
//! Todos os comandos externos usam `std::process::Command` com argumentos
//! separados; nunca ha shell intermediario. Nenhuma senha e usada aqui.

use std::path::Path;
use std::process::{Command, Stdio};

/// Nome do volume group criado pelo instalador.
pub const VG_NAME: &str = "roseus";
/// Nome do volume logico de raiz.
pub const LV_NAME: &str = "root";

const MAPPER_PATH: &str = "/dev/mapper/roseus-root";
const VG_DEVICE_PATH: &str = "/dev/roseus/root";

/// Caminho canonico do dispositivo do LV de raiz.
pub fn lvm_device_path() -> String {
    format!("/dev/mapper/{VG_NAME}-{LV_NAME}")
}

/// Verifica se pvcreate, vgcreate e lvcreate estao disponiveis no PATH
/// (incluindo diretorios administrativos usuais, que podem faltar no PATH
/// minimo de um ambiente pkexec).
pub fn validate_lvm_available() -> Result<(), String> {
    for tool in ["pvcreate", "vgcreate", "lvcreate"] {
        if find_executable(tool).is_none() {
            return Err(format!(
                "ferramenta LVM nao encontrada: {tool} (instale o pacote lvm2)"
            ));
        }
    }
    Ok(())
}

/// Cria PV em `device`, VG `roseus` e LV `root` com 100% do espaco livre.
///
/// Retorna o caminho do dispositivo do LV (preferindo `/dev/mapper/roseus-root`
/// e aceitando `/dev/roseus/root` quando o primeiro ainda nao existe).
/// Em caso de falha, tenta remover o que ja foi criado (best effort).
pub fn create_lvm(device: &str) -> Result<String, String> {
    validate_device_path(device)?;

    if let Err(err) = run_command("pvcreate", &["-ff", "-y", device]) {
        return Err(format!("falha ao criar volume fisico LVM em {device}: {err}"));
    }

    if let Err(err) = run_command("vgcreate", &[VG_NAME, device]) {
        let _ = run_command("pvremove", &["-ff", "-y", device]);
        return Err(format!(
            "falha ao criar volume group {VG_NAME} em {device}: {err}"
        ));
    }

    if let Err(err) = run_command(
        "lvcreate",
        &["-y", "-l", "100%FREE", "-n", LV_NAME, VG_NAME],
    ) {
        let _ = run_command("vgremove", &["-ff", "-y", VG_NAME]);
        let _ = run_command("pvremove", &["-ff", "-y", device]);
        return Err(format!(
            "falha ao criar volume logico {LV_NAME} em {VG_NAME}: {err}"
        ));
    }

    match resolve_created_device(
        Path::new(MAPPER_PATH).exists(),
        Path::new(VG_DEVICE_PATH).exists(),
    ) {
        Some(path) => Ok(path.to_string()),
        None => {
            let _ = run_command("vgremove", &["-ff", "-y", VG_NAME]);
            let _ = run_command("pvremove", &["-ff", "-y", device]);
            Err(format!(
                "volume logico criado, mas nenhum dispositivo LVM foi encontrado ({MAPPER_PATH} ou {VG_DEVICE_PATH})"
            ))
        }
    }
}

/// Remove o VG `roseus` (e o LV de raiz junto). Best effort: usado em limpeza,
/// entao nao falha se o VG ja nao existir.
pub fn remove_lvm() -> Result<(), String> {
    match run_command("vgremove", &["-ff", "-y", VG_NAME]) {
        Ok(_) => Ok(()),
        Err(err) => {
            // Se o VG nao existe mais (ou nunca existiu), considera limpo.
            let still_present = Path::new("/dev").join(VG_NAME).exists()
                || Path::new(MAPPER_PATH).exists()
                || Path::new(VG_DEVICE_PATH).exists();
            if still_present {
                Err(err)
            } else {
                Ok(())
            }
        }
    }
}

fn validate_device_path(device: &str) -> Result<(), String> {
    if device.is_empty() {
        return Err("dispositivo LVM vazio".to_string());
    }
    if !device.starts_with("/dev/") {
        return Err(format!(
            "dispositivo LVM invalido (esperado caminho em /dev/): {device}"
        ));
    }
    if device.chars().any(|c| c.is_whitespace() || c == '\0') {
        return Err(format!("dispositivo LVM contem caracteres invalidos: {device}"));
    }
    Ok(())
}

fn resolve_created_device(mapper_exists: bool, vg_path_exists: bool) -> Option<&'static str> {
    if mapper_exists {
        Some(MAPPER_PATH)
    } else if vg_path_exists {
        Some(VG_DEVICE_PATH)
    } else {
        None
    }
}

fn find_executable(tool: &str) -> Option<std::path::PathBuf> {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    if let Some(path) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path));
    }
    for extra in ["/usr/sbin", "/sbin", "/usr/bin", "/bin"] {
        let dir = std::path::PathBuf::from(extra);
        if !dirs.contains(&dir) {
            dirs.push(dir);
        }
    }
    dirs.into_iter()
        .map(|dir| dir.join(tool))
        .find(|candidate| is_executable_file(candidate))
}

fn is_executable_file(path: &Path) -> bool {
    let meta = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(_) => return false,
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn run_command(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|err| format!("nao foi possivel executar {program}: {err}"))?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let detail = if !stderr.is_empty() {
            stderr
        } else if !stdout.is_empty() {
            stdout
        } else {
            format!("codigo de saida {:?}", output.status.code())
        };
        Err(format!(
            "{program} {} falhou: {detail}",
            args.join(" ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_contract() {
        assert_eq!(VG_NAME, "roseus");
        assert_eq!(LV_NAME, "root");
    }

    #[test]
    fn device_path_uses_mapper_name() {
        assert_eq!(lvm_device_path(), "/dev/mapper/roseus-root");
        assert_eq!(lvm_device_path(), format!("/dev/mapper/{VG_NAME}-{LV_NAME}"));
    }

    #[test]
    fn resolve_prefers_mapper_then_vg_path() {
        assert_eq!(
            resolve_created_device(true, true),
            Some("/dev/mapper/roseus-root")
        );
        assert_eq!(
            resolve_created_device(true, false),
            Some("/dev/mapper/roseus-root")
        );
        assert_eq!(
            resolve_created_device(false, true),
            Some("/dev/roseus/root")
        );
        assert_eq!(resolve_created_device(false, false), None);
    }

    #[test]
    fn device_validation_rejects_unsafe_or_invalid_paths() {
        assert!(validate_device_path("/dev/mapper/cryptroot").is_ok());
        assert!(validate_device_path("/dev/sda3").is_ok());
        assert!(validate_device_path("").is_err());
        assert!(validate_device_path("sda3").is_err());
        assert!(validate_device_path("/dev/sda 3").is_err());
        assert!(validate_device_path("/dev/sda3\n").is_err());
    }
}
