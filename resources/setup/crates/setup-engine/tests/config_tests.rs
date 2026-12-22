//! Testes de integração dos módulos T3 do motor do instalador Roseus.
//!
//! Todos os testes rodam sem privilégios de root, sem executar comandos
//! externos e sem tocar em discos ou em `/target`. As únicas escritas
//! acontecem em diretórios temporários únicos sob `std::env::temp_dir()`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use setup_engine::boot::{grub_install_args, prepare_grub_theme};
use setup_engine::cleanup::{cleanup_target_at, resolve_under_target};
use setup_engine::configure::{
    keyboard_conf, locale_gen_line, validate_timezone, write_file, xorg_keyboard_conf,
};
use setup_engine::initramfs::{crypttab_has_root, swapfile_fstab_line};
use setup_engine::packages::{
    installed_packages_to_purge, parse_dpkg_installed, LIVE_ONLY_PACKAGES, PROTECTED_PACKAGES,
};
use setup_engine::system::{display_manager_link, normalize_machine_id};
use setup_engine::users::{
    hosts_content, validate_hostname, validate_password, validate_username,
};
use setup_plan::{
    default_erase_partitions, DiskIdentity, Filesystem, Firmware, InstallMode, InstallPlan,
    RootPolicy, SwapKind, PLAN_VERSION,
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
            "roseus-setup-config-tests-{label}-{}-{nanos}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("criar diretório temporário de teste");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn write_dummy(root: &Path, relative: &str, contents: &[u8]) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("criar diretório pai de fixture");
    }
    fs::write(&path, contents).expect("gravar fixture temporária");
}

fn sample_plan(firmware: Firmware, disk_path: &str) -> InstallPlan {
    InstallPlan {
        version: PLAN_VERSION,
        mode: InstallMode::EraseDisk,
        disk: DiskIdentity {
            path: disk_path.to_string(),
            size_bytes: 64 * 1024 * 1024 * 1024,
            model: "Disco virtual de teste".to_string(),
            serial: "TESTE-0001".to_string(),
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
        hostname: "roseus-pc".to_string(),
        full_name: "Pessoa de Teste".to_string(),
        username: "maria".to_string(),
        root_policy: RootPolicy::SameAsUser,
    }
}

#[test]
fn configure_locale_gen_line_e_timezone() {
    assert_eq!(
        locale_gen_line("pt_BR.UTF-8").expect("locale válido"),
        "pt_BR.UTF-8 UTF-8"
    );
    assert_eq!(
        locale_gen_line("en_US.UTF-8").expect("locale válido"),
        "en_US.UTF-8 UTF-8"
    );
    assert!(locale_gen_line("pt_BR.UTF-8 UTF-8").is_err());

    assert!(validate_timezone("America/Sao_Paulo").is_ok());
    assert!(validate_timezone("UTC").is_ok());
    assert!(validate_timezone("Europe/../etc").is_err());
    assert!(validate_timezone("/etc/localtime").is_err());
    assert!(validate_timezone("America/Sao_Paulo;rm").is_err());
}

#[test]
fn configure_keyboard_confs_contem_layout_e_variante() {
    let conf = keyboard_conf("br", "abnt2");
    assert!(conf.contains("XKBLAYOUT=\"br\""), "conteúdo: {conf}");
    assert!(conf.contains("XKBVARIANT=\"abnt2\""), "conteúdo: {conf}");
    assert!(conf.contains("XKBMODEL=\"pc105\""), "conteúdo: {conf}");

    let xorg = xorg_keyboard_conf("br", "abnt2");
    assert!(
        xorg.contains("Option \"XkbLayout\" \"br\""),
        "conteúdo: {xorg}"
    );
    assert!(
        xorg.contains("Option \"XkbVariant\" \"abnt2\""),
        "conteúdo: {xorg}"
    );
}

#[test]
fn configure_write_file_grava_conteudo_aplica_modo_e_rejeita_traversal() {
    let temp = TempDir::new("write-file");
    let target = temp.path().join("target");
    fs::create_dir_all(&target).expect("criar target temporário");

    write_file(&target, "etc/roseus.conf", "conteudo=1\n", Some(0o600))
        .expect("gravar arquivo no target");

    let written = target.join("etc/roseus.conf");
    assert_eq!(
        fs::read_to_string(&written).expect("ler arquivo gravado"),
        "conteudo=1\n"
    );
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&written)
            .expect("metadados do arquivo gravado")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }

    assert!(write_file(&target, "../x", "fora", Some(0o644)).is_err());
    assert!(write_file(&target, "etc/../x", "fora", Some(0o644)).is_err());
    assert!(!temp.path().join("x").exists(), "traversal não pode criar arquivo fora do target");
}

#[test]
fn users_validate_username_aceita_e_rejeita() {
    assert!(validate_username("maria").is_ok());
    assert!(validate_username("_servico").is_ok());
    assert!(validate_username("Maria").is_err());
    assert!(validate_username("-x").is_err());
    assert!(validate_username("").is_err());
    assert!(validate_username("maria:root").is_err());
}

#[test]
fn users_validate_hostname_aceita_e_rejeita() {
    assert!(validate_hostname("roseus-pc").is_ok());
    assert!(validate_hostname("-pc").is_err());
    assert!(validate_hostname("").is_err());
    assert!(validate_hostname("roseus-pc-").is_err());
    assert!(validate_hostname("roseus pc").is_err());
}

#[test]
fn users_validate_password_e_hosts_content() {
    assert!(validate_password("1234567").is_err());
    assert!(validate_password("").is_err());
    assert!(validate_password("linha\nquebrada").is_err());
    assert!(validate_password("senha-segura").is_ok());

    let hosts = hosts_content("roseus-pc");
    assert!(hosts.contains("roseus-pc"), "hosts: {hosts}");
    assert!(hosts.contains("127.0.0.1"), "hosts: {hosts}");
    assert!(hosts.contains("127.0.1.1"), "hosts: {hosts}");
}

#[test]
fn system_normalize_machine_id() {
    assert_eq!(
        normalize_machine_id("550E8400-E29B-41D4-A716-446655440000\n")
            .expect("machine-id válido"),
        "550e8400e29b41d4a716446655440000"
    );
    assert_eq!(
        normalize_machine_id("550e8400-e29b-41d4-a716-446655440000")
            .expect("machine-id válido"),
        "550e8400e29b41d4a716446655440000"
    );
    assert!(normalize_machine_id("curto").is_err());
    assert!(normalize_machine_id("0123456789abcdef").is_err());
    assert!(normalize_machine_id("zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz").is_err());
}

#[test]
fn system_display_manager_link_com_tempdir() {
    let temp = TempDir::new("lightdm");
    let target = temp.path();
    write_dummy(target, "lib/systemd/system/lightdm.service", b"[Unit]\n");

    display_manager_link(target).expect("configurar LightDM no target temporário");

    let default_dm = fs::read_to_string(target.join("etc/X11/default-display-manager"))
        .expect("ler default-display-manager");
    assert_eq!(default_dm, "/usr/sbin/lightdm\n");

    let drop_in = fs::read_to_string(
        target.join("etc/lightdm/lightdm.conf.d/90-roseus-setup.conf"),
    )
    .expect("ler drop-in do LightDM");
    assert!(drop_in.contains("autologin-user="), "drop-in: {drop_in}");

    let link = target.join("etc/systemd/system/display-manager.service");
    let meta = fs::symlink_metadata(&link).expect("inspecionar symlink do display manager");
    assert!(meta.file_type().is_symlink());
    assert_eq!(
        fs::read_link(&link).expect("ler destino do symlink"),
        PathBuf::from("/lib/systemd/system/lightdm.service")
    );
}

#[test]
fn boot_grub_install_args_uefi_e_bios() {
    let uefi = sample_plan(Firmware::Uefi, "/dev/sda");
    let args_uefi = grub_install_args(&uefi).expect("argumentos UEFI");
    assert!(args_uefi.iter().any(|arg| arg == "--target=x86_64-efi"), "{args_uefi:?}");
    assert!(args_uefi.iter().any(|arg| arg == "--efi-directory=/boot/efi"), "{args_uefi:?}");
    assert!(args_uefi.iter().any(|arg| arg == "--bootloader-id=debian"), "{args_uefi:?}");

    let bios = sample_plan(Firmware::Bios, "/dev/nvme0n1");
    let args_bios = grub_install_args(&bios).expect("argumentos BIOS");
    assert!(args_bios.iter().any(|arg| arg == "--target=i386-pc"), "{args_bios:?}");
    assert!(args_bios.iter().any(|arg| arg == "/dev/nvme0n1"), "{args_bios:?}");
}

#[test]
fn boot_prepare_grub_theme_copia_wallpaper() {
    let temp = TempDir::new("grub-theme");
    let target = temp.path();
    let wallpaper: &[u8] = b"\x89PNG\r\n\x1a\nwallpaper-teste";
    write_dummy(
        target,
        "usr/share/backgrounds/roseus/roseus-wallpaper.png",
        wallpaper,
    );

    let mut logs: Vec<String> = Vec::new();
    prepare_grub_theme(target, &mut |line| logs.push(line))
        .expect("preparar tema do GRUB no target temporário");

    let destination = target.join("boot/grub/roseus-wallpaper.png");
    assert_eq!(
        fs::read(&destination).expect("ler wallpaper copiado para o GRUB"),
        wallpaper
    );
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&destination)
            .expect("metadados do wallpaper do GRUB")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o644);
    }
    assert!(!logs.is_empty(), "preparação do tema deve registrar log");
}

#[test]
fn initramfs_crypttab_has_root_e_swapfile_fstab_line() {
    assert!(crypttab_has_root(
        "roseus-crypt UUID=11111111-2222-3333-4444-555555555555 none luks"
    ));
    assert!(!crypttab_has_root(
        "# roseus-crypt UUID=11111111-2222-3333-4444-555555555555 none luks"
    ));
    assert!(!crypttab_has_root(
        "outro-crypt UUID=11111111-2222-3333-4444-555555555555 none luks"
    ));
    assert_eq!(swapfile_fstab_line(), "/swapfile none swap sw 0 0");
}

#[test]
fn packages_parse_dpkg_installed_e_filtra_lista() {
    assert!(parse_dpkg_installed("install ok installed"));
    assert!(!parse_dpkg_installed("deinstall ok config-files"));
    assert!(!parse_dpkg_installed(""));

    let statuses = vec![
        ("calamares".to_string(), true),
        ("live-boot".to_string(), false),
        ("pacote-fora-da-allowlist".to_string(), true),
        ("live-tools".to_string(), true),
        ("calamares".to_string(), true),
    ];
    assert_eq!(
        installed_packages_to_purge(&statuses),
        vec!["calamares".to_string(), "live-tools".to_string()]
    );
}

#[test]
fn packages_allowlists_contem_pacotes_esperados() {
    for expected in ["calamares", "roseus-setup", "live-boot"] {
        assert!(
            LIVE_ONLY_PACKAGES.iter().any(|name| *name == expected),
            "LIVE_ONLY_PACKAGES deveria conter {expected}: {LIVE_ONLY_PACKAGES:?}"
        );
    }
    for expected in ["roseus-installer", "linux-image-amd64", "grub-common"] {
        assert!(
            PROTECTED_PACKAGES.iter().any(|name| *name == expected),
            "PROTECTED_PACKAGES deveria conter {expected}: {PROTECTED_PACKAGES:?}"
        );
    }
}

#[test]
fn cleanup_remove_obsoletos_preserva_wallpaper_e_copia_para_grub() {
    let temp = TempDir::new("cleanup");
    let target = temp.path();

    for relative in [
        "etc/xdg/autostart/roseus-welcome.desktop",
        "etc/xdg/autostart/roseus-setup.desktop",
        "usr/share/applications/install-roseus.desktop",
    ] {
        write_dummy(target, relative, b"atalho dummy");
    }
    write_dummy(target, "etc/calamares/settings.conf", b"calamares dummy");
    write_dummy(target, "usr/share/calamares/nested/file.txt", b"calamares dummy");
    write_dummy(
        target,
        "usr/share/backgrounds/roseus/roseus-wallpaper.png",
        b"PNG-WALLPAPER-PRESERVAR",
    );
    write_dummy(target, "etc/roseus-keep.conf", b"manter");

    cleanup_target_at(target, &mut |_line| {})
        .expect("limpeza no target temporário deve concluir");

    for relative in [
        "etc/xdg/autostart/roseus-welcome.desktop",
        "etc/xdg/autostart/roseus-setup.desktop",
        "usr/share/applications/install-roseus.desktop",
        "etc/calamares",
        "usr/share/calamares",
    ] {
        assert!(
            !target.join(relative).exists(),
            "entrada obsoleta deveria ser removida: {relative}"
        );
    }

    let wallpaper = target.join("usr/share/backgrounds/roseus/roseus-wallpaper.png");
    assert_eq!(
        fs::read(&wallpaper).expect("ler wallpaper preservado"),
        b"PNG-WALLPAPER-PRESERVAR"
    );

    let grub_wallpaper = target.join("boot/grub/roseus-wallpaper.png");
    assert_eq!(
        fs::read(&grub_wallpaper).expect("ler wallpaper copiado para boot/grub"),
        b"PNG-WALLPAPER-PRESERVAR"
    );

    let keep = target.join("etc/roseus-keep.conf");
    assert_eq!(fs::read(&keep).expect("ler arquivo não relacionado"), b"manter");
}

#[test]
fn cleanup_resolve_under_target_rejeita_traversal() {
    let temp = TempDir::new("cleanup-resolve");
    let target = temp.path();

    for invalid in [
        "../x",
        "etc/../../x",
        "etc/../x",
        "etc/./x",
        "/etc/passwd",
        "",
    ] {
        assert!(
            resolve_under_target(target, invalid).is_err(),
            "caminho deveria ser rejeitado: {invalid:?}"
        );
    }

    assert_eq!(
        resolve_under_target(target, "etc/ok.conf").expect("caminho relativo válido"),
        target.join("etc/ok.conf")
    );
}
