//! `roseus-voltar`: pontos de volta do sistema pela linha de comando.
//!
//! É também o que o apt chama antes de instalar qualquer coisa, então o
//! comando `auto` nunca falha: não poder criar um ponto não é motivo para
//! impedir uma atualização de segurança.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use voltar::{current_mount, local_date, read_public_list, Kind, Store};

const HELP: &str = "\
Uso: roseus-voltar <comando>

  listar            mostra os pontos de volta
  criar [texto]     cria um ponto agora
  voltar <id>       usa o ponto no próximo boot (o sistema atual vira um ponto)
  apagar <id>       apaga um ponto
  atualizar         refaz a lista e o menu do GRUB
  auto              usado pelo apt antes de cada atualização

A pasta pessoal, os contêineres do Docker e as máquinas virtuais não entram nos
pontos e não mudam ao voltar.";

/// Raiz do sistema. Só os testes trocam: aponta para um btrfs em loop.
fn root() -> PathBuf {
    std::env::var_os("ROSEUS_VOLTAR_RAIZ")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// Comando que disparou o apt, para descrever o ponto.
fn caller() -> String {
    let mut pid = std::os::unix::process::parent_id();
    for _ in 0..6 {
        let read = |file: &str| std::fs::read_to_string(format!("/proc/{pid}/{file}"));
        let command = read("cmdline").unwrap_or_default().replace('\0', " ");
        let program = command.split(' ').next().unwrap_or_default();
        let name = Path::new(program)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !matches!(name.as_str(), "sh" | "dash" | "bash" | "") {
            return match name.as_str() {
                "packagekitd" => "Atualização pela loja".to_string(),
                _ if command.contains("unattended-upgrade") => "Atualização automática".to_string(),
                _ => command.replacen(program, &name, 1),
            };
        }
        // Campo 4 do stat é o pai; o nome entre parênteses pode ter espaços.
        let Some(parent) = read("stat").ok().and_then(|stat| {
            stat.rsplit_once(") ")?.1.split(' ').nth(1)?.parse().ok()
        }) else {
            break;
        };
        pid = parent;
    }
    "Atualização do sistema".to_string()
}

fn list() -> Result<(), String> {
    voltar::check_support(current_mount(&root()).as_ref())?;
    let points = match read_public_list() {
        Some(points) => points,
        None => Store::open(&root())?.points(),
    };
    if points.is_empty() {
        println!("Nenhum ponto de volta ainda.");
    }
    for point in points {
        println!("{}  {}  {}", point.id, local_date(point.created), point.label);
    }
    Ok(())
}

fn execute(args: &[String]) -> Result<(), String> {
    let command = args.first().map(String::as_str).unwrap_or("listar");
    let id = || args.get(1).ok_or_else(|| format!("informe o id: roseus-voltar {command} <id>"));
    match command {
        "listar" => list(),
        "criar" => {
            let label = args[1..].join(" ");
            let label = if label.trim().is_empty() { "Criado manualmente" } else { &label };
            let point = Store::open(&root())?.create(Kind::Manual, label)?;
            println!("Ponto {} criado.", point.id);
            Ok(())
        }
        "voltar" => {
            let kept = Store::open(&root())?.restore(id()?)?;
            println!(
                "Pronto. Reinicie para usar o ponto. O sistema de agora ficou guardado em {}.",
                kept.id
            );
            Ok(())
        }
        "apagar" => Store::open(&root())?.delete(id()?),
        "atualizar" => Store::open(&root())?.refresh(),
        "auto" => {
            // Na sessão live, o apt roda no chroot do instalador: o sistema
            // ainda nem está pronto e não há para onde voltar.
            let live = std::fs::read_to_string("/proc/cmdline")
                .is_ok_and(|cmdline| cmdline.split_whitespace().any(|token| token == "boot=live"));
            if live || voltar::check_support(current_mount(&root()).as_ref()).is_err() {
                return Ok(());
            }
            match Store::open(&root()).and_then(|store| store.create_auto(&caller())) {
                Ok(Some(point)) => println!("roseus-voltar: ponto de volta {} criado", point.id),
                Ok(None) => {}
                Err(err) => eprintln!("roseus-voltar: aviso: {err}"),
            }
            Ok(())
        }
        "--version" | "-v" => {
            println!("roseus-voltar {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "--help" | "-h" => {
            println!("{HELP}");
            Ok(())
        }
        other => Err(format!("comando desconhecido: {other}\n\n{HELP}")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match execute(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("roseus-voltar: {err}");
            ExitCode::FAILURE
        }
    }
}
