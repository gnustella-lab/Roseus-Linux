//! Sondagem do sistema: discos, firmware, RAM, mídia ao vivo e Secure Boot.
//!
//! Todo comando externo é executado com `std::process::Command` e argumentos
//! explícitos, sem shell.

use serde_json::Value;
use setup_plan::{Firmware, ProbeDisk, ProbePartition, ProbeResult};
use std::path::Path;
use std::process::Command;

const LSBLK_COLUMNS: &str = "NAME,PATH,SIZE,MODEL,SERIAL,RM,TRAN,TYPE,FSTYPE,MOUNTPOINT,LABEL,PTTYPE,PARTTYPE";
/// Tipo GPT da partição do sistema EFI.
const ESP_TYPE: &str = "c12a7328-f81f-11d2-ba4b-00a0c93ec93b";
const LIVE_SQUASHFS: &str = "/run/live/medium/live/filesystem.squashfs";
const LIVE_MEDIUM_DIR: &str = "/run/live/medium";

/// Coleta o estado atual do sistema para a UI.
pub fn probe() -> Result<ProbeResult, String> {
    let firmware = detect_firmware();
    let secure_boot = detect_secure_boot();
    let total_ram_mib = read_total_ram_mib()?;
    let live_squashfs = detect_live_squashfs();

    let output = Command::new("lsblk")
        .args(["-J", "-b", "-o", LSBLK_COLUMNS])
        .output()
        .map_err(|e| format!("não foi possível executar lsblk: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr.trim();
        if detail.is_empty() {
            return Err(format!("lsblk falhou com código {:?}", output.status.code()));
        }
        return Err(format!("lsblk falhou: {detail}"));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_lsblk_json(&stdout, firmware, total_ram_mib, live_squashfs, secure_boot)
}

/// Converte a saída JSON do lsblk em um `ProbeResult`.
///
/// Função pura em relação ao hardware, exceto pela checagem de existência de
/// `/run/live/medium` para calcular `is_live`.
pub fn parse_lsblk_json(
    json: &str,
    firmware: Firmware,
    total_ram_mib: u64,
    live_squashfs: Option<String>,
    secure_boot: bool,
) -> Result<ProbeResult, String> {
    let root: Value =
        serde_json::from_str(json).map_err(|e| format!("saída inválida do lsblk: {e}"))?;
    let devices = root
        .get("blockdevices")
        .and_then(Value::as_array)
        .ok_or_else(|| "saída do lsblk sem o campo blockdevices".to_string())?;

    let mut disks = Vec::new();
    for node in devices {
        collect_disks(node, &mut disks);
    }

    let is_live = live_squashfs.is_some() || Path::new(LIVE_MEDIUM_DIR).exists();

    Ok(ProbeResult {
        disks,
        firmware,
        total_ram_mib,
        live_squashfs,
        is_live,
        secure_boot,
    })
}

fn detect_firmware() -> Firmware {
    if Path::new("/sys/firmware/efi").exists() {
        Firmware::Uefi
    } else {
        Firmware::Bios
    }
}

fn detect_secure_boot() -> bool {
    let dir = Path::new("/sys/firmware/efi/efivars");
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return false,
    };

    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.starts_with("SecureBoot-"))
        .collect();
    names.sort();

    let Some(first) = names.first() else {
        return false;
    };

    match std::fs::read(dir.join(first.as_str())) {
        Ok(bytes) => bytes.last() == Some(&1u8),
        Err(_) => false,
    }
}

fn read_total_ram_mib() -> Result<u64, String> {
    let content = std::fs::read_to_string("/proc/meminfo")
        .map_err(|e| format!("não foi possível ler /proc/meminfo: {e}"))?;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            let kb = rest
                .split_whitespace()
                .next()
                .and_then(|value| value.parse::<u64>().ok())
                .ok_or_else(|| "MemTotal inválido em /proc/meminfo".to_string())?;
            return Ok(kb / 1024);
        }
    }
    Err("MemTotal ausente em /proc/meminfo".to_string())
}

fn detect_live_squashfs() -> Option<String> {
    if Path::new(LIVE_SQUASHFS).exists() {
        Some(LIVE_SQUASHFS.to_string())
    } else {
        None
    }
}

fn collect_disks(node: &Value, out: &mut Vec<ProbeDisk>) {
    let Some(kind) = opt_string(node.get("type")) else {
        return;
    };
    if is_ignored_type(&kind) {
        return;
    }

    if kind == "disk" {
        if let Some(disk) = build_disk(node) {
            out.push(disk);
        }
        return;
    }

    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            collect_disks(child, out);
        }
    }
}

fn is_ignored_type(kind: &str) -> bool {
    matches!(kind, "loop" | "rom" | "ram" | "zram")
}

fn build_disk(node: &Value) -> Option<ProbeDisk> {
    let name = opt_string(node.get("name")).unwrap_or_default();
    let path = opt_string(node.get("path")).unwrap_or_else(|| {
        if name.is_empty() {
            String::new()
        } else {
            format!("/dev/{name}")
        }
    });
    if path.is_empty() {
        return None;
    }

    let size_bytes = value_u64(node.get("size")).unwrap_or(0);
    let model = opt_string(node.get("model")).unwrap_or_default();
    let serial = opt_string(node.get("serial")).unwrap_or_default();
    let removable = parse_removable(node.get("rm"));
    let transport = opt_string(node.get("tran"));

    let mut partitions = Vec::new();
    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            collect_partitions(child, &mut partitions);
        }
    }

    let used: u64 = partitions
        .iter()
        .fold(0u64, |acc, part| acc.saturating_add(part.size_bytes));
    let free_bytes = size_bytes.saturating_sub(used);

    Some(ProbeDisk {
        path,
        size_bytes,
        model,
        serial,
        removable,
        transport,
        partitions,
        free_bytes,
        table: opt_string(node.get("pttype")),
    })
}

fn collect_partitions(node: &Value, out: &mut Vec<ProbePartition>) {
    let Some(kind) = opt_string(node.get("type")) else {
        return;
    };
    if is_ignored_type(&kind) {
        return;
    }

    if kind == "part" {
        if let Some(partition) = build_partition(node) {
            out.push(partition);
        }
    }

    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            collect_partitions(child, out);
        }
    }
}

fn build_partition(node: &Value) -> Option<ProbePartition> {
    let name = opt_string(node.get("name")).unwrap_or_default();
    let path = opt_string(node.get("path")).unwrap_or_else(|| {
        if name.is_empty() {
            String::new()
        } else {
            format!("/dev/{name}")
        }
    });
    if path.is_empty() {
        return None;
    }

    Some(ProbePartition {
        path,
        size_bytes: value_u64(node.get("size")).unwrap_or(0),
        fstype: opt_string(node.get("fstype")),
        mountpoint: opt_string(node.get("mountpoint")),
        label: opt_string(node.get("label")),
        esp: opt_string(node.get("parttype"))
            .is_some_and(|kind| kind.eq_ignore_ascii_case(ESP_TYPE)),
    })
}

fn opt_string(value: Option<&Value>) -> Option<String> {
    match value {
        Some(Value::String(s)) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    }
}

fn value_u64(value: Option<&Value>) -> Option<u64> {
    match value? {
        Value::Number(n) => n
            .as_u64()
            .or_else(|| n.as_i64().filter(|v| *v >= 0).map(|v| v as u64))
            .or_else(|| n.as_f64().filter(|v| *v >= 0.0).map(|v| v as u64)),
        Value::String(s) => s.trim().parse::<u64>().ok(),
        _ => None,
    }
}

fn parse_removable(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n
            .as_u64()
            .map(|v| v != 0)
            .or_else(|| n.as_i64().map(|v| v != 0))
            .or_else(|| n.as_f64().map(|v| v != 0.0))
            .unwrap_or(false),
        Some(Value::String(s)) => matches!(
            s.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "y"
        ),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str, firmware: Firmware) -> ProbeResult {
        parse_lsblk_json(json, firmware, 4096, None, false).expect("json válido")
    }

    #[test]
    fn parses_disk_with_partitions_and_free_bytes() {
        let json = r#"{
            "blockdevices": [
                {
                    "name": "sda",
                    "path": "/dev/sda",
                    "size": "1000204886016",
                    "model": " Samsung SSD 860 ",
                    "serial": " S3Z9NB0K123456 ",
                    "rm": false,
                    "tran": "sata",
                    "type": "disk",
                    "children": [
                        {
                            "name": "sda1",
                            "path": "/dev/sda1",
                            "size": 536870912,
                            "fstype": "vfat",
                            "mountpoint": "/boot/efi",
                            "label": "EFI",
                            "type": "part"
                        },
                        {
                            "name": "sda2",
                            "path": "/dev/sda2",
                            "size": "999000000000",
                            "fstype": null,
                            "mountpoint": null,
                            "label": "",
                            "type": "part"
                        }
                    ]
                }
            ]
        }"#;

        let result = parse_lsblk_json(json, Firmware::Uefi, 8192, None, true).unwrap();
        assert_eq!(result.firmware, Firmware::Uefi);
        assert_eq!(result.total_ram_mib, 8192);
        assert_eq!(result.live_squashfs, None);
        assert!(!result.is_live);
        assert!(result.secure_boot);
        assert_eq!(result.disks.len(), 1);

        let disk = &result.disks[0];
        assert_eq!(disk.path, "/dev/sda");
        assert_eq!(disk.size_bytes, 1_000_204_886_016);
        assert_eq!(disk.model, "Samsung SSD 860");
        assert_eq!(disk.serial, "S3Z9NB0K123456");
        assert!(!disk.removable);
        assert_eq!(disk.transport.as_deref(), Some("sata"));
        assert_eq!(disk.partitions.len(), 2);
        assert_eq!(disk.free_bytes, 668_015_104);

        let efi = &disk.partitions[0];
        assert_eq!(efi.path, "/dev/sda1");
        assert_eq!(efi.size_bytes, 536_870_912);
        assert_eq!(efi.fstype.as_deref(), Some("vfat"));
        assert_eq!(efi.mountpoint.as_deref(), Some("/boot/efi"));
        assert_eq!(efi.label.as_deref(), Some("EFI"));

        let data = &disk.partitions[1];
        assert_eq!(data.fstype, None);
        assert_eq!(data.mountpoint, None);
        assert_eq!(data.label, None);
    }

    #[test]
    fn parses_nvme_with_fallback_path_and_numeric_fields() {
        let json = r#"{
            "blockdevices": [
                {
                    "name": "nvme0n1",
                    "size": 512110190592,
                    "model": "WD Black",
                    "serial": "123",
                    "rm": 0,
                    "tran": "nvme",
                    "type": "disk",
                    "children": [
                        {
                            "name": "nvme0n1p1",
                            "size": "1073741824",
                            "fstype": "ext4",
                            "mountpoint": "/",
                            "label": "root",
                            "type": "part"
                        }
                    ]
                }
            ]
        }"#;

        let result = parse(json, Firmware::Bios);
        let disk = &result.disks[0];
        assert_eq!(disk.path, "/dev/nvme0n1");
        assert_eq!(disk.size_bytes, 512_110_190_592);
        assert_eq!(disk.partitions[0].path, "/dev/nvme0n1p1");
        assert_eq!(disk.free_bytes, 511_036_448_768);
        assert!(!disk.removable);
        assert_eq!(disk.transport.as_deref(), Some("nvme"));
    }

    #[test]
    fn removable_accepts_bool_and_int() {
        let json = r#"{
            "blockdevices": [
                {"name": "sdb", "size": 1000, "rm": 1, "type": "disk"},
                {"name": "sdc", "size": 2000, "rm": true, "type": "disk"},
                {"name": "sdd", "size": 3000, "rm": "0", "type": "disk"}
            ]
        }"#;
        let result = parse(json, Firmware::Uefi);
        assert_eq!(result.disks.len(), 3);
        assert!(result.disks[0].removable);
        assert!(result.disks[1].removable);
        assert!(!result.disks[2].removable);
        assert_eq!(result.disks[0].path, "/dev/sdb");
        assert_eq!(result.disks[0].free_bytes, 1000);
    }

    #[test]
    fn ignores_loop_rom_ram_and_zram() {
        let json = r#"{
            "blockdevices": [
                {"name": "loop0", "path": "/dev/loop0", "size": 1024, "type": "loop"},
                {"name": "sr0", "path": "/dev/sr0", "size": "2048", "type": "rom"},
                {"name": "ram0", "path": "/dev/ram0", "size": 4096, "type": "ram"},
                {"name": "zram0", "path": "/dev/zram0", "size": 8192, "type": "zram"}
            ]
        }"#;
        let result = parse(json, Firmware::Bios);
        assert!(result.disks.is_empty());
    }

    #[test]
    fn handles_empty_disk_list() {
        let result = parse(r#"{"blockdevices": []}"#, Firmware::Uefi);
        assert!(result.disks.is_empty());
        assert_eq!(result.firmware, Firmware::Uefi);
        assert_eq!(result.total_ram_mib, 4096);
    }

    #[test]
    fn free_bytes_saturates_when_partitions_exceed_disk() {
        let json = r#"{
            "blockdevices": [
                {
                    "name": "sda",
                    "size": 1000,
                    "type": "disk",
                    "children": [
                        {"name": "sda1", "size": 700, "type": "part"},
                        {"name": "sda2", "size": 700, "type": "part"}
                    ]
                }
            ]
        }"#;
        let result = parse(json, Firmware::Bios);
        assert_eq!(result.disks[0].free_bytes, 0);
    }

    #[test]
    fn preserves_live_fields() {
        let squash = "/run/live/medium/live/filesystem.squashfs".to_string();
        let result =
            parse_lsblk_json(r#"{"blockdevices": []}"#, Firmware::Uefi, 2048, Some(squash.clone()), false)
                .unwrap();
        assert_eq!(result.live_squashfs, Some(squash));
        assert!(result.is_live);
    }

    #[test]
    fn rejects_invalid_json_and_missing_blockdevices() {
        assert!(parse_lsblk_json("not json", Firmware::Bios, 1024, None, false).is_err());
        assert!(parse_lsblk_json("{}", Firmware::Bios, 1024, None, false).is_err());
    }
}
