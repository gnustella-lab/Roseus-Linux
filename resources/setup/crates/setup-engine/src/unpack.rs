//! Cópia do squashfs da mídia live para o sistema de arquivos do destino.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// Caminho absoluto da ferramenta do pacote `squashfs-tools` no Debian trixie.
const UNSQUASHFS: &str = "/usr/bin/unsquashfs";

/// Arquivos que precisam existir no destino após a extração para confirmar que
/// o sistema foi copiado de forma minimamente íntegra.
const REQUIRED_TARGET_FILES: &[&str] = &[
    "etc/os-release",
    "etc/passwd",
    "usr/bin/bash",
    "usr/bin/apt-get",
];

/// Número de processos de descompressão usados pelo unsquashfs.
///
/// O padrão do unsquashfs é um processo; em imagens grandes (a Roseus tem
/// milhares de arquivos) paralelizar a descompressão reduz o tempo de
/// instalação. Limitado a 8 para não disputar CPU com o resto da UI/engine em
/// máquinas com muitos núcleos.
fn unpack_processors() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .clamp(1, 8)
}

/// Extrai o squashfs para `target`, que já deve estar montado e vazio (ou
/// conter apenas o que pode ser sobrescrito), registrando cada linha da saída
/// em `log`. Respeita `cancel` entre linhas e valida o resultado final com
/// [`verify_target_root`].
pub fn unpack_squashfs(
    target: &Path,
    squashfs: &Path,
    log: &mut dyn FnMut(String),
    cancel: &AtomicBool,
) -> Result<(), String> {
    if !target.is_dir() {
        return Err(format!(
            "destino do squashfs não é um diretório: {}",
            target.display()
        ));
    }
    if !squashfs.is_file() {
        return Err(format!(
            "imagem squashfs não encontrada: {}",
            squashfs.display()
        ));
    }
    if cancel.load(Ordering::Acquire) {
        return Err("cancelado".to_string());
    }

    let target_arg = target
        .to_str()
        .ok_or_else(|| "caminho do destino não é UTF-8".to_string())?;
    let squashfs_arg = squashfs
        .to_str()
        .ok_or_else(|| "caminho do squashfs não é UTF-8".to_string())?;
    let processors = unpack_processors().to_string();
    let args = [
        "-f",
        "-no-progress",
        "-processors",
        processors.as_str(),
        "-d",
        target_arg,
        squashfs_arg,
    ];

    let mut forward = |line: &str| log(line.to_string());
    crate::exec::run_streaming(UNSQUASHFS, &args, None, &mut forward, Some(cancel))?;

    if cancel.load(Ordering::Acquire) {
        return Err("cancelado".to_string());
    }

    verify_target_root(target)
}

/// Verifica se os arquivos essenciais do Roseus estão presentes no destino.
pub fn verify_target_root(target: &Path) -> Result<(), String> {
    if !target.is_dir() {
        return Err(format!(
            "diretório do sistema instalado não encontrado: {}",
            target.display()
        ));
    }

    let missing: Vec<&str> = REQUIRED_TARGET_FILES
        .iter()
        .copied()
        .filter(|relative| {
            let path = target.join(*relative);
            !path.is_file()
        })
        .collect();

    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "sistema copiado incompleto; arquivos ausentes no destino: {}",
            missing.join(", ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::AtomicU64;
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
                "roseus-setup-{label}-{}-{nanos}-{id}",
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

    fn populate_minimal_root(root: &Path) {
        for relative in REQUIRED_TARGET_FILES {
            let path = root.join(relative);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).expect("criar diretório pai");
            }
            fs::write(&path, b"dummy").expect("criar arquivo dummy");
        }
    }

    #[test]
    fn verify_target_root_accepts_required_files() {
        let temp = TempDir::new("verify-ok");
        populate_minimal_root(&temp.path);

        assert!(verify_target_root(&temp.path).is_ok());
    }

    #[test]
    fn verify_target_root_reports_missing_file() {
        let temp = TempDir::new("verify-missing");
        populate_minimal_root(&temp.path);
        fs::remove_file(temp.path.join("etc/passwd")).expect("remover arquivo dummy");

        let error = verify_target_root(&temp.path).expect_err("deve falhar sem etc/passwd");
        assert!(error.contains("etc/passwd"), "erro inesperado: {error}");
    }

    #[test]
    fn verify_target_root_rejects_empty_directory() {
        let temp = TempDir::new("verify-empty");

        let error = verify_target_root(&temp.path).expect_err("deve falhar em diretório vazio");
        assert!(error.contains("etc/os-release"), "erro inesperado: {error}");
    }

    #[test]
    fn unpack_squashfs_rejects_missing_squashfs() {
        let temp = TempDir::new("unpack-missing");
        let target = temp.path.join("target");
        fs::create_dir_all(&target).expect("criar destino dummy");
        let squashfs = temp.path.join("filesystem.squashfs");
        let cancel = AtomicBool::new(false);
        let mut lines = Vec::new();

        let result = unpack_squashfs(&target, &squashfs, &mut |line| lines.push(line), &cancel);

        let error = result.expect_err("squashfs ausente deve falhar");
        assert!(error.contains("squashfs"), "erro inesperado: {error}");
    }

    #[test]
    fn processors_is_within_supported_range() {
        let processors = unpack_processors();
        assert!((1..=8).contains(&processors), "processors={processors}");
    }

    #[test]
    fn unpack_squashfs_rejects_cancel_before_start() {
        let temp = TempDir::new("unpack-cancel");
        let target = temp.path.join("target");
        fs::create_dir_all(&target).expect("criar destino dummy");
        let squashfs = temp.path.join("filesystem.squashfs");
        fs::write(&squashfs, b"dummy").expect("criar squashfs dummy");
        let cancel = AtomicBool::new(true);
        let mut lines = Vec::new();

        let result = unpack_squashfs(&target, &squashfs, &mut |line| lines.push(line), &cancel);

        assert_eq!(result, Err("cancelado".to_string()));
    }
}
