//! Instalação do GRUB (BIOS e UEFI) e preparação do tema visual.
//!
//! Todas as ferramentas externas rodam dentro do chroot do sistema alvo por
//! meio de [`crate::configure::run_in_chroot`], com argumentos explícitos e
//! sem shell. Escritas no alvo acontecem sob o diretório montado, verificando
//! cada componente contra symlink e recusando seguir links plantados no
//! sistema instalado.
//!
//! Secure Boot/MOK não é configurado por este módulo.

use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

#[cfg(target_os = "linux")]
use std::os::unix::fs::OpenOptionsExt;

use setup_plan::{Firmware, InstallMode, InstallPlan};

use crate::configure::{run_in_chroot, run_in_chroot_env};
use crate::storage::{MountedTarget, TARGET};

#[cfg(target_os = "linux")]
const O_NOFOLLOW: i32 = 0o400000;

/// Caminho do wallpaper dentro do sistema alvo.
pub const GRUB_THEME_SOURCE: &str = "usr/share/backgrounds/roseus/roseus-wallpaper.png";
/// Caminho do wallpaper copiado para o tema do GRUB.
pub const GRUB_THEME_DEST: &str = "boot/grub/roseus-wallpaper.png";
/// Binário do grub-install no sistema alvo.
const GRUB_INSTALL: &str = "/usr/sbin/grub-install";
/// Binário do grub-mkconfig no sistema alvo.
const GRUB_MKCONFIG: &str = "/usr/sbin/grub-mkconfig";
/// Configuração gerada do GRUB.
const GRUB_CFG: &str = "/boot/grub/grub.cfg";
/// Arquivo de configuração do GRUB no sistema alvo.
const GRUB_DEFAULT: &str = "etc/default/grub";

/// Valida o caminho do alvo antes de qualquer operação.
fn validate_target(target: &Path) -> Result<(), String> {
    if target.as_os_str().is_empty() || !target.is_absolute() {
        return Err(format!(
            "Diretório alvo inválido '{}': informe um caminho absoluto.",
            target.display()
        ));
    }
    match fs::symlink_metadata(target) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(format!(
                    "O destino '{}' não é um diretório real.",
                    target.display()
                ));
            }
            Ok(())
        }
        Err(err) => Err(format!(
            "Não foi possível inspecionar o diretório do sistema '{}': {err}",
            target.display()
        )),
    }
}

fn target_label(target: &Path) -> String {
    if target == Path::new(TARGET) {
        TARGET.to_string()
    } else {
        target.display().to_string()
    }
}

fn relative_components(relative: &str) -> Result<Vec<String>, String> {
    let path = Path::new(relative);
    if relative.is_empty() || path.is_absolute() {
        return Err(format!("Caminho relativo inválido no alvo: '{relative}'."));
    }
    let mut components: Vec<String> = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(name) => {
                let value = name
                    .to_str()
                    .ok_or_else(|| format!("Caminho no alvo não é UTF-8 válido: '{relative}'."))?;
                if value.is_empty() || value == "." || value == ".." {
                    return Err(format!("Caminho relativo inválido no alvo: '{relative}'."));
                }
                components.push(value.to_string());
            }
            Component::CurDir => {}
            Component::RootDir | Component::ParentDir | Component::Prefix(_) => {
                return Err(format!("Caminho relativo inválido no alvo: '{relative}'."));
            }
        }
    }
    if components.is_empty() {
        return Err(format!("Caminho relativo vazio no alvo: '{relative}'."));
    }
    Ok(components)
}

/// Procura um arquivo regular sob o alvo sem atravessar symlinks em nenhum
/// componente. Retorna `Ok(None)` quando algum componente não existe.
fn find_regular_file(target: &Path, relative: &str) -> Result<Option<PathBuf>, String> {
    let components = relative_components(relative)?;
    let mut current = target.to_path_buf();
    for (index, name) in components.iter().enumerate() {
        current.push(name);
        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    return Err(format!(
                        "Recusado seguir symlink no caminho '{}'.",
                        current.display()
                    ));
                }
                if index + 1 == components.len() {
                    if meta.is_file() {
                        return Ok(Some(current));
                    }
                    return Err(format!(
                        "'{}' existe, mas não é um arquivo regular.",
                        current.display()
                    ));
                }
                if !meta.is_dir() {
                    return Err(format!(
                        "'{}' existe, mas não é um diretório.",
                        current.display()
                    ));
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => {
                return Err(format!(
                    "Não foi possível inspecionar '{}': {err}",
                    current.display()
                ));
            }
        }
    }
    Ok(None)
}

/// Grava um arquivo sob o alvo criando os diretórios intermediários sem
/// seguir symlinks. Se `mode` for informado, aplica a permissão final.
fn write_target_file(
    target: &Path,
    relative: &str,
    data: &[u8],
    mode: Option<u32>,
) -> Result<PathBuf, String> {
    let components = relative_components(relative)?;
    let parent = &components[..components.len() - 1];
    if !parent.is_empty() {
        let refs: Vec<&str> = parent.iter().map(String::as_str).collect();
        crate::mounts::ensure_dir_under(target, &refs)?;
    }

    let mut destination = target.to_path_buf();
    for component in &components {
        destination.push(component);
    }

    match fs::symlink_metadata(&destination) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_file() {
                return Err(format!(
                    "Destino '{}' existe, mas não é um arquivo regular.",
                    destination.display()
                ));
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => {
            return Err(format!(
                "Não foi possível inspecionar o destino '{}': {err}",
                destination.display()
            ));
        }
    }

    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(target_os = "linux")]
    {
        options.custom_flags(O_NOFOLLOW);
    }
    let mut file = options.open(&destination).map_err(|err| {
        format!(
            "Não foi possível abrir '{}' para escrita: {err}",
            destination.display()
        )
    })?;
    let meta = file.metadata().map_err(|err| {
        format!(
            "Não foi possível verificar '{}': {err}",
            destination.display()
        )
    })?;
    if !meta.is_file() {
        return Err(format!(
            "'{}' não é um arquivo regular.",
            destination.display()
        ));
    }
    file.write_all(data).map_err(|err| {
        format!(
            "Não foi possível gravar '{}': {err}",
            destination.display()
        )
    })?;
    file.flush().map_err(|err| {
        format!(
            "Não foi possível finalizar a gravação de '{}': {err}",
            destination.display()
        )
    })?;

    if let Some(mode) = mode {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&destination, fs::Permissions::from_mode(mode)).map_err(|err| {
                format!(
                    "Não foi possível ajustar as permissões de '{}': {err}",
                    destination.display()
                )
            })?;
        }
        #[cfg(not(unix))]
        let _ = mode;
    }

    Ok(destination)
}

fn log_output(output: &str, log: &mut dyn FnMut(String)) {
    for line in output.lines() {
        let trimmed = line.trim_end_matches(|c| c == '\r' || c == '\n');
        if !trimmed.trim().is_empty() {
            log(trimmed.to_string());
        }
    }
}

fn validate_disk_path(path: &str) -> Result<(), String> {
    if path.is_empty()
        || path != path.trim()
        || !path.starts_with("/dev/")
        || path.len() <= "/dev/".len()
    {
        return Err(format!(
            "Dispositivo de disco inválido para o GRUB BIOS: '{}'.",
            path.escape_default()
        ));
    }
    if path.contains("..") || path.contains("//") {
        return Err(format!(
            "Dispositivo de disco inválido para o GRUB BIOS: '{}'.",
            path.escape_default()
        ));
    }
    if !path
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | ':' | '+' | '@'))
    {
        return Err(format!(
            "Dispositivo de disco contém caracteres inválidos: '{}'.",
            path.escape_default()
        ));
    }
    Ok(())
}

/// Monta os argumentos do `grub-install` conforme o firmware do plano.
///
/// UEFI instala em `/boot/efi` com id `debian`; BIOS instala na tabela do
/// disco informado no plano. O caminho do disco entra como argumento separado,
/// nunca interpretado por shell.
pub fn grub_install_args(plan: &InstallPlan) -> Result<Vec<String>, String> {
    match plan.firmware {
        Firmware::Uefi => {
            let mut args = vec![
                "--target=x86_64-efi".to_string(),
                "--efi-directory=/boot/efi".to_string(),
                "--bootloader-id=debian".to_string(),
            ];
            // Grava também EFI/BOOT/BOOTX64.EFI com o shim (Secure Boot). Ao
            // lado de outro sistema esse arquivo pode ser dele: não substituir.
            if plan.mode != InstallMode::Alongside {
                args.push("--force-extra-removable".to_string());
            }
            args.push("--recheck".to_string());
            Ok(args)
        }
        Firmware::Bios => {
            validate_disk_path(&plan.disk.path)?;
            Ok(vec![
                "--target=i386-pc".to_string(),
                "--recheck".to_string(),
                plan.disk.path.clone(),
            ])
        }
    }
}

/// Com outro sistema no disco, o menu do GRUB precisa listá-lo e dar tempo de
/// escolher; o padrão da imagem esconde os dois (1 s e sem os-prober).
pub fn dual_boot_config(plan: &InstallPlan) -> Option<&'static str> {
    (plan.mode != InstallMode::EraseDisk).then_some(
        "# Roseus Linux — há outro sistema neste disco: mostrá-lo no menu.\n\
         GRUB_DISABLE_OS_PROBER=false\n\
         GRUB_TIMEOUT=5\n",
    )
}

/// Copia o wallpaper do tema para `/boot/grub/roseus-wallpaper.png` quando
/// presente no sistema alvo. Ausência do wallpaper é apenas um aviso.
pub fn prepare_grub_theme(
    target: &Path,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    validate_target(target)?;
    let source = match find_regular_file(target, GRUB_THEME_SOURCE)? {
        Some(path) => path,
        None => {
            log(format!(
                "aviso: wallpaper '{}' não encontrado em {}; tema do GRUB não será preparado.",
                GRUB_THEME_SOURCE,
                target_label(target)
            ));
            return Ok(());
        }
    };

    let data = fs::read(&source).map_err(|err| {
        format!(
            "Não foi possível ler o wallpaper '{}': {err}",
            source.display()
        )
    })?;
    let destination = write_target_file(target, GRUB_THEME_DEST, &data, Some(0o644))?;
    log(format!(
        "Tema do GRUB: wallpaper copiado para '{}'.",
        destination.display()
    ));
    Ok(())
}

/// Define `GRUB_ENABLE_CRYPTODISK=y` em `/etc/default/grub`. Necessário
/// quando `/boot` fica dentro do LUKS: sem isso o `grub-install` recusa
/// instalar e o GRUB não consegue abrir o volume.
fn enable_cryptodisk(target: &Path, log: &mut dyn FnMut(String)) -> Result<(), String> {
    const LINE: &str = "GRUB_ENABLE_CRYPTODISK=y";
    let existing = match find_regular_file(target, GRUB_DEFAULT)? {
        Some(path) => fs::read_to_string(&path)
            .map_err(|err| format!("Não foi possível ler '{}': {err}", path.display()))?,
        None => String::new(),
    };
    let mut replaced = false;
    let mut lines: Vec<String> = existing
        .lines()
        .map(|line| {
            let t = line.trim_start().trim_start_matches('#').trim_start();
            if t.starts_with("GRUB_ENABLE_CRYPTODISK=") {
                replaced = true;
                LINE.to_string()
            } else {
                line.to_string()
            }
        })
        .collect();
    if !replaced {
        lines.push(LINE.to_string());
    }
    // Mantém apenas a primeira ocorrência ativa.
    let mut seen = false;
    lines.retain(|line| {
        if line.trim() == LINE {
            let keep = !seen;
            seen = true;
            keep
        } else {
            true
        }
    });
    let mut text = lines.join("\n");
    text.push('\n');
    write_target_file(target, GRUB_DEFAULT, text.as_bytes(), Some(0o644))?;
    log(format!("{LINE} gravado em /{GRUB_DEFAULT}."));
    Ok(())
}

/// Gera `/boot/grub/grub.cfg` no sistema alvo com `grub-mkconfig`. O menu sai
/// no idioma do ambiente, então o `LC_ALL=C` padrão do chroot dá lugar a `locale`.
pub fn update_grub(target: &Path, locale: &str, log: &mut dyn FnMut(String)) -> Result<(), String> {
    validate_target(target)?;
    let refs = ["boot", "grub"];
    crate::mounts::ensure_dir_under(target, &refs)?;

    let label = target_label(target);
    log(format!(
        "Atualizando a configuração do GRUB em {label} (grub-mkconfig -o {GRUB_CFG})."
    ));
    let envs = [("LC_ALL", ""), ("LANG", locale)];
    let output = run_in_chroot_env(target, GRUB_MKCONFIG, &["-o", GRUB_CFG], None, &envs)
        .map_err(|err| format!("Falha ao executar grub-mkconfig em {label}: {err}"))?;
    log_output(&output, log);
    log(format!(
        "Configuração do GRUB atualizada em {label}."
    ));
    Ok(())
}

/// Instala o GRUB no sistema alvo (BIOS ou UEFI), copia o wallpaper do tema
/// e regenera `grub.cfg`.
pub fn install_bootloader(
    target: &Path,
    plan: &InstallPlan,
    mounted: &MountedTarget,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    validate_target(target)?;
    prepare_grub_theme(target, log)?;

    if plan.encrypt || mounted.encrypted {
        enable_cryptodisk(target, log)?;
    }

    if let Some(config) = dual_boot_config(plan) {
        write_target_file(
            target,
            "etc/default/grub.d/30-roseus-dualboot.cfg",
            config.as_bytes(),
            Some(0o644),
        )?;
        log("GRUB: menu com os outros sistemas do disco".to_string());
    }

    let args = grub_install_args(plan)?;
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let label = target_label(target);

    match plan.firmware {
        Firmware::Uefi => {
            match mounted
                .efi
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                Some(device) => log(format!(
                    "Instalando GRUB UEFI em {label} (partição EFI: {device})."
                )),
                None => log(format!(
                    "aviso: partição EFI não informada pelo armazenamento; instalando GRUB UEFI em {label} com /boot/efi."
                )),
            }

            let efi_dir = ["boot", "efi", "EFI", "debian"];
            crate::mounts::ensure_dir_under(target, &efi_dir)?;
            let output = run_in_chroot(target, GRUB_INSTALL, &arg_refs, None).map_err(|err| {
                format!("Falha ao instalar o GRUB UEFI em {label}: {err}")
            })?;
            log_output(&output, log);
        }
        Firmware::Bios => {
            log(format!(
                "Instalando GRUB BIOS no disco {} em {label}.",
                plan.disk.path
            ));
            let output = run_in_chroot(target, GRUB_INSTALL, &arg_refs, None).map_err(|err| {
                format!(
                    "Falha ao instalar o GRUB BIOS no disco {}: {err}",
                    plan.disk.path
                )
            })?;
            log_output(&output, log);
        }
    }

    update_grub(target, &plan.locale, log)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    use setup_plan::{
        default_erase_partitions, DiskIdentity, Filesystem, InstallMode, RootPolicy, SwapKind,
        PLAN_VERSION,
    };

    static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(label: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0);
            let id = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "roseus-setup-boot-{label}-{}-{nanos}-{id}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("criar diretório temporário");
            Self { path }
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn sample_plan(firmware: Firmware, disk_path: &str) -> InstallPlan {
        InstallPlan {
            version: PLAN_VERSION,
            mode: InstallMode::EraseDisk,
            disk: DiskIdentity {
                path: disk_path.to_string(),
                size_bytes: 64 * 1024 * 1024 * 1024,
                model: "Disco de teste".to_string(),
                serial: "TESTE123".to_string(),
            },
            firmware,
            filesystem: Filesystem::Ext4,
            encrypt: false,
            lvm: false,
            swap: SwapKind::None,
            partitions: default_erase_partitions(
                firmware,
                Filesystem::Ext4,
                false,
                false,
                SwapKind::None,
                8192,
            ),
            alongside_resize: None,
            locale: "pt_BR.UTF-8".to_string(),
            timezone: "America/Sao_Paulo".to_string(),
            keyboard_layout: "br".to_string(),
            keyboard_variant: "abnt2".to_string(),
            hostname: "roseus-teste".to_string(),
            full_name: "Pessoa de Teste".to_string(),
            username: "roseus".to_string(),
            root_policy: RootPolicy::SameAsUser,
        }
    }

    #[test]
    fn grub_install_args_uefi() {
        let plan = sample_plan(Firmware::Uefi, "/dev/sda");
        let args = grub_install_args(&plan).expect("argumentos UEFI");
        assert_eq!(
            args,
            vec![
                "--target=x86_64-efi".to_string(),
                "--efi-directory=/boot/efi".to_string(),
                "--bootloader-id=debian".to_string(),
                "--force-extra-removable".to_string(),
                "--recheck".to_string(),
            ]
        );
    }

    #[test]
    fn grub_install_args_bios() {
        let plan = sample_plan(Firmware::Bios, "/dev/nvme0n1");
        let args = grub_install_args(&plan).expect("argumentos BIOS");
        assert_eq!(
            args,
            vec![
                "--target=i386-pc".to_string(),
                "--recheck".to_string(),
                "/dev/nvme0n1".to_string(),
            ]
        );
    }

    #[test]
    fn grub_install_args_bios_rejeita_disco_invalido() {
        let plan = sample_plan(Firmware::Bios, "/dev/sda;rm");
        assert!(grub_install_args(&plan).is_err());
        let plan = sample_plan(Firmware::Bios, "sda");
        assert!(grub_install_args(&plan).is_err());
    }

    #[test]
    fn prepare_grub_theme_copia_wallpaper_com_modo_0644() {
        let temp = TempDir::new("theme-ok");
        let target = &temp.path;
        let source = target.join(GRUB_THEME_SOURCE);
        fs::create_dir_all(source.parent().unwrap()).expect("criar diretório do wallpaper");
        let wallpaper = b"\x89PNG\r\n\x1a\nconteudo-do-wallpaper";
        fs::write(&source, wallpaper).expect("gravar wallpaper");
        let mut lines: Vec<String> = Vec::new();

        prepare_grub_theme(target, &mut |line| lines.push(line)).expect("preparar tema");

        let destination = target.join(GRUB_THEME_DEST);
        assert_eq!(
            fs::read(&destination).expect("ler wallpaper copiado"),
            wallpaper
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&destination)
                .expect("metadados do wallpaper")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o644);
        }
        assert!(lines.iter().any(|line| line.contains("Tema do GRUB")));
    }

    #[test]
    fn prepare_grub_theme_sem_wallpaper_loga_aviso_e_segue() {
        let temp = TempDir::new("theme-missing");
        let target = &temp.path;
        let mut lines: Vec<String> = Vec::new();

        let result = prepare_grub_theme(target, &mut |line| lines.push(line));

        assert!(result.is_ok(), "resultado inesperado: {result:?}");
        assert!(lines.iter().any(|line| line.contains("aviso")));
        assert!(!target.join(GRUB_THEME_DEST).exists());
        assert!(!target.join("boot/grub").exists());
    }

    #[test]
    fn prepare_grub_theme_recusa_symlink_na_origem() {
        let temp = TempDir::new("theme-symlink");
        let target = &temp.path;
        let source = target.join(GRUB_THEME_SOURCE);
        fs::create_dir_all(source.parent().unwrap()).expect("criar diretório do wallpaper");
        let real = target.join("wallpaper-real.png");
        fs::write(&real, b"conteudo").expect("gravar wallpaper real");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&real, &source).expect("criar symlink de teste");
        #[cfg(not(unix))]
        fs::write(&source, b"conteudo").expect("gravar wallpaper de teste");

        let mut lines: Vec<String> = Vec::new();
        let result = prepare_grub_theme(target, &mut |line| lines.push(line));
        #[cfg(unix)]
        assert!(result.is_err(), "symlink na origem deve ser recusado");
        #[cfg(not(unix))]
        assert!(result.is_ok());
    }
}
