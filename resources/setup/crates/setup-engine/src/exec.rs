//! Helper de execução de comandos externos sem shell.
//!
//! Todas as chamadas usam std::process::Command com argumentos explícitos;
//! nenhum comando é passado por um shell intermediário. Dados enviados por
//! stdin (como senhas) nunca são incluídos em argv, logs ou mensagens de erro.

use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

/// Limite aproximado de stderr incluído em mensagens de erro (4 KiB).
const STDERR_ERROR_LIMIT: usize = 4096;
const TRUNCATED_SUFFIX: &str = "… [truncado]";

/// Verifica se cmd é um executável disponível no PATH (ou um caminho direto
/// contendo '/'), sem invocar shell nem o utilitário "which".
pub fn which(cmd: &str) -> bool {
    if cmd.is_empty() {
        return false;
    }
    if cmd.contains('/') {
        return is_executable_file(Path::new(cmd));
    }
    let path_var = match std::env::var_os("PATH") {
        Some(value) => value,
        None => return false,
    };
    for dir in std::env::split_paths(&path_var) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        if is_executable_file(&dir.join(cmd)) {
            return true;
        }
    }
    false
}

#[cfg(unix)]
fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    match std::fs::metadata(path) {
        Ok(meta) => meta.is_file() && (meta.permissions().mode() & 0o111 != 0),
        Err(_) => false,
    }
}

#[cfg(not(unix))]
fn is_executable_file(path: &Path) -> bool {
    match std::fs::metadata(path) {
        Ok(meta) => meta.is_file(),
        Err(_) => false,
    }
}

/// Executa cmd com args, opcionalmente enviando stdin, e captura
/// stdout/stderr. Retorna stdout em caso de sucesso; em falha, o erro inclui
/// comando, status e stderr truncado. O conteúdo de stdin nunca aparece em
/// logs ou em mensagens de erro.
pub fn run(cmd: &str, args: &[&str], stdin: Option<&str>) -> Result<String, String> {
    run_captured(cmd, args, stdin, &[])
}

/// Como run(), mas envia input pela entrada padrão. O conteúdo de input nunca
/// aparece em logs ou em mensagens de erro.
pub fn run_with_stdin(cmd: &str, args: &[&str], input: &str) -> Result<String, String> {
    run(cmd, args, Some(input))
}

/// Executa cmd transmitindo stdin opcional, lendo stdout e stderr em threads
/// separadas e chamando on_line para cada linha (sem o terminador).
///
/// Se `cancel` for informado e ficar verdadeiro durante a leitura, o processo
/// filho é morto e a função retorna `Err("cancelado")`.
///
/// Retorna o stdout (com as quebras de linha originais) em caso de sucesso.
/// Em falha, retorna erro com comando, status e stderr truncado; o stdin nunca
/// é incluído no erro.
pub fn run_streaming(
    cmd: &str,
    args: &[&str],
    stdin: Option<&str>,
    on_line: &mut dyn FnMut(&str),
    cancel: Option<&AtomicBool>,
) -> Result<String, String> {
    if is_cancelled(cancel) {
        return Err("cancelado".to_string());
    }

    let mut child = Command::new(cmd)
        .args(args)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| spawn_error(cmd, args, &e))?;

    let mut stdin_thread = match (stdin, child.stdin.take()) {
        (Some(input), Some(mut pipe)) => {
            let input = input.to_string();
            Some(std::thread::spawn(move || {
                use std::io::Write;
                let _ = pipe.write_all(input.as_bytes());
                let _ = pipe.flush();
            }))
        }
        _ => None,
    };

    let (tx, rx) = mpsc::channel::<StreamLine>();
    let mut stdout_thread = child.stdout.take().map(|pipe| {
        let tx = tx.clone();
        spawn_line_reader(pipe, false, tx)
    });
    let mut stderr_thread = child.stderr.take().map(|pipe| {
        let tx = tx.clone();
        spawn_line_reader(pipe, true, tx)
    });
    drop(tx);

    let mut stdout_buf = String::new();
    let mut stderr_buf = String::new();
    let mut cancelled = false;
    loop {
        if is_cancelled(cancel) {
            cancelled = true;
            break;
        }
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(item) => {
                if item.is_stderr {
                    stderr_buf.push_str(&item.text);
                    if item.newline {
                        stderr_buf.push('\n');
                    }
                } else {
                    stdout_buf.push_str(&item.text);
                    if item.newline {
                        stdout_buf.push('\n');
                    }
                }
                on_line(&item.text);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }

    if cancelled {
        let _ = child.kill();
        let _ = child.wait();
        if let Some(handle) = stdout_thread.take() {
            let _ = handle.join();
        }
        if let Some(handle) = stderr_thread.take() {
            let _ = handle.join();
        }
        if let Some(handle) = stdin_thread.take() {
            let _ = handle.join();
        }
        return Err("cancelado".to_string());
    }

    if let Some(handle) = stdout_thread.take() {
        let _ = handle.join();
    }
    if let Some(handle) = stderr_thread.take() {
        let _ = handle.join();
    }
    if let Some(handle) = stdin_thread.take() {
        let _ = handle.join();
    }

    let status = child
        .wait()
        .map_err(|e| format!("falha ao aguardar '{}': {e}", format_command(cmd, args)))?;

    if is_cancelled(cancel) {
        return Err("cancelado".to_string());
    }

    if status.success() {
        Ok(stdout_buf)
    } else {
        Err(format_failure(cmd, args, &status, stderr_buf.as_bytes()))
    }
}

fn is_cancelled(cancel: Option<&AtomicBool>) -> bool {
    cancel
        .map(|flag| flag.load(Ordering::Acquire))
        .unwrap_or(false)
}

/// Executa cmd e envia ao callback de log a linha "+ cmd args" (sem stdin)
/// seguida de cada linha de stdout/stderr.
pub fn run_with_log(
    cmd: &str,
    args: &[&str],
    log: &mut dyn FnMut(String),
) -> Result<String, String> {
    log(format!("+ {}", format_command(cmd, args)));
    let mut forward = |line: &str| log(line.to_string());
    run_streaming(cmd, args, None, &mut forward, None)
}

/// Variante interna usada por ferramentas cujo código de saída 1 ainda é
/// considerado aceitável (por exemplo, e2fsck quando corrige erros).
pub(crate) fn run_accepting_codes(
    cmd: &str,
    args: &[&str],
    accepted_exit_codes: &[i32],
) -> Result<String, String> {
    run_captured(cmd, args, None, accepted_exit_codes)
}

fn run_captured(
    cmd: &str,
    args: &[&str],
    stdin: Option<&str>,
    accepted_exit_codes: &[i32],
) -> Result<String, String> {
    let mut child = Command::new(cmd)
        .args(args)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| spawn_error(cmd, args, &e))?;

    if let (Some(input), Some(mut pipe)) = (stdin, child.stdin.take()) {
        use std::io::Write;
        let write_result = (|| -> std::io::Result<()> {
            pipe.write_all(input.as_bytes())?;
            pipe.flush()
        })();
        if let Err(err) = write_result {
            if err.kind() != std::io::ErrorKind::BrokenPipe {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "falha ao enviar dados para '{}': {err}",
                    format_command(cmd, args)
                ));
            }
        }
        // pipe é fechado neste ponto, sinalizando EOF ao processo.
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("falha ao aguardar '{}': {e}", format_command(cmd, args)))?;

    let accepted = output.status.success()
        || output
            .status
            .code()
            .map(|code| accepted_exit_codes.contains(&code))
            .unwrap_or(false);

    if accepted {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(format_failure(cmd, args, &output.status, &output.stderr))
    }
}

struct StreamLine {
    is_stderr: bool,
    text: String,
    newline: bool,
}

fn spawn_line_reader<R: Read + Send + 'static>(
    pipe: R,
    is_stderr: bool,
    tx: mpsc::Sender<StreamLine>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(pipe);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf) {
                Ok(0) => break,
                Ok(_) => {
                    let newline = buf.last() == Some(&b'\n');
                    while buf.last() == Some(&b'\n') || buf.last() == Some(&b'\r') {
                        buf.pop();
                    }
                    let text = String::from_utf8_lossy(&buf).into_owned();
                    let line = StreamLine {
                        is_stderr,
                        text,
                        newline,
                    };
                    if tx.send(line).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    })
}

fn spawn_error(cmd: &str, args: &[&str], err: &std::io::Error) -> String {
    format!("falha ao iniciar '{}': {err}", format_command(cmd, args))
}

fn format_command(cmd: &str, args: &[&str]) -> String {
    let mut out = String::new();
    out.push_str(cmd);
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

fn truncate_for_error(text: &str) -> String {
    if text.len() <= STDERR_ERROR_LIMIT {
        return text.to_string();
    }
    let mut end = STDERR_ERROR_LIMIT;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{}", &text[..end], TRUNCATED_SUFFIX)
}

fn format_failure(cmd: &str, args: &[&str], status: &ExitStatus, stderr: &[u8]) -> String {
    let raw = String::from_utf8_lossy(stderr);
    let trimmed = raw.trim();
    let detail = if trimmed.is_empty() {
        "(stderr vazio)".to_string()
    } else {
        truncate_for_error(trimmed)
    };
    format!(
        "comando '{}' falhou ({status}); stderr: {detail}",
        format_command(cmd, args)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formata_comando_com_aspas_quando_necessario() {
        assert_eq!(
            format_command("sgdisk", &["--zap-all", "/dev/sda"]),
            "sgdisk --zap-all /dev/sda"
        );
        assert_eq!(
            format_command("mkfs.ext4", &["-L", "Roseus Root", "-F", ""]),
            "mkfs.ext4 -L \"Roseus Root\" -F \"\""
        );
        assert_eq!(
            format_command("eco", &["a\"b"]),
            "eco \"a\\\"b\""
        );
    }

    #[test]
    fn trunca_stderr_no_limite_sem_quebrar_utf8() {
        let curto = "erro curto";
        assert_eq!(truncate_for_error(curto), curto);

        let ascii = "x".repeat(STDERR_ERROR_LIMIT + 500);
        let out = truncate_for_error(&ascii);
        assert!(out.ends_with(TRUNCATED_SUFFIX));
        assert!(out.len() <= STDERR_ERROR_LIMIT + TRUNCATED_SUFFIX.len());

        let multibyte = "é".repeat(STDERR_ERROR_LIMIT);
        let out = truncate_for_error(&multibyte);
        assert!(out.ends_with(TRUNCATED_SUFFIX));
        let prefix = out.strip_suffix(TRUNCATED_SUFFIX).unwrap();
        assert!(prefix.chars().all(|c| c == 'é'));
        assert!(prefix.len() <= STDERR_ERROR_LIMIT);
    }

    #[test]
    fn which_retorna_falso_para_comando_inexistente() {
        assert!(!which(""));
        assert!(!which("__roseus_setup_comando_inexistente__"));
        assert!(!which("/caminho/que/nao/existe/roseus"));
    }

    #[test]
    fn erro_de_spawn_inclui_comando_mas_nunca_stdin() {
        let cmd = "__roseus_setup_comando_inexistente__";
        let err = run_with_stdin(cmd, &["--arg"], "senha-super-secreta").unwrap_err();
        assert!(err.contains(cmd), "erro inesperado: {err}");
        assert!(!err.contains("senha-super-secreta"), "stdin vazou: {err}");
    }

    #[test]
    fn run_with_log_emite_linha_de_comando_sem_stdin() {
        let mut lines: Vec<String> = Vec::new();
        let result = run_with_log(
            "__roseus_setup_comando_inexistente__",
            &["--flag", "valor"],
            &mut |line| lines.push(line),
        );
        assert!(result.is_err());
        assert_eq!(
            lines.first().map(String::as_str),
            Some("+ __roseus_setup_comando_inexistente__ --flag valor")
        );
    }

    #[test]
    fn run_aceita_terceiro_argumento_stdin_opcional() {
        let err = run(
            "__roseus_setup_comando_inexistente__",
            &["--flag"],
            None,
        )
        .unwrap_err();
        assert!(err.contains("__roseus_setup_comando_inexistente__"), "{err}");
    }

    #[test]
    fn run_streaming_cancelado_antes_de_iniciar_retorna_erro() {
        let cancel = AtomicBool::new(true);
        let mut lines: Vec<String> = Vec::new();
        let result = run_streaming(
            "__roseus_setup_comando_inexistente__",
            &[],
            None,
            &mut |line| lines.push(line.to_string()),
            Some(&cancel),
        );
        assert_eq!(result, Err("cancelado".to_string()));
        assert!(lines.is_empty());
    }
}
