//! Regras de validação puras do plano de instalação.

use std::collections::HashSet;

use crate::{
    Firmware, Filesystem, InstallMode, InstallPlan, PartitionRole, SwapKind, PLAN_VERSION,
};

pub(crate) fn validate_plan(plan: &InstallPlan) -> Result<(), String> {
    if plan.version != PLAN_VERSION {
        return Err(format!(
            "Versão do plano inválida: esperado {}, recebido {}.",
            PLAN_VERSION, plan.version
        ));
    }

    validate_disk(plan)?;
    validate_strings(plan)?;
    validate_partitions(plan)?;
    validate_firmware(plan)?;
    validate_alongside(plan)?;
    validate_resize(plan)?;
    validate_total_size(plan)?;

    Ok(())
}

fn validate_disk(plan: &InstallPlan) -> Result<(), String> {
    let path = plan.disk.path.trim();
    if path.is_empty()
        || !path.starts_with("/dev/")
        || path.len() <= "/dev/".len()
        || path.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(format!(
            "Caminho do disco inválido: '{}' deve começar com /dev/.",
            plan.disk.path
        ));
    }
    if plan.disk.size_bytes == 0 {
        return Err("Tamanho do disco inválido: deve ser maior que zero.".to_string());
    }
    Ok(())
}

fn validate_strings(plan: &InstallPlan) -> Result<(), String> {
    if plan.full_name.trim().is_empty() {
        return Err("Nome completo não pode ficar vazio.".to_string());
    }
    if !valid_username(&plan.username) {
        return Err(format!(
            "Usuário inválido '{}': use minúsculas, dígitos, '_' ou '-', começando por letra minúscula ou '_' (máximo 32 caracteres).",
            plan.username
        ));
    }
    if !valid_hostname(&plan.hostname) {
        return Err(format!(
            "Hostname inválido '{}': use apenas letras, dígitos e '-', sem começar ou terminar com '-' (máximo 63 caracteres).",
            plan.hostname
        ));
    }
    if !valid_locale(&plan.locale) {
        return Err(format!(
            "Locale inválido '{}': use um locale de idioma plausível, como pt_BR.UTF-8.",
            plan.locale
        ));
    }
    if !valid_timezone(&plan.timezone) {
        return Err(format!(
            "Fuso horário inválido '{}': use um identificador como America/Sao_Paulo ou UTC.",
            plan.timezone
        ));
    }
    if plan.keyboard_layout.trim().is_empty()
        || plan.keyboard_layout.chars().any(|c| c.is_whitespace())
    {
        return Err(format!(
            "Layout de teclado inválido: '{}' não pode ficar vazio nem conter espaços.",
            plan.keyboard_layout
        ));
    }
    if plan.keyboard_variant.chars().any(|c| c.is_whitespace()) {
        return Err(format!(
            "Variante de teclado inválida: '{}' não pode conter espaços.",
            plan.keyboard_variant
        ));
    }
    Ok(())
}

fn validate_partitions(plan: &InstallPlan) -> Result<(), String> {
    if plan.partitions.is_empty() {
        return Err("O plano deve conter ao menos uma partição.".to_string());
    }

    let mut mount_points: HashSet<&str> = HashSet::new();
    let mut devices: HashSet<&str> = HashSet::new();
    let mut root_count: usize = 0;
    let mut has_efi = false;

    for (index, part) in plan.partitions.iter().enumerate() {
        let number = index + 1;

        if part.role == PartitionRole::Efi {
            has_efi = true;
        }

        match &part.device {
            Some(device) => {
                if plan.mode == InstallMode::EraseDisk {
                    return Err(format!(
                        "Partição {}: o modo apagar disco não aceita dispositivo existente ({}); use device: null.",
                        number, device
                    ));
                }
                let device = device.trim();
                if device.is_empty()
                    || !device.starts_with("/dev/")
                    || device.len() <= "/dev/".len()
                    || device.chars().any(|c| c.is_whitespace() || c.is_control())
                {
                    return Err(format!(
                        "Partição {}: dispositivo inválido '{}'; deve começar com /dev/.",
                        number, device
                    ));
                }
                if !devices.insert(device) {
                    return Err(format!(
                        "Partição {}: dispositivo '{}' foi informado mais de uma vez.",
                        number, device
                    ));
                }
            }
            None => {
                if plan.mode == InstallMode::Manual {
                    return Err(format!(
                        "Partição {}: o modo manual exige uma partição existente em device.",
                        number
                    ));
                }
                if plan.mode == InstallMode::Alongside
                    && !matches!(part.role, PartitionRole::Root | PartitionRole::Swap)
                {
                    return Err(format!(
                        "Partição {}: ao lado de outro sistema, só a raiz e a swap são criadas.",
                        number
                    ));
                }
            }
        }

        if let Some(size) = part.size_mib {
            if size == 0 {
                return Err(format!(
                    "Partição {}: o tamanho em MiB deve ser maior que zero.",
                    number
                ));
            }
        }

        if part.role == PartitionRole::Swap && part.filesystem != Filesystem::Swap {
            return Err(format!(
                "Partição {}: partição de swap deve usar o sistema de arquivos swap.",
                number
            ));
        }

        if part.role == PartitionRole::Root {
            root_count += 1;
            if part.filesystem == Filesystem::Swap {
                return Err(
                    "A partição raiz não pode usar o sistema de arquivos swap.".to_string()
                );
            }
            if part.mount_point.as_deref() != Some("/") {
                return Err("A partição raiz deve ser montada em '/'.".to_string());
            }
        }

        if let Some(mount_point) = &part.mount_point {
            if mount_point.is_empty() || !mount_point.starts_with('/') {
                return Err(format!(
                    "Partição {}: ponto de montagem '{}' inválido; deve ser um caminho absoluto começando com /.",
                    number, mount_point
                ));
            }
            if mount_point
                .chars()
                .any(|c| c.is_whitespace() || c.is_control())
            {
                return Err(format!(
                    "Partição {}: ponto de montagem '{}' contém caracteres inválidos.",
                    number, mount_point
                ));
            }
            if mount_point.split('/').any(|segment| segment == ".." || segment == ".") {
                return Err(format!(
                    "Partição {}: ponto de montagem '{}' não pode conter '.' ou '..'.",
                    number, mount_point
                ));
            }
            if !mount_points.insert(mount_point.as_str()) {
                return Err(format!(
                    "Ponto de montagem duplicado: '{}'.",
                    mount_point
                ));
            }
        }
    }

    if root_count == 0 {
        return Err("O plano deve conter uma partição raiz (root).".to_string());
    }
    if root_count > 1 {
        return Err("O plano deve conter apenas uma partição raiz (root).".to_string());
    }

    if plan.firmware == Firmware::Uefi && !has_efi {
        return Err("Firmware UEFI exige uma partição EFI (efi).".to_string());
    }

    // SwapKind::None e SwapKind::File não exigem partição swap.
    let _ = plan.swap;

    Ok(())
}

fn validate_firmware(plan: &InstallPlan) -> Result<(), String> {
    if plan.firmware == Firmware::Uefi {
        let has_efi = plan
            .partitions
            .iter()
            .any(|part| part.role == PartitionRole::Efi);
        if !has_efi {
            return Err("Firmware UEFI exige uma partição EFI (efi).".to_string());
        }
    }
    if plan.swap == SwapKind::File && plan.mode == InstallMode::EraseDisk {
        // Nada a exigir: a partição swap é opcional neste caso.
    }
    Ok(())
}

/// Ao lado de outro sistema, nada que já existe pode ser formatado: a raiz e a
/// swap são sempre novas e a única partição reaproveitada é a EFI.
fn validate_alongside(plan: &InstallPlan) -> Result<(), String> {
    if plan.mode != InstallMode::Alongside {
        return Ok(());
    }
    if plan.firmware != Firmware::Uefi {
        return Err("Instalar ao lado de outro sistema exige firmware UEFI.".to_string());
    }
    for part in &plan.partitions {
        if part.device.is_some() && (part.role != PartitionRole::Efi || part.format) {
            return Err(
                "Ao lado de outro sistema, uma partição existente não pode ser formatada."
                    .to_string(),
            );
        }
    }
    match plan.partitions.last() {
        Some(root) if root.role == PartitionRole::Root && root.size_mib.is_none() => Ok(()),
        _ => Err("Ao lado de outro sistema, a raiz deve ser a última partição.".to_string()),
    }
}

fn validate_resize(plan: &InstallPlan) -> Result<(), String> {
    if plan.mode == InstallMode::EraseDisk && plan.alongside_resize.is_some() {
        return Err(
            "O modo apagar disco não aceita redimensionamento de partição existente.".to_string(),
        );
    }
    if let Some(resize) = &plan.alongside_resize {
        let partition = resize.partition.trim();
        if partition.is_empty()
            || !partition.starts_with("/dev/")
            || partition.len() <= "/dev/".len()
            || partition.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(format!(
                "Partição de redimensionamento inválida '{}': deve começar com /dev/.",
                resize.partition
            ));
        }
        if resize.new_size_bytes == 0 {
            return Err(
                "O novo tamanho da partição redimensionada deve ser maior que zero.".to_string(),
            );
        }
        if resize.new_size_bytes > plan.disk.size_bytes {
            return Err(format!(
                "O novo tamanho da partição redimensionada ({} bytes) excede o tamanho do disco ({} bytes).",
                resize.new_size_bytes, plan.disk.size_bytes
            ));
        }
    }
    Ok(())
}

fn validate_total_size(plan: &InstallPlan) -> Result<(), String> {
    let mut total_mib: u128 = 0;
    for part in &plan.partitions {
        if let Some(size) = part.size_mib {
            total_mib = total_mib
                .checked_add(u128::from(size))
                .ok_or_else(|| "A soma dos tamanhos das partições é excessiva.".to_string())?;
        }
    }
    let total_bytes = total_mib
        .checked_mul(1024 * 1024)
        .ok_or_else(|| "A soma dos tamanhos das partições é excessiva.".to_string())?;
    if total_bytes > u128::from(plan.disk.size_bytes) {
        return Err(format!(
            "A soma dos tamanhos das partições ({} MiB) excede o tamanho do disco ({} bytes).",
            total_mib, plan.disk.size_bytes
        ));
    }
    Ok(())
}

fn valid_username(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() > 32 {
        return false;
    }
    let first = bytes[0];
    if !(first.is_ascii_lowercase() || first == b'_') {
        return false;
    }
    bytes[1..].iter().all(|&b| {
        b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-'
    })
}

fn valid_hostname(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() > 63 {
        return false;
    }
    if !bytes[0].is_ascii_alphanumeric() || !bytes[bytes.len() - 1].is_ascii_alphanumeric() {
        return false;
    }
    bytes
        .iter()
        .all(|&b| b.is_ascii_alphanumeric() || b == b'-')
}

fn valid_locale(value: &str) -> bool {
    if value.is_empty()
        || value
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return false;
    }

    let (base_and_codeset, modifier) = match value.split_once('@') {
        Some((left, right)) => (left, Some(right)),
        None => (value, None),
    };
    if let Some(modifier) = modifier {
        if modifier.is_empty()
            || !modifier
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return false;
        }
    }

    let (language, codeset) = match base_and_codeset.split_once('.') {
        Some((left, right)) => (left, Some(right)),
        None => (base_and_codeset, None),
    };
    if let Some(codeset) = codeset {
        if codeset.is_empty()
            || !codeset
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return false;
        }
    }

    if language == "C" || language == "POSIX" {
        return true;
    }

    let mut parts = language.split('_');
    let lang = match parts.next() {
        Some(lang) => lang,
        None => return false,
    };
    if !(2..=3).contains(&lang.len()) || !lang.chars().all(|c| c.is_ascii_lowercase()) {
        return false;
    }
    match parts.next() {
        Some(country) => {
            if country.len() != 2 || !country.chars().all(|c| c.is_ascii_uppercase()) {
                return false;
            }
        }
        None => return false,
    }
    parts.next().is_none()
}

fn valid_timezone(value: &str) -> bool {
    if value.is_empty() || value.starts_with('/') || value.ends_with('/') {
        return false;
    }
    if value
        .chars()
        .any(|c| c.is_whitespace() || c.is_control())
    {
        return false;
    }
    if value == "UTC" || value == "GMT" {
        return true;
    }
    let segments: Vec<&str> = value.split('/').collect();
    if segments.len() < 2 {
        return false;
    }
    segments.iter().all(|segment| {
        !segment.is_empty()
            && *segment != "."
            && *segment != ".."
            && segment
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '+')
    })
}
