//! Helpers de chroot/escrita segura no target e configuração de
//! locale, fuso horário, teclado e relógio do sistema instalado.
//!
//! Nenhuma chamada usa shell: todos os processos são iniciados com
//! `std::process::Command` e vetor de argumentos. O helper de chroot valida o
//! target, o comando e o ambiente, limpa o ambiente herdado e nunca inclui o
//! conteúdo de stdin em mensagens de erro. Escritas no target verificam cada
//! componente contra symlink e abrem o arquivo final com `O_NOFOLLOW` no
//! Linux.

use std::fs::{self, DirBuilder};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

use setup_plan::InstallPlan;

const CHROOT_DEFAULT_PATH: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";
const STDOUT_LIMIT: usize = 1024 * 1024;
const STDERR_LIMIT: usize = 4096;
const TRUNCATED_SUFFIX: &str = "… [truncado]";

#[cfg(target_os = "linux")]
const O_NOFOLLOW: i32 = 0o400000;

fn chroot_binary() -> &'static str {
    if Path::new("/usr/sbin/chroot").exists() {
        "/usr/sbin/chroot"
    } else if Path::new("/usr/bin/chroot").exists() {
        "/usr/bin/chroot"
    } else {
        "/usr/sbin/chroot"
    }
}

fn validate_target(target: &Path) -> Result<(), String> {
    if !target.is_absolute() {
        return Err(format!(
            "Target deve ser um caminho absoluto: '{}'.",
            target.display()
        ));
    }
    let meta = fs::symlink_metadata(target)
        .map_err(|e| format!("Target '{}' inacessível: {e}", target.display()))?;
    if meta.file_type().is_symlink() {
        return Err(format!(
            "Target '{}' não pode ser um symlink.",
            target.display()
        ));
    }
    if !meta.is_dir() {
        return Err(format!(
            "Target '{}' não é um diretório.",
            target.display()
        ));
    }
    Ok(())
}

fn validate_command(cmd: &str) -> Result<(), String> {
    if cmd.is_empty() {
        return Err("Comando vazio.".to_string());
    }
    if cmd.len() > 256 {
        return Err("Comando longo demais.".to_string());
    }
    if cmd.starts_with('-') {
        return Err("Comando não pode começar com '-'.".to_string());
    }
    if cmd
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '\0')
    {
        return Err("Comando contém espaços ou caracteres de controle.".to_string());
    }
    if cmd == "." || cmd == ".." {
        return Err("Comando inválido.".to_string());
    }
    if cmd.contains('/') {
        if !cmd.starts_with('/') {
            return Err("Caminho de comando deve ser absoluto dentro do chroot.".to_string());
        }
        let parts: Vec<&str> = cmd.split('/').skip(1).collect();
        if parts.is_empty()
            || parts
                .iter()
                .any(|part| part.is_empty() || *part == "." || *part == "..")
        {
            return Err("Caminho de comando inválido.".to_string());
        }
    }
    if !cmd
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '+') || c == '/')
    {
        return Err("Comando contém caracteres inválidos.".to_string());
    }
    Ok(())
}

fn validate_envs(envs: &[(&str, &str)]) -> Result<(), String> {
    for (key, value) in envs {
        let mut chars = key.chars();
        let valid_start = match chars.next() {
            Some(c) => c.is_ascii_alphabetic() || c == '_',
            None => false,
        };
        if !valid_start || !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(format!("Nome de variável de ambiente inválido: '{key}'."));
        }
        if value.contains('\0') || value.chars().any(|c| c.is_control()) {
            return Err(format!(
                "Valor da variável de ambiente '{key}' contém caractere de controle."
            ));
        }
    }
    Ok(())
}

fn validate_relative(relative: &str) -> Result<Vec<&str>, String> {
    if relative.is_empty() {
        return Err("Caminho relativo vazio.".to_string());
    }
    if relative.starts_with('/') {
        return Err(format!(
            "Caminho relativo não pode ser absoluto: '{relative}'."
        ));
    }
    if relative.contains('\0') {
        return Err("Caminho relativo contém NUL.".to_string());
    }
    if relative.contains('\\') {
        return Err("Caminho relativo contém barra invertida inválida.".to_string());
    }
    let mut components = Vec::new();
    for part in relative.split('/') {
        if part.is_empty() {
            return Err(format!(
                "Caminho relativo contém componente vazio: '{relative}'."
            ));
        }
        if part == "." || part == ".." {
            return Err(format!(
                "Caminho relativo não pode conter '.' ou '..': '{relative}'."
            ));
        }
        if part.chars().any(|c| c.is_control()) {
            return Err("Caminho relativo contém caractere de controle.".to_string());
        }
        components.push(part);
    }
    if components.is_empty() {
        return Err("Caminho relativo vazio.".to_string());
    }
    Ok(components)
}

fn ensure_real_dir(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(format!(
                    "Recusado seguir symlink em componente do target: '{}'.",
                    path.display()
                ));
            }
            if !meta.is_dir() {
                return Err(format!(
                    "Componente do target não é diretório: '{}'.",
                    path.display()
                ));
            }
            Ok(())
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            match DirBuilder::new().mode(0o755).create(path) {
                Ok(()) => {}
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(err) => {
                    return Err(format!(
                        "Falha ao criar diretório '{}': {err}",
                        path.display()
                    ));
                }
            }
            let meta = fs::symlink_metadata(path).map_err(|e| {
                format!("Falha ao verificar diretório '{}': {e}", path.display())
            })?;
            if meta.file_type().is_symlink() || !meta.is_dir() {
                return Err(format!(
                    "Diretório do target inválido ou symlink: '{}'.",
                    path.display()
                ));
            }
            Ok(())
        }
        Err(err) => Err(format!(
            "Falha ao inspecionar componente '{}': {err}",
            path.display()
        )),
    }
}

fn target_path_with_parents(target: &Path, relative: &str) -> Result<PathBuf, String> {
    validate_target(target)?;
    let components = validate_relative(relative)?;
    let mut current = target.to_path_buf();
    let last_index = components.len() - 1;
    for component in &components[..last_index] {
        current.push(component);
        ensure_real_dir(&current)?;
    }
    current.push(components[last_index]);
    Ok(current)
}

/// Escreve um arquivo relativo ao target, criando os diretórios pai sem seguir
/// symlinks. Recusa caminhos absolutos, vazios, com `.`/`..`, componentes
/// vazios ou qualquer symlink no caminho. Se `mode` for informado, aplica as
/// permissões POSIX correspondentes ao arquivo final.
pub fn write_file(
    target: &Path,
    relative: &str,
    contents: &str,
    mode: Option<u32>,
) -> Result<(), String> {
    let path = target_path_with_parents(target, relative)?;

    match fs::symlink_metadata(&path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(format!(
                    "Recusado escrever em symlink: '{}'.",
                    path.display()
                ));
            }
            if meta.is_dir() {
                return Err(format!(
                    "Caminho final é um diretório: '{}'.",
                    path.display()
                ));
            }
            if !meta.is_file() {
                return Err(format!(
                    "Caminho final não é arquivo regular: '{}'.",
                    path.display()
                ));
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => {
            return Err(format!(
                "Falha ao inspecionar '{}': {err}",
                path.display()
            ));
        }
    }

    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(target_os = "linux")]
    {
        options.custom_flags(O_NOFOLLOW);
    }
    let mut file = options.open(&path).map_err(|err| {
        format!("Falha ao abrir '{}' para escrita: {err}", path.display())
    })?;
    let meta = file
        .metadata()
        .map_err(|err| format!("Falha ao verificar '{}': {err}", path.display()))?;
    if !meta.is_file() {
        return Err(format!(
            "Arquivo final não é regular: '{}'.",
            path.display()
        ));
    }
    file.write_all(contents.as_bytes())
        .map_err(|err| format!("Falha ao escrever '{}': {err}", path.display()))?;
    file.flush()
        .map_err(|err| format!("Falha ao finalizar '{}': {err}", path.display()))?;
    drop(file);

    if let Some(mode) = mode {
        fs::set_permissions(&path, fs::Permissions::from_mode(mode))
            .map_err(|err| format!("Falha ao ajustar permissões de '{}': {err}", path.display()))?;
    }
    Ok(())
}

fn read_optional_file(target: &Path, relative: &str) -> Result<Option<String>, String> {
    validate_target(target)?;
    let components = validate_relative(relative)?;
    let mut current = target.to_path_buf();
    let last_index = components.len() - 1;

    for component in &components[..last_index] {
        current.push(component);
        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    return Err(format!(
                        "Recusado seguir symlink em componente do target: '{}'.",
                        current.display()
                    ));
                }
                if !meta.is_dir() {
                    return Err(format!(
                        "Componente do target não é diretório: '{}'.",
                        current.display()
                    ));
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => {
                return Err(format!(
                    "Falha ao inspecionar '{}': {err}",
                    current.display()
                ));
            }
        }
    }

    current.push(components[last_index]);
    match fs::symlink_metadata(&current) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(format!(
                    "Recusado ler symlink no target: '{}'.",
                    current.display()
                ));
            }
            if !meta.is_file() {
                return Err(format!(
                    "Caminho não é arquivo regular: '{}'.",
                    current.display()
                ));
            }
            fs::read_to_string(&current)
                .map(Some)
                .map_err(|err| format!("Falha ao ler '{}': {err}", current.display()))
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(format!(
            "Falha ao inspecionar '{}': {err}",
            current.display()
        )),
    }
}

fn replace_symlink(target: &Path, relative: &str, link_target: &str) -> Result<(), String> {
    let link_path = target_path_with_parents(target, relative)?;
    match fs::symlink_metadata(&link_path) {
        Ok(meta) => {
            if meta.file_type().is_dir() {
                return Err(format!(
                    "Não é possível substituir diretório por symlink: '{}'.",
                    link_path.display()
                ));
            }
            fs::remove_file(&link_path).map_err(|err| {
                format!("Falha ao remover '{}': {err}", link_path.display())
            })?;
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => {
            return Err(format!(
                "Falha ao inspecionar '{}': {err}",
                link_path.display()
            ));
        }
    }
    std::os::unix::fs::symlink(link_target, &link_path).map_err(|err| {
        format!(
            "Falha ao criar symlink '{}' -> '{link_target}': {err}",
            link_path.display()
        )
    })
}

fn format_invocation(args: &[&str]) -> String {
    let mut out = String::from(chroot_binary());
    for arg in args {
        out.push(' ');
        if arg.is_empty() || arg.chars().any(|c| c.is_whitespace() || c == '"') {
            out.push('"');
            for ch in arg.chars() {
                if ch == '"' || ch == '\\' {
                    out.push('\\');
                }
                out.push(ch);
            }
            out.push('"');
        } else {
            out.push_str(arg);
        }
    }
    out
}

fn truncate_text(text: &str, limit: usize) -> String {
    if text.len() <= limit {
        return text.to_string();
    }
    let mut end = limit;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{}", &text[..end], TRUNCATED_SUFFIX)
}

fn read_limited<R: Read>(mut reader: R, limit: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if out.len() < limit {
                    let take = (limit - out.len()).min(n);
                    out.extend_from_slice(&buf[..take]);
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    out
}

/// Executa um comando dentro de `chroot <target>` sem shell, com stdin
/// opcional via pipe. O conteúdo de stdin nunca aparece em mensagens de erro.
pub fn run_in_chroot(
    target: &Path,
    cmd: &str,
    args: &[&str],
    stdin: Option<&str>,
) -> Result<String, String> {
    run_in_chroot_env(target, cmd, args, stdin, &[])
}

/// Igual a [`run_in_chroot`], acrescentando o ambiente controlado `envs`
/// ao ambiente mínimo (`LC_ALL=C` e `PATH` fixo). O ambiente herdado do
/// processo é limpo antes.
pub fn run_in_chroot_env(
    target: &Path,
    cmd: &str,
    args: &[&str],
    stdin: Option<&str>,
    envs: &[(&str, &str)],
) -> Result<String, String> {
    validate_target(target)?;
    validate_command(cmd)?;
    validate_envs(envs)?;
    for arg in args {
        if arg.contains('\0') || arg.chars().any(|c| c.is_control()) {
            return Err("Argumento de comando contém caractere de controle.".to_string());
        }
    }
    let target_str = target
        .to_str()
        .ok_or_else(|| "Caminho do target contém bytes inválidos (não UTF-8).".to_string())?;

    let mut full_args: Vec<&str> = Vec::with_capacity(args.len() + 2);
    full_args.push(target_str);
    full_args.push(cmd);
    full_args.extend_from_slice(args);
    let invocation = format_invocation(&full_args);

    let mut command = Command::new(chroot_binary());
    command.args(&full_args);
    command.env_clear();
    command.env("LC_ALL", "C");
    command.env("PATH", CHROOT_DEFAULT_PATH);
    for (key, value) in envs {
        command.env(key, value);
    }
    command.stdin(if stdin.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    command.stdout(Stdio::piped());
    command.stderr(Stdio::piped());

    let mut child = command
        .spawn()
        .map_err(|err| format!("falha ao iniciar '{invocation}': {err}"))?;

    let stdin_thread = match (stdin, child.stdin.take()) {
        (Some(input), Some(mut pipe)) => {
            let input = input.to_string();
            Some(thread::spawn(move || {
                let _ = pipe.write_all(input.as_bytes());
                let _ = pipe.flush();
            }))
        }
        _ => None,
    };
    let stdout_thread = child
        .stdout
        .take()
        .map(|pipe| thread::spawn(move || read_limited(pipe, STDOUT_LIMIT)));
    let stderr_thread = child
        .stderr
        .take()
        .map(|pipe| thread::spawn(move || read_limited(pipe, STDERR_LIMIT)));

    let status = child
        .wait()
        .map_err(|err| format!("falha ao aguardar '{invocation}': {err}"))?;
    let stdout = stdout_thread
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();
    let stderr = stderr_thread
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();
    if let Some(handle) = stdin_thread {
        let _ = handle.join();
    }

    if status.success() {
        Ok(String::from_utf8_lossy(&stdout).into_owned())
    } else {
        let raw_stderr = String::from_utf8_lossy(&stderr);
        let trimmed = raw_stderr.trim();
        let detail = if trimmed.is_empty() {
            "(stderr vazio)".to_string()
        } else {
            truncate_text(trimmed, STDERR_LIMIT)
        };
        Err(format!(
            "comando '{invocation}' falhou ({status}); stderr: {detail}"
        ))
    }
}

fn validate_locale(locale: &str) -> Result<(), String> {
    if locale.is_empty() {
        return Err("Locale vazio.".to_string());
    }
    if locale.len() > 64 {
        return Err("Locale longo demais.".to_string());
    }
    if locale
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '\0')
    {
        return Err("Locale contém espaços ou caracteres de controle.".to_string());
    }
    let base = match locale.split_once('.') {
        Some((base, charset)) => {
            if base.contains('.') || charset != "UTF-8" {
                return Err(format!(
                    "Locale inválido: '{locale}'. Use o formato xx_XX.UTF-8 ou xx_XX."
                ));
            }
            base
        }
        None => locale,
    };
    let bytes = base.as_bytes();
    let valid = bytes.len() == 5
        && bytes[0].is_ascii_lowercase()
        && bytes[1].is_ascii_lowercase()
        && bytes[2] == b'_'
        && bytes[3].is_ascii_uppercase()
        && bytes[4].is_ascii_uppercase();
    if !valid {
        return Err(format!(
            "Locale inválido: '{locale}'. Use o formato xx_XX.UTF-8 ou xx_XX."
        ));
    }
    Ok(())
}

/// Monta a linha do `/etc/locale.gen` para o locale informado. Aceita
/// `xx_XX.UTF-8` ou `xx_XX`; o charset é `UTF-8` (derivado do sufixo ou
/// padrão).
pub fn locale_gen_line(locale: &str) -> Result<String, String> {
    validate_locale(locale)?;
    let charset = locale
        .split_once('.')
        .map(|(_, charset)| charset)
        .unwrap_or("UTF-8");
    Ok(format!("{locale} {charset}"))
}

/// Valida um fuso horário IANA simples: sem caminho absoluto, sem `..`,
/// componentes não vazios e apenas letras, dígitos, `_`, `+` e `-`.
/// Aceita `UTC` e nomes como `America/Sao_Paulo`.
pub fn validate_timezone(tz: &str) -> Result<(), String> {
    if tz.is_empty() {
        return Err("Fuso horário vazio.".to_string());
    }
    if tz.len() > 128 {
        return Err("Fuso horário longo demais.".to_string());
    }
    if tz.starts_with('/') {
        return Err("Fuso horário não pode ser um caminho absoluto.".to_string());
    }
    if tz.starts_with('-') {
        return Err("Fuso horário não pode começar com '-'.".to_string());
    }
    if tz.contains("..") {
        return Err("Fuso horário contém '..'.".to_string());
    }
    if tz
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '\0')
    {
        return Err("Fuso horário contém espaços ou caracteres de controle.".to_string());
    }
    for component in tz.split('/') {
        if component.is_empty() {
            return Err("Fuso horário contém componente vazio.".to_string());
        }
        if component == "." || component == ".." || component.starts_with('-') {
            return Err(format!("Fuso horário inválido: '{tz}'."));
        }
        if !component
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '-'))
        {
            return Err(format!("Fuso horário inválido: '{tz}'."));
        }
    }
    Ok(())
}

fn escape_keyboard_conf(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '$' => out.push_str("\\$"),
            '`' => out.push_str("\\`"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                use std::fmt::Write as _;
                let _ = write!(&mut out, "\\x{:02x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

fn escape_xorg_conf(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                use std::fmt::Write as _;
                let _ = write!(&mut out, "\\x{:02x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

/// Conteúdo de `/etc/default/keyboard`.
pub fn keyboard_conf(layout: &str, variant: &str) -> String {
    format!(
        "XKBMODEL=\"pc105\"\nXKBLAYOUT=\"{}\"\nXKBVARIANT=\"{}\"\nXKBOPTIONS=\"\"\n",
        escape_keyboard_conf(layout),
        escape_keyboard_conf(variant)
    )
}

/// Conteúdo de `/etc/X11/xorg.conf.d/00-keyboard.conf`.
pub fn xorg_keyboard_conf(layout: &str, variant: &str) -> String {
    format!(
        "Section \"InputClass\"\n    Identifier \"system-keyboard\"\n    MatchIsKeyboard \"on\"\n    Option \"XkbLayout\" \"{}\"\n    Option \"XkbVariant\" \"{}\"\nEndSection\n",
        escape_xorg_conf(layout),
        escape_xorg_conf(variant)
    )
}

fn validate_keyboard_field(label: &str, value: &str, allow_empty: bool) -> Result<(), String> {
    if value.is_empty() {
        return if allow_empty {
            Ok(())
        } else {
            Err(format!("{label} vazio."))
        };
    }
    if value.len() > 64 {
        return Err(format!("{label} longo demais."));
    }
    if value
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '\0')
    {
        return Err(format!("{label} contém espaços ou caracteres de controle."));
    }
    if !value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ',' | '+' | ':'))
    {
        return Err(format!("{label} contém caracteres inválidos."));
    }
    Ok(())
}

fn has_locale_gen_line(contents: &str, wanted: &str) -> bool {
    contents.lines().any(|line| {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return false;
        }
        let mut parts = trimmed.split_whitespace();
        match (parts.next(), parts.next(), parts.next()) {
            (Some(locale), Some(charset), None) => format!("{locale} {charset}") == wanted,
            _ => false,
        }
    })
}

/// Destinos aceitos para `etc/default/locale` quando ele é symlink. O rootfs
/// do trixie entrega `/etc/default/locale -> ../locale.conf` (convenção do
/// systemd); qualquer outro destino continua recusado.
const DEFAULT_LOCALE_LINKS: [&str; 2] = ["../locale.conf", "/etc/locale.conf"];

/// Grava o locale padrão do sistema. Escreve sempre `etc/locale.conf` como
/// arquivo regular; `etc/default/locale` é gravado também, a menos que já seja
/// o symlink do trixie para `locale.conf` — nesse caso ele é preservado, porque
/// já aponta para o arquivo recém-escrito. Symlinks para outros destinos
/// seguem recusados por `write_file`.
fn write_default_locale(target: &Path, contents: &str) -> Result<(), String> {
    write_file(target, "etc/locale.conf", contents, Some(0o644))?;
    let path = target_path_with_parents(target, "etc/default/locale")?;
    if let Ok(meta) = fs::symlink_metadata(&path) {
        if meta.file_type().is_symlink() {
            let dest = fs::read_link(&path).map_err(|err| {
                format!("Falha ao ler symlink '{}': {err}", path.display())
            })?;
            if DEFAULT_LOCALE_LINKS
                .iter()
                .any(|accepted| dest == Path::new(accepted))
            {
                return Ok(());
            }
        }
    }
    write_file(target, "etc/default/locale", contents, Some(0o644))
}

/// Aplica locale, fuso horário, teclado e relógio no sistema montado em
/// `target`. Logue as etapas em `log`; `update-locale` é best-effort.
pub fn apply_locale_time(
    target: &Path,
    plan: &InstallPlan,
    log: &mut dyn FnMut(String),
) -> Result<(), String> {
    validate_target(target)?;
    let locale = plan.locale.as_str();
    let locale_line = locale_gen_line(locale)?;
    validate_timezone(&plan.timezone)?;
    validate_keyboard_field("Layout de teclado", &plan.keyboard_layout, false)?;
    validate_keyboard_field("Variante de teclado", &plan.keyboard_variant, true)?;

    log(format!("Configurando locale {locale} e fuso horário {}.", plan.timezone));

    let existing_locale_gen = read_optional_file(target, "etc/locale.gen")?.unwrap_or_default();
    let mut additions: Vec<String> = Vec::new();
    for wanted in [locale_line.as_str(), "en_US.UTF-8 UTF-8"] {
        if !has_locale_gen_line(&existing_locale_gen, wanted)
            && !additions.iter().any(|line| line == wanted)
        {
            additions.push(wanted.to_string());
        }
    }
    if !additions.is_empty() {
        let mut contents = existing_locale_gen;
        if !contents.is_empty() && !contents.ends_with('\n') {
            contents.push('\n');
        }
        for line in additions {
            contents.push_str(&line);
            contents.push('\n');
        }
        write_file(target, "etc/locale.gen", &contents, Some(0o644))?;
    }

    write_default_locale(target, &format!("LANG={locale}\n"))?;

    log(format!("Executando locale-gen no target para {locale}."));
    run_in_chroot(target, "locale-gen", &[], None)
        .map_err(|err| format!("Falha ao executar locale-gen no target: {err}"))?;
    log(format!("Locale {locale} gerado."));

    let locale_arg = format!("LANG={locale}");
    match run_in_chroot(target, "update-locale", &[locale_arg.as_str()], None) {
        Ok(_) => log(format!("update-locale aplicado: LANG={locale}.")),
        Err(err) => log(format!(
            "Aviso: update-locale não pôde ser aplicado (seguindo): {err}"
        )),
    }

    let link_target = format!("/usr/share/zoneinfo/{}", plan.timezone);
    replace_symlink(target, "etc/localtime", &link_target)?;
    write_file(
        target,
        "etc/timezone",
        &format!("{}\n", plan.timezone),
        Some(0o644),
    )?;
    log(format!("Fuso horário configurado: {}.", plan.timezone));

    write_file(
        target,
        "etc/default/keyboard",
        &keyboard_conf(&plan.keyboard_layout, &plan.keyboard_variant),
        Some(0o644),
    )?;
    write_file(
        target,
        "etc/X11/xorg.conf.d/00-keyboard.conf",
        &xorg_keyboard_conf(&plan.keyboard_layout, &plan.keyboard_variant),
        Some(0o644),
    )?;
    log(format!(
        "Teclado configurado: layout={}, variante={}.",
        plan.keyboard_layout, plan.keyboard_variant
    ));

    write_file(target, "etc/adjtime", "0.0 0 0.0\n0\nUTC\n", Some(0o644))?;
    log("Relógio configurado em UTC.".to_string());

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TestDir {
        path: PathBuf,
    }

    impl TestDir {
        fn new(label: &str) -> Self {
            static COUNTER: AtomicUsize = AtomicUsize::new(0);
            let counter = COUNTER.fetch_add(1, Ordering::SeqCst);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "roseus-setup-configure-{label}-{}-{counter}-{nanos}",
                std::process::id()
            ));
            fs::create_dir_all(&path).unwrap();
            Self { path }
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn locale_gen_line_aceita_formatos_validos() {
        assert_eq!(
            locale_gen_line("pt_BR.UTF-8").unwrap(),
            "pt_BR.UTF-8 UTF-8"
        );
        assert_eq!(
            locale_gen_line("en_US.UTF-8").unwrap(),
            "en_US.UTF-8 UTF-8"
        );
        assert_eq!(locale_gen_line("pt_BR").unwrap(), "pt_BR UTF-8");
        assert_eq!(locale_gen_line("en_US").unwrap(), "en_US UTF-8");
    }

    #[test]
    fn locale_gen_line_rejeita_entradas_invalidas() {
        let invalidos = [
            "",
            "pt_BR.UTF-8 UTF-8",
            " pt_BR.UTF-8",
            "pt_BR.UTF-8 ",
            "pt_BR\n",
            "pt_BR.UTF-8\t",
            "pt_BR.UTF-8\0",
            "pt_br.UTF-8",
            "PT_BR.UTF-8",
            "pt_BR.utf-8",
            "pt_BR.ISO-8859-1",
            "pt-BR.UTF-8",
            "../pt_BR.UTF-8",
            "pt_BR.UTF-8.UTF-8",
            "x_XX.UTF-8",
            "pt_BRX.UTF-8",
        ];
        for entry in invalidos {
            assert!(locale_gen_line(entry).is_err(), "aceitou {entry:?}");
        }
    }

    #[test]
    fn validate_timezone_aceita_fusos_validos() {
        for tz in [
            "UTC",
            "America/Sao_Paulo",
            "America/Argentina/Buenos_Aires",
            "Etc/GMT+3",
            "America/Port-au-Prince",
            "Europe/Berlin",
        ] {
            assert!(validate_timezone(tz).is_ok(), "rejeitou {tz:?}");
        }
    }

    #[test]
    fn validate_timezone_rejeita_traversal_e_lixo() {
        let invalidos = [
            "",
            "/UTC",
            "/usr/share/zoneinfo/UTC",
            "../UTC",
            "America/../etc/passwd",
            "America/..",
            "America/./Sao_Paulo",
            "America//Sao_Paulo",
            "America/Sao_Paulo/",
            "America/Sao Paulo",
            "America/Sao_Paulo;rm",
            "America/Sao_Paulo\n",
            "America/Sao_Paulo\0",
            "-UTC",
            "America/-Sao_Paulo",
            "UTC$(id)",
        ];
        for tz in invalidos {
            assert!(validate_timezone(tz).is_err(), "aceitou {tz:?}");
        }
    }

    #[test]
    fn keyboard_conf_gera_conteudo_esperado() {
        assert_eq!(
            keyboard_conf("br", "abnt2"),
            "XKBMODEL=\"pc105\"\nXKBLAYOUT=\"br\"\nXKBVARIANT=\"abnt2\"\nXKBOPTIONS=\"\"\n"
        );
        assert_eq!(
            keyboard_conf("us", ""),
            "XKBMODEL=\"pc105\"\nXKBLAYOUT=\"us\"\nXKBVARIANT=\"\"\nXKBOPTIONS=\"\"\n"
        );
        let escaped = keyboard_conf("br\"x", "abnt2");
        assert!(escaped.contains("XKBLAYOUT=\"br\\\"x\""), "{escaped}");
    }

    #[test]
    fn xorg_keyboard_conf_gera_conteudo_esperado() {
        assert_eq!(
            xorg_keyboard_conf("br", "abnt2"),
            "Section \"InputClass\"\n    Identifier \"system-keyboard\"\n    MatchIsKeyboard \"on\"\n    Option \"XkbLayout\" \"br\"\n    Option \"XkbVariant\" \"abnt2\"\nEndSection\n"
        );
        let escaped = xorg_keyboard_conf("br\"x", "var\\1");
        assert!(
            escaped.contains("Option \"XkbLayout\" \"br\\\"x\""),
            "{escaped}"
        );
        assert!(
            escaped.contains("Option \"XkbVariant\" \"var\\\\1\""),
            "{escaped}"
        );
    }

    #[test]
    fn write_file_cria_pais_e_aplica_modo() {
        let root = TestDir::new("write");
        let target = root.path.join("target");
        fs::create_dir_all(&target).unwrap();

        write_file(
            &target,
            "etc/X11/xorg.conf.d/00-keyboard.conf",
            "conteudo\n",
            Some(0o600),
        )
        .unwrap();

        let path = target.join("etc/X11/xorg.conf.d/00-keyboard.conf");
        assert_eq!(fs::read_to_string(&path).unwrap(), "conteudo\n");
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);

        write_file(&target, "etc/X11/xorg.conf.d/00-keyboard.conf", "novo", Some(0o644))
            .unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "novo");
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o644);
    }

    #[test]
    fn write_file_rejeita_caminhos_invalidos_e_traversal() {
        let root = TestDir::new("traversal");
        let target = root.path.join("target");
        fs::create_dir_all(&target).unwrap();

        let invalidos = [
            "",
            "/",
            "/etc/passwd",
            ".",
            "..",
            "../fora",
            "etc/../fora",
            "etc/./arquivo",
            "etc//arquivo",
            "etc/",
            "..\\fora",
        ];
        for relative in invalidos {
            assert!(
                write_file(&target, relative, "x", Some(0o644)).is_err(),
                "aceitou {relative:?}"
            );
        }
        assert!(!root.path.join("fora").exists());
        assert!(!target.join("etc").exists());

        let relative_target = Path::new("target-relativo");
        assert!(write_file(relative_target, "etc/x", "x", None).is_err());

        let missing = root.path.join("nao-existe");
        assert!(write_file(&missing, "etc/x", "x", None).is_err());

        let file_target = root.path.join("arquivo");
        fs::write(&file_target, "x").unwrap();
        assert!(write_file(&file_target, "etc/x", "x", None).is_err());
    }

    #[test]
    fn write_file_recusa_symlink_em_componente_e_no_final() {
        let root = TestDir::new("symlink");
        let target = root.path.join("target");
        let outside = root.path.join("outside");
        fs::create_dir_all(&target).unwrap();
        fs::create_dir_all(&outside).unwrap();

        symlink(&outside, target.join("etc")).unwrap();
        assert!(write_file(&target, "etc/passwd", "invasao", Some(0o644)).is_err());
        assert!(!outside.join("passwd").exists());

        let target2 = root.path.join("target2");
        fs::create_dir_all(target2.join("etc")).unwrap();
        let outside_file = outside.join("vítima");
        fs::write(&outside_file, "original").unwrap();
        symlink(&outside_file, target2.join("etc/passwd")).unwrap();
        assert!(write_file(&target2, "etc/passwd", "invasao", Some(0o644)).is_err());
        assert_eq!(fs::read_to_string(&outside_file).unwrap(), "original");
    }

    #[test]
    fn write_default_locale_aceita_symlink_do_trixie_para_locale_conf() {
        for dest in DEFAULT_LOCALE_LINKS {
            let root = TestDir::new("locale-link");
            let target = root.path.join("target");
            fs::create_dir_all(target.join("etc/default")).unwrap();
            symlink(dest, target.join("etc/default/locale")).unwrap();

            write_default_locale(&target, "LANG=pt_BR.UTF-8\n").unwrap();

            assert_eq!(
                fs::read_to_string(target.join("etc/locale.conf")).unwrap(),
                "LANG=pt_BR.UTF-8\n"
            );
            let link = target.join("etc/default/locale");
            assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
            assert_eq!(fs::read_link(&link).unwrap(), Path::new(dest));
        }
    }

    #[test]
    fn write_default_locale_grava_arquivo_regular_sem_symlink() {
        let root = TestDir::new("locale-regular");
        let target = root.path.join("target");
        fs::create_dir_all(&target).unwrap();

        write_default_locale(&target, "LANG=en_US.UTF-8\n").unwrap();

        for relative in ["etc/locale.conf", "etc/default/locale"] {
            let path = target.join(relative);
            assert!(fs::symlink_metadata(&path).unwrap().is_file(), "{relative}");
            assert_eq!(fs::read_to_string(&path).unwrap(), "LANG=en_US.UTF-8\n");
        }
    }

    #[test]
    fn write_default_locale_recusa_symlink_para_outro_destino() {
        let root = TestDir::new("locale-evil");
        let target = root.path.join("target");
        let outside = root.path.join("vítima");
        fs::create_dir_all(target.join("etc/default")).unwrap();
        fs::write(&outside, "original").unwrap();
        symlink(&outside, target.join("etc/default/locale")).unwrap();

        assert!(write_default_locale(&target, "LANG=pt_BR.UTF-8\n").is_err());
        assert_eq!(fs::read_to_string(&outside).unwrap(), "original");

        let target2 = root.path.join("target2");
        fs::create_dir_all(target2.join("etc/default")).unwrap();
        symlink("../shadow", target2.join("etc/default/locale")).unwrap();
        assert!(write_default_locale(&target2, "LANG=pt_BR.UTF-8\n").is_err());
        assert!(!target2.join("etc/shadow").exists());
    }

    #[test]
    fn run_in_chroot_valida_target_comando_e_ambiente() {
        let root = TestDir::new("chroot");
        let target = root.path.join("target");
        fs::create_dir_all(&target).unwrap();

        assert!(run_in_chroot(Path::new("relativo"), "locale-gen", &[], None).is_err());
        assert!(run_in_chroot(&root.path.join("missing"), "locale-gen", &[], None).is_err());
        assert!(run_in_chroot(&target, "", &[], None).is_err());
        assert!(run_in_chroot(&target, "locale gen", &[], None).is_err());
        assert!(run_in_chroot(&target, " locale-gen", &[], None).is_err());
        assert!(run_in_chroot(&target, "locale-gen\n", &[], None).is_err());
        assert!(run_in_chroot(&target, "-x", &[], None).is_err());
        assert!(run_in_chroot(&target, "usr/bin/locale-gen", &[], None).is_err());
        assert!(run_in_chroot(&target, "locale-gen", &["arg\0"], None).is_err());
        assert!(run_in_chroot_env(
            &target,
            "locale-gen",
            &[],
            None,
            &[("BAD KEY", "x")]
        )
        .is_err());
        assert!(run_in_chroot_env(
            &target,
            "locale-gen",
            &[],
            None,
            &[("LC_ALL", "C\n")]
        )
        .is_err());
    }
}
