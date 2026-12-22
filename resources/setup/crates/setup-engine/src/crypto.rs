//! Criptografia de disco com LUKS1 (T2-06).
//!
//! Todas as senhas trafegam apenas por stdin (`--key-file -`), nunca em
//! argumentos de linha de comando, ambiente, logs ou mensagens de erro.
//! Nenhum comando externo e executado por shell: usamos `std::process::Command`
//! com argumentos separados.

use std::io::Write;
use std::process::{Command, Stdio};

/// Nome padrao do mapper criado para a raiz criptografada.
pub const LUKS_MAPPER: &str = "roseus-crypt";

/// Mapper da swap cifrada.
pub const SWAP_MAPPER: &str = "roseus-swap";

/// Script do pacote cryptsetup que deriva uma chave do volume já aberto. O
/// mesmo script roda no initramfs, então a chave calculada aqui e a do boot são
/// a mesma e a pessoa digita só uma senha.
const DECRYPT_DERIVED: &str = "/lib/cryptsetup/scripts/decrypt_derived";

/// Deriva a chave da swap a partir da raiz já aberta em `mapper`.
///
/// O valor é um segredo: não pode ir para log nem para argumentos.
pub fn derived_key(mapper: &str) -> Result<String, String> {
    validate_mapper(mapper)?;
    let output = Command::new(DECRYPT_DERIVED)
        .arg(mapper)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("falha ao executar {DECRYPT_DERIVED}: {e}"))?;
    let key = String::from_utf8_lossy(&output.stdout).into_owned();
    if !output.status.success() || key.is_empty() {
        return Err(format!(
            "não foi possível derivar a chave da swap a partir de {mapper}"
        ));
    }
    Ok(key)
}

struct CmdOutput {
    success: bool,
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn redact(text: &str, secret: Option<&str>) -> String {
    match secret {
        Some(s) if !s.is_empty() => text.replace(s, "[redacted]"),
        _ => text.to_string(),
    }
}

fn run_cryptsetup(
    args: &[&str],
    stdin_data: Option<&str>,
    secret: Option<&str>,
) -> Result<CmdOutput, String> {
    let mut cmd = Command::new("cryptsetup");
    cmd.args(args);
    cmd.stdin(if stdin_data.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("falha ao executar cryptsetup: {e}"))?;

    let mut write_error: Option<String> = None;
    if let Some(data) = stdin_data {
        if let Some(mut stdin) = child.stdin.take() {
            if let Err(e) = stdin.write_all(data.as_bytes()) {
                write_error = Some(e.to_string());
            }
        }
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("falha ao aguardar cryptsetup: {e}"))?;

    let stdout = redact(&String::from_utf8_lossy(&output.stdout), secret);
    let stderr = redact(&String::from_utf8_lossy(&output.stderr), secret);

    if let Some(err) = write_error {
        if !output.status.success() {
            return Err(format!(
                "falha ao enviar dados ao cryptsetup: {err}; {}",
                format_failure(&stderr, &stdout, output.status.code())
            ));
        }
    }

    Ok(CmdOutput {
        success: output.status.success(),
        code: output.status.code(),
        stdout,
        stderr,
    })
}

fn format_failure(stderr: &str, stdout: &str, code: Option<i32>) -> String {
    let detail = if !stderr.trim().is_empty() {
        stderr.trim()
    } else {
        stdout.trim()
    };
    let status = match code {
        Some(c) => format!("exit {c}"),
        None => "interrompido por sinal".to_string(),
    };
    if detail.is_empty() {
        format!("cryptsetup falhou ({status})")
    } else {
        let limited: String = detail.chars().take(1200).collect();
        format!("cryptsetup falhou ({status}): {limited}")
    }
}

fn validate_device(device: &str) -> Result<(), String> {
    if device.is_empty() {
        return Err("dispositivo vazio".to_string());
    }
    if device.contains('\0') {
        return Err("dispositivo invalido".to_string());
    }
    if !device.starts_with('/') || device.split('/').any(|c| c == "..") {
        return Err(format!("dispositivo invalido: {device}"));
    }
    Ok(())
}

fn validate_mapper(mapper: &str) -> Result<(), String> {
    if mapper.is_empty() {
        return Err("nome de mapper vazio".to_string());
    }
    if mapper.len() > 127 {
        return Err("nome de mapper longo demais".to_string());
    }
    if mapper == "." || mapper == ".." || mapper.contains("..") || mapper.contains('/') {
        return Err(format!("nome de mapper inseguro: {mapper}"));
    }
    if mapper.starts_with('-') || mapper.starts_with('.') || mapper.ends_with('.') {
        return Err(format!("nome de mapper inseguro: {mapper}"));
    }
    if !mapper
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
    {
        return Err(format!("nome de mapper inseguro: {mapper}"));
    }
    Ok(())
}

fn validate_password(password: &str) -> Result<(), String> {
    if password.is_empty() {
        return Err("senha de criptografia vazia".to_string());
    }
    if password.contains('\n') || password.contains('\r') {
        return Err("senha de criptografia contem quebra de linha".to_string());
    }
    if password.contains('\0') {
        return Err("senha de criptografia contem byte nulo".to_string());
    }
    Ok(())
}

/// Formata `device` como LUKS1, lendo a senha do stdin.
pub fn format_luks1(device: &str, password: &str) -> Result<(), String> {
    validate_device(device)?;
    validate_password(password)?;

    // Sem '\n' final: com `--key-file -` o cryptsetup usa o stdin inteiro como
    // chave, e o GRUB/initramfs enviam apenas a senha digitada.
    let stdin_data = password.to_string();

    let out = run_cryptsetup(
        &[
            "luksFormat",
            "--type",
            "luks1",
            "--batch-mode",
            "--force-password",
            "--key-file",
            "-",
            device,
        ],
        Some(stdin_data.as_str()),
        Some(password),
    )?;

    if !out.success {
        return Err(format!(
            "cryptsetup luksFormat falhou em {device}: {}",
            format_failure(&out.stderr, &out.stdout, out.code)
        ));
    }
    Ok(())
}

/// Abre o volume LUKS1 em `/dev/mapper/<mapper>`.
pub fn open_luks(device: &str, mapper: &str, password: &str) -> Result<String, String> {
    validate_device(device)?;
    validate_mapper(mapper)?;
    validate_password(password)?;

    // Sem '\n' final: com `--key-file -` o cryptsetup usa o stdin inteiro como
    // chave, e o GRUB/initramfs enviam apenas a senha digitada.
    let stdin_data = password.to_string();

    let out = run_cryptsetup(
        &[
            "open",
            "--type",
            "luks1",
            "--key-file",
            "-",
            device,
            mapper,
        ],
        Some(stdin_data.as_str()),
        Some(password),
    )?;

    if !out.success {
        return Err(format!(
            "cryptsetup open falhou em {device}: {}",
            format_failure(&out.stderr, &out.stdout, out.code)
        ));
    }
    Ok(format!("/dev/mapper/{mapper}"))
}

/// Fecha o mapper LUKS. Se o mapper ja nao estiver ativo, considera sucesso.
pub fn close_luks(mapper: &str) -> Result<(), String> {
    validate_mapper(mapper)?;

    let out = run_cryptsetup(&["close", mapper], None, None)?;
    if out.success {
        return Ok(());
    }

    let combined = format!("{}\n{}", out.stderr, out.stdout).to_lowercase();
    if combined.contains("not active") || combined.contains("nao esta ativo") || combined.contains("não está ativo") {
        return Ok(());
    }

    Err(format!(
        "cryptsetup close falhou para {mapper}: {}",
        format_failure(&out.stderr, &out.stdout, out.code)
    ))
}

/// Verifica se `device` contem um cabecalho LUKS.
pub fn is_luks(device: &str) -> bool {
    if validate_device(device).is_err() {
        return false;
    }
    match run_cryptsetup(&["isLuks", device], None, None) {
        Ok(out) => out.success,
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapper_padrao_e_seguro() {
        assert!(validate_mapper(LUKS_MAPPER).is_ok());
    }

    #[test]
    fn rejeita_nome_de_mapper_inseguro() {
        for bad in ["", "..", ".", "a/b", "/dev/sda", "foo..bar", "-x", ".hidden", "a b"] {
            assert!(
                validate_mapper(bad).is_err(),
                "mapper deveria ser rejeitado: {bad:?}"
            );
        }
    }

    #[test]
    fn aceita_mapper_simples() {
        for good in ["roseus-crypt", "crypt_1", "root.vol"] {
            assert!(validate_mapper(good).is_ok(), "mapper deveria ser aceito: {good:?}");
        }
    }

    #[test]
    fn rejeita_senha_vazia_em_format() {
        let err = format_luks1("/dev/nao-existe", "").unwrap_err();
        assert!(err.contains("vazia"));
    }

    #[test]
    fn rejeita_senha_vazia_em_open() {
        let err = open_luks("/dev/nao-existe", LUKS_MAPPER, "").unwrap_err();
        assert!(err.contains("vazia"));
    }

    #[test]
    fn rejeita_senha_com_quebra_de_linha() {
        assert!(validate_password("linha1\nlinha2").is_err());
        assert!(validate_password("linha1\rlinha2").is_err());
    }

    #[test]
    fn erro_nao_expoe_senha() {
        let secret = "senha-super-secreta";
        let err = open_luks("/dev/nao-existe", "mapper/invalido", secret).unwrap_err();
        assert!(!err.contains(secret), "erro vazou a senha: {err}");
    }
}
