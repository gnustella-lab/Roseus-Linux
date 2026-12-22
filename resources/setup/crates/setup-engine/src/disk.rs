//! Criação, limpeza e redimensionamento de partições do instalador Roseus.
//!
//! Todas as ferramentas externas são chamadas por crate::exec sem shell.
//! Antes de qualquer operação destrutiva, os argumentos e o plano são
//! validados para evitar alterações parciais em casos não suportados.
//!
//! Antes de apagar um disco (modo Apagar disco), o alvo é liberado:
//! sistemas de arquivos montados são desmontados (do mais profundo para o
//! mais raso), swaps ativas são desligadas e holders de device-mapper
//! (LUKS/LVM) ou MD são desativados de cima para baixo. Montagens do
//! sistema/ambiente ao vivo nunca são desmontadas. Se algo continuar em uso,
//! a operação falha antes de escrever no disco.
//!
//! Depois de apagar, criar ou redimensionar, a tabela do kernel é conferida
//! contra a tabela em disco (/sys/class/block e sfdisk -J). `partprobe` é só
//! o gatilho de releitura: uma falha dele não é ignorada se o kernel ainda
//! mostrar partições diferentes das esperadas.
//!
//! Redimensionamento (modo Alongside):
//! - Sem alongside_resize, resize_existing_partition apenas retorna Ok(()).
//! - Com alongside_resize, apenas partições ext4 e NTFS desmontadas são
//!   suportadas.
//!   A geometria é lida com "sfdisk -J" (sem alterar nada), o tipo com
//!   "blkid" e a partição montada é recusada lendo /proc/mounts. Só depois
//!   disso o sistema de arquivos é reduzido (e2fsck -f -y e
//!   resize2fs <part> <alvo>K, ou ntfsresize) e a tabela é encolhida com
//!   "sfdisk -N <N>".
//! - Qualquer outro sistema de arquivos (btrfs, xfs, f2fs, vfat, swap, LUKS),
//!   partição montada, geometria inválida ou tamanho que não seja menor que o
//!   atual retorna erro claro antes de tocar no disco. Se o e2fsck falhar,
//!   nada é redimensionado.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use setup_plan::{partition_device, InstallPlan, PartitionPlan, PartitionRole};

use crate::exec;

const MIB: u64 = 1024 * 1024;
const GPT_MAX_PARTITIONS: u32 = 128;
const SYS_BLOCK: &str = "/sys/class/block";
const MOUNTINFO_PATH: &str = "/proc/self/mountinfo";
const PROC_SWAPS_PATH: &str = "/proc/swaps";
/// `/sys/class/block/<dev>/start` e `size` são sempre setores de 512 bytes.
const KERNEL_SECTOR_BYTES: u64 = 512;

/// Limpa a tabela de partições e assinaturas do disco.
///
/// Primeiro libera o disco (desmonta, desliga swap e desativa holders; falha
/// antes de escrever se algo continuar em uso). Depois executa sgdisk
/// --zap-all; wipefs -a (melhor esforço); partprobe + udevadm settle e confere
/// que o kernel não expõe mais nenhuma partição do disco.
pub fn wipe_disk(disk: &str) -> Result<(), String> {
    validate_device_path(disk)?;

    prepare_target_disk_for_wipe(disk)?;

    // Apaga assinaturas (LUKS/LVM/FS) dentro das partições antigas antes de
    // destruir a tabela; senão um VG `roseus` antigo pode voltar a ser
    // detectado e ativado no mesmo deslocamento da nova partição.
    if let Ok(listing) = exec::run("lsblk", &["-ln", "-o", "PATH", disk], None) {
        for path in listing.lines().map(str::trim) {
            if path.starts_with("/dev/") && path != disk {
                let _ = exec::run("wipefs", &["-a", path], None);
            }
        }
    }

    exec::run("sgdisk", &["--zap-all", disk], None)
        .map_err(|e| format!("falha ao apagar a tabela de partições de {disk}: {e}"))?;

    // Melhor esforço: remove assinaturas residuais de FS/RAID/LVM.
    let _ = exec::run("wipefs", &["-a", disk], None);

    sync_kernel_table(
        disk,
        &[],
        &format!("a tabela de partições de {disk} foi apagada"),
    )
}

/// Apaga o disco e cria uma tabela GPT nova com as partições do plano.
///
/// Valida todas as partições antes de chamar wipe_disk, para que um plano
/// inválido nunca apague o disco. As partições são criadas numa única chamada
/// ao sgdisk (uma única escrita de tabela) e o resultado é conferido no kernel
/// antes de retornar. Retorna os dispositivos /dev/... criados para os índices
/// 1..=parts.len().
pub fn create_gpt_partitions(
    disk: &str,
    parts: &[PartitionPlan],
) -> Result<Vec<String>, String> {
    validate_device_path(disk)?;
    validate_partitions_for_create(parts)?;

    let count = parts.len() as u32;
    let argv = build_sgdisk_create_all_argv(parts, 1, disk)?;

    wipe_disk(disk)?;

    run_sgdisk(&argv, &format!("falha ao criar as partições GPT em {disk}"))?;

    let table = read_disk_table(disk).map_err(|e| {
        format!(
            "as partições foram criadas em {disk}, mas não foi possível conferir a tabela em disco: {e}; reinicie o sistema antes de continuar"
        )
    })?;
    validate_created_indices(&table, 1, count, true)?;
    let expected = expected_extents(&table)?;
    sync_kernel_table(
        disk,
        &expected,
        &format!("as partições de {disk} foram criadas na tabela em disco"),
    )?;

    Ok((1..=count).map(|index| partition_device(disk, index)).collect())
}

/// Cria novas partições no espaço livre de um disco existente, sem apagar a
/// tabela atual.
///
/// Descobre o maior índice existente via sfdisk -J (ou usa existing_count,
/// o que for maior), valida a soma dos tamanhos contra o espaço livre real e
/// cria cada partição em um índice explícito para que os dispositivos
/// retornados correspondam às partições realmente criadas. Se size_mib for
/// None, a última partição usa todo o espaço restante (sgdisk ...:0:0).
pub fn create_partitions_append(
    disk: &str,
    disk_size_bytes: u64,
    parts: &[PartitionPlan],
    existing_count: u32,
) -> Result<Vec<String>, String> {
    validate_device_path(disk)?;
    validate_partitions_for_create(parts)?;
    if disk_size_bytes == 0 {
        return Err("tamanho do disco inválido (0 bytes)".to_string());
    }

    let table = match read_disk_table(disk) {
        Ok(table) => Some(table),
        Err(err) => {
            if existing_count > 0 {
                return Err(format!(
                    "não foi possível ler a tabela de partições de {disk}: {err}"
                ));
            }
            // Disco sem tabela legível e sem partições existentes informadas:
            // segue com a capacidade total; o sgdisk ainda valida o espaço.
            None
        }
    };

    let discovered_max = table
        .as_ref()
        .map(DiskTable::max_partition_number)
        .unwrap_or(0);
    let last_existing = discovered_max.max(existing_count);
    let free_bytes = table
        .as_ref()
        .map(|table| table.free_bytes(disk_size_bytes))
        .unwrap_or(disk_size_bytes);

    validate_append_capacity(parts, free_bytes)?;

    let count = parts.len() as u32;
    let first_index = last_existing
        .checked_add(1)
        .ok_or_else(|| "índice de partição excedeu o limite".to_string())?;
    let last_index = last_existing
        .checked_add(count)
        .ok_or_else(|| "índice de partição excedeu o limite".to_string())?;
    if last_index > GPT_MAX_PARTITIONS {
        return Err(format!(
            "a criação excederia o limite de {GPT_MAX_PARTITIONS} partições GPT (último índice {last_index})"
        ));
    }

    let argv = build_sgdisk_create_all_argv(parts, first_index, disk)?;
    run_sgdisk(&argv, &format!("falha ao criar as partições em {disk}"))?;

    let table = read_disk_table(disk).map_err(|e| {
        format!(
            "as partições foram criadas em {disk}, mas não foi possível conferir a tabela em disco: {e}; reinicie o sistema antes de continuar"
        )
    })?;
    validate_created_indices(&table, first_index, last_index, false)?;
    let expected = expected_extents(&table)?;
    sync_kernel_table(
        disk,
        &expected,
        &format!("as novas partições de {disk} foram criadas na tabela em disco"),
    )?;

    Ok((0..parts.len())
        .map(|offset| partition_device(disk, first_index + offset as u32))
        .collect())
}

/// Redimensiona a partição indicada em plan.alongside_resize, se houver.
///
/// Ver o comentário do módulo para o caminho suportado (apenas ext4). Sem
/// alongside_resize, retorna Ok(()) sem executar nenhum comando.
pub fn resize_existing_partition(plan: &InstallPlan) -> Result<(), String> {
    let resize = match &plan.alongside_resize {
        Some(resize) => resize,
        None => return Ok(()),
    };

    validate_device_path(&plan.disk.path)?;
    validate_device_path(&resize.partition)?;

    if resize.new_size_bytes == 0 {
        return Err("novo tamanho da partição é 0 bytes".to_string());
    }
    if resize.new_size_bytes < MIB {
        return Err(format!(
            "novo tamanho da partição é menor que 1 MiB ({} bytes)",
            resize.new_size_bytes
        ));
    }

    let disk = resolve_device_path(&plan.disk.path);
    let partition = resolve_device_path(&resize.partition);

    if let Ok(mounts) = std::fs::read_to_string("/proc/mounts") {
        if is_device_mounted(&mounts, &partition)
            || is_device_mounted(&mounts, resize.partition.trim_end_matches('/'))
        {
            return Err(format!(
                "redimensionamento automático recusado: a partição {partition} está montada"
            ));
        }
    }

    let fstype = exec::run(
        "blkid",
        &["-o", "value", "-s", "TYPE", partition.as_str()],
        None,
    )
        .map_err(|e| {
            format!(
                "não foi possível identificar o sistema de arquivos de {partition}: {e}"
            )
        })?;
    let fstype = fstype.trim();
    if !matches!(fstype, "ext4" | "ntfs") {
        let found = if fstype.is_empty() {
            "desconhecido"
        } else {
            fstype
        };
        return Err(format!(
            "redimensionamento automático suportado apenas para ext4 e NTFS (partição {partition} contém '{found}')"
        ));
    }

    let table = read_disk_table(&disk)?;
    let part = find_partition(&table, &partition)
        .or_else(|| find_partition(&table, &resize.partition))
        .ok_or_else(|| format!("partição {partition} não encontrada na tabela de {disk}"))?;

    let current_bytes = part
        .size_sectors
        .checked_mul(table.sector_size)
        .ok_or_else(|| "tamanho atual da partição excedeu o limite numérico".to_string())?;
    if resize.new_size_bytes >= current_bytes {
        return Err(format!(
            "o novo tamanho ({}) deve ser menor que o tamanho atual da partição ({current_bytes} bytes)",
            resize.new_size_bytes
        ));
    }

    let target_sectors = resize.new_size_bytes / table.sector_size;
    if target_sectors == 0 {
        return Err("novo tamanho menor que um setor do disco".to_string());
    }
    let target_bytes = target_sectors
        .checked_mul(table.sector_size)
        .ok_or_else(|| "novo tamanho da partição excedeu o limite numérico".to_string())?;
    let fs_kib = target_bytes / 1024;
    if fs_kib == 0 {
        return Err("novo tamanho do sistema de arquivos é 0 KiB".to_string());
    }
    // Garante que todas as ferramentas necessárias existem antes de alterar
    // qualquer coisa no disco.
    let fs_tools: &[&str] = if fstype == "ntfs" {
        &["ntfsresize"]
    } else {
        &["e2fsck", "resize2fs"]
    };
    for tool in fs_tools.iter().chain(&["sfdisk", "partprobe", "udevadm"]) {
        if !exec::which(tool) {
            return Err(format!(
                "ferramenta necessária ausente para redimensionar {partition}: {tool}"
            ));
        }
    }

    // A partir daqui há alterações. Ordem segura: primeiro o sistema de
    // arquivos, depois a tabela de partições. Se a verificação falhar, nada
    // muda; se o sfdisk falhar, o sistema de arquivos reduzido continua íntegro
    // dentro de uma partição maior.
    if fstype == "ntfs" {
        shrink_ntfs(&partition, target_bytes)?;
    } else {
        // O alvo do resize2fs é arredondado para baixo em KiB ("<n>K"),
        // garantindo que o sistema de arquivos caiba na partição.
        exec::run_accepting_codes("e2fsck", &["-f", "-y", partition.as_str()], &[1]).map_err(
            |e| format!("e2fsck falhou em {partition}; nenhuma alteração de tamanho foi feita: {e}"),
        )?;
        let target_arg = format!("{fs_kib}K");
        exec::run("resize2fs", &[partition.as_str(), target_arg.as_str()], None)
            .map_err(|e| format!("resize2fs falhou em {partition}: {e}"))?;
    }

    // sfdisk e não parted: em modo script o parted recusa encolher partição.
    // Com -N e o início omitido, só o tamanho muda; tipo, nome e UUID ficam.
    let number_arg = part.number.to_string();
    exec::run(
        "sfdisk",
        &["--no-reread", "--no-tell-kernel", "-N", number_arg.as_str(), disk.as_str()],
        Some(&format!(",{target_sectors}\n")),
    )
    .map_err(|e| {
        format!("sfdisk falhou ao reduzir a partição {number_arg} de {disk}: {e}")
    })?;

    let table = read_disk_table(disk.as_str())?;
    let expected = expected_extents(&table)?;
    sync_kernel_table(
        disk.as_str(),
        &expected,
        &format!("a partição {number_arg} de {disk} foi reduzida na tabela em disco"),
    )
}

/// Reduz um NTFS. O `ntfsresize` recusa sozinho um volume sujo ou com o
/// Windows hibernado (Inicialização Rápida); o ensaio com `--no-action` faz a
/// recusa acontecer antes de qualquer escrita.
fn shrink_ntfs(partition: &str, target_bytes: u64) -> Result<(), String> {
    let size = target_bytes.to_string();
    exec::run(
        "ntfsresize",
        &["--no-action", "--no-progress-bar", "--size", &size, partition],
        Some("y\n"),
    )
    .map_err(|e| {
        format!(
            "o Windows em {partition} não pode ser reduzido agora e nada foi alterado. \
             No Windows, desative a Inicialização Rápida, rode o chkdsk e desligue por \
             completo antes de tentar de novo: {e}"
        )
    })?;
    exec::run(
        "ntfsresize",
        &["--no-progress-bar", "--size", &size, partition],
        Some("y\n"),
    )
    .map(|_| ())
    .map_err(|e| format!("ntfsresize falhou em {partition}: {e}"))
}

/// Menor raiz aceita ao lado de outro sistema.
const MIN_ALONGSIDE_ROOT_MIB: u64 = 20 * 1024;

/// Confere se existe um único trecho livre que comporte as partições novas.
///
/// O total livre não basta: espalhado em pedaços, a raiz cairia num resto de
/// poucos MiB e a cópia do sistema falharia no meio.
pub fn ensure_contiguous_space(disk: &str, parts: &[PartitionPlan]) -> Result<(), String> {
    let gap_mib = read_disk_table(disk)?.largest_gap_bytes() / MIB;
    let needed: u64 =
        parts.iter().filter_map(|part| part.size_mib).sum::<u64>() + MIN_ALONGSIDE_ROOT_MIB;
    if gap_mib < needed {
        return Err(format!(
            "o maior espaço livre contínuo de {disk} tem {gap_mib} MiB; são necessários {needed} MiB"
        ));
    }
    Ok(())
}

fn validate_device_path(path: &str) -> Result<(), String> {
    if path.is_empty() {
        return Err("caminho de dispositivo vazio".to_string());
    }
    if !path.starts_with("/dev/") || path.len() <= "/dev/".len() {
        return Err(format!(
            "caminho de dispositivo inválido (esperado /dev/...): {path:?}"
        ));
    }
    if path.chars().any(|c| c.is_whitespace() || c == '\0') {
        return Err(format!(
            "caminho de dispositivo contém caracteres inválidos: {path:?}"
        ));
    }
    if path.split('/').skip(1).any(|component| {
        component.is_empty() || component == "." || component == ".."
    }) {
        return Err(format!("caminho de dispositivo inválido: {path:?}"));
    }
    Ok(())
}

fn resolve_device_path(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    std::fs::canonicalize(trimmed)
        .ok()
        .and_then(|resolved| resolved.to_str().map(|s| s.to_string()))
        .unwrap_or_else(|| trimmed.to_string())
}

fn validate_partitions_for_create(parts: &[PartitionPlan]) -> Result<(), String> {
    if parts.is_empty() {
        return Err("nenhuma partição para criar".to_string());
    }
    if parts.len() > GPT_MAX_PARTITIONS as usize {
        return Err(format!(
            "quantidade de partições ({}) excede o limite GPT de {GPT_MAX_PARTITIONS}",
            parts.len()
        ));
    }
    for (idx, part) in parts.iter().enumerate() {
        if let Some(device) = &part.device {
            return Err(format!(
                "a partição {} ({:?}) aponta para o dispositivo existente {device} e não pode ser criada",
                idx + 1,
                part.role
            ));
        }
        if part.size_mib == Some(0) {
            return Err(format!(
                "tamanho inválido (0 MiB) para a partição {} ({:?})",
                idx + 1,
                part.role
            ));
        }
        if part.size_mib.is_none() && idx + 1 != parts.len() {
            return Err(format!(
                "somente a última partição pode usar o espaço restante (partição {} sem tamanho)",
                idx + 1
            ));
        }
    }
    Ok(())
}

fn gpt_type_code(role: PartitionRole) -> &'static str {
    match role {
        PartitionRole::Efi => "ef00",
        PartitionRole::BiosGrub => "ef02",
        PartitionRole::Root
        | PartitionRole::Home
        | PartitionRole::Data
        | PartitionRole::Boot => "8300",
        PartitionRole::Swap => "8200",
    }
}

fn gpt_partition_label(role: PartitionRole) -> &'static str {
    match role {
        PartitionRole::Efi => "EFI",
        PartitionRole::BiosGrub => "BIOS",
        PartitionRole::Boot => "BOOT",
        PartitionRole::Root => "ROOT",
        PartitionRole::Home => "HOME",
        PartitionRole::Swap => "SWAP",
        PartitionRole::Data => "DATA",
    }
}

/// Opções do sgdisk para uma partição (`-n`, `-t`, `-c`), sem o disco.
/// number = None usa 0 (próxima partição livre); Some(n) usa o índice n.
fn sgdisk_partition_args(part: &PartitionPlan, number: Option<u32>) -> Result<Vec<String>, String> {
    let num = match number {
        Some(0) => {
            return Err("número de partição 0 não é válido para criação explícita".to_string())
        }
        Some(n) => n.to_string(),
        None => "0".to_string(),
    };
    let new_spec = match part.size_mib {
        Some(0) => {
            return Err(format!(
                "tamanho inválido (0 MiB) para a partição {:?}",
                part.role
            ))
        }
        Some(mib) => format!("{num}:0:+{mib}M"),
        None => format!("{num}:0:0"),
    };
    Ok(vec![
        "-n".to_string(),
        new_spec,
        "-t".to_string(),
        format!("{num}:{}", gpt_type_code(part.role)),
        "-c".to_string(),
        format!("{num}:{}", gpt_partition_label(part.role)),
    ])
}

/// Monta o argv completo do sgdisk para uma única partição (disco por último).
#[cfg(test)]
fn build_sgdisk_create_argv(
    part: &PartitionPlan,
    number: Option<u32>,
    disk: &str,
) -> Result<Vec<String>, String> {
    let mut argv = sgdisk_partition_args(part, number)?;
    argv.push(disk.to_string());
    Ok(argv)
}

/// Monta uma única chamada ao sgdisk criando todas as partições do plano.
/// first_index é o primeiro índice GPT (1 no disco apagado; seguinte ao maior
/// existente no modo append). Uma chamada evita reescritas/uevents
/// intermediários da tabela entre partições.
fn build_sgdisk_create_all_argv(
    parts: &[PartitionPlan],
    first_index: u32,
    disk: &str,
) -> Result<Vec<String>, String> {
    let mut argv = Vec::new();
    for (offset, part) in parts.iter().enumerate() {
        let offset = u32::try_from(offset)
            .map_err(|_| "quantidade de partições excede o limite numérico".to_string())?;
        let index = first_index
            .checked_add(offset)
            .ok_or_else(|| "índice de partição excedeu o limite numérico".to_string())?;
        argv.extend(sgdisk_partition_args(part, Some(index))?);
    }
    argv.push(disk.to_string());
    Ok(argv)
}

fn run_sgdisk(argv: &[String], context: &str) -> Result<(), String> {
    let refs: Vec<&str> = argv.iter().map(String::as_str).collect();
    exec::run("sgdisk", &refs, None)
        .map(|_| ())
        .map_err(|e| format!("{context}: {e}"))
}

fn read_disk_table(disk: &str) -> Result<DiskTable, String> {
    let output = exec::run("sfdisk", &["-J", disk], None)
        .map_err(|e| format!("sfdisk -J falhou em {disk}: {e}"))?;
    parse_sfdisk_table(&output)
}

// ---------------------------------------------------------------------------
// Liberação do disco-alvo antes de apagar
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct MountRecord {
    dev_id: String,
    mount_point: String,
    order: usize,
}

fn unescape_mountinfo_field(field: &str) -> String {
    let bytes = field.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\'
            && i + 3 < bytes.len()
            && (b'0'..=b'7').contains(&bytes[i + 1])
            && (b'0'..=b'7').contains(&bytes[i + 2])
            && (b'0'..=b'7').contains(&bytes[i + 3])
        {
            let value = ((bytes[i + 1] - b'0') as u16) * 64
                + ((bytes[i + 2] - b'0') as u16) * 8
                + (bytes[i + 3] - b'0') as u16;
            if value <= 255 {
                out.push(value as u8);
                i += 4;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Extrai dispositivo (major:minor), ponto de montagem e ordem de
/// `/proc/self/mountinfo`. Linhas malformadas são ignoradas.
fn parse_mountinfo(content: &str) -> Vec<MountRecord> {
    content
        .lines()
        .enumerate()
        .filter_map(|(order, line)| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() < 5 || !fields[2].contains(':') {
                return None;
            }
            Some(MountRecord {
                dev_id: fields[2].to_string(),
                mount_point: unescape_mountinfo_field(fields[4]),
                order,
            })
        })
        .collect()
}

fn mount_depth(mount_point: &str) -> usize {
    mount_point
        .split('/')
        .filter(|segment| !segment.is_empty())
        .count()
}

/// Seleciona montagens cujo dispositivo pertence ao disco-alvo e as ordena
/// para desmontagem: mais profundas primeiro; sobreposições no mesmo ponto
/// desmontam na ordem inversa da montagem.
fn mounts_for_devices(records: &[MountRecord], devices: &BTreeSet<String>) -> Vec<MountRecord> {
    let mut selected: Vec<MountRecord> = records
        .iter()
        .filter(|record| devices.contains(&record.dev_id))
        .cloned()
        .collect();
    selected.sort_by(|left, right| {
        mount_depth(&right.mount_point)
            .cmp(&mount_depth(&left.mount_point))
            .then_with(|| right.mount_point.len().cmp(&left.mount_point.len()))
            .then_with(|| right.order.cmp(&left.order))
    });
    selected
}

fn read_mount_records() -> Result<Vec<MountRecord>, String> {
    fs::read_to_string(MOUNTINFO_PATH)
        .map(|content| parse_mountinfo(&content))
        .map_err(|e| format!("não foi possível ler {MOUNTINFO_PATH}: {e}"))
}

/// Montagens que nunca podem ser desmontadas pelo instalador: o sistema em
/// execução e a mídia ao vivo. `/run/media` e outros pontos de automontagem
/// não estão nesta lista.
fn is_protected_mountpoint(mount_point: &str) -> bool {
    let normalized = mount_point.trim_end_matches('/');
    if normalized.is_empty() {
        return true;
    }
    const PROTECTED: &[&str] = &[
        "/run/live", "/rofs", "/cow", "/usr", "/lib", "/lib64", "/bin", "/sbin", "/etc",
        "/dev", "/proc", "/sys",
    ];
    PROTECTED.iter().any(|prefix| {
        normalized == *prefix
            || normalized
                .strip_prefix(prefix)
                .map(|rest| rest.starts_with('/'))
                .unwrap_or(false)
    })
}

/// Extrai os dispositivos de swap ativos de `/proc/swaps`.
fn parse_proc_swaps(content: &str) -> Vec<String> {
    content
        .lines()
        .skip(1)
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let filename = fields.next()?;
            fields.next()?;
            Some(unescape_mountinfo_field(filename))
        })
        .collect()
}

#[derive(Debug, Clone)]
struct BlockNode {
    path: String,
    dev_id: Option<String>,
}

/// Árvore de bloqueio do disco-alvo: disco, partições e holders
/// (device-mapper, MD), incluindo partições de holders (ex.: `md0p1`),
/// obtidos de `/sys/class/block`.
#[derive(Debug, Default)]
struct BlockTree {
    disk_name: String,
    nodes: BTreeMap<String, BlockNode>,
    partition_edges: BTreeMap<String, Vec<String>>,
    holder_edges: BTreeMap<String, Vec<String>>,
}

impl BlockTree {
    fn dev_ids(&self) -> BTreeSet<String> {
        self.nodes
            .values()
            .filter_map(|node| node.dev_id.clone())
            .collect()
    }

    fn device_path_for_id(&self, dev_id: &str) -> Option<String> {
        self.nodes
            .values()
            .find(|node| node.dev_id.as_deref() == Some(dev_id))
            .map(|node| node.path.clone())
    }

    /// Ordem de desativação dos holders: filhos antes do pai. Ex.: um LV
    /// LVM (dm-1) sobre um mapper LUKS (dm-0) sai antes do mapper LUKS.
    fn holder_release_order(&self) -> Vec<String> {
        fn visit(
            tree: &BlockTree,
            parent: &str,
            visited: &mut BTreeSet<String>,
            out: &mut Vec<String>,
        ) {
            if let Some(partitions) = tree.partition_edges.get(parent) {
                for partition in partitions {
                    if visited.insert(partition.clone()) {
                        visit(tree, partition, visited, out);
                    }
                }
            }
            if let Some(holders) = tree.holder_edges.get(parent) {
                for holder in holders {
                    if visited.insert(holder.clone()) {
                        visit(tree, holder, visited, out);
                        out.push(holder.clone());
                    }
                }
            }
        }

        let mut out = Vec::new();
        let mut visited = BTreeSet::new();
        visit(self, &self.disk_name, &mut visited, &mut out);
        out
    }

    fn holder_descriptions(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (parent, children) in &self.holder_edges {
            for child in children {
                out.push(format!(
                    "/dev/{child} depende de /dev/{parent} (holder ativo)"
                ));
            }
        }
        out
    }

    /// Caminho de nó correspondente a um argumento de dispositivo (aceita
    /// symlinks como `/dev/mapper/nome` e `/dev/disk/by-*`).
    fn resolve_node_path(&self, raw: &str) -> Option<String> {
        let canonical = fs::canonicalize(raw)
            .ok()
            .and_then(|path| path.to_str().map(str::to_string))
            .unwrap_or_else(|| raw.to_string());
        self.nodes
            .values()
            .find(|node| node.path == canonical)
            .map(|node| node.path.clone())
    }
}

fn sys_block_dir(name: &str) -> std::path::PathBuf {
    Path::new(SYS_BLOCK).join(name)
}

fn add_block_node(tree: &mut BlockTree, name: &str, path: &str) {
    let dev_id = fs::read_to_string(sys_block_dir(name).join("dev"))
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    tree.nodes.insert(
        name.to_string(),
        BlockNode {
            path: path.to_string(),
            dev_id,
        },
    );
}

/// Percorre recursivamente partições e holders de um dispositivo de bloco.
/// Além das partições diretas do disco, inclui partições de holders (ex.:
/// `md0p1`, `dm-0p1`) e holders empilhados, para que montagens/swap nesses
/// dispositivos também sejam identificadas e liberadas.
fn collect_node_children(
    tree: &mut BlockTree,
    parent: &str,
    visited: &mut BTreeSet<String>,
) -> Result<(), String> {
    let sys_dir = sys_block_dir(parent);

    let entries = match fs::read_dir(&sys_dir) {
        Ok(entries) => entries,
        Err(err) => {
            return Err(format!(
                "não foi possível inspecionar {}: {err}",
                sys_dir.display()
            ))
        }
    };
    let mut partitions: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().join("partition").is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| !name.is_empty())
        .collect();
    partitions.sort();
    for partition in partitions {
        if !tree.nodes.contains_key(&partition) {
            add_block_node(tree, &partition, &format!("/dev/{partition}"));
        }
        tree.partition_edges
            .entry(parent.to_string())
            .or_default()
            .push(partition.clone());
        if visited.insert(partition.clone()) {
            collect_node_children(tree, &partition, visited)?;
        }
    }

    let holders_dir = sys_dir.join("holders");
    let holder_entries = match fs::read_dir(&holders_dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => {
            return Err(format!(
                "não foi possível inspecionar holders em {}: {err}",
                holders_dir.display()
            ))
        }
    };
    let mut holders: Vec<String> = holder_entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| !name.is_empty())
        .collect();
    holders.sort();
    for holder in holders {
        if !tree.nodes.contains_key(&holder) {
            add_block_node(tree, &holder, &format!("/dev/{holder}"));
        }
        tree.holder_edges
            .entry(parent.to_string())
            .or_default()
            .push(holder.clone());
        if visited.insert(holder.clone()) {
            collect_node_children(tree, &holder, visited)?;
        }
    }
    Ok(())
}

fn collect_block_tree(disk: &str) -> Result<BlockTree, String> {
    let disk_path = resolve_device_path(disk);
    let disk_name = Path::new(&disk_path)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .ok_or_else(|| format!("nome de dispositivo inválido para {disk:?}"))?
        .to_string();
    let sys_dir = sys_block_dir(&disk_name);
    if !sys_dir.is_dir() {
        return Err(format!(
            "não foi possível inspecionar {disk}: {} não existe",
            sys_dir.display()
        ));
    }

    let mut tree = BlockTree {
        disk_name: disk_name.clone(),
        ..BlockTree::default()
    };
    add_block_node(&mut tree, &disk_name, &disk_path);
    let mut visited = BTreeSet::new();
    collect_node_children(&mut tree, &disk_name, &mut visited)?;
    Ok(tree)
}

/// Descreve o que ainda mantém o disco-alvo em uso, para diagnóstico.
fn describe_blockers(tree: &BlockTree) -> Option<String> {
    let mut items = Vec::new();
    let devices = tree.dev_ids();

    if let Ok(records) = read_mount_records() {
        for mount in mounts_for_devices(&records, &devices) {
            let device = tree
                .device_path_for_id(&mount.dev_id)
                .unwrap_or(mount.dev_id);
            items.push(format!("{device} montado em {}", mount.mount_point));
        }
    }

    if let Ok(content) = fs::read_to_string(PROC_SWAPS_PATH) {
        for swap in parse_proc_swaps(&content) {
            if let Some(path) = tree.resolve_node_path(&swap) {
                items.push(format!("{path} em uso como swap ativa"));
            }
        }
    }

    items.extend(tree.holder_descriptions());
    items.sort();
    items.dedup();
    if items.is_empty() {
        None
    } else {
        Some(items.join("; "))
    }
}

fn describe_in_use(disk: &str) -> Option<String> {
    collect_block_tree(disk)
        .ok()
        .and_then(|tree| describe_blockers(&tree))
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum HolderAction {
    CloseLuks(String),
    RemoveDm(String),
    StopMd(String),
}

fn validate_holder_token(holder: &str, token: &str) -> Result<(), String> {
    if token.is_empty()
        || token.starts_with('-')
        || token.contains('/')
        || token
            .chars()
            .any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(format!(
            "nome de dispositivo associado ao holder {holder} não é seguro para desativação automática: {token:?}"
        ));
    }
    Ok(())
}

fn plan_holder_action(
    holder: &str,
    dm: Option<(&str, &str)>,
    is_md: bool,
) -> Result<HolderAction, String> {
    if let Some((name, uuid)) = dm {
        validate_holder_token(holder, name)?;
        if uuid.starts_with("CRYPT-LUKS") {
            Ok(HolderAction::CloseLuks(name.to_string()))
        } else {
            Ok(HolderAction::RemoveDm(name.to_string()))
        }
    } else if is_md {
        if holder.is_empty()
            || holder.contains('/')
            || holder
                .chars()
                .any(|c| c.is_control() || c.is_whitespace())
        {
            return Err(format!("nome de array MD inválido para desativação: {holder:?}"));
        }
        Ok(HolderAction::StopMd(format!("/dev/{holder}")))
    } else {
        Err(format!(
            "o dispositivo {holder} mantém o disco-alvo em uso e não é um holder LUKS/LVM/MD reconhecido; desative-o manualmente"
        ))
    }
}

fn read_sys_text(path: &Path) -> Result<String, String> {
    fs::read_to_string(path)
        .map(|value| value.trim().to_string())
        .map_err(|e| format!("não foi possível ler {}: {e}", path.display()))
}

fn deactivate_holder(holder: &str) -> Result<(), String> {
    let dir = sys_block_dir(holder);
    let dm_dir = dir.join("dm");
    let action = if dm_dir.is_dir() {
        let name = read_sys_text(&dm_dir.join("name"))?;
        let uuid = fs::read_to_string(dm_dir.join("uuid"))
            .map(|value| value.trim().to_string())
            .unwrap_or_default();
        plan_holder_action(holder, Some((name.as_str(), uuid.as_str())), false)?
    } else if dir.join("md").is_dir() {
        plan_holder_action(holder, None, true)?
    } else {
        plan_holder_action(holder, None, false)?
    };

    let failure = match action {
        HolderAction::CloseLuks(name) => {
            exec::run("cryptsetup", &["close", name.as_str()], None)
                .map(|_| ())
                .map_err(|e| format!("falha ao fechar o mapper LUKS {name} (holder {holder}): {e}"))
        }
        HolderAction::RemoveDm(name) => exec::run("dmsetup", &["remove", name.as_str()], None)
            .map(|_| ())
            .map_err(|e| format!("falha ao desativar o dispositivo mapeado {name} (holder {holder}): {e}")),
        HolderAction::StopMd(path) => exec::run("mdadm", &["--stop", path.as_str()], None)
            .map(|_| ())
            .map_err(|e| format!("falha ao parar o array MD {path} (holder {holder}): {e}")),
    };
    failure.map_err(|err| {
        format!(
            "{err}; o disco ainda não foi apagado. Desative o uso manualmente ou reinicie o sistema antes de tentar novamente"
        )
    })
}

fn topmost_mount_at<'a>(records: &'a [MountRecord], mount_point: &str) -> Option<&'a MountRecord> {
    records
        .iter()
        .filter(|record| record.mount_point == mount_point)
        .max_by_key(|record| record.order)
}

/// Seleciona as montagens do alvo que podem ser desmontadas com segurança.
/// Recusa montagens do sistema/ambiente ao vivo e montagens do alvo que
/// estejam cobertas por um overmount de outro dispositivo (desmontar por
/// caminho removeria o filesystem errado).
fn select_releasable_target_mounts(
    tree: &BlockTree,
    records: &[MountRecord],
    devices: &BTreeSet<String>,
) -> Result<Vec<MountRecord>, String> {
    let mounts = mounts_for_devices(records, devices);
    for mount in &mounts {
        let device = tree
            .device_path_for_id(&mount.dev_id)
            .unwrap_or_else(|| mount.dev_id.clone());
        if is_protected_mountpoint(&mount.mount_point) {
            return Err(format!(
                "operação recusada: {device} está montado em {} e faz parte do sistema/ambiente ao vivo em execução",
                mount.mount_point
            ));
        }
        if let Some(top) = topmost_mount_at(records, &mount.mount_point) {
            if !devices.contains(&top.dev_id) {
                return Err(format!(
                    "não é possível desmontar {device} montado em {}: há outra montagem (dispositivo {}) sobre o mesmo ponto, fora do disco-alvo; desmonte-a manualmente antes de tentar novamente. O disco ainda não foi apagado",
                    mount.mount_point, top.dev_id
                ));
            }
        }
        if let Some(nested) = records.iter().find(|record| {
            !devices.contains(&record.dev_id)
                && record.mount_point != mount.mount_point
                && path_within_mountpoint(&record.mount_point, &mount.mount_point)
        }) {
            return Err(format!(
                "não é possível desmontar {device} montado em {}: há outra montagem (dispositivo {}) em {} dentro dele; desmonte-a manualmente antes de tentar novamente. O disco ainda não foi apagado",
                mount.mount_point, nested.dev_id, nested.mount_point
            ));
        }
    }
    Ok(mounts)
}

fn path_within_mountpoint(path: &str, mount_point: &str) -> bool {
    if !path.starts_with('/') {
        return false;
    }
    let mount_point = mount_point.trim_end_matches('/');
    if mount_point.is_empty() {
        return true;
    }
    path == mount_point
        || path
            .strip_prefix(mount_point)
            .map(|rest| rest.starts_with('/'))
            .unwrap_or(false)
}

/// Um swapfile em `/proc/swaps` pertence ao alvo quando a montagem mais
/// específica que o cobre (considerando montagens aninhadas e sobreposições)
/// é de um dispositivo do alvo. Ex.: um swapfile em `<alvo>/outro/swap`, com
/// outro filesystem montado em `<alvo>/outro`, não é do alvo.
fn swapfile_on_target_mounts(
    swap: &str,
    records: &[MountRecord],
    devices: &BTreeSet<String>,
) -> bool {
    if !swap.starts_with('/') {
        return false;
    }
    let canonical_swap = fs::canonicalize(swap)
        .ok()
        .and_then(|path| path.to_str().map(str::to_string));
    let candidate = canonical_swap.as_deref().unwrap_or(swap);

    let mut best: Option<(usize, usize, &MountRecord)> = None;
    for mount in records {
        let canonical_mount = fs::canonicalize(&mount.mount_point)
            .ok()
            .and_then(|path| path.to_str().map(str::to_string))
            .unwrap_or_else(|| mount.mount_point.clone());
        if !path_within_mountpoint(candidate, &canonical_mount) {
            continue;
        }
        let specificity = canonical_mount.trim_end_matches('/').len();
        let better = match best {
            None => true,
            Some((best_len, best_order, _)) => {
                specificity > best_len || (specificity == best_len && mount.order > best_order)
            }
        };
        if better {
            best = Some((specificity, mount.order, mount));
        }
    }
    best.map(|(_, _, mount)| devices.contains(&mount.dev_id))
        .unwrap_or(false)
}

/// Desliga swap, desmonta e desativa holders do disco-alvo. Recusa montagens
/// do sistema/ambiente ao vivo e overmounts de outros dispositivos. Qualquer
/// falha acontece antes de escrever no disco.
fn prepare_target_disk_for_wipe(disk: &str) -> Result<(), String> {
    let tree = collect_block_tree(disk)?;
    let devices = tree.dev_ids();
    let initial_records = read_mount_records()?;
    select_releasable_target_mounts(&tree, &initial_records, &devices)?;

    // Swap antes do umount: um swapfile ativo dentro de uma partição do alvo
    // mantém o filesystem ocupado e só pode ser desligado enquanto está
    // montado/acessível pelo caminho.
    let swaps = fs::read_to_string(PROC_SWAPS_PATH)
        .map_err(|e| format!("não foi possível ler {PROC_SWAPS_PATH} antes de apagar {disk}: {e}"))?;
    for swap in parse_proc_swaps(&swaps) {
        let target_swap = match tree.resolve_node_path(&swap) {
            Some(path) => Some(path),
            None if swapfile_on_target_mounts(&swap, &initial_records, &devices) => {
                Some(swap.clone())
            }
            None => None,
        };
        if let Some(target_swap) = target_swap {
            exec::run("swapoff", &["--", target_swap.as_str()], None).map_err(|e| {
                format!(
                    "não foi possível desativar a swap {target_swap}: {e}; o disco ainda não foi apagado. Desative-a manualmente ou reinicie o sistema antes de tentar novamente"
                )
            })?;
        }
    }

    // Relê o estado após swapoff para não desmontar nada que tenha mudado.
    let tree = collect_block_tree(disk)?;
    let devices = tree.dev_ids();
    let records = read_mount_records()?;
    let mounts = select_releasable_target_mounts(&tree, &records, &devices)?;
    for mount in &mounts {
        exec::run("umount", &["--", mount.mount_point.as_str()], None).map_err(|e| {
            format!(
                "não foi possível desmontar {} (em uso): {e}; o disco ainda não foi apagado. Feche os programas que o utilizam ou reinicie o sistema antes de tentar novamente",
                mount.mount_point
            )
        })?;
    }

    let tree = collect_block_tree(disk)?;
    for holder in tree.holder_release_order() {
        deactivate_holder(&holder)?;
    }

    let _ = exec::run("udevadm", &["settle", "--timeout=30"], None);
    let tree = collect_block_tree(disk)?;
    if let Some(blockers) = describe_blockers(&tree) {
        return Err(format!(
            "não foi possível liberar {disk} antes de apagar: {blockers}; o disco ainda não foi apagado. Desative o uso manualmente ou reinicie o sistema antes de tentar novamente"
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Conferência da tabela do kernel contra a tabela em disco
// ---------------------------------------------------------------------------

/// Extensão de uma partição em bytes; `number` é o índice GPT.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PartitionExtent {
    number: u32,
    start_bytes: u64,
    size_bytes: u64,
}

fn expected_extents(table: &DiskTable) -> Result<Vec<PartitionExtent>, String> {
    let mut extents = Vec::with_capacity(table.partitions.len());
    let mut seen = BTreeSet::new();
    for part in &table.partitions {
        if !seen.insert(part.number) {
            return Err(format!(
                "a tabela em disco contém a partição {} mais de uma vez",
                part.number
            ));
        }
        let start_bytes = part
            .start_sector
            .checked_mul(table.sector_size)
            .ok_or_else(|| "início da partição excedeu o limite numérico".to_string())?;
        let size_bytes = part
            .size_sectors
            .checked_mul(table.sector_size)
            .ok_or_else(|| "tamanho da partição excedeu o limite numérico".to_string())?;
        extents.push(PartitionExtent {
            number: part.number,
            start_bytes,
            size_bytes,
        });
    }
    extents.sort_by_key(|extent| extent.number);
    Ok(extents)
}

fn validate_created_indices(
    table: &DiskTable,
    first_index: u32,
    last_index: u32,
    fresh_table: bool,
) -> Result<(), String> {
    for index in first_index..=last_index {
        if !table.partitions.iter().any(|part| part.number == index) {
            return Err(format!(
                "a partição {index} não aparece na tabela em disco após a criação"
            ));
        }
    }
    if fresh_table {
        let expected: BTreeSet<u32> = (first_index..=last_index).collect();
        let actual: BTreeSet<u32> = table.partitions.iter().map(|part| part.number).collect();
        let expected_len = last_index.saturating_sub(first_index).saturating_add(1) as usize;
        if actual != expected || table.partitions.len() != expected_len {
            return Err(format!(
                "a tabela nova deveria conter apenas as partições {first_index}..={last_index}, mas contém os índices {:?}",
                actual
            ));
        }
    }
    Ok(())
}

fn read_u64_file(path: &Path) -> Result<u64, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("não foi possível ler {}: {e}", path.display()))?;
    raw.trim()
        .parse::<u64>()
        .map_err(|e| format!("valor inválido em {}: {e}", path.display()))
}

/// Lê as partições que o kernel expõe para o disco em `/sys/class/block`.
fn read_kernel_extents(disk: &str) -> Result<Vec<PartitionExtent>, String> {
    let resolved = resolve_device_path(disk);
    let disk_name = Path::new(&resolved)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .ok_or_else(|| format!("nome de dispositivo inválido para {disk:?}"))?;
    let sys_dir = sys_block_dir(disk_name);
    if !sys_dir.is_dir() {
        return Err(format!("{} não existe", sys_dir.display()));
    }

    let entries = fs::read_dir(&sys_dir)
        .map_err(|e| format!("não foi possível ler {}: {e}", sys_dir.display()))?;
    let mut extents = Vec::new();
    let mut seen = BTreeSet::new();
    for entry in entries.filter_map(|entry| entry.ok()) {
        let dir = entry.path();
        if !dir.join("partition").is_file() {
            continue;
        }
        let number = u32::try_from(read_u64_file(&dir.join("partition"))?)
            .map_err(|_| format!("número de partição fora do intervalo em {}", dir.display()))?;
        if !seen.insert(number) {
            return Err(format!(
                "o kernel expõe a partição {number} mais de uma vez em {}",
                sys_dir.display()
            ));
        }
        let start_sectors = read_u64_file(&dir.join("start"))?;
        let size_sectors = read_u64_file(&dir.join("size"))?;
        let start_bytes = start_sectors
            .checked_mul(KERNEL_SECTOR_BYTES)
            .ok_or_else(|| "início da partição no kernel excedeu o limite numérico".to_string())?;
        let size_bytes = size_sectors
            .checked_mul(KERNEL_SECTOR_BYTES)
            .ok_or_else(|| "tamanho da partição no kernel excedeu o limite numérico".to_string())?;
        extents.push(PartitionExtent {
            number,
            start_bytes,
            size_bytes,
        });
    }
    extents.sort_by_key(|extent| extent.number);
    Ok(extents)
}

fn rescan_partitions(disk: &str) -> Result<(), String> {
    exec::run("partprobe", &[disk], None)
        .map(|_| ())
        .map_err(|e| format!("comando 'partprobe {disk}' falhou: {e}"))
}

/// Garante que o kernel reflete `expected`: tenta reler a tabela até duas
/// vezes e confere o resultado em `/sys/class/block` após cada tentativa.
/// A falha do `partprobe` só é aceita se a conferência passar; caso contrário
/// retorna erro com o diagnóstico do que ainda está em uso.
fn sync_kernel_table(
    disk: &str,
    expected: &[PartitionExtent],
    situation: &str,
) -> Result<(), String> {
    sync_kernel_table_with(
        disk,
        expected,
        situation,
        || rescan_partitions(disk),
        || {
            let _ = exec::run("udevadm", &["settle", "--timeout=30"], None);
        },
        || read_kernel_extents(disk),
        || describe_in_use(disk),
    )
}

fn sync_kernel_table_with<R, S, K, D>(
    disk: &str,
    expected: &[PartitionExtent],
    situation: &str,
    mut rescan: R,
    mut settle: S,
    mut read_kernel: K,
    mut describe: D,
) -> Result<(), String>
where
    R: FnMut() -> Result<(), String>,
    S: FnMut(),
    K: FnMut() -> Result<Vec<PartitionExtent>, String>,
    D: FnMut() -> Option<String>,
{
    let mut last_rescan_error: Option<String> = None;
    let mut last_read_error: Option<String> = None;
    let mut observed: Vec<PartitionExtent> = Vec::new();

    for _ in 0..2 {
        match rescan() {
            Ok(()) => last_rescan_error = None,
            Err(err) => last_rescan_error = Some(err),
        }
        settle();
        match read_kernel() {
            Ok(extents) => {
                observed = extents;
                last_read_error = None;
                if observed.as_slice() == expected {
                    return Ok(());
                }
            }
            Err(err) => last_read_error = Some(err),
        }
    }

    let mut detail = format!(
        "{situation}, mas o kernel ainda não reflete a tabela esperada após duas tentativas de releitura"
    );
    if let Some(err) = last_rescan_error {
        detail.push_str(&format!(" (última releitura: {err})"));
    }
    if let Some(err) = last_read_error {
        detail.push_str(&format!(
            "; não foi possível conferir as partições no kernel para {disk}: {err}"
        ));
    } else {
        detail.push_str(&format!(
            "; partições vistas pelo kernel: {}; partições esperadas: {}",
            format_extents(&observed),
            format_extents(expected)
        ));
    }
    if let Some(blockers) = describe() {
        detail.push_str(&format!("; ainda em uso: {blockers}"));
    }
    detail.push_str(
        "; desative o que estiver em uso e reinicie o sistema antes de tentar novamente — o disco já foi alterado",
    );
    Err(detail)
}

fn format_extents(extents: &[PartitionExtent]) -> String {
    if extents.is_empty() {
        return "nenhuma".to_string();
    }
    extents
        .iter()
        .map(|extent| {
            format!(
                "{}@{} ({} bytes)",
                extent.number, extent.start_bytes, extent.size_bytes
            )
        })
        .collect::<Vec<String>>()
        .join(", ")
}

fn validate_append_capacity(parts: &[PartitionPlan], free_bytes: u64) -> Result<(), String> {
    let mut requested_mib: u64 = 0;
    let mut has_rest = false;
    for part in parts {
        match part.size_mib {
            Some(mib) => {
                requested_mib = requested_mib.checked_add(mib).ok_or_else(|| {
                    "soma dos tamanhos das partições excedeu o limite numérico".to_string()
                })?;
            }
            None => has_rest = true,
        }
    }
    let requested_bytes = requested_mib.checked_mul(MIB).ok_or_else(|| {
        "soma dos tamanhos das partições excedeu o limite numérico".to_string()
    })?;
    if requested_bytes > free_bytes {
        return Err(format!(
            "espaço insuficiente no disco: solicitado {requested_mib} MiB, livre {} MiB",
            free_bytes / MIB
        ));
    }
    if has_rest && free_bytes.saturating_sub(requested_bytes) < MIB {
        return Err(format!(
            "não há espaço restante suficiente para a última partição (livre {} MiB, solicitado {requested_mib} MiB)",
            free_bytes / MIB
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TablePartition {
    node: Option<String>,
    number: u32,
    start_sector: u64,
    size_sectors: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DiskTable {
    sector_size: u64,
    first_lba: Option<u64>,
    last_lba: Option<u64>,
    partitions: Vec<TablePartition>,
}

impl DiskTable {
    /// Maior trecho contínuo sem partição, em bytes.
    fn largest_gap_bytes(&self) -> u64 {
        let (Some(first), Some(last)) = (self.first_lba, self.last_lba) else {
            return 0;
        };
        let mut used: Vec<(u64, u64)> = self
            .partitions
            .iter()
            .map(|part| (part.start_sector, part.start_sector + part.size_sectors))
            .collect();
        used.sort_unstable();
        let mut cursor = first;
        let mut largest = 0;
        for (start, end) in used {
            largest = largest.max(start.saturating_sub(cursor));
            cursor = cursor.max(end);
        }
        largest = largest.max((last + 1).saturating_sub(cursor));
        largest.saturating_mul(self.sector_size)
    }

    fn max_partition_number(&self) -> u32 {
        self.partitions.iter().map(|p| p.number).max().unwrap_or(0)
    }

    fn used_bytes(&self) -> Option<u64> {
        let mut total: u64 = 0;
        for part in &self.partitions {
            let bytes = part.size_sectors.checked_mul(self.sector_size)?;
            total = total.checked_add(bytes)?;
        }
        Some(total)
    }

    fn free_bytes(&self, disk_size_bytes: u64) -> u64 {
        let used = self.used_bytes().unwrap_or(0);
        if let (Some(first), Some(last)) = (self.first_lba, self.last_lba) {
            if last >= first {
                if let Some(usable) = (last - first + 1).checked_mul(self.sector_size) {
                    return usable.saturating_sub(used);
                }
            }
        }
        disk_size_bytes.saturating_sub(used)
    }
}

fn parse_sfdisk_table(json: &str) -> Result<DiskTable, String> {
    let root: serde_json::Value = serde_json::from_str(json)
        .map_err(|e| format!("resposta inválida de sfdisk -J: {e}"))?;
    let table = root
        .get("partitiontable")
        .ok_or_else(|| "resposta de sfdisk -J sem o campo partitiontable".to_string())?;
    let sector_size = json_u64(table.get("sectorsize")).unwrap_or(512);
    if sector_size == 0 {
        return Err("sectorsize igual a 0 em sfdisk -J".to_string());
    }
    let first_lba = json_u64(table.get("firstlba"));
    let last_lba = json_u64(table.get("lastlba"));

    let mut partitions = Vec::new();
    if let Some(array) = table.get("partitions").and_then(|value| value.as_array()) {
        for (idx, item) in array.iter().enumerate() {
            let node = item
                .get("node")
                .and_then(|value| value.as_str())
                .map(|s| s.to_string());
            let start_sector = json_u64(item.get("start"))
                .ok_or_else(|| format!("partição {} sem campo start em sfdisk -J", idx + 1))?;
            let size_sectors = json_u64(item.get("size"))
                .ok_or_else(|| format!("partição {} sem campo size em sfdisk -J", idx + 1))?;
            let number = node
                .as_deref()
                .and_then(partition_index_from_node)
                .or_else(|| {
                    json_u64(item.get("number")).and_then(|n| u32::try_from(n).ok())
                })
                .unwrap_or((idx + 1) as u32);
            partitions.push(TablePartition {
                node,
                number,
                start_sector,
                size_sectors,
            });
        }
    }

    Ok(DiskTable {
        sector_size,
        first_lba,
        last_lba,
        partitions,
    })
}

fn json_u64(value: Option<&serde_json::Value>) -> Option<u64> {
    match value? {
        serde_json::Value::Number(number) => number.as_u64(),
        serde_json::Value::String(text) => text.trim().parse::<u64>().ok(),
        _ => None,
    }
}

fn partition_index_from_node(node: &str) -> Option<u32> {
    let trimmed = node.trim_end_matches('/');
    let start = trimmed
        .rfind(|c: char| !c.is_ascii_digit())
        .map(|idx| idx + 1)
        .unwrap_or(0);
    let digits = &trimmed[start..];
    if digits.is_empty() {
        None
    } else {
        digits.parse::<u32>().ok()
    }
}

fn find_partition<'a>(table: &'a DiskTable, partition_path: &str) -> Option<&'a TablePartition> {
    let target = partition_path.trim_end_matches('/');
    table.partitions.iter().find(|part| {
        part.node
            .as_deref()
            .map(|node| node.trim_end_matches('/') == target)
            .unwrap_or(false)
    })
}

fn is_device_mounted(mounts: &str, device: &str) -> bool {
    mounts
        .lines()
        .any(|line| line.split_whitespace().next() == Some(device))
}

#[cfg(test)]
mod tests {
    use super::*;
    use setup_plan::{
        DiskIdentity, Filesystem, Firmware, InstallMode, ResizePlan, RootPolicy, SwapKind,
    };

    fn make_part(role: PartitionRole, size_mib: Option<u64>) -> PartitionPlan {
        PartitionPlan {
            role,
            device: None,
            size_mib,
            filesystem: Filesystem::Ext4,
            mount_point: None,
            encrypted: false,
            lvm: false,
            btrfs_subvolume: None,
            format: true,
        }
    }

    fn sample_plan() -> InstallPlan {
        InstallPlan {
            version: 1,
            mode: InstallMode::Alongside,
            disk: DiskIdentity {
                path: "/dev/sda".to_string(),
                size_bytes: 100 * 1024 * MIB,
                model: "Disco de teste".to_string(),
                serial: "SN1".to_string(),
            },
            firmware: Firmware::Uefi,
            filesystem: Filesystem::Ext4,
            encrypt: false,
            lvm: false,
            swap: SwapKind::None,
            partitions: Vec::new(),
            alongside_resize: None,
            locale: "pt_BR.UTF-8".to_string(),
            timezone: "America/Sao_Paulo".to_string(),
            keyboard_layout: "br".to_string(),
            keyboard_variant: String::new(),
            hostname: "roseus".to_string(),
            full_name: "Roseus".to_string(),
            username: "roseus".to_string(),
            root_policy: RootPolicy::SameAsUser,
        }
    }

    const SAMPLE_SFDISK_JSON: &str = r#"{
      "partitiontable": {
        "label": "gpt",
        "id": "12345678-1234-1234-1234-1234567890AB",
        "device": "/dev/sda",
        "unit": "sectors",
        "firstlba": 2048,
        "lastlba": 20971486,
        "sectorsize": 512,
        "partitions": [
          {
            "node": "/dev/sda1",
            "start": 2048,
            "size": 204800,
            "type": "C12A7328-F81F-11D2-BA4B-00A0C93EC93B",
            "name": "EFI"
          },
          {
            "node": "/dev/sda2",
            "start": 206848,
            "size": 1048576,
            "type": "0FC63DAF-8483-4772-8E79-3D69D8477DE4",
            "name": "ROOT"
          }
        ]
      }
    }"#;

    #[test]
    fn argv_sgdisk_efi_usa_proxima_livre() {
        let part = make_part(PartitionRole::Efi, Some(512));
        assert_eq!(
            build_sgdisk_create_argv(&part, None, "/dev/sda").unwrap(),
            vec![
                "-n",
                "0:0:+512M",
                "-t",
                "0:ef00",
                "-c",
                "0:EFI",
                "/dev/sda"
            ]
        );
    }

    #[test]
    fn argv_sgdisk_indice_explicito_e_restante() {
        let root = make_part(PartitionRole::Root, None);
        assert_eq!(
            build_sgdisk_create_argv(&root, Some(3), "/dev/nvme0n1").unwrap(),
            vec![
                "-n",
                "3:0:0",
                "-t",
                "3:8300",
                "-c",
                "3:ROOT",
                "/dev/nvme0n1"
            ]
        );
    }

    #[test]
    fn argv_sgdisk_tipos_e_rotulos_por_papel() {
        let cases = [
            (PartitionRole::Efi, "ef00", "EFI"),
            (PartitionRole::BiosGrub, "ef02", "BIOS"),
            (PartitionRole::Boot, "8300", "BOOT"),
            (PartitionRole::Root, "8300", "ROOT"),
            (PartitionRole::Home, "8300", "HOME"),
            (PartitionRole::Data, "8300", "DATA"),
            (PartitionRole::Swap, "8200", "SWAP"),
        ];
        for (role, type_code, label) in cases {
            let part = make_part(role, Some(1024));
            let argv = build_sgdisk_create_argv(&part, None, "/dev/sda").unwrap();
            assert_eq!(argv[1], "0:0:+1024M");
            assert_eq!(argv[3], format!("0:{type_code}"));
            assert_eq!(argv[5], format!("0:{label}"));
            assert_eq!(argv[6], "/dev/sda");
        }
    }

    #[test]
    fn argv_sgdisk_rejeita_tamanho_zero() {
        let part = make_part(PartitionRole::Swap, Some(0));
        assert!(build_sgdisk_create_argv(&part, None, "/dev/sda").is_err());
    }

    #[test]
    fn valida_particoes_antes_de_tocar_no_disco() {
        assert!(validate_partitions_for_create(&[]).is_err());

        let mut existing = make_part(PartitionRole::Root, Some(1024));
        existing.device = Some("/dev/sda2".to_string());
        assert!(validate_partitions_for_create(&[existing]).is_err());

        let rest_nao_ultima = vec![
            make_part(PartitionRole::Root, None),
            make_part(PartitionRole::Home, Some(1024)),
        ];
        assert!(validate_partitions_for_create(&rest_nao_ultima).is_err());

        let ok = vec![
            make_part(PartitionRole::Efi, Some(512)),
            make_part(PartitionRole::Root, None),
        ];
        assert!(validate_partitions_for_create(&ok).is_ok());
    }

    #[test]
    fn valida_caminho_de_dispositivo() {
        assert!(validate_device_path("/dev/sda").is_ok());
        assert!(validate_device_path("/dev/nvme0n1").is_ok());
        assert!(validate_device_path("/dev/disk/by-id/ata-Disco_1").is_ok());
        assert!(validate_device_path("").is_err());
        assert!(validate_device_path("sda").is_err());
        assert!(validate_device_path("/dev/").is_err());
        assert!(validate_device_path("/dev/sda/").is_err());
        assert!(validate_device_path("/dev/sda 1").is_err());
        assert!(validate_device_path("/dev/../sda").is_err());
        assert!(validate_device_path("/dev//sda").is_err());
    }

    #[test]
    fn operacoes_publicas_recusam_entrada_invalida_sem_executar() {
        assert!(create_gpt_partitions("sda", &[]).is_err());
        assert!(create_gpt_partitions("/dev/sda", &[]).is_err());
        assert!(create_partitions_append("/dev/sda", 1024 * MIB, &[], 0).is_err());
        assert!(create_partitions_append("sda", 1024 * MIB, &[make_part(PartitionRole::Root, None)], 0).is_err());
        assert!(wipe_disk("sda").is_err());
    }

    #[test]
    fn resize_sem_plano_nao_faz_nada() {
        let plan = sample_plan();
        assert_eq!(resize_existing_partition(&plan), Ok(()));
    }

    #[test]
    fn resize_com_caminho_invalido_falha_antes_de_executar() {
        let mut plan = sample_plan();
        plan.alongside_resize = Some(ResizePlan {
            partition: "sda2".to_string(),
            new_size_bytes: 50 * 1024 * MIB,
        });
        assert!(resize_existing_partition(&plan).is_err());
    }

    #[test]
    fn parse_sfdisk_json_extrai_geometria_e_espaco_livre() {
        let table = parse_sfdisk_table(SAMPLE_SFDISK_JSON).unwrap();
        assert_eq!(table.sector_size, 512);
        assert_eq!(table.first_lba, Some(2048));
        assert_eq!(table.last_lba, Some(20971486));
        assert_eq!(table.partitions.len(), 2);
        assert_eq!(table.partitions[0].number, 1);
        assert_eq!(table.partitions[0].start_sector, 2048);
        assert_eq!(table.partitions[1].number, 2);
        assert_eq!(table.partitions[1].node.as_deref(), Some("/dev/sda2"));
        assert_eq!(table.max_partition_number(), 2);

        let used = (204800u64 + 1048576u64) * 512;
        let usable = (20971486u64 - 2048u64 + 1) * 512;
        assert_eq!(table.used_bytes(), Some(used));
        assert_eq!(table.free_bytes(100 * 1024 * MIB), usable - used);

        let found = find_partition(&table, "/dev/sda2").unwrap();
        assert_eq!(found.number, 2);
        assert!(find_partition(&table, "/dev/sda9").is_none());
    }

    #[test]
    fn parse_sfdisk_json_aceita_tabela_sem_particoes() {
        let json = r#"{"partitiontable":{"sectorsize":512,"partitions":null}}"#;
        let table = parse_sfdisk_table(json).unwrap();
        assert_eq!(table.partitions.len(), 0);
        assert_eq!(table.max_partition_number(), 0);
        assert_eq!(table.free_bytes(1024 * MIB), 1024 * MIB);
    }

    #[test]
    fn parse_sfdisk_json_rejeita_resposta_invalida() {
        assert!(parse_sfdisk_table("nao e json").is_err());
        assert!(parse_sfdisk_table("{}").is_err());
        assert!(parse_sfdisk_table(
            r#"{"partitiontable":{"sectorsize":512,"partitions":[{"node":"/dev/sda1"}]}}"#
        )
        .is_err());
    }

    #[test]
    fn indice_da_particao_pelo_no() {
        assert_eq!(partition_index_from_node("/dev/sda12"), Some(12));
        assert_eq!(partition_index_from_node("/dev/nvme0n1p3"), Some(3));
        assert_eq!(partition_index_from_node("/dev/mmcblk0p2"), Some(2));
        assert_eq!(partition_index_from_node("/dev/loop0p1"), Some(1));
        assert_eq!(partition_index_from_node("/dev/disk/by-id/sem-numero"), None);
    }

    #[test]
    fn valida_soma_contra_espaco_livre() {
        let parts = vec![
            make_part(PartitionRole::Root, Some(1024)),
            make_part(PartitionRole::Home, Some(1024)),
        ];
        assert!(validate_append_capacity(&parts, 2048 * MIB).is_ok());
        assert!(validate_append_capacity(&parts, 2047 * MIB).is_err());

        let with_rest = vec![
            make_part(PartitionRole::Root, Some(1024)),
            make_part(PartitionRole::Home, None),
        ];
        assert!(validate_append_capacity(&with_rest, 2048 * MIB).is_ok());
        assert!(validate_append_capacity(&with_rest, 1024 * MIB).is_err());
        assert!(validate_append_capacity(&with_rest, 0).is_err());
    }

    #[test]
    fn detecta_particao_montada_em_mounts() {
        let mounts = "/dev/sda2 / ext4 rw,relatime 0 0\n/dev/sda3 /home ext4 rw 0 0\n";
        assert!(is_device_mounted(mounts, "/dev/sda2"));
        assert!(is_device_mounted(mounts, "/dev/sda3"));
        assert!(!is_device_mounted(mounts, "/dev/sda1"));
    }

    #[test]
    fn argv_sgdisk_unico_cria_todas_as_particoes_com_indices_explicitos() {
        let parts = vec![
            make_part(PartitionRole::Efi, Some(512)),
            make_part(PartitionRole::Root, None),
        ];
        assert_eq!(
            build_sgdisk_create_all_argv(&parts, 1, "/dev/sda").unwrap(),
            vec![
                "-n",
                "1:0:+512M",
                "-t",
                "1:ef00",
                "-c",
                "1:EFI",
                "-n",
                "2:0:0",
                "-t",
                "2:8300",
                "-c",
                "2:ROOT",
                "/dev/sda"
            ]
        );
        assert_eq!(
            build_sgdisk_create_all_argv(&parts, 3, "/dev/nvme0n1").unwrap()[1],
            "3:0:+512M"
        );
        assert!(build_sgdisk_create_all_argv(
            &[make_part(PartitionRole::Swap, Some(0))],
            1,
            "/dev/sda"
        )
        .is_err());
    }

    #[test]
    fn mountinfo_seleciona_disco_alvo_e_desmonta_mais_profundo_primeiro() {
        let content = concat!(
            "26 1 8:19 / /media/roseus/Data rw,relatime shared:1 - ext4 /dev/sdb3 rw\n",
            "27 26 8:19 /docs /media/roseus/Data/docs rw shared:2 - ext4 /dev/sdb3 rw\n",
            "28 1 8:33 / /mnt/outro rw shared:3 - ext4 /dev/sdc1 rw\n",
            "29 1 0:30 / /run/live/medium ro shared:4 - iso9660 /dev/sr0 ro\n",
            "30 1 8:19 / /media/roseus/Disco\\040com\\040espaco rw shared:5 - ext4 /dev/sdb3 rw\n"
        );
        let records = parse_mountinfo(content);
        assert_eq!(records.len(), 5);
        assert_eq!(records[4].mount_point, "/media/roseus/Disco com espaco");

        let devices: BTreeSet<String> = ["8:19".to_string()].into_iter().collect();
        let selected = mounts_for_devices(&records, &devices);
        let points: Vec<&str> = selected
            .iter()
            .map(|mount| mount.mount_point.as_str())
            .collect();
        assert_eq!(
            points,
            vec![
                "/media/roseus/Data/docs",
                "/media/roseus/Disco com espaco",
                "/media/roseus/Data",
            ]
        );
    }

    #[test]
    fn mountinfo_sobreposto_no_mesmo_ponto_desmonta_ordem_inversa() {
        let content = concat!(
            "10 1 8:19 / /mnt/dados rw - ext4 /dev/sdb3 rw\n",
            "11 10 8:19 /copia /mnt/dados rw - ext4 /dev/sdb3 rw\n"
        );
        let records = parse_mountinfo(content);
        let devices: BTreeSet<String> = ["8:19".to_string()].into_iter().collect();
        let selected = mounts_for_devices(&records, &devices);
        let orders: Vec<usize> = selected.iter().map(|mount| mount.order).collect();
        assert_eq!(orders, vec![1, 0]);
    }

    #[test]
    fn montagens_do_sistema_ao_vivo_sao_protegidas_mas_automontagens_nao() {
        assert!(is_protected_mountpoint("/"));
        assert!(is_protected_mountpoint("/run/live"));
        assert!(is_protected_mountpoint("/run/live/medium"));
        assert!(is_protected_mountpoint("/rofs"));
        assert!(is_protected_mountpoint("/cow/upper"));
        assert!(is_protected_mountpoint("/usr"));
        assert!(is_protected_mountpoint("/dev"));
        assert!(!is_protected_mountpoint("/run/media/roseus/Disco"));
        assert!(!is_protected_mountpoint("/media/roseus/Data"));
        assert!(!is_protected_mountpoint("/mnt/backup"));
        assert!(!is_protected_mountpoint("/boot/efi"));
    }

    #[test]
    fn proc_swaps_extrai_dispositivos_e_ignora_cabecalho() {
        let content = concat!(
            "Filename\t\t\t\tType\t\tSize\t\tUsed\t\tPriority\n",
            "/dev/sdb3                               partition\t2097148\t\t0\t\t-2\n",
            "/dev/dm-0                               partition\t1048572\t\t0\t\t-3\n",
            "/swapfile                               file\t\t1024\t\t0\t\t-4\n"
        );
        assert_eq!(
            parse_proc_swaps(content),
            vec![
                "/dev/sdb3".to_string(),
                "/dev/dm-0".to_string(),
                "/swapfile".to_string()
            ]
        );
    }

    #[test]
    fn holder_luks_lvm_md_gera_acao_correta_e_recusa_nome_inseguro() {
        assert_eq!(
            plan_holder_action("dm-0", Some(("disco-antigo", "CRYPT-LUKS1-abc")), false).unwrap(),
            HolderAction::CloseLuks("disco-antigo".to_string())
        );
        assert_eq!(
            plan_holder_action("dm-1", Some(("vg-root", "LVM-abc")), false).unwrap(),
            HolderAction::RemoveDm("vg-root".to_string())
        );
        assert_eq!(
            plan_holder_action("md0", None, true).unwrap(),
            HolderAction::StopMd("/dev/md0".to_string())
        );
        let err = plan_holder_action("loop7", None, false).unwrap_err();
        assert!(err.contains("loop7"));
        assert!(plan_holder_action("dm-0", Some(("-perigoso", "LVM-x")), false).is_err());
    }

    #[test]
    fn holders_sao_desativados_de_cima_para_baixo() {
        let mut tree = BlockTree {
            disk_name: "sdb".to_string(),
            ..BlockTree::default()
        };
        tree.partition_edges
            .insert("sdb".to_string(), vec!["sdb3".to_string()]);
        tree.holder_edges
            .insert("sdb3".to_string(), vec!["dm-0".to_string()]);
        tree.holder_edges
            .insert("dm-0".to_string(), vec!["dm-1".to_string()]);
        tree.holder_edges
            .insert("dm-1".to_string(), vec!["dm-2".to_string()]);
        tree.partition_edges
            .insert("dm-2".to_string(), vec!["dm-2p1".to_string()]);
        tree.holder_edges
            .insert("dm-2p1".to_string(), vec!["dm-3".to_string()]);
        assert_eq!(
            tree.holder_release_order(),
            vec![
                "dm-3".to_string(),
                "dm-2".to_string(),
                "dm-1".to_string(),
                "dm-0".to_string()
            ]
        );
        let descriptions = tree.holder_descriptions();
        assert!(descriptions
            .iter()
            .any(|line| line.contains("/dev/dm-0 depende de /dev/sdb3")));
    }

    #[test]
    fn overmount_de_outro_dispositivo_impede_desmonte_do_alvo() {
        let records = parse_mountinfo(concat!(
            "20 1 8:19 / /mnt/dados rw - ext4 /dev/sdb3 rw\n",
            "21 20 8:33 / /mnt/dados rw - ext4 /dev/sdc1 rw\n"
        ));
        let devices: BTreeSet<String> = ["8:19".to_string()].into_iter().collect();
        let mut tree = BlockTree {
            disk_name: "sdb".to_string(),
            ..BlockTree::default()
        };
        tree.nodes.insert(
            "sdb3".to_string(),
            BlockNode {
                path: "/dev/sdb3".to_string(),
                dev_id: Some("8:19".to_string()),
            },
        );
        let err = select_releasable_target_mounts(&tree, &records, &devices).unwrap_err();
        assert!(err.contains("outra montagem"), "{err}");
        assert!(err.contains("8:33"), "{err}");
        assert!(err.contains("ainda não foi apagado"), "{err}");
    }

    #[test]
    fn overmount_do_mesmo_disco_alvo_e_permitido_e_sai_em_ordem_inversa() {
        let records = parse_mountinfo(concat!(
            "20 1 8:19 / /mnt/dados rw - ext4 /dev/sdb3 rw\n",
            "21 20 8:19 /copia /mnt/dados rw - ext4 /dev/sdb3 rw\n"
        ));
        let devices: BTreeSet<String> = ["8:19".to_string()].into_iter().collect();
        let mut tree = BlockTree {
            disk_name: "sdb".to_string(),
            ..BlockTree::default()
        };
        tree.nodes.insert(
            "sdb3".to_string(),
            BlockNode {
                path: "/dev/sdb3".to_string(),
                dev_id: Some("8:19".to_string()),
            },
        );
        let selected = select_releasable_target_mounts(&tree, &records, &devices).unwrap();
        let orders: Vec<usize> = selected.iter().map(|mount| mount.order).collect();
        assert_eq!(orders, vec![1, 0]);
    }

    #[test]
    fn swapfile_dentro_de_montagem_do_alvo_e_reconhecido_sem_confundir_prefixo() {
        let records = parse_mountinfo(concat!(
            "20 1 8:19 / /media/Data rw - ext4 /dev/sdb3 rw\n",
            "21 20 8:33 / /media/Data/outro rw - ext4 /dev/sdc1 rw\n"
        ));
        let devices: BTreeSet<String> = ["8:19".to_string()].into_iter().collect();
        assert!(swapfile_on_target_mounts(
            "/media/Data/swapfile",
            &records,
            &devices
        ));
        assert!(!swapfile_on_target_mounts(
            "/media/Data/outro/swap",
            &records,
            &devices
        ));
        assert!(!swapfile_on_target_mounts(
            "/media/Data2/swapfile",
            &records,
            &devices
        ));
        assert!(!swapfile_on_target_mounts("/swapfile", &records, &devices));
        assert!(!swapfile_on_target_mounts("/dev/sdb3", &records, &devices));
        assert!(path_within_mountpoint("/media/Data", "/media/Data/"));
    }

    #[test]
    fn montagem_estrangeira_aninhada_impede_desmonte_do_alvo() {
        let records = parse_mountinfo(concat!(
            "20 1 8:19 / /mnt/dados rw - ext4 /dev/sdb3 rw\n",
            "21 20 8:33 / /mnt/dados/outro rw - ext4 /dev/sdc1 rw\n"
        ));
        let devices: BTreeSet<String> = ["8:19".to_string()].into_iter().collect();
        let mut tree = BlockTree {
            disk_name: "sdb".to_string(),
            ..BlockTree::default()
        };
        tree.nodes.insert(
            "sdb3".to_string(),
            BlockNode {
                path: "/dev/sdb3".to_string(),
                dev_id: Some("8:19".to_string()),
            },
        );
        let err = select_releasable_target_mounts(&tree, &records, &devices).unwrap_err();
        assert!(err.contains("outra montagem"), "{err}");
        assert!(err.contains("/mnt/dados/outro"), "{err}");
        assert!(err.contains("8:33"), "{err}");
    }

    #[test]
    fn unescape_mountinfo_decodifica_octal_e_preserva_escape_invalido() {
        assert_eq!(unescape_mountinfo_field(r"/mnt/a\040b"), "/mnt/a b");
        assert_eq!(unescape_mountinfo_field(r"/mnt/a\134b"), r"/mnt/a\b");
        assert_eq!(unescape_mountinfo_field(r"/mnt/a\04x"), r"/mnt/a\04x");
        assert_eq!(unescape_mountinfo_field("/mnt/simples"), "/mnt/simples");
    }

    fn extent(number: u32, start_bytes: u64, size_bytes: u64) -> PartitionExtent {
        PartitionExtent {
            number,
            start_bytes,
            size_bytes,
        }
    }

    #[test]
    fn releitura_aceita_erro_do_partprobe_quando_kernel_confere() {
        let expected = vec![extent(1, 1_048_576, 536_870_912)];
        let mut rescans = 0;
        let result = sync_kernel_table_with(
            "/dev/sdb",
            &expected,
            "as partições foram criadas",
            || {
                rescans += 1;
                Err("partprobe ocupado".to_string())
            },
            || {},
            || Ok(expected.clone()),
            || Some("não deveria ser consultado".to_string()),
        );
        assert!(result.is_ok(), "erro inesperado: {result:?}");
        assert_eq!(rescans, 1);
    }

    #[test]
    fn releitura_tenta_duas_vezes_e_falha_se_particao_antiga_permanece() {
        let old = vec![extent(3, 1_048_576, 104_857_600)];
        let mut rescans = 0;
        let mut reads = 0;
        let result = sync_kernel_table_with(
            "/dev/sdb",
            &[],
            "a tabela de partições de /dev/sdb foi apagada",
            || {
                rescans += 1;
                Err("partprobe: partição 3 em uso".to_string())
            },
            || {},
            || {
                reads += 1;
                Ok(old.clone())
            },
            || Some("/dev/sdb3 montado em /media/Data".to_string()),
        );
        let err = result.unwrap_err();
        assert_eq!(rescans, 2);
        assert_eq!(reads, 2);
        assert!(err.contains("foi apagada"), "{err}");
        assert!(err.contains("partição 3 em uso"), "{err}");
        assert!(err.contains("/dev/sdb3 montado em /media/Data"), "{err}");
        assert!(err.contains("reinicie"), "{err}");
    }

    #[test]
    fn releitura_aceita_sucesso_na_segunda_tentativa() {
        let expected = vec![
            extent(1, 1_048_576, 536_870_912),
            extent(2, 538_968_064, 10_737_418_240),
        ];
        let stale = vec![extent(1, 1_048_576, 536_870_912)];
        let mut first = Some(stale);
        let mut reads = 0;
        let result = sync_kernel_table_with(
            "/dev/sdb",
            &expected,
            "as partições foram criadas",
            || Ok(()),
            || {},
            || {
                reads += 1;
                if let Some(stale) = first.take() {
                    Ok(stale)
                } else {
                    Ok(expected.clone())
                }
            },
            || None,
        );
        assert!(result.is_ok(), "erro inesperado: {result:?}");
        assert_eq!(reads, 2);
    }

    #[test]
    fn releitura_rejeita_mesmo_indice_com_inicio_ou_tamanho_diferente() {
        let expected = vec![extent(2, 206_848 * 512, 1_000 * 512)];
        let old_size = vec![extent(2, 206_848 * 512, 2_000 * 512)];
        let mut reads = 0;
        let result = sync_kernel_table_with(
            "/dev/sdb",
            &expected,
            "a partição 2 foi reduzida na tabela em disco",
            || Ok(()),
            || {},
            || {
                reads += 1;
                Ok(old_size.clone())
            },
            || None,
        );
        let err = result.unwrap_err();
        assert_eq!(reads, 2);
        assert!(err.contains("partições vistas pelo kernel"), "{err}");
        assert!(err.contains("partições esperadas"), "{err}");
    }

    #[test]
    fn releitura_tolera_erro_transitorio_de_leitura_do_sysfs() {
        let expected = vec![extent(1, 1_048_576, 536_870_912)];
        let mut calls = 0;
        let result = sync_kernel_table_with(
            "/dev/sdb",
            &expected,
            "as partições foram criadas",
            || Ok(()),
            || {},
            || {
                calls += 1;
                if calls == 1 {
                    Err("leitura transitória do sysfs".to_string())
                } else {
                    Ok(expected.clone())
                }
            },
            || None,
        );
        assert!(result.is_ok(), "erro inesperado: {result:?}");
        assert_eq!(calls, 2);
    }

    #[test]
    fn extensoes_esperadas_usam_bytes_e_tabela_nova_exige_so_os_indices_criados() {
        let table = parse_sfdisk_table(SAMPLE_SFDISK_JSON).unwrap();
        let extents = expected_extents(&table).unwrap();
        assert_eq!(extents.len(), 2);
        assert_eq!(extents[0].number, 1);
        assert_eq!(extents[0].start_bytes, 2048 * 512);
        assert_eq!(extents[0].size_bytes, 204_800 * 512);
        assert_eq!(extents[1].number, 2);
        assert_eq!(extents[1].start_bytes, 206_848 * 512);
        // Um buraco no meio e outro no fim: vale o maior trecho, não a soma.
        let gaps = parse_sfdisk_table(
            r#"{"partitiontable":{"sectorsize":512,"firstlba":100,"lastlba":999,"partitions":[
            {"node":"/dev/sda1","start":100,"size":100},{"node":"/dev/sda2","start":500,"size":300}]}}"#,
        )
        .unwrap();
        assert_eq!(gaps.largest_gap_bytes(), 300 * 512);

        assert!(validate_created_indices(&table, 1, 2, true).is_ok());
        assert!(validate_created_indices(&table, 1, 2, false).is_ok());
        assert!(validate_created_indices(&table, 1, 3, true).is_err());
        assert!(validate_created_indices(&table, 1, 1, true).is_err());

        let four_k = r#"{"partitiontable":{"sectorsize":4096,"partitions":[{"node":"/dev/sda1","start":256,"size":1024}]}}"#;
        let table_4k = parse_sfdisk_table(four_k).unwrap();
        let extents_4k = expected_extents(&table_4k).unwrap();
        assert_eq!(extents_4k[0].start_bytes, 256 * 4096);
        assert_eq!(extents_4k[0].size_bytes, 1024 * 4096);
    }
}
