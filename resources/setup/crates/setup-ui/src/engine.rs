//! Ponte entre a interface e o motor privilegiado do instalador.
//!
//! Mantém a API pública congelada para a Onda 1: `EngineEvent`,
//! `EngineHandle`, `engine_binary_path`, `probe_system` e
//! `start_install`.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use setup_ipc::{
    decode_engine, encode_ui, EngineMessage, StartRequest, UiMessage, PROTOCOL_VERSION,
};
use setup_plan::{InstallPlan, ProbeResult};

/// Limite aproximado de texto técnico incluído em mensagens de erro (2 KiB).
const ERROR_TEXT_LIMIT: usize = 2048;
const TRUNCATION_SUFFIX: &str = "… [truncado]";

/// Evento entregue à UI pela thread leitora do motor.
#[derive(Clone, Debug)]
pub enum EngineEvent {
    Message(EngineMessage),
    Failed(String),
}

/// Alça de controle de uma instalação em andamento.
#[derive(Clone)]
pub struct EngineHandle {
    rx: async_channel::Receiver<EngineEvent>,
    stdin: Arc<Mutex<Option<ChildStdin>>>,
}

impl EngineHandle {
    /// Canal de eventos do motor para esta instalação.
    pub fn events(&self) -> async_channel::Receiver<EngineEvent> {
        self.rx.clone()
    }

    /// Envia `UiMessage::Cancel` ao motor pelo stdin da sessão.
    pub fn cancel(&self) {
        let Ok(line) = encode_ui(&UiMessage::Cancel) else {
            return;
        };
        let mut guard = self
            .stdin
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(stdin) = guard.as_mut() {
            let _ = writeln!(stdin, "{line}");
            let _ = stdin.flush();
        }
    }
}

/// Resolve o binário do motor: `ROSEUS_SETUP_ENGINE`, caminho do sistema ou
/// `roseus-setup-engine` no `PATH`.
pub fn engine_binary_path() -> PathBuf {
    // Override por ambiente só existe em builds de desenvolvimento; no binário
    // de release o caminho vem do sistema ou do PATH controlado.
    if cfg!(debug_assertions) {
        if let Some(path) = std::env::var_os("ROSEUS_SETUP_ENGINE") {
            if !path.is_empty() {
                return PathBuf::from(path);
            }
        }
    }
    let system = PathBuf::from("/usr/libexec/roseus-setup-engine");
    if std::fs::metadata(&system)
        .map(|meta| meta.is_file())
        .unwrap_or(false)
    {
        return system;
    }
    PathBuf::from("roseus-setup-engine")
}

/// Executa `roseus-setup-engine --probe` e interpreta o JSON devolvido.
pub fn probe_system() -> Result<ProbeResult, String> {
    let engine = engine_binary_path();
    let output = Command::new(&engine)
        .arg("--probe")
        .output()
        .map_err(|error| {
            format!(
                "Não foi possível executar o motor de instalação em {}: {error}. Verifique se o pacote roseus-setup-engine está instalado ou defina ROSEUS_SETUP_ENGINE.",
                engine.display()
            )
        })?;

    if !output.status.success() {
        let code = output
            .status
            .code()
            .map(|value| value.to_string())
            .unwrap_or_else(|| "desconhecido".to_string());
        let stderr = truncate_error(&String::from_utf8_lossy(&output.stderr));
        if stderr.is_empty() {
            return Err(format!(
                "O motor de instalação terminou com código {code}."
            ));
        }
        return Err(format!(
            "O motor de instalação terminou com código {code}: {stderr}"
        ));
    }

    parse_probe_output(&output.stdout)
}

fn parse_probe_output(stdout: &[u8]) -> Result<ProbeResult, String> {
    serde_json::from_slice::<ProbeResult>(stdout).map_err(|error| {
        let snippet = truncate_error(&String::from_utf8_lossy(stdout));
        if snippet.is_empty() {
            format!("Resposta inválida do motor de instalação: {error}. A saída estava vazia.")
        } else {
            format!("Resposta inválida do motor de instalação: {error}. Saída recebida: {snippet}")
        }
    })
}

fn truncate_text(text: &str, limit_chars: usize) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= limit_chars {
        return trimmed.to_string();
    }
    let mut out: String = trimmed.chars().take(limit_chars).collect();
    out.push_str(TRUNCATION_SUFFIX);
    out
}

fn truncate_error(text: &str) -> String {
    truncate_text(text, ERROR_TEXT_LIMIT)
}

fn build_start_line(
    plan: &InstallPlan,
    password: &str,
    root_password: Option<&str>,
) -> Result<String, String> {
    let message = UiMessage::Start(StartRequest {
        version: PROTOCOL_VERSION,
        plan: plan.clone(),
        password: password.to_string(),
        root_password: root_password.map(str::to_string),
    });
    encode_ui(&message)
}

fn find_pkexec() -> Result<PathBuf, String> {
    if cfg!(debug_assertions) {
        if let Some(path) = std::env::var_os("ROSEUS_SETUP_PKEXEC") {
            if !path.is_empty() {
                return Ok(PathBuf::from(path));
            }
        }
    }
    let system = PathBuf::from("/usr/bin/pkexec");
    if is_executable_file(&system) {
        return Ok(system);
    }
    if let Some(found) = which_program("pkexec") {
        return Ok(found);
    }
    Err(
        "O programa pkexec não foi encontrado. Reinstale o pacote pkexec."
            .to_string(),
    )
}

fn which_program(program: &str) -> Option<PathBuf> {
    if program.is_empty() {
        return None;
    }
    if program.contains('/') {
        let path = Path::new(program);
        return is_executable_file(path).then(|| path.to_path_buf());
    }
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        let candidate = dir.join(program);
        if is_executable_file(&candidate) {
            return Some(candidate);
        }
    }
    None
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

fn terminate_child(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

/// Inicia `pkexec <engine> --stdio`, envia `UiMessage::Start` e devolve a
/// alça para acompanhar eventos e cancelar antes do commit.
pub fn start_install(
    plan: &InstallPlan,
    password: &str,
    root_password: Option<&str>,
) -> Result<EngineHandle, String> {
    let start_line = build_start_line(plan, password, root_password)?;
    let engine = engine_binary_path();
    let pkexec = find_pkexec()?;

    let mut child = Command::new(&pkexec)
        .arg(&engine)
        .arg("--stdio")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| {
            format!(
                "Não foi possível iniciar o pkexec ({}) para o motor de instalação: {error}",
                pkexec.display()
            )
        })?;

    let mut input = match child.stdin.take() {
        Some(input) => input,
        None => {
            terminate_child(&mut child);
            return Err("O stdin do motor de instalação não está disponível.".to_string());
        }
    };
    let stdout = match child.stdout.take() {
        Some(stdout) => stdout,
        None => {
            terminate_child(&mut child);
            return Err("O stdout do motor de instalação não está disponível.".to_string());
        }
    };
    let stderr = match child.stderr.take() {
        Some(stderr) => stderr,
        None => {
            terminate_child(&mut child);
            return Err("O stderr do motor de instalação não está disponível.".to_string());
        }
    };

    if let Err(error) = writeln!(input, "{start_line}").and_then(|_| input.flush()) {
        terminate_child(&mut child);
        return Err(format!(
            "Não foi possível enviar o plano ao motor de instalação: {error}"
        ));
    }

    let stdin = Arc::new(Mutex::new(Some(input)));
    let (tx, rx) = async_channel::unbounded::<EngineEvent>();
    let terminal = Arc::new(AtomicBool::new(false));
    let stderr_buffer = Arc::new(Mutex::new(String::new()));

    let stderr_thread = {
        let stderr_buffer = Arc::clone(&stderr_buffer);
        thread::spawn(move || {
            for line in BufReader::new(stderr).lines() {
                match line {
                    Ok(line) => {
                        let mut guard = stderr_buffer
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        if !guard.is_empty() {
                            guard.push('\n');
                        }
                        guard.push_str(&line);
                    }
                    Err(_) => break,
                }
            }
        })
    };

    let terminal_reader = Arc::clone(&terminal);
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let line = match line {
                Ok(line) => line,
                Err(error) => {
                    terminal_reader.store(true, Ordering::SeqCst);
                    let _ = tx.send_blocking(EngineEvent::Failed(format!(
                        "Falha ao ler a saída do motor de instalação: {error}"
                    )));
                    break;
                }
            };
            if line.trim().is_empty() {
                continue;
            }
            match decode_engine(&line) {
                Ok(message) => {
                    if matches!(
                        &message,
                        EngineMessage::Finished { .. } | EngineMessage::Error { .. }
                    ) {
                        terminal_reader.store(true, Ordering::SeqCst);
                    }
                    if tx.send_blocking(EngineEvent::Message(message)).is_err() {
                        break;
                    }
                }
                Err(error) => {
                    terminal_reader.store(true, Ordering::SeqCst);
                    let preview = truncate_error(&line);
                    if tx
                        .send_blocking(EngineEvent::Failed(format!(
                            "Evento inválido do motor de instalação: {error}. Linha: {preview}"
                        )))
                        .is_err()
                    {
                        break;
                    }
                }
            }
        }

        let status = child.wait();
        let _ = stderr_thread.join();
        let stderr_text = stderr_buffer
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default();

        if !terminal.load(Ordering::SeqCst) {
            let message = match status {
                Ok(status) if status.success() => "O motor terminou sem mensagem final.".to_string(),
                Ok(status) => {
                    let detail = truncate_error(&stderr_text);
                    format!("O motor terminou com código {:?}: {detail}", status.code())
                }
                Err(error) => format!("Não foi possível aguardar o motor de instalação: {error}"),
            };
            let _ = tx.send_blocking(EngineEvent::Failed(message));
        }
        drop(tx);
    });

    Ok(EngineHandle { rx, stdin })
}

#[cfg(test)]
mod tests {
    use super::*;
    use setup_ipc::decode_ui;
    use setup_plan::{
        DiskIdentity, Filesystem, Firmware, InstallMode, PartitionPlan, PartitionRole, RootPolicy,
        SwapKind,
    };

    fn sample_plan() -> InstallPlan {
        InstallPlan {
            version: 1,
            mode: InstallMode::EraseDisk,
            disk: DiskIdentity {
                path: "/dev/sda".to_string(),
                size_bytes: 64_000_000_000,
                model: "Disk Virtual".to_string(),
                serial: "SN-TEST-0001".to_string(),
            },
            firmware: Firmware::Uefi,
            filesystem: Filesystem::Ext4,
            encrypt: false,
            lvm: false,
            swap: SwapKind::Small,
            partitions: vec![PartitionPlan {
                role: PartitionRole::Root,
                device: None,
                size_mib: None,
                filesystem: Filesystem::Ext4,
                mount_point: Some("/".to_string()),
                encrypted: false,
                lvm: false,
                btrfs_subvolume: None,
                format: true,
            }],
            alongside_resize: None,
            locale: "pt_BR.UTF-8".to_string(),
            timezone: "America/Sao_Paulo".to_string(),
            keyboard_layout: "br".to_string(),
            keyboard_variant: "abnt2".to_string(),
            hostname: "roseus".to_string(),
            full_name: "Usuária Teste".to_string(),
            username: "user".to_string(),
            root_policy: RootPolicy::Locked,
        }
    }

    #[test]
    fn build_start_line_roundtrips() {
        let plan = sample_plan();
        let password = "senha-fixture-start";
        let root_password = "root-fixture-start";

        let line = build_start_line(&plan, password, Some(root_password))
            .expect("montar linha start");
        assert!(!line.contains('\n'), "linha deve ocupar uma única linha");
        assert!(line.contains("\"type\":\"start\""), "campo type ausente");
        assert!(line.contains("\"version\":1"), "versão ausente");
        assert!(line.contains("\"plan\":{"), "campo plan ausente");
        assert!(line.contains("\"password\":\""), "campo password ausente");

        let decoded = decode_ui(&line).expect("decodificar linha start");
        match decoded {
            UiMessage::Start(request) => {
                assert_eq!(request.version, PROTOCOL_VERSION);
                assert_eq!(request.plan.username, plan.username);
                assert_eq!(request.plan.disk.path, plan.disk.path);
                assert!(request.password == password, "senha divergente no roundtrip");
                assert!(
                    request.root_password.as_deref() == Some(root_password),
                    "root_password divergente no roundtrip"
                );
            }
            other => panic!("esperava Start, veio {other:?}"),
        }

        let line_without_root =
            build_start_line(&plan, password, None).expect("montar linha start sem root");
        let decoded = decode_ui(&line_without_root).expect("decodificar start sem root");
        match decoded {
            UiMessage::Start(request) => {
                assert!(request.root_password.is_none(), "root_password deveria ser nulo");
            }
            other => panic!("esperava Start, veio {other:?}"),
        }
    }

    #[test]
    fn parse_probe_output_accepts_fixture() {
        let fixture = br#"{
            "disks": [{
                "path": "/dev/vda",
                "size_bytes": 68719476736,
                "model": "VirtIO Disk",
                "serial": "SN-PROBE-0001",
                "removable": false,
                "transport": "virtio",
                "partitions": [{
                    "path": "/dev/vda1",
                    "size_bytes": 536870912,
                    "fstype": "vfat",
                    "mountpoint": "/boot/efi",
                    "label": "EFI"
                }],
                "free_bytes": 68719476736
            }],
            "firmware": "uefi",
            "total_ram_mib": 4096,
            "live_squashfs": "/run/live/medium/live/filesystem.squashfs",
            "is_live": true,
            "secure_boot": false
        }"#;

        let probe = parse_probe_output(fixture).expect("interpretar probe fixture");
        assert_eq!(probe.firmware, Firmware::Uefi);
        assert_eq!(probe.total_ram_mib, 4096);
        assert!(probe.is_live, "fixture deveria indicar ambiente live");
        assert!(!probe.secure_boot, "fixture deveria indicar Secure Boot desligado");
        assert_eq!(probe.disks.len(), 1);
        assert_eq!(probe.disks[0].path, "/dev/vda");
        assert_eq!(probe.disks[0].partitions.len(), 1);
    }

    #[test]
    fn parse_probe_output_reports_invalid_json() {
        let error = parse_probe_output(b"resposta que nao e json").expect_err("deveria falhar");
        assert!(error.contains("Resposta inválida"), "erro inesperado: {error}");
        assert!(error.contains("resposta que nao e json"), "trecho ausente: {error}");
    }

    #[test]
    fn truncate_error_keeps_short_text_and_truncates_long_text() {
        assert_eq!(truncate_error("  falha curta\n"), "falha curta");

        let long = "é".repeat(ERROR_TEXT_LIMIT + 50);
        let truncated = truncate_error(&long);
        assert!(truncated.ends_with(TRUNCATION_SUFFIX), "sufixo ausente");
        assert_eq!(
            truncated.chars().count(),
            ERROR_TEXT_LIMIT + TRUNCATION_SUFFIX.chars().count()
        );
    }
}
