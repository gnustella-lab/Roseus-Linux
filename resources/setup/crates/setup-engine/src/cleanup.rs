//! Limpeza final do sistema alvo após a cópia e configuração.
//!
//! Remove atalhos/autostart do instalador e restos do Calamares que possam
//! ter sido copiados do squashfs live para o sistema instalado, e copia o
//! papel de parede do Roseus para o diretório do GRUB.
//!
//! Nenhuma remoção segue symlink: componentes intermediários que sejam
//! symlinks são recusados e um symlink no caminho final é removido apenas como
//! link. Remoções de diretório usam `remove_dir_all` somente depois de
//! confirmar que o caminho está estritamente dentro de `target`.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Arquivos obsoletos do live/instalador removidos do sistema alvo.
const OBSOLETE_FILES: &[&str] = &[
    "etc/xdg/autostart/roseus-welcome.desktop",
    "etc/xdg/autostart/roseus-setup.desktop",
    "usr/share/applications/install-roseus.desktop",
];

/// Diretórios do Calamares removidos do sistema alvo.
const OBSOLETE_DIRS: &[&str] = &["etc/calamares", "usr/share/calamares"];

/// Papel de parede no sistema instalado (preservado).
const WALLPAPER_SOURCE: &str = "usr/share/backgrounds/roseus/roseus-wallpaper.png";
/// Cópia do papel de parede usada pelo tema do GRUB.
const WALLPAPER_DEST: &str = "boot/grub/roseus-wallpaper.png";

/// Executa a limpeza em `target` (normalmente `/target`), registrando cada
/// ação em `log`.
pub fn cleanup_target(target: &Path, log: &mut dyn FnMut(String)) -> Result<(), String> {
    cleanup_target_at(target, log)
}

/// Valida `target` como diretório real (não symlink) e devolve um caminho
/// seguro para `relative`, sem permitir travessia (`..`, `.`, caminho
/// absoluto, componentes vazios ou caracteres de controle).
///
/// Componentes intermediários existentes precisam ser diretórios reais; se
/// algum for symlink, a função recusa. O componente final também não pode ser
/// symlink. Componentes ausentes são aceitos lexicalmente (úteis antes de
/// criar diretórios), mas quem escreve deve criar os pais sem seguir symlink.
pub fn resolve_under_target(target: &Path, relative: &str) -> Result<PathBuf, String> {
    let segments = split_relative(relative)?;
    validate_target_dir(target)?;

    let mut current = target.to_path_buf();
    for (index, segment) in segments.iter().enumerate() {
        let is_last = index + 1 == segments.len();
        current.push(segment);

        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    return Err(format!(
                        "Caminho '{}' sob o alvo é um symlink; recusado.",
                        current.display()
                    ));
                }
                if !is_last && !meta.is_dir() {
                    return Err(format!(
                        "Caminho '{}' sob o alvo não é um diretório.",
                        current.display()
                    ));
                }
            }
            Err(err) if err.kind() == ErrorKind::NotFound => {}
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

/// Executa a limpeza completa em `target`: remove atalhos/autostart do
/// instalador e diretórios do Calamares (ignorando o que não existir) e copia
/// o papel de parede para `boot/grub/roseus-wallpaper.png`.
pub fn cleanup_target_at(target: &Path, log: &mut dyn FnMut(String)) -> Result<(), String> {
    validate_target_dir(target)?;

    for &relative in OBSOLETE_FILES {
        remove_entry(target, relative, log)?;
    }
    for &relative in OBSOLETE_DIRS {
        remove_entry(target, relative, log)?;
    }

    copy_grub_wallpaper(target, log)
}

/// Divide um caminho relativo em segmentos válidos, rejeitando qualquer forma
/// de travessia ou caractere de controle.
fn split_relative(relative: &str) -> Result<Vec<&str>, String> {
    if relative.is_empty() {
        return Err("Caminho relativo vazio.".to_string());
    }
    if relative.chars().any(|ch| ch.is_control()) {
        return Err(format!(
            "Caminho relativo inválido (contém caractere de controle): '{relative}'."
        ));
    }
    if relative.starts_with('/') {
        return Err(format!(
            "Caminho relativo não pode ser absoluto: '{relative}'."
        ));
    }

    let mut segments = Vec::new();
    for segment in relative.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(format!("Caminho relativo inválido: '{relative}'."));
        }
        segments.push(segment);
    }
    Ok(segments)
}

fn validate_target_dir(target: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(target)
        .map_err(|err| format!("Alvo '{}' inacessível: {err}", target.display()))?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(format!(
            "Alvo '{}' não é um diretório real.",
            target.display()
        ));
    }
    Ok(())
}

fn ensure_strictly_under(target: &Path, path: &Path) -> Result<(), String> {
    if path == target || !path.starts_with(target) {
        return Err(format!(
            "Caminho '{}' está fora do alvo '{}'; remoção recusada.",
            path.display(),
            target.display()
        ));
    }
    Ok(())
}

/// Resolve um caminho para remoção, checando componentes intermediários
/// contra symlink. O componente final pode ser um symlink: o chamador remove
/// apenas o link, sem jamais seguir o destino.
fn resolve_for_removal(target: &Path, relative: &str) -> Result<PathBuf, String> {
    let segments = split_relative(relative)?;
    validate_target_dir(target)?;

    let mut current = target.to_path_buf();
    for (index, segment) in segments.iter().enumerate() {
        let is_last = index + 1 == segments.len();
        current.push(segment);

        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    if is_last {
                        return Ok(current);
                    }
                    return Err(format!(
                        "Caminho '{}' sob o alvo é um symlink; recusado.",
                        current.display()
                    ));
                }
                if !is_last && !meta.is_dir() {
                    return Err(format!(
                        "Caminho '{}' sob o alvo não é um diretório.",
                        current.display()
                    ));
                }
            }
            Err(err) if err.kind() == ErrorKind::NotFound => {}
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

fn remove_entry(
    target: &Path,
    relative: &str,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    let path = resolve_for_removal(target, relative)?;
    let meta = match fs::symlink_metadata(&path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == ErrorKind::NotFound => {
            log(format!(
                "Limpeza: '{}' já não existe; ignorado.",
                path.display()
            ));
            return Ok(());
        }
        Err(err) => {
            return Err(format!(
                "Não foi possível verificar '{}': {err}",
                path.display()
            ));
        }
    };

    let file_type = meta.file_type();
    if file_type.is_symlink() {
        log(format!("Limpeza: removendo symlink '{}'", path.display()));
        fs::remove_file(&path).map_err(|err| {
            format!("Não foi possível remover o symlink '{}': {err}", path.display())
        })?;
    } else if file_type.is_dir() {
        ensure_strictly_under(target, &path)?;
        log(format!("Limpeza: removendo diretório '{}'", path.display()));
        fs::remove_dir_all(&path).map_err(|err| {
            format!(
                "Não foi possível remover o diretório '{}': {err}",
                path.display()
            )
        })?;
    } else {
        ensure_strictly_under(target, &path)?;
        log(format!("Limpeza: removendo arquivo '{}'", path.display()));
        fs::remove_file(&path).map_err(|err| {
            format!("Não foi possível remover o arquivo '{}': {err}", path.display())
        })?;
    }

    Ok(())
}

fn copy_grub_wallpaper(target: &Path, log: &mut dyn FnMut(String)) -> Result<(), String> {
    let source = resolve_under_target(target, WALLPAPER_SOURCE)?;
    match fs::symlink_metadata(&source) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_file() {
                return Err(format!(
                    "Origem do wallpaper '{}' não é um arquivo regular.",
                    source.display()
                ));
            }
        }
        Err(err) if err.kind() == ErrorKind::NotFound => {
            log(format!(
                "aviso: wallpaper '{}' não encontrado; cópia para o GRUB ignorada.",
                source.display()
            ));
            return Ok(());
        }
        Err(err) => {
            return Err(format!(
                "Não foi possível verificar o wallpaper '{}': {err}",
                source.display()
            ));
        }
    }

    // Cria boot/grub sob o alvo verificando cada componente contra symlink.
    crate::mounts::ensure_dir_under(target, &["boot", "grub"])?;

    let destination = resolve_under_target(target, WALLPAPER_DEST)?;
    match fs::symlink_metadata(&destination) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_file() {
                return Err(format!(
                    "Destino do wallpaper '{}' não é um arquivo regular.",
                    destination.display()
                ));
            }
        }
        Err(err) if err.kind() == ErrorKind::NotFound => {}
        Err(err) => {
            return Err(format!(
                "Não foi possível verificar o destino do wallpaper '{}': {err}",
                destination.display()
            ));
        }
    }

    fs::copy(&source, &destination).map_err(|err| {
        format!(
            "Não foi possível copiar o wallpaper '{}' para '{}': {err}",
            source.display(),
            destination.display()
        )
    })?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let permissions = fs::Permissions::from_mode(0o644);
        fs::set_permissions(&destination, permissions).map_err(|err| {
            format!(
                "Não foi possível ajustar permissões de '{}': {err}",
                destination.display()
            )
        })?;
    }

    log(format!(
        "Wallpaper copiado de '{}' para '{}'.",
        source.display(),
        destination.display()
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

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
                "roseus-setup-cleanup-{label}-{}-{nanos}-{id}",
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

    fn write_dummy(root: &Path, relative: &str, contents: &[u8]) {
        let path = root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("criar diretório pai");
        }
        fs::write(&path, contents).expect("criar arquivo dummy");
    }

    fn populate_target(root: &Path) {
        for &relative in OBSOLETE_FILES {
            write_dummy(root, relative, b"dummy");
        }
        for &relative in OBSOLETE_DIRS {
            write_dummy(root, &format!("{relative}/config.conf"), b"config");
            write_dummy(root, &format!("{relative}/nested/file.txt"), b"nested");
        }
        write_dummy(root, WALLPAPER_SOURCE, b"PNG-WALLPAPER-DATA");
        write_dummy(root, "etc/keep.conf", b"manter");
    }

    #[test]
    fn cleanup_remove_obsoletos_e_copia_wallpaper() {
        let temp = TempDir::new("remove");
        let target = temp.path.join("target");
        populate_target(&target);

        let mut logs = Vec::new();
        cleanup_target_at(&target, &mut |line| logs.push(line))
            .expect("limpeza deve concluir");

        for &relative in OBSOLETE_FILES {
            assert!(
                !target.join(relative).exists(),
                "arquivo obsoleto permaneceu: {relative}"
            );
        }
        for &relative in OBSOLETE_DIRS {
            assert!(
                !target.join(relative).exists(),
                "diretório obsoleto permaneceu: {relative}"
            );
        }

        let wallpaper = target.join(WALLPAPER_SOURCE);
        assert!(wallpaper.is_file(), "wallpaper de origem deve ser preservado");
        assert_eq!(
            fs::read(&wallpaper).expect("ler wallpaper preservado"),
            b"PNG-WALLPAPER-DATA"
        );

        let grub_wallpaper = target.join(WALLPAPER_DEST);
        assert!(grub_wallpaper.is_file(), "wallpaper do GRUB deve existir");
        assert_eq!(
            fs::read(&grub_wallpaper).expect("ler wallpaper do GRUB"),
            b"PNG-WALLPAPER-DATA"
        );

        assert!(target.join("etc/keep.conf").is_file(), "arquivo não relacionado deve permanecer");
        assert!(
            logs.iter().any(|line| line.contains("Wallpaper copiado")),
            "log deveria registrar a cópia do wallpaper: {logs:?}"
        );
    }

    #[test]
    fn cleanup_cria_boot_grub_quando_ausente() {
        let temp = TempDir::new("mkdir");
        let target = temp.path.join("target");
        write_dummy(&target, WALLPAPER_SOURCE, b"PNG");

        let mut logs = Vec::new();
        cleanup_target(&target, &mut |line| logs.push(line))
            .expect("limpeza deve criar boot/grub e copiar wallpaper");

        assert!(target.join("boot/grub").is_dir());
        assert_eq!(
            fs::read(target.join(WALLPAPER_DEST)).expect("ler wallpaper copiado"),
            b"PNG"
        );
    }

    #[test]
    fn cleanup_ignora_entradas_ausentes_e_avisa_sem_wallpaper() {
        let temp = TempDir::new("missing");
        let target = temp.path.join("target");
        fs::create_dir_all(&target).expect("criar alvo vazio");

        let mut logs = Vec::new();
        let result = cleanup_target_at(&target, &mut |line| logs.push(line));

        assert!(result.is_ok(), "entradas ausentes não devem falhar: {result:?}");
        assert!(
            logs.iter().any(|line| line.contains("aviso:") && line.contains("wallpaper")),
            "deveria registrar aviso de wallpaper ausente: {logs:?}"
        );
        assert!(!target.join(WALLPAPER_DEST).exists());
    }

    #[test]
    fn cleanup_remove_symlink_sem_tocar_no_destino() {
        use std::os::unix::fs::symlink;

        let temp = TempDir::new("symlink");
        let target = temp.path.join("target");
        let outside = temp.path.join("outside");
        fs::create_dir_all(target.join("etc/xdg/autostart")).expect("criar autostart");
        fs::create_dir_all(outside.join("calamares")).expect("criar fora");
        write_dummy(&outside, "calamares/sentinel.txt", b"manter");
        write_dummy(&outside, "outside.desktop", b"manter");

        symlink(&outside.join("calamares"), target.join("etc/calamares"))
            .expect("criar symlink de diretório");
        symlink(
            outside.join("outside.desktop"),
            target.join("etc/xdg/autostart/roseus-welcome.desktop"),
        )
        .expect("criar symlink de arquivo");

        let mut logs = Vec::new();
        cleanup_target_at(&target, &mut |line| logs.push(line)).expect("limpeza deve concluir");

        assert!(
            fs::symlink_metadata(target.join("etc/calamares")).is_err(),
            "symlink de diretório deve ser removido"
        );
        assert!(
            fs::symlink_metadata(target.join("etc/xdg/autostart/roseus-welcome.desktop")).is_err(),
            "symlink de arquivo deve ser removido"
        );
        assert_eq!(
            fs::read(outside.join("calamares/sentinel.txt")).expect("sentinel fora intacto"),
            b"manter"
        );
        assert_eq!(
            fs::read(outside.join("outside.desktop")).expect("arquivo fora intacto"),
            b"manter"
        );
    }

    #[test]
    fn cleanup_recusa_symlink_intermediario() {
        use std::os::unix::fs::symlink;

        let temp = TempDir::new("intermediate");
        let target = temp.path.join("target");
        let outside = temp.path.join("outside");
        fs::create_dir_all(&target).expect("criar alvo");
        fs::create_dir_all(outside.join("autostart")).expect("criar fora");
        write_dummy(&outside, "autostart/roseus-welcome.desktop", b"manter");
        // etc/xdg/autostart aponta para fora do alvo; a limpeza não pode seguir.
        fs::create_dir_all(target.join("etc/xdg")).expect("criar etc/xdg");
        symlink(outside.join("autostart"), target.join("etc/xdg/autostart"))
            .expect("criar autostart symlink");

        let mut logs = Vec::new();
        let result = cleanup_target_at(&target, &mut |line| logs.push(line));

        assert!(result.is_err(), "symlink intermediário deve ser recusado");
        assert_eq!(
            fs::read(outside.join("autostart/roseus-welcome.desktop")).expect("arquivo fora intacto"),
            b"manter"
        );
    }

    #[test]
    fn resolve_under_target_rejeita_traversal_e_caminho_absoluto() {
        let temp = TempDir::new("traversal");
        let target = temp.path.join("target");
        fs::create_dir_all(&target).expect("criar alvo");

        for invalid in [
            "",
            "/etc/passwd",
            "../outside",
            "etc/../../outside",
            "etc/../outside",
            "./etc/passwd",
            "etc/./passwd",
            "etc//passwd",
            "etc/",
            "etc/passwd\0x",
            "etc/passwd\n",
        ] {
            assert!(
                resolve_under_target(&target, invalid).is_err(),
                "caminho inválido deveria ser rejeitado: {invalid:?}"
            );
        }
    }

    #[test]
    fn resolve_under_target_aceita_caminho_relativo_valido() {
        let temp = TempDir::new("resolve");
        let target = temp.path.join("target");
        fs::create_dir_all(target.join("etc")).expect("criar etc");
        write_dummy(&target, "etc/passwd", b"x");

        let resolved = resolve_under_target(&target, "etc/passwd").expect("resolver caminho válido");
        assert_eq!(resolved, target.join("etc/passwd"));

        let missing = resolve_under_target(&target, "boot/grub/roseus-wallpaper.png")
            .expect("componentes ausentes podem ser resolvidos lexicalmente");
        assert_eq!(missing, target.join("boot/grub/roseus-wallpaper.png"));
    }

    #[test]
    fn resolve_under_target_rejeita_symlink() {
        use std::os::unix::fs::symlink;

        let temp = TempDir::new("resolve-symlink");
        let target = temp.path.join("target");
        let outside = temp.path.join("outside");
        fs::create_dir_all(&target).expect("criar alvo");
        fs::create_dir_all(&outside).expect("criar fora");
        write_dummy(&outside, "arquivo", b"x");
        symlink(outside.join("arquivo"), target.join("link")).expect("criar symlink");

        assert!(resolve_under_target(&target, "link").is_err());
        assert!(resolve_under_target(&target, "link/sub").is_err());
    }

    #[test]
    fn cleanup_target_delega_e_recusa_alvo_inexistente() {
        let temp = TempDir::new("target-inexistente");
        let missing = temp.path.join("nao-existe");
        let mut logs = Vec::new();
        let result = cleanup_target(&missing, &mut |line| logs.push(line));
        assert!(result.is_err());
    }
}
