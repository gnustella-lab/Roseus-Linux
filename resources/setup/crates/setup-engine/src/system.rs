//! Configuração do sistema instalado: machine-id, display manager, rede e sessão.
//!
//! Todas as escritas acontecem sob o diretório do sistema instalado (target),
//! usando os helpers de `configure` que não seguem symlinks. O autologin do
//! LightDM é explicitamente desativado.

use std::fs;
use std::os::unix::fs::{symlink, DirBuilderExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};

use setup_plan::InstallPlan;

use crate::configure::write_file;

const MACHINE_ID_PATH: &str = "/proc/sys/kernel/random/uuid";
const LIGHTDM_UNIT_LIB: &str = "lib/systemd/system/lightdm.service";
const LIGHTDM_UNIT_USR_LIB: &str = "usr/lib/systemd/system/lightdm.service";
const NETWORK_SOURCE_DIR: &str = "/etc/NetworkManager/system-connections";
const NETWORK_TARGET_DIR: &str = "/etc/NetworkManager/system-connections";

/// Aplica as configurações de sistema do target: machine-id, LightDM
/// (com autologin desativado) e perfis de rede do host, quando existirem.
pub fn apply_system(
    target: &Path,
    plan: &InstallPlan,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    log(format!(
        "Configurando o sistema instalado (hostname: {})",
        plan.hostname
    ));

    apply_machine_id(target, log)?;
    display_manager_link(target)?;
    log("LightDM configurado sem autologin".to_string());
    copy_network_config(target, log)?;

    Ok(())
}

/// Normaliza um machine-id: remove hífens e quebras de linha, valida que o
/// resultado tem exatamente 32 dígitos hexadecimais e devolve em minúsculas.
pub fn normalize_machine_id(input: &str) -> Result<String, String> {
    let mut normalized = String::with_capacity(32);
    for ch in input.chars() {
        match ch {
            '-' | '\n' | '\r' => continue,
            c if c.is_ascii_hexdigit() => normalized.push(c.to_ascii_lowercase()),
            other => {
                return Err(format!(
                    "machine-id inválido: caractere inesperado U+{:04X}",
                    other as u32
                ));
            }
        }
    }

    if normalized.len() != 32 {
        return Err(format!(
            "machine-id inválido: esperados 32 dígitos hexadecimais, obtidos {}",
            normalized.len()
        ));
    }

    Ok(normalized)
}

/// Configura o display manager LightDM no target: define o executável padrão,
/// cria o symlink `display-manager.service` para o unit encontrado no target e
/// grava um drop-in que desativa autologin.
pub fn display_manager_link(target: &Path) -> Result<(), String> {
    let unit_relative = if target_regular_file_exists(target, LIGHTDM_UNIT_LIB) {
        LIGHTDM_UNIT_LIB
    } else if target_regular_file_exists(target, LIGHTDM_UNIT_USR_LIB) {
        LIGHTDM_UNIT_USR_LIB
    } else {
        return Err(format!(
            "Não foi possível configurar o display manager: nenhum unit do LightDM encontrado no target (esperado /{} ou /{})",
            LIGHTDM_UNIT_LIB, LIGHTDM_UNIT_USR_LIB
        ));
    };

    ensure_target_dir(target, "/etc/X11", 0o755)?;
    write_file(
        target,
        "etc/X11/default-display-manager",
        "/usr/sbin/lightdm\n",
        Some(0o644),
    )?;

    ensure_target_dir(target, "/etc/systemd/system", 0o755)?;
    ensure_target_dir(target, "/etc/lightdm/lightdm.conf.d", 0o755)?;
    write_file(
        target,
        "etc/lightdm/lightdm.conf.d/90-roseus-setup.conf",
        "[Seat:*]\nautologin-user=\n",
        Some(0o644),
    )?;

    let link_path = target.join("etc/systemd/system/display-manager.service");
    remove_existing_entry(&link_path, "display-manager.service")?;

    let link_target = format!("/{unit_relative}");
    symlink(&link_target, &link_path).map_err(|error| {
        format!(
            "Não foi possível criar o symlink '{}' -> '{}': {error}",
            link_path.display(),
            link_target
        )
    })?;

    Ok(())
}

/// Copia os perfis regulares de `/etc/NetworkManager/system-connections` do
/// host para o target, com permissão 0600, em diretório 0700. Symlinks e
/// outras entradas não regulares são ignoradas. A ausência do diretório de
/// origem não é erro.
pub fn copy_network_config(
    target: &Path,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    let source = Path::new(NETWORK_SOURCE_DIR);
    let source_meta = match fs::symlink_metadata(source) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            log("sem perfis de rede para copiar".to_string());
            return Ok(());
        }
        Err(error) => {
            return Err(format!(
                "Não foi possível inspecionar '{}': {error}",
                NETWORK_SOURCE_DIR
            ));
        }
    };

    if source_meta.file_type().is_symlink() || !source_meta.is_dir() {
        return Err(format!(
            "'{}' não é um diretório regular; cópia de perfis de rede abortada",
            NETWORK_SOURCE_DIR
        ));
    }

    let mut files: Vec<(String, PathBuf)> = Vec::new();
    let entries = fs::read_dir(source).map_err(|error| {
        format!(
            "Não foi possível listar '{}': {error}",
            NETWORK_SOURCE_DIR
        )
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            format!(
                "Não foi possível ler uma entrada de '{}': {error}",
                NETWORK_SOURCE_DIR
            )
        })?;
        let file_type = entry.file_type().map_err(|error| {
            format!(
                "Não foi possível inspecionar '{}': {error}",
                entry.path().display()
            )
        })?;
        if !file_type.is_file() {
            log(format!(
                "Ignorando entrada não regular em NetworkManager: {:?}",
                entry.file_name()
            ));
            continue;
        }
        let name = match entry.file_name().into_string() {
            Ok(name) if !name.is_empty() && name != "." && name != ".." => name,
            _ => {
                log(format!(
                    "Ignorando perfil de rede com nome inválido: {:?}",
                    entry.file_name()
                ));
                continue;
            }
        };
        files.push((name, entry.path()));
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));

    ensure_target_dir(target, NETWORK_TARGET_DIR, 0o700)?;
    let target_dir = target.join("etc/NetworkManager/system-connections");
    fs::set_permissions(&target_dir, fs::Permissions::from_mode(0o700)).map_err(|error| {
        format!(
            "Não foi possível ajustar as permissões de '{}': {error}",
            target_dir.display()
        )
    })?;

    if files.is_empty() {
        log("sem perfis de rede para copiar".to_string());
        return Ok(());
    }

    for (name, source_path) in files {
        let content = fs::read_to_string(&source_path).map_err(|error| {
            format!(
                "Não foi possível ler o perfil de rede '{}': {error}",
                source_path.display()
            )
        })?;
        let relative = format!("{NETWORK_TARGET_DIR}/{name}");
        let destination = target.join("etc/NetworkManager/system-connections").join(&name);
        if let Ok(meta) = fs::symlink_metadata(&destination) {
            if meta.file_type().is_symlink() || meta.is_dir() {
                return Err(format!(
                    "Destino inesperado para o perfil de rede '{}': não é arquivo regular",
                    destination.display()
                ));
            }
        }
        write_file(target, &relative, &content, Some(0o600))?;
        log(format!("Perfil de rede copiado: {}", name.escape_default()));
    }

    Ok(())
}

fn apply_machine_id(target: &Path, log: &mut dyn FnMut(String)) -> Result<(), String> {
    let raw = fs::read_to_string(MACHINE_ID_PATH).map_err(|error| {
        format!(
            "Não foi possível ler a identidade da máquina em '{MACHINE_ID_PATH}': {error}"
        )
    })?;
    let machine_id = normalize_machine_id(&raw)?;

    ensure_target_dir(target, "/etc", 0o755)?;
    write_file(
        target,
        "etc/machine-id",
        &format!("{machine_id}\n"),
        Some(0o644),
    )?;

    ensure_target_dir(target, "/var/lib/dbus", 0o755)?;
    let dbus_link = target.join("var/lib/dbus/machine-id");
    remove_existing_entry(&dbus_link, "/var/lib/dbus/machine-id")?;
    symlink("/etc/machine-id", &dbus_link).map_err(|error| {
        format!(
            "Não foi possível criar o symlink '{}' -> '/etc/machine-id': {error}",
            dbus_link.display()
        )
    })?;

    log(format!("machine-id configurado: {machine_id}"));
    Ok(())
}

/// Cria um diretório sob o target verificando cada componente com
/// `symlink_metadata`, sem seguir symlinks. Componentes existentes precisam
/// ser diretórios reais.
fn ensure_target_dir(target: &Path, relative: &str, mode: u32) -> Result<(), String> {
    let target_meta = fs::symlink_metadata(target).map_err(|error| {
        format!(
            "Não foi possível inspecionar o diretório do sistema '{}': {error}",
            target.display()
        )
    })?;
    if target_meta.file_type().is_symlink() || !target_meta.is_dir() {
        return Err(format!(
            "O destino '{}' não é um diretório regular",
            target.display()
        ));
    }

    let mut current = target.to_path_buf();
    for component in Path::new(relative).components() {
        let name = match component {
            Component::RootDir | Component::CurDir => continue,
            Component::Normal(name) => name,
            Component::ParentDir | Component::Prefix(_) => {
                return Err(format!(
                    "Caminho de diretório inválido no target: '{relative}'"
                ));
            }
        };
        current.push(name);

        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    return Err(format!(
                        "Recusado seguir symlink no caminho '{}'",
                        current.display()
                    ));
                }
                if !meta.is_dir() {
                    return Err(format!(
                        "'{}' existe, mas não é um diretório",
                        current.display()
                    ));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                fs::DirBuilder::new()
                    .mode(mode)
                    .create(&current)
                    .map_err(|error| {
                        format!(
                            "Não foi possível criar o diretório '{}': {error}",
                            current.display()
                        )
                    })?;
                fs::set_permissions(&current, fs::Permissions::from_mode(mode)).map_err(
                    |error| {
                        format!(
                            "Não foi possível ajustar as permissões de '{}': {error}",
                            current.display()
                        )
                    },
                )?;
            }
            Err(error) => {
                return Err(format!(
                    "Não foi possível inspecionar '{}': {error}",
                    current.display()
                ));
            }
        }
    }

    Ok(())
}

/// Remove um arquivo ou symlink existente no destino de um novo symlink.
/// Diretórios reais são recusados para não remover conteúdo inesperado.
fn remove_existing_entry(path: &Path, label: &str) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            if meta.is_dir() && !meta.file_type().is_symlink() {
                return Err(format!(
                    "Não foi possível substituir '{label}': '{}' é um diretório",
                    path.display()
                ));
            }
            fs::remove_file(path).map_err(|error| {
                format!(
                    "Não foi possível remover '{label}' existente em '{}': {error}",
                    path.display()
                )
            })
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "Não foi possível inspecionar '{label}' em '{}': {error}",
            path.display()
        )),
    }
}

/// Verifica se um arquivo regular existe sob o target sem atravessar symlinks
/// em nenhum componente. Assim um symlink absoluto do target (por exemplo
/// `/lib -> /usr/lib`) nunca consulta o sistema live por engano; o caminho
/// equivalente em `/usr/lib` é testado separadamente.
fn target_regular_file_exists(target: &Path, relative: &str) -> bool {
    let mut current = target.to_path_buf();
    let components: Vec<_> = Path::new(relative)
        .components()
        .filter_map(|component| match component {
            Component::Normal(name) => Some(name.to_os_string()),
            _ => None,
        })
        .collect();
    if components.is_empty() {
        return false;
    }

    for (index, name) in components.iter().enumerate() {
        current.push(name);
        let meta = match fs::symlink_metadata(&current) {
            Ok(meta) => meta,
            Err(_) => return false,
        };
        if meta.file_type().is_symlink() {
            return false;
        }
        if index + 1 == components.len() {
            return meta.is_file();
        }
        if !meta.is_dir() {
            return false;
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_TEMP: AtomicUsize = AtomicUsize::new(0);

    struct TempTarget {
        path: PathBuf,
    }

    impl TempTarget {
        fn new(label: &str) -> Self {
            let unique = NEXT_TEMP.fetch_add(1, Ordering::SeqCst);
            let path = std::env::temp_dir().join(format!(
                "roseus-system-{label}-{}-{unique}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("criar diretório temporário de teste");
            Self { path }
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempTarget {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn write_dummy_unit(target: &Path, relative: &str) {
        let path = target.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("criar diretório do unit dummy");
        }
        fs::write(&path, "[Unit]\nDescription=LightDM dummy\n").expect("gravar unit dummy");
    }

    #[test]
    fn normalize_machine_id_aceita_uuid_com_hifens_e_quebras() {
        let out = normalize_machine_id("550E8400-E29B-41D4-A716-446655440000\n")
            .expect("uuid válido");
        assert_eq!(out, "550e8400e29b41d4a716446655440000");
        assert_eq!(out.len(), 32);
        assert!(out.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn normalize_machine_id_remove_hifens_e_crlf() {
        assert_eq!(
            normalize_machine_id("0123456789abcdef0123456789abcdef\r\n").unwrap(),
            "0123456789abcdef0123456789abcdef"
        );
        assert_eq!(
            normalize_machine_id("01234567-89ab-cdef-0123-456789abcdef").unwrap(),
            "0123456789abcdef0123456789abcdef"
        );
    }

    #[test]
    fn normalize_machine_id_rejeita_tamanho_errado() {
        assert!(normalize_machine_id("").is_err());
        assert!(normalize_machine_id("0123456789abcdef").is_err());
        assert!(normalize_machine_id("0123456789abcdef0123456789abcdef0").is_err());
        assert!(normalize_machine_id("01234567-89ab-cdef-0123-456789abcde").is_err());
    }

    #[test]
    fn normalize_machine_id_rejeita_caracteres_invalidos() {
        assert!(normalize_machine_id("zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz").is_err());
        assert!(normalize_machine_id("01234567 89ab cdef 0123 456789abcdef").is_err());
        assert!(normalize_machine_id("01234567-89ab-cdef-0123-456789abcde\0").is_err());
        assert!(normalize_machine_id("01234567/89ab-cdef-0123-456789abcdef").is_err());
    }

    #[test]
    fn display_manager_link_usa_lib_e_grava_arquivos() {
        let temp = TempTarget::new("lightdm-lib");
        let target = temp.path();
        write_dummy_unit(target, LIGHTDM_UNIT_LIB);

        // Symlink antigo deve ser substituído.
        let systemd_dir = target.join("etc/systemd/system");
        fs::create_dir_all(&systemd_dir).unwrap();
        symlink("/algum/outro.service", systemd_dir.join("display-manager.service")).unwrap();

        display_manager_link(target).expect("configurar LightDM");

        let default_dm = fs::read_to_string(target.join("etc/X11/default-display-manager")).unwrap();
        assert_eq!(default_dm, "/usr/sbin/lightdm\n");

        let drop_in = fs::read_to_string(
            target.join("etc/lightdm/lightdm.conf.d/90-roseus-setup.conf"),
        )
        .unwrap();
        assert_eq!(drop_in, "[Seat:*]\nautologin-user=\n");

        let link = target.join("etc/systemd/system/display-manager.service");
        let meta = fs::symlink_metadata(&link).unwrap();
        assert!(meta.file_type().is_symlink());
        assert_eq!(
            fs::read_link(&link).unwrap(),
            PathBuf::from("/lib/systemd/system/lightdm.service")
        );

        let mode = fs::metadata(&default_dm_path(target))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o644);
    }

    #[test]
    fn display_manager_link_usa_usr_lib_como_fallback() {
        let temp = TempTarget::new("lightdm-usr-lib");
        let target = temp.path();
        write_dummy_unit(target, LIGHTDM_UNIT_USR_LIB);

        display_manager_link(target).expect("configurar LightDM com fallback usr/lib");

        let link = target.join("etc/systemd/system/display-manager.service");
        assert_eq!(
            fs::read_link(&link).unwrap(),
            PathBuf::from("/usr/lib/systemd/system/lightdm.service")
        );
    }

    #[test]
    fn display_manager_link_falha_sem_unit_do_lightdm() {
        let temp = TempTarget::new("lightdm-ausente");
        let target = temp.path();

        let err = display_manager_link(target).expect_err("deve falhar sem unit");
        assert!(err.contains("LightDM"), "erro inesperado: {err}");
        assert!(
            fs::symlink_metadata(target.join("etc/systemd/system/display-manager.service")).is_err()
        );
    }

    fn default_dm_path(target: &Path) -> PathBuf {
        target.join("etc/X11/default-display-manager")
    }
}
