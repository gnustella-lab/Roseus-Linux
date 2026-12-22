//! Geração de `/etc/fstab` e `/etc/crypttab` do sistema instalado.
//!
//! # Contrato para a Onda 3 (T3)
//!
//! A função pública principal (assinatura final da Onda 3) é:
//!
//! ```ignore
//! pub fn write_fstab_and_crypttab(
//!     plan: &InstallPlan,
//!     mounted: &MountedTarget,
//!     luks_source_uuid: Option<&str>,
//!     log: &mut dyn FnMut(String),
//! ) -> Result<(), String>
//! ```
//!
//! O parâmetro `luks_source_uuid` deve ser o UUID da **partição física** que
//! contém o cabeçalho LUKS (por exemplo, a saída de
//! `blkid -s UUID -o value /dev/sda2`), nunca o caminho ou UUID do mapper
//! `/dev/mapper/roseus-crypt`. O mapper é apenas o dispositivo desbloqueado
//! usado durante a instalação e montado como raiz; o `crypttab` precisa do
//! UUID da partição para que o initramfs consiga desbloqueá-la no boot.
//!
//! Quando `plan.encrypt` (ou `mounted.encrypted`) for verdadeiro:
//! - se `luks_source_uuid` for `Some` não vazio, ele é validado e usado;
//! - se for `None` ou vazio, a função usa `mounted.luks_source` (o caminho
//!   físico da partição LUKS, ex.: `/dev/sda2`) para consultar o UUID via
//!   `blkid` com `device_uuid`;
//! - se nenhum dos dois estiver disponível, retorna `Err` com uma mensagem
//!   explicando a ausência do UUID, sem gravar nenhum arquivo parcial.
//!
//! A linha gerada em `/target/etc/crypttab` é:
//!
//! ```text
//! roseus-crypt UUID=<uuid-da-particao-luks> none luks
//! ```
//!
//! O `/target/etc/fstab` recebe o cabeçalho `# /etc/fstab — Roseus Linux` e
//! uma linha por `MountEntry` em `mounted.mounts`, sempre por UUID:
//!
//! ```text
//! UUID=<uuid> <mount_point> <fstype> <options> 0 <pass>
//! ```
//!
//! Regras de `<pass>`: swap e btrfs (inclusive raiz/subvolumes) usam 0; raiz
//! (/) em outros sistemas usa 1; demais pontos de montagem usam 2. Entradas
//! de swap viram `UUID=<uuid> none swap sw 0 0`; vfat sem opções explícitas
//! usa `umask=0077,shortname=mixed`; demais entradas sem opções usam
//! `defaults`. Para btrfs, as opções de `MountEntry` (ex.: `subvol=@home`)
//! são preservadas.
//!
//! Nenhum comando é executado por shell: `device_uuid` chama `blkid` via
//! `crate::exec::run`, com os argumentos separados. Nenhuma senha é usada,
//! registrada em log ou colocada em argumentos/ambiente.

use std::fs;
use std::path::Path;

use setup_plan::InstallPlan;

use crate::storage::{MountEntry, MountedTarget};

/// Caminho do fstab no sistema alvo.
pub const FSTAB_PATH: &str = "/target/etc/fstab";
/// Caminho do crypttab no sistema alvo.
pub const CRYPTTAB_PATH: &str = "/target/etc/crypttab";
/// Nome do dispositivo mapper criptografado.
pub const CRYPTTAB_NAME: &str = "roseus-crypt";
/// Cabeçalho gravado no fstab.
pub const FSTAB_HEADER: &str = "# /etc/fstab — Roseus Linux";
/// Cabeçalho gravado no crypttab.
pub const CRYPTTAB_HEADER: &str = "# /etc/crypttab — Roseus Linux";

/// Consulta o UUID de um dispositivo com `blkid -s UUID -o value <source>`.
///
/// Usa `crate::exec::run` sem shell. Retorna erro se a saída for vazia ou não
/// contiver um UUID canônico nem o número de série de um volume FAT.
pub fn device_uuid(source: &str) -> Result<String, String> {
    if source.is_empty()
        || !source.starts_with("/dev/")
        || source.len() <= "/dev/".len()
        || source.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(format!(
            "Dispositivo inválido para consulta de UUID: '{}'.",
            source
        ));
    }

    let output = crate::exec::run("blkid", &["-s", "UUID", "-o", "value", source], None)
        .map_err(|e| format!("Falha ao consultar UUID de {source}: {e}"))?;
    parse_uuid_output(&output).map_err(|e| format!("UUID inválido para {source}: {e}"))
}

/// Interpreta a saída de `blkid -s UUID -o value` (ou de um fixture de teste).
///
/// Remove espaços nas pontas, rejeita saída vazia ou com múltiplas linhas e
/// devolve o UUID em minúsculas.
pub(crate) fn parse_uuid_output(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("o comando não retornou UUID.".to_string());
    }
    if trimmed.contains('\n') || trimmed.contains('\r') {
        return Err(format!("saída com múltiplas linhas: '{}'.", trimmed));
    }
    normalize_uuid(trimmed)
}

/// Valida e normaliza o identificador de um sistema de arquivos.
///
/// UUIDs canônicos saem em minúsculas. A partição EFI é FAT, que só tem um
/// número de série (`2014-CED2`); ele fica em maiúsculas, como em
/// `/dev/disk/by-uuid`, que diferencia as duas formas.
pub(crate) fn normalize_uuid(value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if is_valid_uuid(trimmed) {
        Ok(trimmed.to_ascii_lowercase())
    } else if is_fat_serial(trimmed) {
        Ok(trimmed.to_ascii_uppercase())
    } else {
        Err(format!(
            "UUID inválido '{}': esperado o formato 8-4-4-4-12 (ou XXXX-XXXX em FAT) em hexadecimal.",
            value
        ))
    }
}

/// Número de série de um volume FAT, como o `blkid` o mostra: `XXXX-XXXX`.
fn is_fat_serial(value: &str) -> bool {
    value.len() == 9
        && value
            .bytes()
            .enumerate()
            .all(|(index, byte)| if index == 4 { byte == b'-' } else { byte.is_ascii_hexdigit() })
}

/// Verifica se o texto é um UUID canônico 8-4-4-4-12 em hexadecimal.
pub(crate) fn is_valid_uuid(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for (index, &byte) in bytes.iter().enumerate() {
        if matches!(index, 8 | 13 | 18 | 23) {
            if byte != b'-' {
                return false;
            }
        } else if !byte.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

/// Formata uma linha de `/etc/fstab` a partir de uma entrada de montagem e do
/// UUID já resolvido. Função pura, sem I/O.
pub(crate) fn format_fstab_line(entry: &MountEntry, uuid: &str) -> Result<String, String> {
    let uuid = normalize_uuid(uuid)?;
    let fstype = entry.fstype.trim().to_ascii_lowercase();
    if fstype.is_empty() {
        return Err(format!(
            "Entrada de montagem '{}' sem sistema de arquivos.",
            entry.mount_point
        ));
    }
    if fstype.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(format!(
            "Sistema de arquivos inválido para a entrada '{}'.",
            entry.mount_point
        ));
    }

    if fstype == "swap" {
        return Ok(format!("UUID={uuid} none swap sw 0 0"));
    }

    let mount_point = entry.mount_point.trim();
    if mount_point.is_empty()
        || !mount_point.starts_with('/')
        || mount_point.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(format!(
            "Ponto de montagem inválido para UUID={uuid}: '{}'.",
            entry.mount_point
        ));
    }

    let mut options = entry.options.trim().to_string();
    if options.is_empty() {
        options = default_mount_options(&fstype).to_string();
    }
    if options.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(format!(
            "Opções de montagem inválidas para '{}': '{}'.",
            mount_point, entry.options
        ));
    }

    let pass = fstab_pass(&fstype, mount_point);
    Ok(format!(
        "UUID={uuid} {mount_point} {fstype} {options} 0 {pass}"
    ))
}

/// Versão pública pura de `format_fstab_line`, útil para testes de integração
/// e para pré-visualização na UI sem tocar no sistema de arquivos.
pub fn format_fstab_entry(entry: &MountEntry, uuid: &str) -> Result<String, String> {
    format_fstab_line(entry, uuid)
}

fn default_mount_options(fstype: &str) -> &'static str {
    if fstype == "vfat" {
        "umask=0077,shortname=mixed"
    } else {
        "defaults"
    }
}

fn fstab_pass(fstype: &str, mount_point: &str) -> u8 {
    if fstype == "swap" || fstype == "btrfs" {
        0
    } else if mount_point == "/" {
        1
    } else {
        2
    }
}

/// Renderiza o conteúdo completo do fstab a partir de uma lista de entradas,
/// usando a função `resolve_uuid` para obter o UUID de cada origem.
pub(crate) fn render_fstab_lines<F>(
    entries: &[MountEntry],
    resolve_uuid: &mut F,
) -> Result<String, String>
where
    F: FnMut(&str) -> Result<String, String>,
{
    if entries.is_empty() {
        return Err("Nenhuma entrada de montagem para gerar o fstab.".to_string());
    }

    let mut output = String::new();
    output.push_str(FSTAB_HEADER);
    output.push('\n');

    for entry in entries {
        let source = entry.source.trim();
        if source.is_empty() {
            return Err(format!(
                "Entrada de montagem '{}' sem dispositivo de origem.",
                entry.mount_point
            ));
        }
        let uuid = resolve_uuid(source)?;
        let line = format_fstab_line(entry, &uuid)?;
        output.push_str(&line);
        output.push('\n');
    }

    Ok(output)
}

/// Versão pública para testes/pré-visualização que recebe as entradas e um
/// resolvedor de UUID injetado (sem chamar `blkid`).
pub fn render_fstab_entries_with<F>(
    entries: &[MountEntry],
    resolve_uuid: &mut F,
) -> Result<String, String>
where
    F: FnMut(&str) -> Result<String, String>,
{
    render_fstab_lines(entries, resolve_uuid)
}

/// Renderiza o conteúdo do fstab a partir de `mounted.mounts`, resolvendo os
/// UUIDs com a função injetada (sem I/O de blkid).
pub fn render_fstab_with<F>(
    mounted: &MountedTarget,
    resolve_uuid: &mut F,
) -> Result<String, String>
where
    F: FnMut(&str) -> Result<String, String>,
{
    render_fstab_lines(&mounted.mounts, resolve_uuid)
}

/// Renderiza o conteúdo de `/etc/crypttab` para o mapper `roseus-crypt`.
///
/// Exige o UUID da partição física LUKS; rejeita UUIDs inválidos.
pub fn render_crypttab(luks_source_uuid: &str) -> Result<String, String> {
    let uuid = normalize_uuid(luks_source_uuid)?;
    Ok(format!(
        "{CRYPTTAB_HEADER}\n{CRYPTTAB_NAME} UUID={uuid} none luks\n"
    ))
}

/// Linha do `crypttab` para a swap cifrada com a chave derivada da raiz.
///
/// `initramfs` abre o volume cedo, antes de o kernel procurar a imagem de
/// hibernação; `decrypt_derived` evita uma segunda senha.
pub fn render_crypttab_swap(swap_luks_uuid: &str) -> Result<String, String> {
    let uuid = normalize_uuid(swap_luks_uuid)?;
    Ok(format!(
        "{} UUID={uuid} {CRYPTTAB_NAME} luks,initramfs,keyscript=decrypt_derived\n",
        crate::crypto::SWAP_MAPPER
    ))
}

/// Gera e grava `/target/etc/fstab` e, se a criptografia estiver ativa,
/// `/target/etc/crypttab`.
///
/// `luks_source_uuid` é o UUID da partição física LUKS (não do mapper).
/// Quando `None` ou vazio, usa `mounted.luks_source` automaticamente para
/// consultar o UUID com `blkid`. Sem nenhum dos dois, uma instalação
/// criptografada falha antes de qualquer gravação.
/// Nenhuma senha é lida, recebida, registrada em log ou passada a comandos.
pub fn write_fstab_and_crypttab(
    plan: &InstallPlan,
    mounted: &MountedTarget,
    luks_source_uuid: Option<&str>,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    let encrypted = plan.encrypt || mounted.encrypted;

    let crypttab = if encrypted {
        let raw_uuid = match luks_source_uuid
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            Some(uuid) => uuid.to_string(),
            None => {
                let source = mounted
                    .luks_source
                    .as_deref()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| {
                        "Instalação criptografada exige luks_source_uuid ou mounted.luks_source: informe a partição física LUKS (nunca o mapper /dev/mapper/roseus-crypt).".to_string()
                    })?;
                let uuid = device_uuid(source).map_err(|err| {
                    format!(
                        "Não foi possível obter o UUID da partição LUKS '{source}': {err}"
                    )
                })?;
                log(format!("crypttab: {source} -> UUID={uuid}"));
                uuid
            }
        };
        let mut content = render_crypttab(&raw_uuid)?;
        if let Some(source) = mounted.swap_luks_source.as_deref() {
            let uuid = device_uuid(source)?;
            log(format!("crypttab: swap {source} -> UUID={uuid}"));
            content.push_str(&render_crypttab_swap(&uuid)?);
        }
        Some(content)
    } else {
        None
    };

    let fstab = render_fstab_with(mounted, &mut |source| {
        let uuid = device_uuid(source)?;
        log(format!("fstab: {source} -> UUID={uuid}"));
        Ok(uuid)
    })?;

    ensure_parent_dir(FSTAB_PATH)?;
    write_file_0644(FSTAB_PATH, &fstab)?;
    log(format!("fstab gravado em {FSTAB_PATH}"));

    if let Some(crypttab) = crypttab {
        ensure_parent_dir(CRYPTTAB_PATH)?;
        write_file_0644(CRYPTTAB_PATH, &crypttab)?;
        log(format!(
            "crypttab gravado em {CRYPTTAB_PATH} ({CRYPTTAB_NAME})"
        ));
    } else {
        log("crypttab não gerado (criptografia desabilitada)".to_string());
    }

    Ok(())
}

fn ensure_parent_dir(path: &str) -> Result<(), String> {
    if let Some(parent) = Path::new(path).parent() {
        fs::create_dir_all(parent).map_err(|error| {
            format!(
                "Não foi possível criar o diretório '{}': {error}",
                parent.display()
            )
        })?;
    }
    Ok(())
}

fn write_file_0644(path: &str, contents: &str) -> Result<(), String> {
    fs::write(path, contents).map_err(|error| format!("Não foi possível gravar {path}: {error}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let permissions = fs::Permissions::from_mode(0o644);
        fs::set_permissions(path, permissions).map_err(|error| {
            format!("Não foi possível ajustar as permissões de {path}: {error}")
        })?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const UUID_ROOT: &str = "11111111-2222-3333-4444-555555555555";
    const UUID_EFI: &str = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
    const UUID_SWAP: &str = "01234567-89ab-cdef-0123-456789abcdef";

    fn entry(source: &str, mount_point: &str, fstype: &str, options: &str) -> MountEntry {
        MountEntry {
            source: source.to_string(),
            mount_point: mount_point.to_string(),
            fstype: fstype.to_string(),
            options: options.to_string(),
        }
    }

    #[test]
    fn formata_raiz_ext4_com_pass_1() {
        let mount = entry("/dev/sda2", "/", "ext4", "");
        let line = format_fstab_line(&mount, UUID_ROOT).unwrap();
        assert_eq!(
            line,
            format!("UUID={UUID_ROOT} / ext4 defaults 0 1")
        );
    }

    #[test]
    fn formata_outros_monts_com_pass_2_e_preserva_opcoes() {
        let mount = entry("/dev/sda3", "/home", "xfs", "defaults,noatime");
        let line = format_fstab_line(&mount, UUID_ROOT).unwrap();
        assert_eq!(
            line,
            format!("UUID={UUID_ROOT} /home xfs defaults,noatime 0 2")
        );
    }

    #[test]
    fn formata_efi_vfat_com_opcoes_padrao() {
        let mount = entry("/dev/sda1", "/boot/efi", "vfat", "");
        let line = format_fstab_line(&mount, UUID_EFI).unwrap();
        assert_eq!(
            line,
            format!("UUID={UUID_EFI} /boot/efi vfat umask=0077,shortname=mixed 0 2")
        );

        let custom = entry("/dev/sda1", "/boot/efi", "vfat", "umask=0077");
        let line = format_fstab_line(&custom, UUID_EFI).unwrap();
        assert_eq!(
            line,
            format!("UUID={UUID_EFI} /boot/efi vfat umask=0077 0 2")
        );
    }

    #[test]
    fn formata_swap_como_none_swap_sw_e_pass_0() {
        let mount = entry("/dev/sda4", "/swap", "swap", "ignorado");
        let line = format_fstab_line(&mount, UUID_SWAP).unwrap();
        assert_eq!(line, format!("UUID={UUID_SWAP} none swap sw 0 0"));
    }

    #[test]
    fn formata_btrfs_raiz_e_subvol_com_pass_0_e_subvol_preservado() {
        let root = entry("/dev/sda2", "/", "btrfs", "subvol=@,compress=zstd");
        let line = format_fstab_line(&root, UUID_ROOT).unwrap();
        assert_eq!(
            line,
            format!("UUID={UUID_ROOT} / btrfs subvol=@,compress=zstd 0 0")
        );

        let home = entry("/dev/sda2", "/home", "btrfs", "subvol=@home,compress=zstd");
        let line = format_fstab_line(&home, UUID_ROOT).unwrap();
        assert_eq!(
            line,
            format!("UUID={UUID_ROOT} /home btrfs subvol=@home,compress=zstd 0 0")
        );
    }

    #[test]
    fn normaliza_uuid_em_maiusculas_e_rejeita_invalido() {
        let upper = "AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE";
        assert_eq!(normalize_uuid(upper).unwrap(), UUID_EFI);
        // Partição EFI: toda instalação UEFI passa por aqui.
        assert_eq!(normalize_uuid("2014-ced2\n").unwrap(), "2014-CED2");
        assert!(normalize_uuid("2014CED2").is_err());
        assert!(normalize_uuid("2014-CEG2").is_err());
        assert!(normalize_uuid("").is_err());
        assert!(normalize_uuid("nao-e-uuid").is_err());
        assert!(normalize_uuid("aaaaaaaabbbbccccddddeeeeeeeeeeee").is_err());
        assert!(normalize_uuid("gggggggg-bbbb-cccc-dddd-eeeeeeeeeeee").is_err());
        assert!(format_fstab_line(&entry("/dev/sda2", "/", "ext4", ""), "invalido").is_err());
    }

    #[test]
    fn parseia_saida_do_blkid() {
        assert_eq!(
            parse_uuid_output(&format!("  {}\n", UUID_ROOT.to_uppercase())).unwrap(),
            UUID_ROOT
        );
        assert!(parse_uuid_output("   \n").is_err());
        assert!(parse_uuid_output(&format!("{UUID_ROOT}\n{UUID_EFI}\n")).is_err());
        assert!(parse_uuid_output("sem uuid").is_err());
    }

    #[test]
    fn rejeita_entrada_com_campos_inseguros() {
        let bad_mount = entry("/dev/sda2", "sem-barra", "ext4", "");
        assert!(format_fstab_line(&bad_mount, UUID_ROOT).is_err());

        let space_mount = entry("/dev/sda2", "/com espaco", "ext4", "");
        assert!(format_fstab_line(&space_mount, UUID_ROOT).is_err());

        let bad_options = entry("/dev/sda2", "/", "ext4", "defaults noatime");
        assert!(format_fstab_line(&bad_options, UUID_ROOT).is_err());

        let no_fs = entry("/dev/sda2", "/", "   ", "");
        assert!(format_fstab_line(&no_fs, UUID_ROOT).is_err());
    }

    #[test]
    fn renderiza_fstab_com_cabecalho_e_uuid_por_origem() {
        let mounts = vec![
            entry("/dev/sda1", "/boot/efi", "vfat", "umask=0077"),
            entry("/dev/sda2", "/", "ext4", "errors=remount-ro"),
            entry("/dev/sda3", "/home", "btrfs", "subvol=@home"),
        ];
        let mut resolver = |source: &str| -> Result<String, String> {
            match source {
                "/dev/sda1" => Ok(UUID_EFI.to_string()),
                "/dev/sda2" => Ok(UUID_ROOT.to_string()),
                "/dev/sda3" => Ok(UUID_SWAP.to_string()),
                other => Err(format!("origem desconhecida: {other}")),
            }
        };
        let rendered = render_fstab_entries_with(&mounts, &mut resolver).unwrap();
        let expected = format!(
            "{FSTAB_HEADER}\n\
UUID={UUID_EFI} /boot/efi vfat umask=0077 0 2\n\
UUID={UUID_ROOT} / ext4 errors=remount-ro 0 1\n\
UUID={UUID_SWAP} /home btrfs subvol=@home 0 0\n"
        );
        assert_eq!(rendered, expected);
    }

    #[test]
    fn renderiza_crypttab_com_uuid_da_particao_fisica() {
        let rendered = render_crypttab(UUID_ROOT).unwrap();
        assert_eq!(
            rendered,
            format!("{CRYPTTAB_HEADER}\n{CRYPTTAB_NAME} UUID={UUID_ROOT} none luks\n")
        );
        assert!(render_crypttab("").is_err());
        assert!(render_crypttab("nao-e-uuid").is_err());
    }

    #[test]
    fn device_uuid_rejeita_origem_invalida_sem_executar_comando() {
        assert!(device_uuid("").is_err());
        assert!(device_uuid("sda2").is_err());
        assert!(device_uuid("/dev/").is_err());
        assert!(device_uuid("/dev/sda 2").is_err());
        assert!(device_uuid("/dev/sda2\n").is_err());
    }

    #[test]
    fn render_fstab_rejeita_lista_vazia_ou_origem_vazia() {
        let mut resolver = |_source: &str| -> Result<String, String> { Ok(UUID_ROOT.to_string()) };
        assert!(render_fstab_entries_with(&[], &mut resolver).is_err());

        let mounts = vec![entry("", "/", "ext4", "")];
        assert!(render_fstab_entries_with(&mounts, &mut resolver).is_err());
    }
}
