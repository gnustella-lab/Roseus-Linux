//! Interface de linha de comando compartilhada.
//!
//! O parse não tem efeito colateral: devolve [`Launch`] e quem chama (o
//! launcher ou um teste) decide o que imprimir. `--solve`, `--gcalccmd`,
//! `--version` e `--help` saem aqui sem tocar em GPU nem em GTK — é o que
//! garante que o contrato de console da distro nunca dependa da UI de vidro.
//!
//! Linha de comando:
//!   roseus-calculator                     abre a janela
//!   roseus-calculator --solve "2 + 3*4"   imprime o resultado e sai
//!   roseus-calculator --version
//!   gcalccmd                              modo console compatível (argv[0])
//!   roseus-calculator --gcalccmd          idem, sem precisar do symlink

use std::io::{self, IsTerminal, Write};

use crate::{engine, VERSION};

/// O que os argumentos pedem ao executável.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Launch {
    /// Abre a janela. `ignored` são argumentos posicionais que o usuário
    /// passou sem querer; o launcher avisa e segue.
    Gui { degrees: bool, ignored: Vec<String> },
    /// Modo console compatível com gcalccmd.
    Cli {
        degrees: bool,
        initial: Option<String>,
    },
    /// Calcula uma expressão e imprime o resultado (ponto decimal).
    Solve { expr: String, degrees: bool },
    /// Imprime a versão e sai com 0.
    Version { cli: bool },
    /// Imprime a ajuda e sai com 0.
    Help { cli: bool },
    /// Uso inválido: imprime a mensagem em stderr e sai com 2.
    Error(String),
}

/// Interpreta os argumentos (sem o `argv[0]`).
///
/// `invoked_as_cli` é `true` quando o nome do executável era `gcalccmd`. O
/// modo console também é reconhecido pela flag `--gcalccmd` em qualquer
/// posição. Nada é impresso: o retorno descreve o modo pedido.
pub fn parse_launch(args: &[String], invoked_as_cli: bool) -> Launch {
    // Procura o modo console antes de tudo para que --version saia com o nome
    // certo mesmo quando o symlink gcalccmd vem antes do argumento.
    let cli = invoked_as_cli || args.iter().any(|arg| arg == "--gcalccmd");
    let mut degrees = true;
    let mut solve: Option<String> = None;
    let mut extras: Vec<String> = Vec::new();
    let mut after_dashdash = false;

    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if after_dashdash {
            extras.push(arg.to_string());
            index += 1;
            continue;
        }
        match arg {
            "--gcalccmd" => {}
            "--" => after_dashdash = true,
            "--version" | "-v" => return Launch::Version { cli },
            "--help" | "-h" => return Launch::Help { cli },
            "--degrees" | "--deg" => degrees = true,
            "--radians" | "--rad" => degrees = false,
            "--solve" => {
                if index + 1 >= args.len() {
                    return Launch::Error(
                        "roseus-calculator: --solve exige uma expressão".to_string(),
                    );
                }
                index += 1;
                solve = Some(args[index].clone());
            }
            other if other.starts_with("--solve=") => {
                solve = Some(other["--solve=".len()..].to_string());
            }
            other if other.starts_with('-') && other != "-" => {
                if cli {
                    extras.push(other.to_string());
                } else {
                    return Launch::Error(format!(
                        "roseus-calculator: opção desconhecida: {other}"
                    ));
                }
            }
            other => extras.push(other.to_string()),
        }
        index += 1;
    }

    if let Some(expr) = solve {
        return Launch::Solve { expr, degrees };
    }

    if cli {
        let initial = if extras.is_empty() {
            None
        } else {
            Some(extras.join(" "))
        };
        return Launch::Cli { degrees, initial };
    }

    Launch::Gui {
        degrees,
        ignored: extras,
    }
}

/// Imprime a versão; em modo console usa o nome `gcalccmd`.
pub fn print_version(cli: bool) {
    if cli {
        println!("gcalccmd {} (Roseus Calculator)", VERSION);
    } else {
        println!("roseus-calculator {}", VERSION);
    }
}

/// Imprime a ajuda da janela ou do console.
pub fn print_help(cli: bool) {
    if cli {
        println!(
            "gcalccmd: console compatível com a Calculadora Roseus\n\n\
             Uso: gcalccmd [--degrees|--radians] [EXPRESSÃO]\n\n\
             Sem EXPRESSÃO, lê uma expressão por linha da entrada padrão.\n\
             Comandos: help, version, clear, ans, degrees, radians, quit.\n\n\
             Exemplos:\n  \
             printf '2 + 3 * 4\\n' | gcalccmd\n  \
             gcalccmd 'sqrt(2)'\n\n\
             As funções disponíveis são sin cos tan asin acos atan ln log\n\
             sqrt abs exp, além de pi, ans, ^, ! e %."
        );
        return;
    }

    println!(
        "roseus-calculator: calculadora da Roseus Linux\n\n\
         Uso:\n  \
         roseus-calculator\n  \
         roseus-calculator --solve \"2 + 3 * 4\"\n  \
         roseus-calculator --version\n\n\
         Opções:\n  \
         --solve EXPR    calcula EXPR e imprime o resultado (ponto decimal)\n  \
         --degrees       ângulos em graus (padrão)\n  \
         --radians       ângulos em radianos\n  \
         --ui=MODO       janela: auto (padrão), glass ou gtk\n  \
         --gcalccmd      inicia o modo console compatível com gcalccmd\n  \
         --version, -v   mostra a versão\n  \
         --help, -h      mostra esta ajuda\n\n\
         Variável de ambiente:\n  \
         ROSEUS_CALCULATOR_UI=auto|glass|gtk  mesmo efeito de --ui\n\n\
         Na janela: vírgula decimal, histórico, memória, modo científico,\n\
         cópia do resultado e atalhos de teclado (F1 abre o Sobre).\n\n\
         A janela de vidro (rust-glass/wgpu) só abre com GPU Vulkan/DX12/Metal\n\
         utilizável; sem ela, o launcher cai na janela GTK automaticamente."
    );
}

/// Calcula uma expressão única (`--solve`) e imprime o resultado com ponto
/// decimal. Sai com 0 em sucesso e 1 em erro.
pub fn solve(expr: &str, degrees: bool) -> i32 {
    let expr = expr.trim().trim_end_matches('=').trim();
    match engine::evaluate(expr, 0.0, degrees) {
        Ok(value) => {
            println!("{}", engine::format_number(value));
            0
        }
        Err(error) => {
            eprintln!("roseus-calculator: {error}");
            1
        }
    }
}

/// Modo console compatível com `gcalccmd`: lê uma expressão por linha,
/// mantém `ans` entre as linhas e aceita os comandos históricos.
pub fn gcalccmd(mut degrees: bool, initial: Option<String>) -> i32 {
    if let Some(expr) = initial {
        let expr = expr.trim().trim_end_matches('=').trim();
        return match engine::evaluate(expr, 0.0, degrees) {
            Ok(value) => {
                println!("{}", engine::format_number(value));
                0
            }
            Err(error) => {
                eprintln!("erro: {error}");
                1
            }
        };
    }

    let stdin = io::stdin();
    let interactive = stdin.is_terminal();
    if interactive {
        println!("gcalccmd {} (Roseus Calculator)", VERSION);
        println!("Digite help para os comandos; quit para sair.");
    }

    let mut ans = 0.0_f64;
    loop {
        if interactive {
            print!("> ");
            let _ = io::stdout().flush();
        }

        let mut line = String::new();
        match stdin.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => break,
        }

        let raw = line.trim();
        if raw.is_empty() {
            continue;
        }

        let command = raw.to_ascii_lowercase();
        match command.as_str() {
            "quit" | "exit" | "q" => break,
            "help" | "?" => {
                print_cli_help();
                continue;
            }
            "version" => {
                println!("gcalccmd {} (Roseus Calculator)", VERSION);
                continue;
            }
            "clear" | "c" | "ac" => {
                ans = 0.0;
                continue;
            }
            "ans" => {
                println!("{}", engine::format_number(ans));
                continue;
            }
            "degrees" | "deg" => {
                degrees = true;
                println!("graus");
                continue;
            }
            "radians" | "rad" => {
                degrees = false;
                println!("radianos");
                continue;
            }
            "base" | "store" => {
                eprintln!("gcalccmd: comando '{raw}' não é suportado");
                continue;
            }
            other if other.starts_with("base ") || other.starts_with("store ") => {
                eprintln!("gcalccmd: comando '{raw}' não é suportado");
                continue;
            }
            _ => {}
        }

        let expr = raw.trim_end_matches('=').trim();
        match engine::evaluate(expr, ans, degrees) {
            Ok(value) => {
                ans = value;
                println!("{}", engine::format_number(value));
            }
            Err(error) => eprintln!("erro: {error}"),
        }
    }

    if interactive {
        println!();
    }
    0
}

fn print_cli_help() {
    println!(
        "Expressões: 2 + 3 * 4 · sqrt(2) · sin(30) · 5! · 20% · 2^10\n\
         Funções: sin cos tan asin acos atan ln log sqrt abs exp\n\
         Constantes: pi, ans\n\n\
         Comandos:\n  \
         ans              mostra o último resultado\n  \
         clear            zera o valor de ans\n  \
         degrees          ângulos em graus (padrão)\n  \
         radians          ângulos em radianos\n  \
         version          versão do aplicativo\n  \
         help, ?          esta ajuda\n  \
         quit, exit       encerra o console"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn janela_e_o_padrao() {
        assert_eq!(
            parse_launch(&args(&[]), false),
            Launch::Gui {
                degrees: true,
                ignored: Vec::new()
            }
        );
        assert_eq!(
            parse_launch(&args(&["--radians"]), false),
            Launch::Gui {
                degrees: false,
                ignored: Vec::new()
            }
        );
    }

    #[test]
    fn solve_aceita_as_duas_formas() {
        for a in [args(&["--solve", "2+3*4"]), args(&["--solve=2+3*4"])] {
            assert_eq!(
                parse_launch(&a, false),
                Launch::Solve {
                    expr: "2+3*4".into(),
                    degrees: true
                }
            );
        }
        assert_eq!(
            parse_launch(&args(&["--solve"]), false),
            Launch::Error("roseus-calculator: --solve exige uma expressão".into())
        );
    }

    #[test]
    fn gcalccmd_reconhece_argv0_e_flag() {
        let launch = parse_launch(&args(&["sqrt(2)"]), true);
        assert_eq!(
            launch,
            Launch::Cli {
                degrees: true,
                initial: Some("sqrt(2)".into())
            }
        );
        let launch = parse_launch(&args(&["--gcalccmd", "--radians", "2+2"]), false);
        assert_eq!(
            launch,
            Launch::Cli {
                degrees: false,
                initial: Some("2+2".into())
            }
        );
    }

    #[test]
    fn versao_e_ajuda_respeitam_o_modo() {
        assert_eq!(
            parse_launch(&args(&["--version"]), false),
            Launch::Version { cli: false }
        );
        assert_eq!(
            parse_launch(&args(&["--gcalccmd", "--version"]), false),
            Launch::Version { cli: true }
        );
        assert_eq!(
            parse_launch(&args(&["-h"]), false),
            Launch::Help { cli: false }
        );
    }

    #[test]
    fn opcao_desconhecida_so_e_erro_fora_do_console() {
        assert!(matches!(
            parse_launch(&args(&["--nope"]), false),
            Launch::Error(_)
        ));
        assert!(matches!(
            parse_launch(&args(&["--nope"]), true),
            Launch::Cli { .. }
        ));
    }

    #[test]
    fn solve_imprime_o_mesmo_formato_do_motor() {
        assert_eq!(engine::format_number(14.0), "14");
        assert_eq!(engine::evaluate("2 + 3*4", 0.0, true).unwrap(), 14.0);
    }
}
