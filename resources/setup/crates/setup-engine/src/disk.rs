//! Criação, limpeza e redimensionamento de partições do instalador Roseus.
//!
//! Todas as ferramentas externas são chamadas por crate::exec sem shell.
//! Antes de qualquer operação destrutiva, os argumentos e o plano são
//! validados para evitar alterações parciais em casos não suportados.
//!
//! Redimensionamento (modo Alongside):
//! - Sem alongside_resize, resize_existing_partition apenas retorna Ok(()).
//! - Com alongside_resize, apenas partições ext4 desmontadas são suportadas.
//!   A geometria é lida com "sfdisk -J" (sem alterar nada), o tipo com
//!   "blkid" e a partição montada é recusada lendo /proc/mounts. Só depois
//!   disso o sistema de arquivos é reduzido (e2fsck -f -y e
//!   resize2fs <part> <alvo>K) e a tabela é encolhida com
//!   "parted -s <disco> unit s resizepart <N> <fim>s".
//! - Qualquer outro sistema de arquivos (btrfs, xfs, f2fs, vfat, swap, LUKS),
//!   partição montada, geometria inválida ou tamanho que não seja menor que o
//!   atual retorna erro claro antes de tocar no disco. Se o e2fsck falhar,
//!   nada é redimensionado.

use setup_plan::{partition_device, InstallPlan, PartitionPlan, PartitionRole};

use crate::exec;

const MIB: u64 = 1024 * 1024;
const GPT_MAX_PARTITIONS: u32 = 128;

/// Limpa a tabela de partições e assinaturas do disco.
///
/// Sequência: sgdisk --zap-all; wipefs -a (melhor esforço, falha ignorada);
/// partprobe; udevadm settle.
pub fn wipe_disk(disk: &str) -> Result<(), String> {
    validate_device_path(disk)?;

    exec::run("sgdisk", &["--zap-all", disk], None)
        .map_err(|e| format!("falha ao apagar a tabela de partições de {disk}: {e}"))?;

    // Melhor esforço: remove assinaturas residuais de FS/RAID/LVM.
    let _ = exec::run("wipefs", &["-a", disk], None);

    partprobe(disk)?;
    udevadm_settle()?;
    Ok(())
}

/// Apaga o disco e cria uma tabela GPT nova com as partições do plano.
///
/// Valida todas as partições antes de chamar wipe_disk, para que um plano
/// inválido nunca apague o disco. Retorna os dispositivos /dev/... criados
/// para os índices 1..=parts.len().
pub fn create_gpt_partitions(
    disk: &str,
    parts: &[PartitionPlan],
) -> Result<Vec<String>, String> {
    validate_device_path(disk)?;
    validate_partitions_for_create(parts)?;

    let mut argv_list = Vec::with_capacity(parts.len());
    for part in parts {
        // Número 0 = próxima partição livre do sgdisk nesta invocação.
        argv_list.push(build_sgdisk_create_argv(part, None, disk)?);
    }

    wipe_disk(disk)?;

    for (idx, argv) in argv_list.iter().enumerate() {
        let context = format!(
            "falha ao criar a partição {} ({:?}) em {disk}",
            idx + 1,
            parts[idx].role
        );
        run_sgdisk(argv, &context)?;
    }

    partprobe(disk)?;
    udevadm_settle()?;

    Ok((1..=parts.len() as u32)
        .map(|index| partition_device(disk, index))
        .collect())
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

    let mut argv_list = Vec::with_capacity(parts.len());
    for (offset, part) in parts.iter().enumerate() {
        let index = first_index + offset as u32;
        argv_list.push(build_sgdisk_create_argv(part, Some(index), disk)?);
    }

    for (offset, argv) in argv_list.iter().enumerate() {
        let index = first_index + offset as u32;
        let context = format!(
            "falha ao criar a partição {index} ({:?}) em {disk}",
            parts[offset].role
        );
        run_sgdisk(argv, &context)?;
    }

    partprobe(disk)?;
    udevadm_settle()?;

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
    if fstype != "ext4" {
        let found = if fstype.is_empty() {
            "desconhecido"
        } else {
            fstype
        };
        return Err(format!(
            "redimensionamento automático suportado apenas para ext4 (partição {partition} contém '{found}')"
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
    let end_sector = part
        .start_sector
        .checked_add(target_sectors - 1)
        .ok_or_else(|| "fim da partição excedeu o limite numérico".to_string())?;

    // Garante que todas as ferramentas necessárias existem antes de alterar
    // qualquer coisa no disco.
    for tool in ["e2fsck", "resize2fs", "parted", "partprobe", "udevadm"] {
        if !exec::which(tool) {
            return Err(format!(
                "ferramenta necessária ausente para redimensionar {partition}: {tool}"
            ));
        }
    }

    // A partir daqui há alterações. Ordem segura: primeiro o sistema de
    // arquivos, depois a tabela de partições. Se o e2fsck falhar, nada muda;
    // se o resize2fs falhar, nada muda; se o parted falhar, o sistema de
    // arquivos reduzido continua íntegro dentro de uma partição maior.
    // O alvo do resize2fs é arredondado para baixo ao limite de setor e
    // convertido para KiB ("<n>K"), garantindo que o FS caiba na partição.
    exec::run_accepting_codes("e2fsck", &["-f", "-y", partition.as_str()], &[1]).map_err(|e| {
        format!(
            "e2fsck falhou em {partition}; nenhuma alteração de tamanho foi feita: {e}"
        )
    })?;

    let target_arg = format!("{fs_kib}K");
    exec::run(
        "resize2fs",
        &[partition.as_str(), target_arg.as_str()],
        None,
    )
        .map_err(|e| format!("resize2fs falhou em {partition}: {e}"))?;

    let number_arg = part.number.to_string();
    let end_arg = format!("{end_sector}s");
    exec::run(
        "parted",
        &[
            "-s",
            disk.as_str(),
            "unit",
            "s",
            "resizepart",
            number_arg.as_str(),
            end_arg.as_str(),
        ],
        None,
    )
    .map_err(|e| {
        format!(
            "parted falhou ao reduzir a partição {number_arg} de {disk} após resize2fs: {e}"
        )
    })?;

    partprobe(disk.as_str())?;
    udevadm_settle()?;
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

/// Monta o argv completo do sgdisk (incluindo o disco por último).
/// number = None usa 0 (próxima partição livre); Some(n) usa o índice n.
fn build_sgdisk_create_argv(
    part: &PartitionPlan,
    number: Option<u32>,
    disk: &str,
) -> Result<Vec<String>, String> {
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
        disk.to_string(),
    ])
}

fn run_sgdisk(argv: &[String], context: &str) -> Result<(), String> {
    let refs: Vec<&str> = argv.iter().map(String::as_str).collect();
    exec::run("sgdisk", &refs, None)
        .map(|_| ())
        .map_err(|e| format!("{context}: {e}"))
}

fn partprobe(disk: &str) -> Result<(), String> {
    exec::run("partprobe", &[disk], None)
        .map(|_| ())
        .map_err(|e| format!("falha ao reler a tabela de partições de {disk}: {e}"))
}

fn udevadm_settle() -> Result<(), String> {
    exec::run("udevadm", &["settle"], None)
        .map(|_| ())
        .map_err(|e| format!("falha ao aguardar udevadm settle: {e}"))
}

fn read_disk_table(disk: &str) -> Result<DiskTable, String> {
    let output = exec::run("sfdisk", &["-J", disk], None)
        .map_err(|e| format!("sfdisk -J falhou em {disk}: {e}"))?;
    parse_sfdisk_table(&output)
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
}
