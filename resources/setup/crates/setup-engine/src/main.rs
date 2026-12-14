//! CLI do motor privilegiado do instalador Roseus (`roseus-setup-engine`).
//!
//! Modos:
//! - `--version` / `-V`: imprime a versão do crate.
//! - `--help` / `-h`: mostra o uso curto.
//! - `--probe`: imprime `ProbeResult` em JSON (somente leitura, sem root).
//! - `--stdio`: lê `UiMessage::Start` em uma linha do stdin, executa
//!   `orchestrator::run_install` e emite `EngineMessage` em NDJSON no stdout,
//!   aceitando `UiMessage::Cancel` em uma thread leitora até EOF.
//!
//! Nenhuma senha é registrada em argv, ambiente, log ou mensagem de saída; o
//! log `/var/log/roseus-setup.log` é aberto como root, modo `0600`, sem seguir
//! symlink.

use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

use setup_engine::orchestrator;
use setup_ipc::{
    decode_ui, encode_engine, log_line_safe, EngineMessage, UiMessage, PROTOCOL_VERSION,
};

const LOG_PATH: &str = "/var/log/roseus-setup.log";
const FINISHED_MESSAGE: &str = "Roseus Linux instalado. Você já pode reiniciar.";
const MAX_TEXT_CHARS: usize = 8192;
const MAX_LOG_LINE_CHARS: usize = 16384;
const MAX_START_LINE_BYTES: usize = 1024 * 1024;
const MAX_CANCEL_LINE_BYTES: usize = 1024;
// O_NOFOLLOW no Linux amd64 (asm-generic). Evita seguir symlink plantado no log.
const O_NOFOLLOW: i32 = 0o400000;

const USAGE: &str = "Uso: roseus-setup-engine [--version|-V | --help|-h | --probe | --stdio]";

fn main() {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if args.len() != 1 {
        eprintln!("{USAGE}");
        std::process::exit(2);
    }
    let arg = match args[0].to_str() {
        Some(a) => a,
        None => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    };
    let code = match arg {
        "--version" | "-V" => {
            println!("roseus-setup-engine {}", env!("CARGO_PKG_VERSION"));
            0
        }
        "--help" | "-h" => {
            println!("{USAGE}");
            0
        }
        "--probe" => run_probe(),
        "--stdio" => run_stdio(),
        _ => {
            eprintln!("{USAGE}");
            2
        }
    };
    std::process::exit(code);
}

fn run_probe() -> i32 {
    match setup_engine::probe::probe() {
        Ok(result) => match serde_json::to_string(&result) {
            Ok(json) => {
                println!("{json}");
                0
            }
            Err(e) => {
                eprintln!("roseus-setup-engine: falha ao serializar probe: {e}");
                1
            }
        },
        Err(e) => {
            eprintln!("roseus-setup-engine: {e}");
            1
        }
    }
}

fn effective_uid_is_root() -> bool {
    let status = match std::fs::read_to_string("/proc/self/status") {
        Ok(s) => s,
        Err(_) => return false,
    };
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("Uid:") {
            let mut fields = rest.split_whitespace();
            let _real = fields.next();
            if let Some(effective) = fields.next() {
                return effective == "0";
            }
        }
    }
    false
}

fn open_install_log() -> Option<File> {
    let mut options = OpenOptions::new();
    options
        .create(true)
        .append(true)
        .write(true)
        .mode(0o600)
        .custom_flags(O_NOFOLLOW);
    let file = options.open(LOG_PATH).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.file_type().is_file() || meta.uid() != 0 {
        return None;
    }
    let _ = file.set_permissions(std::fs::Permissions::from_mode(0o600));
    Some(file)
}

fn write_engine_stdout(msg: &EngineMessage) {
    if let Ok(line) = encode_engine(msg) {
        let stdout = io::stdout();
        let mut out = stdout.lock();
        let _ = writeln!(out, "{line}");
        let _ = out.flush();
    }
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut short: String = text.chars().take(max_chars).collect();
    short.push_str(" [truncado]");
    short
}

fn starts_with_key_ignore_case(bytes: &[u8], pos: usize, key: &[u8]) -> bool {
    if pos + key.len() > bytes.len() {
        return false;
    }
    bytes[pos..pos + key.len()]
        .iter()
        .zip(key.iter())
        .all(|(a, b)| a.to_ascii_lowercase() == b.to_ascii_lowercase())
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}

/// Substitui valores de campos sensíveis (`password=...`, `"token": "..."`, etc.)
/// por `[redacted]` sem usar shell nem regex externas.
fn redact_patterns(input: &str) -> String {
    const KEYS: [&[u8]; 6] = [
        b"password",
        b"passphrase",
        b"secret",
        b"token",
        b"key",
        b"senha",
    ];
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut last = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if i > 0 && is_ident_byte(bytes[i - 1]) {
            i += 1;
            continue;
        }
        let mut matched_key = None;
        for key in KEYS {
            if starts_with_key_ignore_case(bytes, i, key) {
                let after_key = i + key.len();
                if after_key < bytes.len() && is_ident_byte(bytes[after_key]) {
                    continue;
                }
                matched_key = Some(after_key);
                break;
            }
        }
        let after_key = match matched_key {
            Some(pos) => pos,
            None => {
                i += 1;
                continue;
            }
        };
        let mut pos = after_key;
        if pos < bytes.len() && (bytes[pos] == b'"' || bytes[pos] == b'\'') {
            pos += 1;
        }
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= bytes.len() || (bytes[pos] != b'=' && bytes[pos] != b':') {
            i += 1;
            continue;
        }
        pos += 1;
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= bytes.len() {
            i += 1;
            continue;
        }
        let quote = if bytes[pos] == b'"' || bytes[pos] == b'\'' {
            Some(bytes[pos])
        } else {
            None
        };
        let value_start = if quote.is_some() { pos + 1 } else { pos };
        let mut value_end = value_start;
        if let Some(q) = quote {
            let mut escaped = false;
            while value_end < bytes.len() {
                let b = bytes[value_end];
                if escaped {
                    escaped = false;
                } else if b == b'\\' {
                    escaped = true;
                } else if b == q {
                    break;
                }
                value_end += 1;
            }
        } else {
            while value_end < bytes.len() {
                let b = bytes[value_end];
                if b.is_ascii_whitespace()
                    || matches!(b, b',' | b';' | b'"' | b'\'' | b'}' | b']')
                {
                    break;
                }
                value_end += 1;
            }
        }
        if value_end <= value_start {
            i += 1;
            continue;
        }
        out.push_str(&input[last..value_start]);
        out.push_str("[redacted]");
        last = value_end;
        i = value_end;
    }
    out.push_str(&input[last..]);
    out
}

fn redact_secret(text: &str, secret: &str) -> String {
    if secret.is_empty() {
        return text.to_string();
    }
    let mut out = text.replace(secret, "[redacted]");
    if let Ok(escaped) = serde_json::to_string(secret) {
        if escaped.len() >= 2 {
            let inner = &escaped[1..escaped.len() - 1];
            if !inner.is_empty() && inner != secret {
                out = out.replace(inner, "[redacted]");
            }
        }
    }
    out
}

fn sanitize_text(input: &str, secrets: &[&str]) -> String {
    let mut text = input.to_string();
    for secret in secrets {
        if !secret.is_empty() {
            text = redact_secret(&text, secret);
        }
    }
    text = redact_patterns(&text);
    let mut cleaned = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch.is_control() {
            if ch == '\n' || ch == '\r' || ch == '\t' {
                cleaned.push(' ');
            }
        } else {
            cleaned.push(ch);
        }
    }
    truncate_chars(&cleaned, MAX_TEXT_CHARS)
}

struct Emitter<'a> {
    log: Option<File>,
    secrets: Vec<&'a str>,
}

impl<'a> Emitter<'a> {
    fn sanitize(&self, text: &str) -> String {
        sanitize_text(text, &self.secrets)
    }

    fn emit(&mut self, mut msg: EngineMessage) {
        match &mut msg {
            EngineMessage::Started { steps } => {
                for step in steps.iter_mut() {
                    *step = self.sanitize(step);
                }
            }
            EngineMessage::Step { title, message, .. } => {
                *title = self.sanitize(title);
                *message = self.sanitize(message);
            }
            EngineMessage::Log { line } => {
                *line = self.sanitize(line);
            }
            EngineMessage::Finished { .. } => {
                // Mensagem fixa emitida por main.rs; nao contem dados do plano.
            }
            EngineMessage::Error {
                message, detail, ..
            } => {
                *message = self.sanitize(message);
                if let Some(d) = detail.as_mut() {
                    *d = self.sanitize(d);
                }
            }
        }

        let line = match encode_engine(&msg) {
            Ok(line) => line,
            Err(_) => return,
        };
        {
            let stdout = io::stdout();
            let mut out = stdout.lock();
            let _ = writeln!(out, "{line}");
            let _ = out.flush();
        }
        if let Some(log) = self.log.as_mut() {
            let safe = log_line_safe(&line);
            let safe = truncate_chars(&safe, MAX_LOG_LINE_CHARS);
            let _ = writeln!(log, "{safe}");
            let _ = log.flush();
        }
    }
}

fn wipe_string(value: &mut String) {
    if value.is_empty() {
        return;
    }
    unsafe {
        for byte in value.as_bytes_mut().iter_mut() {
            std::ptr::write_volatile(byte, 0);
        }
    }
    value.clear();
}

fn run_stdio() -> i32 {
    let mut line = String::new();
    let read_result = {
        let stdin = io::stdin();
        let mut lock = stdin.lock();
        lock.read_line(&mut line)
    };
    let read_len = match read_result {
        Ok(n) => n,
        Err(e) => {
            eprintln!("roseus-setup-engine: falha ao ler stdin: {e}");
            return 1;
        }
    };
    if read_len == 0 || line.trim().is_empty() {
        eprintln!("roseus-setup-engine: nenhum StartRequest recebido no stdin");
        return 1;
    }
    if line.len() > MAX_START_LINE_BYTES {
        eprintln!("roseus-setup-engine: StartRequest excede o limite de tamanho");
        return 1;
    }
    let message = match decode_ui(&line) {
        Ok(msg) => msg,
        Err(e) => {
            eprintln!("roseus-setup-engine: {e}");
            return 1;
        }
    };
    let mut req = match message {
        UiMessage::Start(req) => req,
        UiMessage::Cancel => {
            eprintln!(
                "roseus-setup-engine: esperava UiMessage::Start na primeira linha do stdin"
            );
            return 1;
        }
    };
    if req.version != PROTOCOL_VERSION {
        let msg = EngineMessage::Error {
            step: None,
            message: format!(
                "Versão do protocolo incompatível: esperado {PROTOCOL_VERSION}, recebido {}.",
                req.version
            ),
            detail: None,
        };
        write_engine_stdout(&msg);
        return 1;
    }
    if !effective_uid_is_root() {
        let msg = EngineMessage::Error {
            step: None,
            message: "O motor precisa ser executado como root via pkexec.".to_string(),
            detail: None,
        };
        write_engine_stdout(&msg);
        eprintln!("roseus-setup-engine: --stdio exige root efetivo");
        return 1;
    }

    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_reader = Arc::clone(&cancel);
    thread::spawn(move || {
        let stdin = io::stdin();
        let mut reader = stdin.lock();
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) => break,
                Ok(_) => {
                    if line.len() <= MAX_CANCEL_LINE_BYTES {
                        if let Ok(UiMessage::Cancel) = decode_ui(&line) {
                            cancel_reader.store(true, Ordering::SeqCst);
                        }
                    }
                }
                Err(_) => break,
            }
        }
    });

    let log = open_install_log();
    let mut secrets: Vec<&str> = vec![req.password.as_str()];
    if let Some(ref root_password) = req.root_password {
        if !root_password.is_empty() {
            secrets.push(root_password.as_str());
        }
    }

    let outcome = {
        let mut emitter = Emitter { log, secrets };
        let mut emit = |msg: EngineMessage| emitter.emit(msg);
        match orchestrator::run_install(
            &req.plan,
            &req.password,
            req.root_password.as_deref(),
            &mut emit,
            &cancel,
        ) {
            Ok(()) => {
                emit(EngineMessage::Finished {
                    message: FINISHED_MESSAGE.to_string(),
                });
                0
            }
            Err(err) => {
                emit(EngineMessage::Error {
                    step: err.step,
                    message: err.message,
                    detail: err.detail,
                });
                1
            }
        }
    };

    wipe_string(&mut req.password);
    if let Some(ref mut root_password) = req.root_password {
        wipe_string(root_password);
    }
    outcome
}
