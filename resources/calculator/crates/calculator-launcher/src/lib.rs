//! Launcher da Calculadora Roseus.
//!
//! O binário `/usr/bin/roseus-calculator` é leve e std-only: trata
//! `--solve`, `--gcalccmd`, `--version` e `--help` direto (sem tocar em GPU
//! nem em GTK) e, para abrir a janela, escolhe entre duas UIs:
//!
//! - **vidro**: `roseus-calculator-glass` (rust-glass/wgpu, Liquid Glass);
//! - **GTK**: `roseus-calculator-gtk` (GTK4/libadwaita, fallback congelado).
//!
//! A escolha segue a ordem: flag `--ui=auto|glass|gtk`, variável
//! `ROSEUS_CALCULATOR_UI`, padrão `auto`.
//!
//! Em `auto` o launcher dispara o glass com [`LAUNCHER_ENV`] no ambiente e
//! espera, no stdout dele, a linha [`READY_LINE`] — que o glass só imprime
//! quando o primeiro quadro foi desenhado, depois de janela, adapter e
//! superfície criados com sucesso. Se o glass sair antes disso com
//! [`EXIT_NO_GPU`] (sem adapter Vulkan/DX12/Metal utilizável, ou só adapter
//! de CPU como o lavapipe de VM), não existir, falhar ao iniciar ou estourar
//! [`READY_TIMEOUT`], o launcher executa o GTK com os mesmos argumentos.
//! Depois de READY o launcher sai e a janela pertence ao glass: uma falha
//! posterior não reabre o GTK (reabrir perderia expressão e memória).
//!
//! Os binários são procurados ao lado do executável atual. Em
//! desenvolvimento, `ROSEUS_CALCULATOR_GLASS_BIN` e
//! `ROSEUS_CALCULATOR_GTK_BIN` apontam para outro caminho.

use std::env;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

/// Nome do helper da UI de vidro, ao lado do launcher.
pub const GLASS_BIN: &str = "roseus-calculator-glass";
/// Nome do helper GTK de fallback, ao lado do launcher.
pub const GTK_BIN: &str = "roseus-calculator-gtk";
/// Variável que sobrescreve o caminho do helper glass (desenvolvimento/teste).
pub const GLASS_BIN_ENV: &str = "ROSEUS_CALCULATOR_GLASS_BIN";
/// Variável que sobrescreve o caminho do helper GTK (desenvolvimento/teste).
pub const GTK_BIN_ENV: &str = "ROSEUS_CALCULATOR_GTK_BIN";
/// Variável de ambiente com a preferência de UI: `auto`, `glass` ou `gtk`.
pub const UI_ENV: &str = "ROSEUS_CALCULATOR_UI";

/// Protocolo launcher <-> UI de vidro, definido em `calc-core::protocol` para
/// as duas pontas compartilharem as mesmas constantes.
pub use calc_core::protocol::{EXIT_NO_GPU, LAUNCHER_ENV, READY_LINE};

/// Tempo máximo esperando READY antes de desistir do glass e cair no GTK.
pub const READY_TIMEOUT: Duration = Duration::from_secs(12);

/// UI de janela preferida.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiPref {
    /// Vidro quando houver GPU utilizável; GTK caso contrário.
    Auto,
    /// Sempre vidro; erro claro se não houver GPU (sem fallback).
    Glass,
    /// Sempre GTK.
    Gtk,
}

impl UiPref {
    /// Interpreta `auto`, `glass` ou `gtk` (sem diferenciar maiúsculas).
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(UiPref::Auto),
            "glass" => Some(UiPref::Glass),
            "gtk" => Some(UiPref::Gtk),
            _ => None,
        }
    }
}

/// Remove `--ui=MODO` / `--ui MODO` de `args` e devolve a preferência pedida,
/// se houver. Qualquer outro argumento fica intacto para o `parse_launch`.
/// Valor desconhecido ou `--ui` sem valor vira mensagem de erro (exit 2).
pub fn split_ui_flag(args: &[String]) -> Result<(Option<UiPref>, Vec<String>), String> {
    let mut pref = None;
    let mut rest = Vec::with_capacity(args.len());
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if let Some(value) = arg.strip_prefix("--ui=") {
            pref = Some(parse_ui_value(value)?);
        } else if arg == "--ui" {
            let Some(value) = args.get(index + 1) else {
                return Err(
                    "roseus-calculator: --ui exige um valor (auto, glass ou gtk)".to_string(),
                );
            };
            pref = Some(parse_ui_value(value)?);
            index += 1;
        } else {
            rest.push(args[index].clone());
        }
        index += 1;
    }
    Ok((pref, rest))
}

fn parse_ui_value(value: &str) -> Result<UiPref, String> {
    UiPref::parse(value).ok_or_else(|| {
        format!("roseus-calculator: valor inválido para --ui: {value:?} (use auto, glass ou gtk)")
    })
}

/// Resolve a preferência: flag vence a variável de ambiente, que vence o
/// `auto`. Devolve também um aviso quando a variável tem valor inválido.
pub fn resolve_ui(flag: Option<UiPref>, env_value: Option<&str>) -> (UiPref, Option<String>) {
    if let Some(pref) = flag {
        return (pref, None);
    }
    match env_value {
        None => (UiPref::Auto, None),
        Some(value) if value.trim().is_empty() => (UiPref::Auto, None),
        Some(value) => match UiPref::parse(value) {
            Some(pref) => (pref, None),
            None => (
                UiPref::Auto,
                Some(format!(
                    "roseus-calculator: {} inválido: {value:?}; usando auto",
                    UI_ENV
                )),
            ),
        },
    }
}

/// Caminho do helper `name` ao lado do executável atual, com a extensão da
/// plataforma (`EXE_SUFFIX`).
pub fn sibling_path(name: &str) -> Option<PathBuf> {
    let exe = env::current_exe().ok()?;
    let dir = exe.parent()?;
    Some(dir.join(format!("{name}{}", env::consts::EXE_SUFFIX)))
}

/// Resolve um helper: variável `override_var` (se não vazia) vence; senão o
/// irmão do executável atual, se existir. Devolve `None` se nada foi achado
/// (no caso da variável, o caminho é aceito mesmo que não exista, para a
/// tentativa de spawn reportar o erro de forma explícita).
pub fn helper_path(name: &str, override_var: &str) -> Option<PathBuf> {
    if let Some(value) = env::var_os(override_var) {
        if !value.is_empty() {
            return Some(PathBuf::from(value));
        }
    }
    sibling_path(name).filter(|path| path.is_file())
}

/// Argumentos normalizados repassados ao helper da UI.
pub fn ui_args(degrees: bool) -> Vec<String> {
    vec![if degrees { "--degrees" } else { "--radians" }.to_string()]
}

/// Nome que os helpers recebem em `argv[0]`. O winit (UI de vidro) usa o
/// basename de `argv[0]` como `WM_CLASS` no X11, e o Cinnamon associa a janela
/// ao .desktop (ícone na barra de tarefas) por esse nome; como o app agora e'
/// um launcher que dispara helpers com outro nome de arquivo, o launcher
/// apresenta todos ao X11 como `roseus-calculator`, igual ao `Exec=` do
/// `.desktop`. O GTK tambem usa o `argv[0]` (program name) na classe da janela.
#[cfg(unix)]
fn launcher_argv0(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    command.arg0("roseus-calculator");
}

#[cfg(not(unix))]
fn launcher_argv0(_command: &mut Command) {}

/// Como o glass terminou a fase de inicialização.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassStart {
    /// Imprimiu [`READY_LINE`]: a janela foi criada e segue viva.
    Ready,
    /// Saiu com [`EXIT_NO_GPU`] antes de READY (sem GPU utilizável).
    NoGpu,
    /// Saiu antes de READY com outro código (ou por sinal, ou nem iniciou).
    Failed(Option<i32>),
    /// Não imprimiu READY dentro do prazo; foi encerrado.
    Timeout,
}

/// Dispara `glass`, espera [`READY_LINE`] no stdout até `timeout` e classifica
/// o resultado. stderr é herdado (os erros do glass aparecem no terminal) e
/// stdin é nulo (a janela não lê entrada padrão).
pub fn start_glass(glass: &Path, args: &[String], timeout: Duration) -> GlassStart {
    let mut command = Command::new(glass);
    launcher_argv0(&mut command);
    command
        .args(args)
        .env(LAUNCHER_ENV, "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(err) => {
            eprintln!(
                "roseus-calculator: não foi possível iniciar a UI de vidro ({}): {err}",
                glass.display()
            );
            return GlassStart::Failed(None);
        }
    };
    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return GlassStart::Failed(None);
    };
    let (tx, rx) = mpsc::channel::<String>();
    let reader = thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        loop {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let text = line.trim_end_matches(['\r', '\n']).to_string();
                    if tx.send(text).is_err() {
                        break;
                    }
                }
            }
        }
    });

    let deadline = Instant::now() + timeout;
    let outcome = loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            let _ = child.kill();
            let _ = child.wait();
            // Nao esperar o leitor: um neto do filho pode ter herdado o stdout
            // e segurar o pipe aberto; o prazo do timeout tem de valer. O
            // processo chamador segue para o fallback e a thread morre com ele
            // (ou quando o ultimo escritor do pipe fechar).
            drop(reader);
            break GlassStart::Timeout;
        }
        match rx.recv_timeout(remaining) {
            Ok(line) if line == READY_LINE => {
                // O filho continua rodando: não esperar nem encerrar. O leitor
                // morre junto com o launcher (o glass não escreve mais nada).
                break GlassStart::Ready;
            }
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                let code = child.wait().ok().and_then(|status| status.code());
                let _ = reader.join();
                break match code {
                    Some(code) if code == EXIT_NO_GPU => GlassStart::NoGpu,
                    other => GlassStart::Failed(other),
                };
            }
        }
    };
    outcome
}

/// Executa o glass quando a UI foi forçada (`--ui=glass`): sem fallback, sem
/// protocolo de READY. No Unix substitui o processo (exec), preservando
/// sinais e código de saída; nas demais plataformas espera e devolve o código.
pub fn run_glass_forced(glass: &Path, args: &[String]) -> i32 {
    let mut command = Command::new(glass);
    launcher_argv0(&mut command);
    command.args(args).stdin(Stdio::inherit());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let err = command.exec();
        eprintln!(
            "roseus-calculator: não foi possível abrir a UI de vidro ({}): {err}",
            glass.display()
        );
        127
    }
    #[cfg(not(unix))]
    {
        match command.status() {
            Ok(status) => status.code().unwrap_or(1),
            Err(err) => {
                eprintln!(
                    "roseus-calculator: não foi possível abrir a UI de vidro ({}): {err}",
                    glass.display()
                );
                1
            }
        }
    }
}

/// Executa a UI GTK. No Unix substitui o processo (exec); nas demais
/// plataformas espera e devolve o código de saída.
pub fn run_gtk(gtk: &Path, args: &[String]) -> i32 {
    let mut command = Command::new(gtk);
    launcher_argv0(&mut command);
    command.args(args);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let err = command.exec();
        eprintln!(
            "roseus-calculator: não foi possível abrir a janela GTK ({}): {err}",
            gtk.display()
        );
        127
    }
    #[cfg(not(unix))]
    {
        match command.status() {
            Ok(status) => status.code().unwrap_or(1),
            Err(err) => {
                eprintln!(
                    "roseus-calculator: não foi possível abrir a janela GTK ({}): {err}",
                    gtk.display()
                );
                1
            }
        }
    }
}

/// Abre a janela conforme a preferência, com fallback GTK em `auto`.
/// Devolve o código de saída do processo que ficou com a janela.
pub fn launch_gui(pref: UiPref, degrees: bool) -> i32 {
    let args = ui_args(degrees);
    match pref {
        UiPref::Glass => match helper_path(GLASS_BIN, GLASS_BIN_ENV) {
            Some(glass) => run_glass_forced(&glass, &args),
            None => {
                eprintln!(
                    "roseus-calculator: UI de vidro pedida (--ui=glass), mas {GLASS_BIN} não foi encontrado ao lado do launcher."
                );
                1
            }
        },
        UiPref::Gtk => match helper_path(GTK_BIN, GTK_BIN_ENV) {
            Some(gtk) => run_gtk(&gtk, &args),
            None => {
                eprintln!(
                    "roseus-calculator: UI GTK pedida, mas {GTK_BIN} não foi encontrado ao lado do launcher."
                );
                1
            }
        },
        UiPref::Auto => {
            let glass = helper_path(GLASS_BIN, GLASS_BIN_ENV);
            let gtk = helper_path(GTK_BIN, GTK_BIN_ENV);
            if let Some(glass) = &glass {
                match start_glass(glass, &args, READY_TIMEOUT) {
                    GlassStart::Ready => return 0,
                    GlassStart::NoGpu => {
                        eprintln!(
                            "roseus-calculator: UI de vidro indisponível (sem GPU Vulkan/DX12/Metal utilizável); abrindo a janela GTK."
                        );
                    }
                    GlassStart::Timeout => {
                        eprintln!(
                            "roseus-calculator: a UI de vidro não iniciou em {}s; abrindo a janela GTK.",
                            READY_TIMEOUT.as_secs()
                        );
                    }
                    GlassStart::Failed(code) => {
                        match code {
                            Some(code) => eprintln!(
                                "roseus-calculator: a UI de vidro falhou ao iniciar (código {code}); tentando a janela GTK."
                            ),
                            None => eprintln!(
                                "roseus-calculator: a UI de vidro falhou ao iniciar; tentando a janela GTK."
                            ),
                        }
                    }
                }
            }
            match gtk {
                Some(gtk) => run_gtk(&gtk, &args),
                None => {
                    eprintln!(
                        "roseus-calculator: não encontrei {GTK_BIN} ao lado do launcher e a UI de vidro não iniciou; nenhuma janela disponível."
                    );
                    1
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn ui_flag_e_removida_dos_argumentos() {
        let (pref, rest) = split_ui_flag(&args(&["--ui=glass", "--radians", "x"])).unwrap();
        assert_eq!(pref, Some(UiPref::Glass));
        assert_eq!(rest, args(&["--radians", "x"]));
        let (pref, rest) = split_ui_flag(&args(&["--ui", "gtk"])).unwrap();
        assert_eq!(pref, Some(UiPref::Gtk));
        assert!(rest.is_empty());
        let (pref, _) = split_ui_flag(&args(&["--radians"])).unwrap();
        assert_eq!(pref, None);
    }

    #[test]
    fn ui_flag_invalida_ou_vazia_e_erro() {
        assert!(split_ui_flag(&args(&["--ui=metal"]))
            .unwrap_err()
            .contains("metal"));
        assert!(split_ui_flag(&args(&["--ui"]))
            .unwrap_err()
            .contains("--ui"));
    }

    #[test]
    fn flag_vence_o_ambiente_e_ambiente_invalido_avisa() {
        assert_eq!(
            resolve_ui(Some(UiPref::Gtk), Some("glass")),
            (UiPref::Gtk, None)
        );
        assert_eq!(resolve_ui(None, Some("glass")), (UiPref::Glass, None));
        assert_eq!(resolve_ui(None, Some("AUTO")), (UiPref::Auto, None));
        assert_eq!(resolve_ui(None, None), (UiPref::Auto, None));
        assert_eq!(resolve_ui(None, Some("  ")), (UiPref::Auto, None));
        let (pref, warning) = resolve_ui(None, Some("opengl"));
        assert_eq!(pref, UiPref::Auto);
        assert!(warning.unwrap().contains("opengl"));
    }

    #[test]
    fn argumentos_do_helper_sao_normalizados() {
        assert_eq!(ui_args(true), vec!["--degrees".to_string()]);
        assert_eq!(ui_args(false), vec!["--radians".to_string()]);
    }

    #[cfg(unix)]
    fn fake_script(dir: &Path, name: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        // `exec sleep 5`: matar o filho mata o sleep, sem neto preso ao pipe.
        let body = body.replace("sleep 5", "exec sleep 5");
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        let mut perms = fs::metadata(&path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&path, perms).unwrap();
        path
    }

    #[cfg(windows)]
    fn fake_script(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(format!("{name}.cmd"));
        // Caminho absoluto: um `ping` de outro diretório no PATH (MSYS2, por
        // exemplo) pode não aceitar as opções do ping do Windows e o script
        // sairia na hora em vez de esperar.
        let body = body.replace(
            "sleep 5",
            r"%SystemRoot%\System32\ping.exe -n 4 127.0.0.1 >nul",
        );
        fs::write(&path, format!("@echo off\r\n{body}\r\n")).unwrap();
        path
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            env::temp_dir().join(format!("roseus-launcher-test-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn glass_pronto_quando_imprime_ready() {
        let dir = temp_dir("ready");
        let script = fake_script(&dir, "glass-ready", &format!("echo {READY_LINE}"));
        let start = start_glass(&script, &[], Duration::from_secs(5));
        assert_eq!(start, GlassStart::Ready);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn glass_sem_gpu_sai_com_42() {
        let dir = temp_dir("nogpu");
        let script = fake_script(&dir, "glass-nogpu", &format!("exit {EXIT_NO_GPU}"));
        let start = start_glass(&script, &[], Duration::from_secs(5));
        assert_eq!(start, GlassStart::NoGpu);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn glass_que_falha_antes_de_ready_nao_vira_nogpu() {
        let dir = temp_dir("fail");
        let script = fake_script(&dir, "glass-fail", "exit 7");
        let start = start_glass(&script, &[], Duration::from_secs(5));
        assert_eq!(start, GlassStart::Failed(Some(7)));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn glass_travado_estoura_o_prazo() {
        let dir = temp_dir("timeout");
        let script = fake_script(&dir, "glass-slow", "sleep 5");
        let started = Instant::now();
        let start = start_glass(&script, &[], Duration::from_millis(250));
        assert_eq!(start, GlassStart::Timeout);
        assert!(started.elapsed() < Duration::from_secs(4));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn caminho_inexistente_falha_sem_panico() {
        let missing = env::temp_dir().join("roseus-calculator-nao-existe-92f31c");
        let start = start_glass(&missing, &[], Duration::from_millis(200));
        assert_eq!(start, GlassStart::Failed(None));
    }
}
