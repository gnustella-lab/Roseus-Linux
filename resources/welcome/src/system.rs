// Leitura de estado do sistema — somente leitura, sempre.
//
// Contrato do app: abrir a janela NUNCA eleva privilégio. Tudo aqui é
// subprocesso de consulta (lspci -k, dkms status, fwupdmgr get-devices)
// rodando como o usuário, ou leitura direta de /proc e /usr/lib/os-release.
// As únicas ações que precisam de root (instalação, atualização de firmware)
// só disparam depois de um clique; o instalador próprio eleva privilégio apenas
// no motor; o Calamares foi removido no cutover.
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

/// Versão exibida da distro. O Cargo.toml é sincronizado pelo release.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DISTRO: &str = "Roseus Linux";
pub const EDITION: &str = "Centifolia";

/// Limite duro por comando: um lspci travado não pode congelar a UI.
const TIMEOUT: Duration = Duration::from_secs(12);

// ---------------------------------------------------------------------------
// os-release
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OsRelease {
    pub pretty: String,
    pub name: String,
    pub version_id: String,
    pub codename: String,
    pub id_like: String,
}

impl OsRelease {
    /// Lê o os-release de `path` ou dos locais padrão. Devolve None se nada
    /// existir — a UI mostra um texto de reserva em vez de quebrar.
    pub fn load(path: Option<&str>) -> Option<OsRelease> {
        let candidates: Vec<String> = match path {
            Some(p) => vec![p.to_string()],
            None => vec![
                "/usr/lib/os-release".to_string(),
                "/etc/os-release".to_string(),
            ],
        };

        for file in candidates {
            let Ok(text) = std::fs::read_to_string(&file) else {
                continue;
            };
            return Some(parse_os_release(&text));
        }
        None
    }

    pub fn version_line(&self) -> String {
        match (self.version_id.is_empty(), self.codename.is_empty()) {
            (false, false) => format!("{} · {}", self.version_id, self.codename),
            (false, true) => self.version_id.clone(),
            (true, false) => self.codename.clone(),
            (true, true) => DISTRO.to_string(),
        }
    }

    pub fn is_roseus(&self) -> bool {
        self.pretty.to_lowercase().contains("roseus")
            || self.name.to_lowercase().contains("roseus")
            || self.id_like.to_lowercase().contains("roseus")
    }

    /// Linha da base Debian, sem confundir com a versão da própria Roseus.
    pub fn base_line(&self) -> String {
        if self.is_roseus() || self.id_like.to_lowercase().contains("debian") {
            return "Debian 13 trixie".to_string();
        }
        let mut out = if self.name.is_empty() {
            "Debian".to_string()
        } else {
            self.name.clone()
        };
        if !self.version_id.is_empty() {
            out.push(' ');
            out.push_str(&self.version_id);
        }
        if !self.codename.is_empty() {
            out.push_str(&format!(" ({})", self.codename));
        }
        out
    }
}

/// Parser puro, separado da leitura de arquivo para poder ser testado.
pub fn parse_os_release(text: &str) -> OsRelease {
    let mut os = OsRelease::default();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .to_string();
        match key.trim() {
            "PRETTY_NAME" => os.pretty = value,
            "NAME" => os.name = value,
            "VERSION_ID" => os.version_id = value,
            "VERSION_CODENAME" => os.codename = value,
            "ID_LIKE" => os.id_like = value,
            _ => {}
        }
    }
    if os.pretty.is_empty() {
        os.pretty = if os.name.is_empty() {
            DISTRO.to_string()
        } else {
            os.name.clone()
        };
    }
    os
}

// ---------------------------------------------------------------------------
// Resumo da máquina
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Machine {
    pub hostname: String,
    pub kernel: String,
    pub arch: String,
    pub cpu: String,
    pub cores: usize,
    pub memory_mib: Option<u64>,
    pub desktop: String,
    pub session: String,
}

impl Machine {
    pub fn collect() -> Machine {
        let hostname = read_trim("/proc/sys/kernel/hostname").unwrap_or_else(|| "roseus".into());
        let kernel = read_trim("/proc/sys/kernel/osrelease").unwrap_or_else(|| "—".into());
        let cpu = std::fs::read_to_string("/proc/cpuinfo")
            .ok()
            .and_then(|text| parse_cpu_model(&text))
            .unwrap_or_else(|| "Processador não identificado".into());
        let memory_mib = std::fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|text| parse_meminfo_mib(&text));
        let cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        let desktop = std::env::var("XDG_CURRENT_DESKTOP")
            .ok()
            .map(|v| pretty_desktop(&v))
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "Cinnamon".into());
        let session = std::env::var("XDG_SESSION_TYPE")
            .ok()
            .map(|v| pretty_session(&v))
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "desconhecida".into());

        Machine {
            hostname,
            kernel,
            arch: std::env::consts::ARCH.to_string(),
            cpu,
            cores,
            memory_mib,
            desktop,
            session,
        }
    }

    pub fn memory_label(&self) -> String {
        self.memory_mib
            .map(format_memory)
            .unwrap_or_else(|| "—".into())
    }

    pub fn cores_label(&self) -> String {
        if self.cores == 1 {
            "1 núcleo".to_string()
        } else {
            format!("{} núcleos", self.cores)
        }
    }

    pub fn desktop_label(&self) -> String {
        format!("{} · {}", self.desktop, self.session)
    }
}

fn read_trim(path: &str) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn parse_meminfo_mib(text: &str) -> Option<u64> {
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("MemTotal:") else {
            continue;
        };
        let kib: u64 = rest
            .trim()
            .split_whitespace()
            .next()
            .and_then(|v| v.parse().ok())?;
        return Some(kib / 1024);
    }
    None
}

/// Memória em GB com vírgula decimal (pt-BR), sem inventar precisão.
pub fn format_memory(mib: u64) -> String {
    if mib >= 1024 {
        let gb = mib as f64 / 1024.0;
        if (gb - gb.round()).abs() < 0.05 {
            format!("{:.0} GB", gb.round())
        } else {
            format!("{:.1} GB", gb).replace('.', ",")
        }
    } else {
        format!("{mib} MB")
    }
}

pub fn parse_cpu_model(text: &str) -> Option<String> {
    for line in text.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if key.trim() == "model name" {
            let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
            if !value.is_empty() {
                return Some(value);
            }
        }
    }
    None
}

pub fn pretty_desktop(raw: &str) -> String {
    let first = raw.split(':').next().unwrap_or("").trim();
    let first = first.strip_prefix("X-").unwrap_or(first);
    match first {
        "" => String::new(),
        "GNOME" => "GNOME".into(),
        "Cinnamon" => "Cinnamon".into(),
        other => other.to_string(),
    }
}

pub fn pretty_session(raw: &str) -> String {
    match raw.trim().to_lowercase().as_str() {
        "x11" => "X11".into(),
        "wayland" => "Wayland".into(),
        "tty" => "Console".into(),
        "" => String::new(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        }
    }
}

/// Marcadores de sessão ao vivo do Debian live (live-boot/casper).
pub const LIVE_MARKERS: &[&str] = &[
    "/run/live/medium",
    "/lib/live/mount/medium",
    "/run/casper",
];

pub fn detect_live(markers: &[&str], exists: impl Fn(&str) -> bool) -> bool {
    markers.iter().any(|path| exists(path))
}

pub fn live_session() -> bool {
    detect_live(LIVE_MARKERS, |path| Path::new(path).exists())
}

// ---------------------------------------------------------------------------
// Comandos de diagnóstico
// ---------------------------------------------------------------------------

/// Resultado de um comando de consulta.
#[derive(Debug, Clone)]
pub struct Probe {
    pub cmd: String,
    pub stdout: String,
    pub stderr: String,
    pub code: Option<i32>,
    pub missing: bool,
    pub timed_out: bool,
}

impl Probe {
    pub fn ok(&self) -> bool {
        !self.missing && !self.timed_out && self.code == Some(0)
    }

    /// Texto único para exibir no bloco de diagnóstico.
    pub fn render(&self) -> String {
        if self.missing {
            return format!(
                "$ {}\n(não instalado neste sistema: comando ausente no PATH)",
                self.cmd
            );
        }
        if self.timed_out {
            return format!(
                "$ {}\n(tempo esgotado após {}s; nada foi executado como root)",
                self.cmd,
                TIMEOUT.as_secs()
            );
        }
        let mut out = format!("$ {}\n", self.cmd);
        let body = if self.stdout.trim().is_empty() {
            self.stderr.trim()
        } else {
            self.stdout.trim()
        };
        if body.is_empty() {
            out.push_str("(sem saída)");
        } else {
            out.push_str(body);
        }
        match self.code {
            Some(0) => {}
            Some(code) => out.push_str(&format!("\n\n(código de saída {code})")),
            None => out.push_str("\n\n(interrompido)"),
        }
        out
    }
}

/// Roda um comando de leitura com timeout. Nunca usa shell: os argumentos vão
/// como vetor, então nada de interpolação de string vira execução acidental.
pub fn probe(argv: &[&str]) -> Probe {
    let cmd = argv.join(" ");
    let Some(program) = argv.first() else {
        return Probe {
            cmd,
            stdout: String::new(),
            stderr: String::new(),
            code: None,
            missing: true,
            timed_out: false,
        };
    };

    if which(program).is_none() {
        return Probe {
            cmd,
            stdout: String::new(),
            stderr: String::new(),
            code: None,
            missing: true,
            timed_out: false,
        };
    }

    let started = Instant::now();
    let mut child = match Command::new(program)
        .args(&argv[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("LC_ALL", "C.UTF-8")
        .env("LANG", "C.UTF-8")
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            return Probe {
                cmd,
                stdout: String::new(),
                stderr: format!("falha ao executar: {error}"),
                code: None,
                missing: false,
                timed_out: false,
            }
        }
    };

    // std não tem wait_timeout: polling curto. `try_wait` guarda o status no
    // Child, então o `wait_with_output` seguinte ainda lê os pipes.
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return match child.wait_with_output() {
                    Ok(output) => Probe {
                        cmd,
                        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
                        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
                        code: status.code(),
                        missing: false,
                        timed_out: false,
                    },
                    Err(error) => Probe {
                        cmd,
                        stdout: String::new(),
                        stderr: format!("falha ao ler a saída: {error}"),
                        code: status.code(),
                        missing: false,
                        timed_out: false,
                    },
                };
            }
            Ok(None) => {
                if started.elapsed() > TIMEOUT {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Probe {
                        cmd,
                        stdout: String::new(),
                        stderr: String::new(),
                        code: None,
                        missing: false,
                        timed_out: true,
                    };
                }
                std::thread::sleep(Duration::from_millis(120));
            }
            Err(error) => {
                let _ = child.kill();
                return Probe {
                    cmd,
                    stdout: String::new(),
                    stderr: format!("falha ao esperar o processo: {error}"),
                    code: None,
                    missing: false,
                    timed_out: false,
                };
            }
        }
    }
}

pub fn which(program: &str) -> Option<std::path::PathBuf> {
    use std::os::unix::fs::PermissionsExt;

    fn executable(path: &std::path::Path) -> bool {
        path.is_file()
            && path
                .metadata()
                .map(|metadata| metadata.permissions().mode() & 0o111 != 0)
                .unwrap_or(false)
    }

    if program.contains('/') {
        let path = std::path::PathBuf::from(program);
        return if executable(&path) { Some(path) } else { None };
    }
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        let candidate = dir.join(program);
        if executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Drivers
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceKind {
    Graphics,
    Network,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PciDevice {
    pub description: String,
    pub driver: Option<String>,
    pub kind: DeviceKind,
}

impl PciDevice {
    pub fn label(&self) -> String {
        match &self.driver {
            Some(driver) => format!("{} — driver {driver}", self.description),
            None => format!("{} — sem driver carregado", self.description),
        }
    }
}

/// Separa os blocos do `lspci -k`: linha da placa + linhas indentadas com o
/// módulo do kernel. Puro, para o teste não depender do hardware da máquina.
pub fn parse_lspci(text: &str) -> Vec<PciDevice> {
    fn classify(description: &str) -> DeviceKind {
        let lower = description.to_lowercase();
        if lower.contains("vga compatible")
            || lower.contains("3d controller")
            || lower.contains("display controller")
        {
            DeviceKind::Graphics
        } else if lower.contains("ethernet")
            || lower.contains("network controller")
            || lower.contains("wireless")
        {
            DeviceKind::Network
        } else {
            DeviceKind::Other
        }
    }

    let mut devices = Vec::new();
    let mut current: Option<PciDevice> = None;

    for line in text.lines() {
        if line.trim().is_empty() {
            if let Some(device) = current.take() {
                devices.push(device);
            }
            continue;
        }
        if line.starts_with(char::is_whitespace) {
            if let Some(device) = current.as_mut() {
                if let Some(rest) = line.trim().strip_prefix("Kernel driver in use:") {
                    device.driver = Some(rest.trim().to_string());
                }
            }
        } else {
            if let Some(device) = current.take() {
                devices.push(device);
            }
            let description = line
                .split_once(' ')
                .map(|(_, rest)| rest.trim())
                .unwrap_or_else(|| line.trim());
            current = Some(PciDevice {
                description: description.to_string(),
                driver: None,
                kind: classify(description),
            });
        }
    }
    if let Some(device) = current.take() {
        devices.push(device);
    }
    devices
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Pci,
    Dkms,
    Firmware,
    Ready,
}

#[derive(Debug, Clone)]
pub struct DriverReport {
    pub stage: Stage,
    pub devices: Vec<PciDevice>,
    pub pci: Option<Probe>,
    pub dkms: Option<Probe>,
    pub fwupd: Option<Probe>,
    pub dkms_modules: usize,
    pub hints: Vec<String>,
}

impl DriverReport {
    pub fn new() -> DriverReport {
        DriverReport {
            stage: Stage::Pci,
            devices: Vec::new(),
            pci: None,
            dkms: None,
            fwupd: None,
            dkms_modules: 0,
            hints: Vec::new(),
        }
    }

    pub fn gpu(&self) -> Option<&PciDevice> {
        self.devices
            .iter()
            .find(|device| device.kind == DeviceKind::Graphics)
    }

    pub fn network(&self) -> Option<&PciDevice> {
        self.devices
            .iter()
            .find(|device| device.kind == DeviceKind::Network)
    }

    pub fn nvidia(&self) -> bool {
        self.devices
            .iter()
            .any(|device| device.description.to_lowercase().contains("nvidia"))
    }

    pub fn nvidia_proprietary(&self) -> bool {
        self.devices
            .iter()
            .any(|device| device.driver.as_deref() == Some("nvidia"))
    }

    pub fn fwupd_available(&self) -> bool {
        self.fwupd.as_ref().map(Probe::ok).unwrap_or(false)
    }

    pub fn dkms_summary(&self) -> String {
        match &self.dkms {
            None => "aguardando a leitura do dkms".into(),
            Some(probe) if probe.missing => "dkms não instalado".into(),
            Some(probe) if probe.timed_out => "dkms não respondeu (tempo esgotado)".into(),
            Some(probe) if !probe.ok() => "dkms não respondeu".into(),
            Some(_) => match self.dkms_modules {
                0 => "nenhum módulo de terceiros instalado".into(),
                1 => "1 módulo gerenciado pelo DKMS".into(),
                count => format!("{count} módulos gerenciados pelo DKMS"),
            },
        }
    }

    pub fn firmware_summary(&self) -> String {
        match &self.fwupd {
            None => "fwupd não instalado nesta imagem".into(),
            Some(probe) if probe.missing => "fwupd não instalado nesta imagem".into(),
            Some(probe) if probe.timed_out => "a consulta de firmware esgotou o tempo".into(),
            Some(probe) if probe.ok() => {
                "fwupd disponível: o app Atualizações pode verificar firmware".into()
            }
            Some(_) => "fwupd presente, mas não retornou dispositivos".into(),
        }
    }

    /// Saída crua para o painel de diagnóstico, com o fwupdmgr truncado.
    pub fn diagnostic(&self) -> String {
        let mut out = String::new();
        match &self.pci {
            Some(probe) => out.push_str(&probe.render()),
            None => out.push_str("$ lspci -k\n(aguardando)"),
        }
        out.push_str("\n\n");
        match &self.dkms {
            Some(probe) => out.push_str(&probe.render()),
            None => out.push_str("$ dkms status\n(aguardando)"),
        }
        if let Some(probe) = &self.fwupd {
            out.push_str("\n\n");
            let mut short = probe.clone();
            short.stdout = truncate_lines(&probe.stdout, 40);
            out.push_str(&short.render());
        }
        out
    }
}

fn truncate_lines(text: &str, limit: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() <= limit {
        return text.to_string();
    }
    let mut out = lines[..limit].join("\n");
    out.push_str(&format!("\n… (saída truncada em {limit} linhas)"));
    out
}

fn build_hints(report: &DriverReport) -> Vec<String> {
    let mut hints = Vec::new();
    if report.nvidia() && !report.nvidia_proprietary() {
        hints.push(
            "Placa NVIDIA detectada com o driver livre (nouveau). Para jogos, CUDA e \
             aceleração de vídeo, use o driver proprietário (pacote nvidia-driver)."
                .to_string(),
        );
    }
    if let Some(probe) = &report.pci {
        if probe.missing {
            hints.push(
                "O lspci não está instalado (pacote pciutils); sem ele não é possível \
                 listar as placas PCI desta máquina."
                    .to_string(),
            );
        }
    }
    if let Some(probe) = &report.dkms {
        if probe.missing {
            hints.push(
                "O dkms não está instalado. Módulos de terceiros (NVIDIA, VirtualBox) \
                 dependem dele; instale com: sudo apt install dkms"
                    .to_string(),
            );
        } else if !probe.ok() {
            hints.push(
                "O dkms está presente, mas a consulta não respondeu. Verifique com \
                 dkms status no terminal."
                    .to_string(),
            );
        }
    }
    if report.fwupd_available() {
        hints.push(
            "Atualizações de firmware são aplicadas pelo app Atualizações (fwupd) ou \
             por fwupdmgr update; os dois pedem autorização na hora."
                .to_string(),
        );
    }
    hints
}

/// Executa a varredura em uma thread e envia um retrato por etapa. A UI
/// continua responsiva: lspci, dkms e fwupdmgr podem levar segundos.
pub fn spawn_driver_scan(sender: Sender<DriverReport>) {
    std::thread::spawn(move || scan(sender));
}

fn scan(sender: Sender<DriverReport>) {
    let mut report = DriverReport::new();

    let pci = probe(&["lspci", "-k"]);
    report.devices = parse_lspci(&pci.stdout);
    report.pci = Some(pci);
    report.stage = Stage::Pci;
    if sender.send(report.clone()).is_err() {
        return;
    }

    let dkms = probe(&["dkms", "status"]);
    report.dkms_modules = if dkms.ok() {
        dkms.stdout
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count()
    } else {
        0
    };
    report.dkms = Some(dkms);
    report.stage = Stage::Dkms;
    if sender.send(report.clone()).is_err() {
        return;
    }

    if which("fwupdmgr").is_some() {
        report.fwupd = Some(probe(&[
            "fwupdmgr",
            "get-devices",
            "--no-unreported-check",
        ]));
    }
    report.stage = Stage::Firmware;
    if sender.send(report.clone()).is_err() {
        return;
    }

    report.hints = build_hints(&report);
    report.stage = Stage::Ready;
    let _ = sender.send(report);
}

pub fn installer_available() -> bool {
    which("roseus-setup").is_some()
}

/// Abre o instalador `roseus-setup` sem pkexec: a UI roda como o usuário e
/// somente o motor pede privilégio, no momento de iniciar a instalação.
/// Sempre parte de um clique confirmado.
pub fn launch_installer() -> Result<(), String> {
    if which("roseus-setup").is_some() {
        return spawn_detached(&["roseus-setup"]);
    }
    Err("o instalador roseus-setup não está instalado nesta imagem".into())
}

/// Assistente do roseus-settings que instala o driver da NVIDIA.
const NVIDIA_HELPER: &str = "/usr/lib/roseus/roseus-nvidia-install";

pub fn nvidia_installer_available() -> bool {
    std::path::Path::new(NVIDIA_HELPER).is_file() && which("gnome-terminal").is_some()
}

/// Abre o assistente num terminal, para a pessoa acompanhar o apt e responder
/// ao registro da chave do Secure Boot. O pkexec pede a senha.
pub fn launch_nvidia_installer() -> Result<(), String> {
    spawn_detached(&["gnome-terminal", "--", "pkexec", NVIDIA_HELPER])
}

/// Troca o kernel estável pelo do trixie-backports, ou desfaz a troca.
const KERNEL_HELPER: &str = "/usr/lib/roseus/roseus-kernel-novo";
/// Fonte que o assistente cria: existe enquanto a troca estiver ativa.
const BACKPORTS_SOURCE: &str = "/etc/apt/sources.list.d/roseus-backports.sources";

pub fn kernel_helper_available() -> bool {
    std::path::Path::new(KERNEL_HELPER).is_file() && which("gnome-terminal").is_some()
}

pub fn newer_kernel_enabled() -> bool {
    std::path::Path::new(BACKPORTS_SOURCE).exists()
}

pub fn launch_kernel_helper(remove: bool) -> Result<(), String> {
    let action = if remove { "remover" } else { "instalar" };
    spawn_detached(&["gnome-terminal", "--", "pkexec", KERNEL_HELPER, action])
}

pub fn launch_program(argv: &[&str]) -> Result<(), String> {
    spawn_detached(argv)
}

fn spawn_detached(argv: &[&str]) -> Result<(), String> {
    let Some(program) = argv.first() else {
        return Err("comando vazio".into());
    };
    Command::new(program)
        .args(&argv[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("não foi possível executar {program}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok_probe(cmd: &str, stdout: &str) -> Probe {
        Probe {
            cmd: cmd.into(),
            stdout: stdout.into(),
            stderr: String::new(),
            code: Some(0),
            missing: false,
            timed_out: false,
        }
    }

    #[test]
    fn os_release_reads_quotes_and_ignores_comments() {
        let text = r#"
# comentário
NAME="Roseus Linux"
PRETTY_NAME="Roseus Linux 0.8.0 (Centifolia)"
VERSION_ID="0.8.0"
VERSION_CODENAME='Centifolia'
ID_LIKE=debian
HOME_URL="https://roseus.stella404.tech/"
SOMETHING=else
"#;
        let os = parse_os_release(text);
        assert_eq!(os.pretty, "Roseus Linux 0.8.0 (Centifolia)");
        assert_eq!(os.name, "Roseus Linux");
        assert_eq!(os.version_id, "0.8.0");
        assert_eq!(os.codename, "Centifolia");
        assert_eq!(os.id_like, "debian");
        assert!(os.is_roseus());
        assert_eq!(os.version_line(), "0.8.0 · Centifolia");
        assert_eq!(os.base_line(), "Debian 13 trixie");
    }

    #[test]
    fn os_release_falls_back_to_name_or_distro() {
        let os = parse_os_release("NAME=Debian\nVERSION_ID=12\nVERSION_CODENAME=bookworm");
        assert_eq!(os.pretty, "Debian");
        assert!(!os.is_roseus());
        assert_eq!(os.base_line(), "Debian 12 (bookworm)");
        assert_eq!(parse_os_release("").pretty, "Roseus Linux");
    }

    #[test]
    fn meminfo_and_human_memory() {
        let text = "MemTotal:       16384000 kB\nMemFree: 100 kB\n";
        assert_eq!(parse_meminfo_mib(text), Some(16000));
        assert_eq!(format_memory(16000), "15,6 GB");
        assert_eq!(format_memory(8192), "8 GB");
        assert_eq!(format_memory(512), "512 MB");
        assert_eq!(parse_meminfo_mib("Sem memória aqui"), None);
    }

    #[test]
    fn cpu_model_and_labels() {
        let text = "processor : 0\nmodel name : Intel(R) Core(TM) i5-8250U CPU @ 1.60GHz\n";
        assert_eq!(
            parse_cpu_model(text).as_deref(),
            Some("Intel(R) Core(TM) i5-8250U CPU @ 1.60GHz")
        );
        assert_eq!(parse_cpu_model("vendor_id : GenuineIntel"), None);
        assert_eq!(pretty_desktop("X-Cinnamon"), "Cinnamon");
        assert_eq!(pretty_desktop("GNOME"), "GNOME");
        assert_eq!(pretty_session("wayland"), "Wayland");
        assert_eq!(pretty_session("x11"), "X11");
        assert_eq!(pretty_session(""), "");
    }

    #[test]
    fn live_detection_uses_any_marker() {
        assert!(detect_live(&["/a", "/b"], |path| path == "/b"));
        assert!(!detect_live(&["/a", "/b"], |_| false));
        assert!(detect_live(&["/run/live/medium"], |path| path.ends_with("medium")));
    }

    #[test]
    fn lspci_separates_gpu_network_and_driver() {
        let text = "\
00:02.0 VGA compatible controller: Intel Corporation UHD Graphics 620 (rev 07)
	Subsystem: Lenovo Device 2258
	Kernel driver in use: i915
	Kernel modules: i915

00:14.3 Network controller: Intel Corporation Wireless-AC 9560
	Kernel driver in use: iwlwifi

00:1f.3 Audio device: Intel Corporation Sunrise Point-LP HD Audio
	Kernel driver in use: snd_hda_intel
";
        let devices = parse_lspci(text);
        assert_eq!(devices.len(), 3);
        assert_eq!(devices[0].kind, DeviceKind::Graphics);
        assert_eq!(devices[0].driver.as_deref(), Some("i915"));
        assert_eq!(devices[1].kind, DeviceKind::Network);
        assert_eq!(devices[2].kind, DeviceKind::Other);

        let mut report = DriverReport::new();
        report.devices = devices;
        assert!(report.gpu().is_some());
        assert!(report.network().is_some());
        assert!(!report.nvidia());
    }

    #[test]
    fn driver_summaries_and_nvidia_hint() {
        let mut report = DriverReport::new();
        report.devices = parse_lspci(
            "01:00.0 VGA compatible controller: NVIDIA Corporation GP107 [GeForce GTX 1050]\n\tKernel driver in use: nouveau\n",
        );
        report.pci = Some(ok_probe("lspci -k", ""));
        report.dkms = Some(ok_probe("dkms status", "nvidia/535, 6.1.0, x86_64: installed\n"));
        report.dkms_modules = 1;
        report.fwupd = Some(ok_probe("fwupdmgr get-devices", "Devices\n"));
        report.hints = build_hints(&report);

        assert!(report.nvidia());
        assert!(!report.nvidia_proprietary());
        assert!(report.fwupd_available());
        assert_eq!(report.dkms_summary(), "1 módulo gerenciado pelo DKMS");
        assert!(report.firmware_summary().contains("fwupd disponível"));
        assert!(report.hints.iter().any(|hint| hint.contains("nvidia-driver")));
    }

    #[test]
    fn probe_render_marks_missing_and_truncated() {
        let missing = Probe {
            cmd: "dkms status".into(),
            stdout: String::new(),
            stderr: String::new(),
            code: None,
            missing: true,
            timed_out: false,
        };
        assert!(missing.render().contains("não instalado"));

        let mut report = DriverReport::new();
        report.pci = Some(ok_probe("lspci -k", "linha"));
        report.dkms = Some(ok_probe("dkms status", ""));
        let long = (1..=50).map(|n| format!("linha {n}")).collect::<Vec<_>>().join("\n");
        report.fwupd = Some(ok_probe("fwupdmgr get-devices", &long));
        let diagnostic = report.diagnostic();
        assert!(diagnostic.contains("$ lspci -k"));
        assert!(diagnostic.contains("truncada em 40 linhas"));
        assert!(!diagnostic.contains("linha 50"));
    }
}