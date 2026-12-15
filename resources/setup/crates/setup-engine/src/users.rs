//! Usuários, grupos, senhas, hostname e hosts do sistema instalado.
//!
//! Todas as operações privilegiadas ocorrem dentro do chroot do sistema alvo,
//! por meio dos helpers de [`crate::configure`]. Senhas nunca são colocadas em
//! argv, ambiente ou log: apenas no stdin do `chpasswd`.

use std::path::Path;

use setup_plan::{InstallPlan, RootPolicy};

use crate::configure::{run_in_chroot, run_in_chroot_env, write_file};

/// Grupos adicionais aplicados ao usuário principal quando existirem no alvo.
const USER_GROUPS: &[&str] = &[
    "sudo", "adm", "dialout", "cdrom", "audio", "video", "plugdev", "netdev",
    "users",
];

/// Valida o nome de usuário segundo `^[a-z_][a-z0-9_-]{0,31}$`.
pub fn validate_username(username: &str) -> Result<(), String> {
    let bytes = username.as_bytes();
    if bytes.is_empty() || bytes.len() > 32 {
        return Err(
            "Nome de usuário inválido: use de 1 a 32 caracteres, começando por letra minúscula ou '_'."
                .to_string(),
        );
    }
    let first = bytes[0];
    if !(first.is_ascii_lowercase() || first == b'_') {
        return Err(
            "Nome de usuário inválido: deve começar por letra minúscula ou '_'.".to_string(),
        );
    }
    if !bytes[1..].iter().all(|&b| {
        b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-'
    }) {
        return Err(
            "Nome de usuário inválido: use apenas letras minúsculas, dígitos, '_' e '-'."
                .to_string(),
        );
    }
    Ok(())
}

/// Valida o hostname: até 63 caracteres ASCII alfanuméricos ou '-', sem
/// começar ou terminar com '-'.
pub fn validate_hostname(hostname: &str) -> Result<(), String> {
    let bytes = hostname.as_bytes();
    if bytes.is_empty() || bytes.len() > 63 {
        return Err(
            "Hostname inválido: use de 1 a 63 caracteres alfanuméricos ou '-'.".to_string(),
        );
    }
    if !bytes[0].is_ascii_alphanumeric() || !bytes[bytes.len() - 1].is_ascii_alphanumeric() {
        return Err(
            "Hostname inválido: não pode começar nem terminar com '-'.".to_string(),
        );
    }
    if !bytes
        .iter()
        .all(|&b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err(
            "Hostname inválido: use apenas letras ASCII, dígitos e '-'.".to_string(),
        );
    }
    Ok(())
}

/// Valida a senha: não vazia, pelo menos 8 caracteres e sem quebra de linha,
/// retorno de carro ou NUL.
pub fn validate_password(password: &str) -> Result<(), String> {
    if password.is_empty() {
        return Err("A senha não pode ficar vazia.".to_string());
    }
    if password
        .chars()
        .any(|c| c == '\n' || c == '\r' || c == '\0')
    {
        return Err(
            "A senha não pode conter quebras de linha nem caractere NUL.".to_string(),
        );
    }
    if password.chars().count() < 8 {
        return Err("A senha deve ter pelo menos 8 caracteres.".to_string());
    }
    Ok(())
}

/// Conteúdo padrão de `/etc/hosts` para o hostname informado.
pub fn hosts_content(hostname: &str) -> String {
    format!(
        "127.0.0.1\tlocalhost\n127.0.1.1\t{hostname}\n::1\tlocalhost ip6-localhost ip6-loopback\n"
    )
}

/// Configura hostname/hosts, cria o usuário principal com seus grupos, define
/// as senhas do usuário e do root conforme `plan.root_policy` e ajusta as
/// permissões do diretório home.
pub fn apply_users(
    target: &Path,
    plan: &InstallPlan,
    password: &str,
    root_password: Option<&str>,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    validate_username(&plan.username)?;
    validate_hostname(&plan.hostname)?;
    validate_password(password)?;

    let effective_root_password = match plan.root_policy {
        RootPolicy::SameAsUser => {
            let candidate = root_password.unwrap_or(password);
            validate_password(candidate)?;
            Some(candidate)
        }
        RootPolicy::Locked => None,
    };

    let username = plan.username.as_str();

    if run_in_chroot(target, "getent", &["passwd", username], None).is_ok() {
        return Err(format!(
            "Usuário '{username}' já existe no sistema alvo; escolha outro nome de usuário."
        ));
    }

    let hostname_contents = format!("{}\n", plan.hostname);
    write_file(target, "etc/hostname", &hostname_contents, Some(0o644))
        .map_err(|err| format!("Não foi possível gravar /etc/hostname: {err}"))?;
    let hosts = hosts_content(&plan.hostname);
    write_file(target, "etc/hosts", &hosts, Some(0o644))
        .map_err(|err| format!("Não foi possível gravar /etc/hosts: {err}"))?;
    log(format!("Hostname '{}' e /etc/hosts configurados.", plan.hostname));

    run_in_chroot(
        target,
        "useradd",
        &["-m", "-s", "/bin/bash", "-U", username],
        None,
    )
    .map_err(|err| format!("Não foi possível criar o usuário '{username}': {err}"))?;
    log(format!("Usuário '{username}' criado."));

    for group in USER_GROUPS {
        match run_in_chroot(target, "getent", &["group", group], None) {
            Ok(_) => {
                run_in_chroot(target, "usermod", &["-aG", group, username], None)
                    .map_err(|err| {
                        format!(
                            "Não foi possível adicionar '{username}' ao grupo '{group}': {err}"
                        )
                    })?;
                log(format!("Grupo '{group}' adicionado a '{username}'."));
            }
            Err(_) => {
                log(format!(
                    "Grupo '{group}' não existe no sistema alvo; ignorando."
                ));
            }
        }
    }

    let groups_output = run_in_chroot(target, "id", &["-nG", username], None)
        .map_err(|err| format!("Não foi possível verificar os grupos de '{username}': {err}"))?;
    let groups: Vec<&str> = groups_output.split_whitespace().collect();
    let has_sudo = groups.iter().any(|group| *group == "sudo");
    let has_users = groups.iter().any(|group| *group == "users");
    if !has_sudo || !has_users {
        return Err(format!(
            "Usuário '{username}' não pertence aos grupos obrigatórios (sudo e users); grupos encontrados: {}.",
            groups.join(", ")
        ));
    }
    log(format!(
        "Grupos de '{username}' verificados: {}.",
        groups.join(", ")
    ));

    match valid_full_name(&plan.full_name) {
        Some(full_name) => {
            match run_in_chroot(target, "chfn", &["-f", full_name, username], None) {
                Ok(_) => log(format!("Nome completo definido para '{username}'.")),
                Err(err) => log(format!(
                    "aviso: não foi possível definir o nome completo de '{username}': {err}"
                )),
            }
        }
        None => log(
            "aviso: nome completo vazio ou com ':'/caractere de controle; chfn ignorado."
                .to_string(),
        ),
    }

    set_password(target, username, password)?;
    log(format!("Senha de '{username}' definida."));

    match effective_root_password {
        Some(root_secret) => {
            set_password(target, "root", root_secret)?;
            log("Senha do root definida conforme a política SameAsUser.".to_string());
        }
        None => {
            run_in_chroot(target, "passwd", &["-l", "root"], None)
                .map_err(|err| format!("Não foi possível bloquear a conta root: {err}"))?;
            log("Conta root bloqueada conforme a política Locked.".to_string());
        }
    }

    apply_home_permissions(target, username, log)?;

    Ok(())
}

/// Devolve o nome completo aparado quando puder ser passado ao `chfn`.
fn valid_full_name(full_name: &str) -> Option<&str> {
    let trimmed = full_name.trim();
    if trimmed.is_empty()
        || trimmed.contains(':')
        || trimmed.chars().any(|c| c.is_control())
    {
        return None;
    }
    Some(trimmed)
}

/// Envia `conta:senha` ao `chpasswd` pelo stdin do chroot e apaga o buffer
/// temporário em seguida. A senha nunca entra em argv, ambiente ou log.
fn set_password(target: &Path, account: &str, secret: &str) -> Result<(), String> {
    let mut input = format!("{account}:{secret}\n");
    let result = run_in_chroot_env(
        target,
        "chpasswd",
        &[],
        Some(&input),
        &[("LC_ALL", "C")],
    );
    wipe_string(&mut input);
    result
        .map(|_| ())
        .map_err(|err| format!("Falha ao definir a senha de '{account}': {err}"))
}

/// Sobrescreve o buffer com zeros antes de liberar a memória (best-effort).
fn wipe_string(value: &mut String) {
    // SAFETY: 0x00 é um byte UTF-8 válido e o String é limpo logo em seguida.
    unsafe {
        value.as_bytes_mut().fill(0);
    }
    value.clear();
}

#[cfg(unix)]
fn apply_home_permissions(
    target: &Path,
    username: &str,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    let home = target.join("home").join(username);
    match fs::symlink_metadata(&home) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(format!(
                    "Diretório home '{}' não é um diretório real.",
                    home.display()
                ));
            }
            fs::set_permissions(&home, fs::Permissions::from_mode(0o700)).map_err(|err| {
                format!(
                    "Não foi possível ajustar as permissões de '{}' para 0700: {err}",
                    home.display()
                )
            })?;
            log(format!(
                "Permissões de '{}' ajustadas para 0700.",
                home.display()
            ));
            Ok(())
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            log(format!(
                "aviso: diretório home '{}' não existe; permissões não ajustadas.",
                home.display()
            ));
            Ok(())
        }
        Err(err) => Err(format!(
            "Não foi possível inspecionar o diretório home '{}': {err}",
            home.display()
        )),
    }
}

#[cfg(not(unix))]
fn apply_home_permissions(
    _target: &Path,
    _username: &str,
    _log: &mut dyn FnMut(String),
) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aceita_nomes_de_usuario_validos() {
        assert!(validate_username("roseus").is_ok());
        assert!(validate_username("_servico").is_ok());
        assert!(validate_username("user-1").is_ok());
        assert!(validate_username("a").is_ok());
        assert!(validate_username(&"a".repeat(32)).is_ok());
    }

    #[test]
    fn rejeita_nomes_de_usuario_invalidos() {
        assert!(validate_username("").is_err());
        assert!(validate_username("Roseus").is_err());
        assert!(validate_username("1user").is_err());
        assert!(validate_username("-user").is_err());
        assert!(validate_username("user name").is_err());
        assert!(validate_username("user.name").is_err());
        assert!(validate_username("usuário").is_err());
        assert!(validate_username(&"a".repeat(33)).is_err());
    }

    #[test]
    fn aceita_hostnames_validos() {
        assert!(validate_hostname("roseus").is_ok());
        assert!(validate_hostname("Roseus-Linux").is_ok());
        assert!(validate_hostname("a").is_ok());
        assert!(validate_hostname("pc-01").is_ok());
        assert!(validate_hostname(&"a".repeat(63)).is_ok());
    }

    #[test]
    fn rejeita_hostnames_invalidos() {
        assert!(validate_hostname("").is_err());
        assert!(validate_hostname("-roseus").is_err());
        assert!(validate_hostname("roseus-").is_err());
        assert!(validate_hostname("roseus linux").is_err());
        assert!(validate_hostname("roseus_linux").is_err());
        assert!(validate_hostname("roseus.local").is_err());
        assert!(validate_hostname("roséus").is_err());
        assert!(validate_hostname(&"a".repeat(64)).is_err());
    }

    #[test]
    fn aceita_senhas_validas() {
        assert!(validate_password("12345678").is_ok());
        assert!(validate_password("senha com espaços").is_ok());
        assert!(validate_password("áéíóúãõç").is_ok());
    }

    #[test]
    fn rejeita_senhas_invalidas() {
        assert!(validate_password("").is_err());
        assert!(validate_password("1234567").is_err());
        assert!(validate_password("1234567\n").is_err());
        assert!(validate_password("linha1\nlinha2").is_err());
        assert!(validate_password("senha\rlonga").is_err());
        assert!(validate_password("senha\0longa").is_err());
    }

    #[test]
    fn gera_conteudo_de_hosts_exato() {
        assert_eq!(
            hosts_content("roseus"),
            "127.0.0.1\tlocalhost\n127.0.1.1\troseus\n::1\tlocalhost ip6-localhost ip6-loopback\n"
        );
    }

    #[test]
    fn valida_nome_completo_para_chfn() {
        assert_eq!(valid_full_name("  Usuária Roseus  "), Some("Usuária Roseus"));
        assert_eq!(valid_full_name("Nome: com dois pontos"), None);
        assert_eq!(valid_full_name("Nome\nquebrado"), None);
        assert_eq!(valid_full_name("   "), None);
    }
}
