//! `roseus-ambiente`: um contêiner por projeto, com as versões de linguagem que
//! ele pede e sem acesso ao resto da pasta pessoal.
//!
//! O projeto guarda um arquivo `.roseus-ambiente`, que vai para o git. A imagem
//! é montada a partir das imagens oficiais de cada linguagem e roda com Podman
//! sem root. Um `npm install` malicioso alcança o projeto e uma pasta pessoal
//! só dele, e não as chaves SSH, o navegador ou outros projetos.

use std::collections::BTreeMap;
use std::fs;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const FILE: &str = ".roseus-ambiente";
const HELP: &str = "\
Uso: roseus-ambiente [comando]

  criar [opções]     cria o ambiente do projeto na pasta atual
      --node 22  --python 3.12  --rust 1.83  --go 1.23
      --pacotes postgresql-client,jq     pacotes do Debian
      --portas 3000,5173                 portas abertas só para este computador
  entrar             abre um terminal no ambiente (padrão)
  rodar <comando>    executa um comando no ambiente
  atualizar          refaz a imagem com as versões mais novas
  apagar             apaga a pasta pessoal do ambiente; o projeto fica

O ambiente enxerga a pasta do projeto e mais nada da sua pasta pessoal. Os
arquivos do projeto continuam ao alcance dele: revise scripts antes de
executá-los fora do ambiente.";

type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Default, PartialEq, Eq)]
struct Spec {
    /// node, python, rust, go → versão.
    languages: BTreeMap<String, String>,
    packages: Vec<String>,
    ports: Vec<u16>,
}

const LANGUAGES: [&str; 4] = ["go", "node", "python", "rust"];

fn valid_version(version: &str) -> bool {
    !version.is_empty()
        && version.len() <= 16
        && version.split('.').all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
}

/// Nome de pacote do Debian. Vai para uma linha `RUN`, então nada além disso.
fn valid_package(name: &str) -> bool {
    name.len() >= 2
        && name.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "+-.".contains(c))
}

impl Spec {
    fn set(&mut self, key: &str, value: &str) -> Result<()> {
        let items = || value.split(',').map(str::trim).filter(|item| !item.is_empty());
        match key {
            _ if LANGUAGES.contains(&key) => {
                if !valid_version(value) {
                    return Err(format!("versão inválida para {key}: '{value}' (exemplo: 22 ou 3.12)"));
                }
                self.languages.insert(key.to_string(), value.to_string());
            }
            "pacotes" => {
                for item in items() {
                    if !valid_package(item) {
                        return Err(format!("nome de pacote inválido: '{item}'"));
                    }
                    self.packages.push(item.to_string());
                }
                self.packages.sort();
                self.packages.dedup();
            }
            "portas" => {
                for item in items() {
                    match item.parse::<u16>() {
                        Ok(port) if port >= 1024 => self.ports.push(port),
                        _ => return Err(format!("porta inválida: '{item}' (use de 1024 a 65535)")),
                    }
                }
                self.ports.sort_unstable();
                self.ports.dedup();
            }
            _ => return Err(format!("opção desconhecida: '{key}'")),
        }
        Ok(())
    }

    fn parse(text: &str) -> Result<Self> {
        let mut spec = Spec::default();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| format!("{FILE}, linha {}: esperado 'nome = valor'", number + 1))?;
            spec.set(key.trim(), value.trim())
                .map_err(|err| format!("{FILE}, linha {}: {err}", number + 1))?;
        }
        Ok(spec)
    }

    fn render(&self) -> String {
        let mut text = String::from(
            "# Ambiente deste projeto. Entre com: roseus-ambiente\n\
             # Linguagens: node, python, rust, go. Também: pacotes, portas.\n",
        );
        for (language, version) in &self.languages {
            text.push_str(&format!("{language} = {version}\n"));
        }
        if !self.packages.is_empty() {
            text.push_str(&format!("pacotes = {}\n", self.packages.join(", ")));
        }
        if !self.ports.is_empty() {
            let ports: Vec<String> = self.ports.iter().map(u16::to_string).collect();
            text.push_str(&format!("portas = {}\n", ports.join(", ")));
        }
        text
    }

    /// Receita da imagem. As linguagens vêm das imagens oficiais, que instalam
    /// tudo em /usr/local; as bibliotecas de que o Python depende vêm do Debian.
    fn containerfile(&self) -> String {
        let mut packages = vec![
            "build-essential", "ca-certificates", "curl", "git", "less", "pkg-config", "procps",
        ];
        if self.languages.contains_key("python") {
            packages.extend([
                "libbz2-1.0", "libexpat1", "libffi8", "libgdbm6t64", "liblzma5", "libncursesw6",
                "libreadline8t64", "libsqlite3-0", "libssl3t64", "libuuid1", "zlib1g",
            ]);
        }
        packages.extend(self.packages.iter().map(String::as_str));
        let mut text = format!(
            "FROM docker.io/library/debian:trixie-slim\n\
             LABEL roseus.ambiente=1\n\
             RUN apt-get update && apt-get install -y --no-install-recommends {} \
             && rm -rf /var/lib/apt/lists/*\n",
            packages.join(" ")
        );
        for (language, version) in &self.languages {
            let copies: &[(&str, &str)] = match language.as_str() {
                "node" => &[("node:{}-slim", "/usr/local")],
                "python" => &[("python:{}-slim", "/usr/local")],
                "go" => &[("golang:{}", "/usr/local/go")],
                _ => &[("rust:{}-slim", "/usr/local/rustup"), ("rust:{}-slim", "/usr/local/cargo")],
            };
            for (image, path) in copies {
                let image = image.replace("{}", version);
                text.push_str(&format!("COPY --from=docker.io/library/{image} {path} {path}\n"));
            }
        }
        // O CARGO_HOME fica na pasta pessoal do ambiente, onde dá para escrever.
        text.push_str(
            "RUN ldconfig && mkdir -p /home/dev /projeto\n\
             ENV HOME=/home/dev LANG=C.UTF-8 RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/home/dev/.cargo \
             NPM_CONFIG_PREFIX=/home/dev/.npm-global \
             PATH=/home/dev/.npm-global/bin:/home/dev/.local/bin:/home/dev/.cargo/bin:/home/dev/go/bin:\
/usr/local/cargo/bin:/usr/local/go/bin:/usr/local/bin:/usr/bin:/bin\n\
             WORKDIR /projeto\n",
        );
        text
    }

    fn image(&self) -> String {
        format!("localhost/roseus-ambiente:{:016x}", hash(&self.containerfile()))
    }
}

/// FNV-1a: só precisa ser estável entre versões, não resistente a ataques.
fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Volume com a pasta pessoal do ambiente, um por projeto.
fn volume(project: &Path) -> String {
    let name: String = project
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .take(24)
        .collect();
    format!("roseus-{}-{:08x}", name.trim_matches('-'), hash(&project.to_string_lossy()) as u32)
}

/// Montar a pasta pessoal (ou algo acima dela) anularia o isolamento.
fn check_project(project: &Path, home: &Path) -> Result<()> {
    if home.starts_with(project) {
        return Err(format!(
            "{} contém a sua pasta pessoal inteira; crie o ambiente dentro da pasta de um projeto",
            project.display()
        ));
    }
    if project.to_string_lossy().contains([':', ',']) {
        return Err("o caminho do projeto não pode ter ':' nem ','".to_string());
    }
    Ok(())
}

/// Sobe a partir da pasta atual até achar o arquivo do ambiente.
fn find_project() -> Result<(PathBuf, Spec)> {
    let start = std::env::current_dir().map_err(|err| format!("pasta atual inacessível: {err}"))?;
    let project = start
        .ancestors()
        .find(|dir| dir.join(FILE).is_file())
        .ok_or("nenhum ambiente nesta pasta. Crie um com, por exemplo: roseus-ambiente criar --node 22")?;
    let text = fs::read_to_string(project.join(FILE)).map_err(|err| format!("{FILE}: {err}"))?;
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    check_project(project, &home)?;
    Ok((project.to_path_buf(), Spec::parse(&text)?))
}

fn podman(args: &[String]) -> Result<i32> {
    let status = Command::new("podman")
        .args(args)
        .status()
        .map_err(|err| format!("não foi possível executar o podman: {err}"))?;
    Ok(status.code().unwrap_or(1))
}

fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|arg| arg.to_string()).collect()
}

fn build(spec: &Spec, refresh: bool) -> Result<()> {
    let image = spec.image();
    if !refresh && podman(&strings(&["image", "exists", &image]))? == 0 {
        return Ok(());
    }
    eprintln!("Preparando o ambiente. Na primeira vez isso baixa as imagens das linguagens.");
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache")
    });
    let dir = base.join("roseus-ambiente").join(image.rsplit(':').next().unwrap_or("imagem"));
    let recipe = dir.join("Containerfile");
    fs::create_dir_all(&dir)
        .and_then(|()| fs::write(&recipe, spec.containerfile()))
        .map_err(|err| format!("{}: {err}", recipe.display()))?;
    let mut args = strings(&["build", "--tag", &image]);
    if refresh {
        args.extend(strings(&["--pull=newer", "--no-cache"]));
    }
    args.push(dir.to_string_lossy().into_owned());
    match podman(&args)? {
        0 => Ok(()),
        _ => Err("a imagem não foi montada; confira a internet e as versões pedidas".to_string()),
    }
}

/// Argumentos do `podman run`, separados para poderem ser testados.
fn run_args(project: &Path, spec: &Spec, relative: &Path, terminal: bool, command: &[String]) -> Vec<String> {
    let path = project.to_string_lossy();
    let mut args = strings(&[
        "run",
        "--rm",
        "--interactive",
        "--init",
        // Os arquivos criados no projeto continuam da pessoa.
        "--userns=keep-id",
        "--cap-drop=all",
        "--security-opt=no-new-privileges",
        "--hostname=ambiente",
    ]);
    if terminal {
        args.push("--tty".to_string());
    }
    args.push(format!("--volume={path}:/projeto"));
    args.push(format!("--volume={}:/home/dev:U", volume(project)));
    // Um hook ou uma opção plantada na configuração do git seria executada fora
    // do ambiente no próximo `git commit`.
    for item in [".git/hooks", ".git/config"] {
        if project.join(item).exists() {
            args.push(format!("--volume={path}/{item}:/projeto/{item}:ro"));
        }
    }
    for port in &spec.ports {
        args.push(format!("--publish=127.0.0.1:{port}:{port}"));
    }
    args.push(format!("--workdir={}", Path::new("/projeto").join(relative).display()));
    args.push(spec.image());
    args.extend_from_slice(command);
    args
}

fn enter(command: &[String]) -> Result<i32> {
    let (project, spec) = find_project()?;
    build(&spec, false)?;
    let here = std::env::current_dir().map_err(|err| err.to_string())?;
    let relative = here.strip_prefix(&project).unwrap_or(Path::new(""));
    let terminal = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    podman(&run_args(&project, &spec, relative, terminal, command))
}

fn create(args: &[String]) -> Result<i32> {
    let project = std::env::current_dir().map_err(|err| err.to_string())?;
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    check_project(&project, &home)?;
    if project.join(FILE).exists() {
        return Err(format!("esta pasta já tem um {FILE}; edite o arquivo e entre de novo"));
    }
    let mut spec = Spec::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let key = arg.strip_prefix("--").ok_or_else(|| format!("opção inesperada: '{arg}'"))?;
        let value = args.next().ok_or_else(|| format!("--{key} precisa de um valor"))?;
        spec.set(key, value)?;
    }
    if spec.languages.is_empty() && spec.packages.is_empty() {
        return Err("diga o que o projeto usa, por exemplo: roseus-ambiente criar --node 22".into());
    }
    build(&spec, false)?;
    fs::write(project.join(FILE), spec.render()).map_err(|err| format!("{FILE}: {err}"))?;
    println!("Ambiente pronto. Entre com: roseus-ambiente");
    Ok(0)
}

fn execute(args: &[String]) -> Result<i32> {
    match args.first().map(String::as_str).unwrap_or("entrar") {
        "entrar" => enter(&strings(&["bash"])),
        "criar" => create(&args[1..]),
        "rodar" if args.len() > 1 => enter(&args[1..]),
        "rodar" => Err("diga o comando: roseus-ambiente rodar npm test".to_string()),
        "atualizar" => {
            let (_, spec) = find_project()?;
            build(&spec, true).map(|()| 0)
        }
        "apagar" => {
            let (project, _) = find_project()?;
            podman(&strings(&["volume", "rm", "--force", &volume(&project)]))
        }
        "--version" | "-v" => {
            println!("roseus-ambiente {}", env!("CARGO_PKG_VERSION"));
            Ok(0)
        }
        "--help" | "-h" | "ajuda" => {
            println!("{HELP}");
            Ok(0)
        }
        other => Err(format!("comando desconhecido: '{other}'\n\n{HELP}")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match execute(&args) {
        Ok(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        Err(err) => {
            eprintln!("roseus-ambiente: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> Spec {
        Spec::parse("# x\nnode = 22\npython = 3.12\npacotes = jq, git-lfs\nportas = 5173,3000\n").unwrap()
    }

    #[test]
    fn arquivo_vai_e_volta() {
        let spec = spec();
        assert_eq!(spec.ports, [3000, 5173]);
        assert_eq!(Spec::parse(&spec.render()).unwrap(), spec);
    }

    #[test]
    fn arquivo_malicioso_nao_vira_comando() {
        for bad in [
            "node = 22 && curl x",
            "node = latest",
            "python = ../x",
            "pacotes = jq;id",
            "pacotes = -oDpkg::x",
            "pacotes = $(id)",
            "portas = 22",
            "shell = sh",
            "node",
        ] {
            assert!(Spec::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn receita_usa_as_imagens_oficiais() {
        let text = spec().containerfile();
        assert!(text.contains("COPY --from=docker.io/library/node:22-slim /usr/local /usr/local\n"));
        assert!(text.contains("COPY --from=docker.io/library/python:3.12-slim "));
        assert!(text.contains(" jq"));
        assert!(!text.contains("rust:"));
        assert_ne!(spec().image(), Spec::parse("node = 20").unwrap().image());
    }

    #[test]
    fn so_o_projeto_e_montado() {
        let project = Path::new("/home/ana/loja");
        let args = run_args(project, &spec(), Path::new("web"), false, &strings(&["npm", "test"]));
        let volumes: Vec<&String> = args.iter().filter(|arg| arg.starts_with("--volume=")).collect();
        assert_eq!(volumes.len(), 2);
        assert_eq!(volumes[0], "--volume=/home/ana/loja:/projeto");
        assert!(args.contains(&"--publish=127.0.0.1:3000:3000".to_string()));
        assert!(args.contains(&"--workdir=/projeto/web".to_string()));
        assert!(!args.iter().any(|arg| arg.contains("network") || arg == "--tty"));
        assert_eq!(args[args.len() - 2..], ["npm", "test"]);
    }

    #[test]
    fn pasta_pessoal_inteira_e_recusada() {
        let home = Path::new("/home/ana");
        for bad in ["/home/ana", "/home", "/"] {
            assert!(check_project(Path::new(bad), home).is_err(), "{bad}");
        }
        assert_eq!(check_project(Path::new("/home/ana/loja"), home), Ok(()));
    }

    #[test]
    fn volume_e_unico_por_projeto() {
        let one = volume(Path::new("/home/ana/Loja Nova"));
        assert!(one.starts_with("roseus-loja-nova-"), "{one}");
        assert_ne!(one, volume(Path::new("/srv/Loja Nova")));
    }
}
