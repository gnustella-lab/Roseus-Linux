//! Criação de sistemas de arquivos e áreas de swap.
//!
//! Todas as ferramentas são executadas por argumentos, via `crate::exec::run`,
//! sem shell. Nenhuma senha participa destes comandos. A partição `BiosGrub`
//! (papel de partição, não sistema de arquivos) não é formatada aqui: o
//! orquestrador deve ignorá-la.

use setup_plan::Filesystem;

/// Nome técnico do sistema de arquivos, usado em logs e mensagens.
pub fn filesystem_type_name(fs: Filesystem) -> &'static str {
    match fs {
        Filesystem::Ext4 => "ext4",
        Filesystem::Btrfs => "btrfs",
        Filesystem::Xfs => "xfs",
        Filesystem::F2fs => "f2fs",
        Filesystem::Swap => "swap",
        Filesystem::Vfat => "vfat",
    }
}

/// Indica se o sistema de arquivos pode ser usado na partição raiz.
///
/// `Vfat` é reservado à partição EFI e `Swap` tem fluxo próprio
/// (`make_swap`).
pub fn is_supported_root_fs(fs: Filesystem) -> bool {
    matches!(
        fs,
        Filesystem::Ext4 | Filesystem::Btrfs | Filesystem::Xfs | Filesystem::F2fs
    )
}

#[derive(Debug, PartialEq, Eq)]
struct CommandSpec<'a> {
    program: &'static str,
    args: Vec<&'a str>,
}

fn validate_device(device: &str) -> Result<(), String> {
    if device.len() <= 5 || !device.starts_with("/dev/") || device.contains('\0') {
        return Err(format!(
            "Dispositivo inválido para formatação: {device:?} (esperado caminho /dev/...)"
        ));
    }
    Ok(())
}

/// Mapeamento puro de sistema de arquivos para o comando `mkfs.*`.
///
/// `Swap` não é formatado com `mkfs`; use `swap_spec`/`make_swap`.
fn mkfs_spec<'a>(device: &'a str, fs: Filesystem) -> Result<CommandSpec<'a>, String> {
    validate_device(device)?;
    match fs {
        Filesystem::Ext4 => Ok(CommandSpec {
            program: "mkfs.ext4",
            args: vec!["-F", "-L", "roseus", device],
        }),
        Filesystem::Btrfs => Ok(CommandSpec {
            program: "mkfs.btrfs",
            args: vec!["-f", "-L", "roseus", device],
        }),
        Filesystem::Xfs => Ok(CommandSpec {
            program: "mkfs.xfs",
            args: vec!["-f", "-L", "roseus", device],
        }),
        Filesystem::F2fs => Ok(CommandSpec {
            program: "mkfs.f2fs",
            args: vec!["-f", "-l", "roseus", device],
        }),
        Filesystem::Vfat => Ok(CommandSpec {
            program: "mkfs.vfat",
            args: vec!["-F", "32", "-n", "EFI", device],
        }),
        Filesystem::Swap => Err(format!(
            "{} não é um sistema de arquivos de mkfs; use make_swap",
            filesystem_type_name(fs)
        )),
    }
}

/// Mapeamento puro de dispositivo para o comando `mkswap`.
fn swap_spec<'a>(device: &'a str) -> Result<CommandSpec<'a>, String> {
    validate_device(device)?;
    Ok(CommandSpec {
        program: "mkswap",
        args: vec!["-f", "-L", "roseus-swap", device],
    })
}

/// Cria o sistema de arquivos em `device`.
///
/// `Filesystem::Swap` delega para `make_swap`. `Filesystem::Vfat` usa
/// `mkfs.vfat -F 32 -n EFI`, adequado à partição EFI.
pub fn make_filesystem(device: &str, fs: Filesystem) -> Result<(), String> {
    if fs == Filesystem::Swap {
        return make_swap(device);
    }

    let spec = mkfs_spec(device, fs)?;
    crate::exec::run(spec.program, &spec.args, None)
        .map(|_| ())
        .map_err(|err| {
            format!(
                "Falha ao criar sistema de arquivos {} em {}: {}",
                filesystem_type_name(fs),
                device,
                err
            )
        })
}

/// Cria a área de swap em `device` com `mkswap -f -L roseus-swap`.
///
/// A ativação (`swapon`) não acontece aqui; fica a cargo das montagens.
pub fn make_swap(device: &str) -> Result<(), String> {
    let spec = swap_spec(device)?;
    crate::exec::run(spec.program, &spec.args, None)
        .map(|_| ())
        .map_err(|err| format!("Falha ao criar swap em {device}: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(program: &'static str, args: &[&'static str]) -> CommandSpec<'static> {
        CommandSpec {
            program,
            args: args.to_vec(),
        }
    }

    #[test]
    fn nomes_dos_sistemas_de_arquivos() {
        assert_eq!(filesystem_type_name(Filesystem::Ext4), "ext4");
        assert_eq!(filesystem_type_name(Filesystem::Btrfs), "btrfs");
        assert_eq!(filesystem_type_name(Filesystem::Xfs), "xfs");
        assert_eq!(filesystem_type_name(Filesystem::F2fs), "f2fs");
        assert_eq!(filesystem_type_name(Filesystem::Swap), "swap");
        assert_eq!(filesystem_type_name(Filesystem::Vfat), "vfat");
    }

    #[test]
    fn sistemas_de_arquivos_suportados_na_raiz() {
        assert!(is_supported_root_fs(Filesystem::Ext4));
        assert!(is_supported_root_fs(Filesystem::Btrfs));
        assert!(is_supported_root_fs(Filesystem::Xfs));
        assert!(is_supported_root_fs(Filesystem::F2fs));
        assert!(!is_supported_root_fs(Filesystem::Swap));
        assert!(!is_supported_root_fs(Filesystem::Vfat));
    }

    #[test]
    fn mapeamento_mkfs_por_sistema_de_arquivos() {
        let dev = "/dev/sda1";
        assert_eq!(
            mkfs_spec(dev, Filesystem::Ext4).unwrap(),
            spec("mkfs.ext4", &["-F", "-L", "roseus", dev])
        );
        assert_eq!(
            mkfs_spec(dev, Filesystem::Btrfs).unwrap(),
            spec("mkfs.btrfs", &["-f", "-L", "roseus", dev])
        );
        assert_eq!(
            mkfs_spec(dev, Filesystem::Xfs).unwrap(),
            spec("mkfs.xfs", &["-f", "-L", "roseus", dev])
        );
        assert_eq!(
            mkfs_spec(dev, Filesystem::F2fs).unwrap(),
            spec("mkfs.f2fs", &["-f", "-l", "roseus", dev])
        );
        assert_eq!(
            mkfs_spec("/dev/sda2", Filesystem::Vfat).unwrap(),
            spec("mkfs.vfat", &["-F", "32", "-n", "EFI", "/dev/sda2"])
        );
    }

    #[test]
    fn swap_usa_mkswap_sem_ativar() {
        let dev = "/dev/sda3";
        assert_eq!(
            swap_spec(dev).unwrap(),
            spec("mkswap", &["-f", "-L", "roseus-swap", dev])
        );
        assert!(mkfs_spec(dev, Filesystem::Swap).is_err());
    }

    #[test]
    fn rejeita_dispositivo_invalido() {
        assert!(mkfs_spec("", Filesystem::Ext4).is_err());
        assert!(mkfs_spec("sda1", Filesystem::Ext4).is_err());
        assert!(mkfs_spec("/dev/", Filesystem::Ext4).is_err());
        assert!(swap_spec("").is_err());
        assert!(swap_spec("/dev/").is_err());
    }

    #[test]
    fn comandos_nao_usam_shell() {
        let specs = [
            mkfs_spec("/dev/sda1", Filesystem::Ext4).unwrap(),
            mkfs_spec("/dev/sda1", Filesystem::Btrfs).unwrap(),
            mkfs_spec("/dev/sda1", Filesystem::Xfs).unwrap(),
            mkfs_spec("/dev/sda1", Filesystem::F2fs).unwrap(),
            mkfs_spec("/dev/sda1", Filesystem::Vfat).unwrap(),
            swap_spec("/dev/sda2").unwrap(),
        ];
        for s in specs {
            assert!(
                !matches!(s.program, "sh" | "bash" | "dash" | "zsh"),
                "programa inesperado: {}",
                s.program
            );
            assert!(!s.args.iter().any(|a| *a == "-c"));
            assert!(s.program.starts_with("mkfs.") || s.program == "mkswap");
        }
    }
}
