//! Motor do Roseus Voltar: pontos de volta do sistema em btrfs.
//!
//! O instalador grava a raiz no subvolume `@` e deixa `/home`, logs, cache,
//! Docker e máquinas virtuais em outros. Um ponto é um snapshot só do `@`:
//! voltar desfaz uma atualização sem tocar nos arquivos da pessoa.
//!
//! Layout no topo do btrfs (`subvolid=5`), que nunca fica montado:
//!
//! ```text
//! @                      sistema em uso
//! @voltar/<id>/raiz      snapshot gravável, para poder iniciar por ele
//! @voltar/<id>/info      tipo, data e descrição
//! ```
//!
//! Os comandos externos (`btrfs`, `mount`, `cp`) recebem argumentos separados,
//! sem shell.

use std::ffi::CString;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

/// Subvolume do sistema em uso.
pub const SYSTEM: &str = "@";
/// Diretório, no topo do btrfs, onde ficam os pontos.
pub const STORE: &str = "@voltar";
/// Arquivos de execução: o topo montado e a lista legível por qualquer pessoa.
pub const RUN_DIR: &str = "/run/roseus-voltar";
/// Quantos pontos automáticos manter.
pub const KEEP_AUTO: usize = 6;
/// Quantos pontos aparecem no GRUB.
const GRUB_ENTRIES: usize = 8;
/// Intervalo mínimo entre pontos automáticos. O apt chama o gancho antes de
/// cada execução do dpkg, várias vezes na mesma atualização.
const AUTO_INTERVAL: u64 = 10 * 60;
/// Abaixo disto, pontos automáticos antigos saem para dar lugar.
const LOW_SPACE: u64 = 5 << 30;
/// Abaixo disto, nenhum ponto automático é criado.
const NO_SPACE: u64 = 2 << 30;

pub type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Criado antes de uma atualização; sai sozinho com o tempo.
    Auto,
    /// Criado pela pessoa; só ela apaga.
    Manual,
    /// O sistema que estava em uso quando a pessoa voltou.
    Return,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Kind::Auto => "auto",
            Kind::Manual => "manual",
            Kind::Return => "retorno",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value {
            "auto" => Some(Kind::Auto),
            "manual" => Some(Kind::Manual),
            "retorno" => Some(Kind::Return),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Point {
    pub id: String,
    pub kind: Kind,
    /// Segundos desde 1970.
    pub created: u64,
    pub label: String,
}

impl Point {
    /// Uma linha por ponto, com campos separados por tabulação.
    pub fn to_line(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}",
            self.id,
            self.kind.as_str(),
            self.created,
            clean_label(&self.label)
        )
    }

    pub fn from_line(line: &str) -> Option<Self> {
        let mut fields = line.splitn(4, '\t');
        let point = Point {
            id: fields.next()?.to_string(),
            kind: Kind::parse(fields.next()?)?,
            created: fields.next()?.parse().ok()?,
            label: fields.next()?.to_string(),
        };
        valid_id(&point.id).then_some(point)
    }
}

/// Descrição em uma linha, sem caracteres de controle e de tamanho limitado.
pub fn clean_label(label: &str) -> String {
    let text: String = label
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(100)
        .collect()
}

/// O id vira caminho e linha do GRUB: só dígitos e hífens.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 24
        && id.starts_with(|c: char| c.is_ascii_digit())
        && id.chars().all(|c| c.is_ascii_digit() || c == '-')
}

/// Data em UTC no formato `AAAAMMDD-HHMMSS`.
pub fn id_from_epoch(epoch: u64) -> String {
    let days = (epoch / 86_400) as i64;
    let seconds = epoch % 86_400;
    // Dias → data civil (algoritmo de Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

/// Onde a raiz está montada, segundo o `mountinfo`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RootMount {
    pub fstype: String,
    pub source: String,
    /// Subvolume, sem a barra inicial (`@`, `@voltar/…/raiz`).
    pub subvolume: String,
}

/// Lê a montagem que está no topo de `mount_point`.
pub fn parse_root_mount(mountinfo: &str, mount_point: &str) -> Option<RootMount> {
    mountinfo.lines().rev().find_map(|line| {
        let (left, right) = line.split_once(" - ")?;
        let left: Vec<&str> = left.split(' ').collect();
        if left.get(4) != Some(&mount_point) {
            return None;
        }
        let mut right = right.split(' ');
        Some(RootMount {
            fstype: right.next()?.to_string(),
            source: right.next()?.to_string(),
            subvolume: left.get(3)?.trim_start_matches('/').to_string(),
        })
    })
}

/// Por que este sistema não tem pontos de volta (`Ok` se tem).
pub fn check_support(mount: Option<&RootMount>) -> Result<()> {
    let Some(mount) = mount else {
        return Err("Não foi possível identificar a partição do sistema.".to_string());
    };
    if mount.fstype == "overlay" {
        return Err("Esta é a sessão ao vivo. Os pontos de volta aparecem depois que a \
             Roseus é instalada com btrfs, o padrão do instalador."
            .to_string());
    }
    if mount.fstype != "btrfs" {
        return Err(format!(
            "O sistema está em {}. Os pontos de volta existem só em instalações com btrfs, \
             o padrão do instalador da Roseus.",
            mount.fstype
        ));
    }
    if mount.subvolume != SYSTEM && point_of_subvolume(&mount.subvolume).is_none() {
        return Err(format!(
            "O btrfs não segue o layout da Roseus (a raiz está em '{}').",
            mount.subvolume
        ));
    }
    Ok(())
}

/// Id do ponto pelo qual o sistema foi iniciado, se for o caso.
pub fn point_of_subvolume(subvolume: &str) -> Option<&str> {
    let id = subvolume
        .strip_prefix(STORE)?
        .strip_prefix('/')?
        .strip_suffix("/raiz")?;
    valid_id(id).then_some(id)
}

pub fn point_subvolume(id: &str) -> String {
    format!("{STORE}/{id}/raiz")
}

/// Aponta a linha de `/` do fstab para outro subvolume, sem mexer no resto.
pub fn fstab_with_root(fstab: &str, subvolume: &str) -> String {
    let mut output = String::with_capacity(fstab.len() + 32);
    for line in fstab.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if !line.trim_start().starts_with('#')
            && fields.len() >= 4
            && fields[1] == "/"
            && fields[2] == "btrfs"
        {
            let options: Vec<String> = fields[3]
                .split(',')
                .map(|option| {
                    if option.starts_with("subvol=") {
                        format!("subvol={subvolume}")
                    } else {
                        option.to_string()
                    }
                })
                .collect();
            let options = options.join(",");
            let mut changed = fields.clone();
            changed[3] = &options;
            output.push_str(&changed.join(" "));
        } else {
            output.push_str(line);
        }
        output.push('\n');
    }
    output
}

/// Pontos automáticos que excedem o limite, do mais antigo para o mais novo.
/// `points` vem do mais novo para o mais antigo.
pub fn expired(points: &[Point], keep: usize) -> Vec<Point> {
    let mut old: Vec<Point> = points
        .iter()
        .filter(|point| point.kind == Kind::Auto)
        .skip(keep)
        .cloned()
        .collect();
    old.reverse();
    old
}

/// Entrada do GRUB para um ponto.
pub struct GrubEntry {
    pub title: String,
    pub subvolume: String,
    pub kernel: String,
    pub initrd: String,
}

/// Texto entre aspas simples do GRUB.
fn grub_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// Menu com os pontos, lido por `/etc/grub.d/41_roseus_voltar`.
///
/// Os módulos e a senha do disco já foram resolvidos: este arquivo mora no
/// mesmo btrfs de onde o GRUB leu o `grub.cfg`.
pub fn render_grub(entries: &[GrubEntry], uuid: &str, root: &str, extra: &str) -> String {
    let mut out = String::from("# Gerado pelo roseus-voltar; não editar.\n");
    if entries.is_empty() {
        return out;
    }
    out.push_str("submenu 'Voltar para um ponto anterior' --class roseus {\n");
    for entry in entries {
        out.push_str(&format!(
            "\tmenuentry {} --class roseus {{\n\
             \t\tsearch --no-floppy --fs-uuid --set=root {uuid}\n\
             \t\tlinux /{sub}/boot/{kernel} root={root} ro rootflags=subvol={sub} {extra}\n\
             \t\tinitrd /{sub}/boot/{initrd}\n\
             \t}}\n",
            grub_quote(&entry.title),
            sub = entry.subvolume,
            kernel = entry.kernel,
            initrd = entry.initrd,
        ));
    }
    out.push_str("}\n");
    out
}

/// Parâmetros do boot atual que valem também para um ponto.
pub fn boot_parameters(cmdline: &str) -> (Option<String>, String) {
    let mut root = None;
    let mut extra = Vec::new();
    for token in cmdline.split_whitespace() {
        if let Some(value) = token.strip_prefix("root=") {
            root = Some(value.to_string());
        } else if !token.starts_with("rootflags=")
            && !token.starts_with("BOOT_IMAGE=")
            // Retomar a hibernação de outro sistema corromperia o disco.
            && !token.starts_with("resume=")
            && token != "ro"
            && token != "rw"
        {
            extra.push(token);
        }
    }
    extra.push("noresume");
    (root, extra.join(" "))
}

/// Kernel mais novo de um diretório `/boot` que tem initrd correspondente.
fn newest_kernel(boot: &Path) -> Option<(String, String)> {
    let mut versions: Vec<(Vec<u64>, String)> = fs::read_dir(boot)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let version = name.strip_prefix("vmlinuz-")?.to_string();
            boot.join(format!("initrd.img-{version}"))
                .is_file()
                .then(|| (version_key(&version), version))
        })
        .collect();
    versions.sort();
    let (_, version) = versions.pop()?;
    Some((format!("vmlinuz-{version}"), format!("initrd.img-{version}")))
}

/// Números de uma versão, para que 6.12.100 venha depois de 6.12.9.
fn version_key(version: &str) -> Vec<u64> {
    version
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|part| part.parse().ok())
        .collect()
}

fn run(program: &str, args: &[&str]) -> Result<String> {
    let output = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .map_err(|err| format!("não foi possível executar {program}: {err}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
    }
    let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(format!("{program} {}: {detail}", args.join(" ")))
}

fn io_err(action: &str, path: &Path, err: io::Error) -> String {
    format!("não foi possível {action} {}: {err}", path.display())
}

/// Troca dois caminhos num passo só. Com dois `rename` haveria um instante sem
/// `@`, e uma queda de energia ali deixaria a máquina sem sistema.
fn exchange(a: &Path, b: &Path) -> Result<()> {
    let to_c = |path: &Path| {
        CString::new(path.as_os_str().as_bytes()).map_err(|_| "caminho inválido".to_string())
    };
    let (from, to) = (to_c(a)?, to_c(b)?);
    // SAFETY: os dois ponteiros vêm de CString vivas até o fim da chamada.
    let status = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            from.as_ptr(),
            libc::AT_FDCWD,
            to.as_ptr(),
            libc::RENAME_EXCHANGE,
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(io_err("trocar", a, io::Error::last_os_error()))
    }
}

/// Bytes livres para quem não é root.
fn free_bytes(path: &Path) -> Result<u64> {
    let c_path =
        CString::new(path.as_os_str().as_bytes()).map_err(|_| "caminho inválido".to_string())?;
    // SAFETY: statvfs só escreve na estrutura passada, que é inteira de zeros.
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) } != 0 {
        return Err(io_err("medir o espaço de", path, io::Error::last_os_error()));
    }
    Ok(stat.f_bavail as u64 * stat.f_frsize as u64)
}

/// O btrfs do sistema com o topo montado. Desmonta ao sair de escopo.
pub struct Store {
    top: PathBuf,
    /// Raiz em uso ("/", salvo em teste).
    root: PathBuf,
    mount: RootMount,
    /// Trava entre execuções simultâneas (apt e a janela, por exemplo).
    _lock: fs::File,
}

impl Drop for Store {
    fn drop(&mut self) {
        let _ = Command::new("umount").arg(&self.top).status();
    }
}

/// Montagem de `root` neste instante.
pub fn current_mount(root: &Path) -> Option<RootMount> {
    let mountinfo = fs::read_to_string("/proc/self/mountinfo").ok()?;
    parse_root_mount(&mountinfo, root.to_str()?)
}

impl Store {
    /// Abre os pontos do sistema montado em `root`. Exige root.
    pub fn open(root: &Path) -> Result<Self> {
        let mount = current_mount(root);
        check_support(mount.as_ref())?;
        let mount = mount.expect("check_support garante a montagem");

        let run_dir = Path::new(RUN_DIR);
        fs::create_dir_all(run_dir).map_err(|err| io_err("criar", run_dir, err))?;
        let lock_path = run_dir.join("trava");
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&lock_path)
            .map_err(|err| io_err("abrir", &lock_path, err))?;
        // SAFETY: o descritor pertence a `lock`, vivo durante a chamada.
        if unsafe { libc::flock(std::os::fd::AsRawFd::as_raw_fd(&lock), libc::LOCK_EX) } != 0 {
            return Err(io_err("travar", &lock_path, io::Error::last_os_error()));
        }

        let top = run_dir.join("topo");
        fs::create_dir_all(&top).map_err(|err| io_err("criar", &top, err))?;
        // O topo expõe todos os subvolumes; só o root entra.
        fs::set_permissions(&top, fs::Permissions::from_mode(0o700))
            .map_err(|err| io_err("proteger", &top, err))?;
        run(
            "mount",
            &["-t", "btrfs", "-o", "subvolid=5,noatime", &mount.source, &top.to_string_lossy()],
        )?;
        Ok(Store { top, root: root.to_path_buf(), mount, _lock: lock })
    }

    /// Id do ponto pelo qual o sistema foi iniciado, se for o caso.
    pub fn booted_point(&self) -> Option<&str> {
        point_of_subvolume(&self.mount.subvolume)
    }

    fn dir(&self, id: &str) -> PathBuf {
        self.top.join(STORE).join(id)
    }

    fn snapshot_path(&self, id: &str) -> Result<PathBuf> {
        if !valid_id(id) {
            return Err(format!("ponto inválido: '{id}'"));
        }
        let path = self.dir(id).join("raiz");
        if path.is_dir() {
            Ok(path)
        } else {
            Err(format!("o ponto {id} não existe"))
        }
    }

    /// Pontos do mais novo para o mais antigo.
    pub fn points(&self) -> Vec<Point> {
        let Ok(entries) = fs::read_dir(self.top.join(STORE)) else {
            return Vec::new();
        };
        let mut points: Vec<Point> = entries
            .flatten()
            .filter_map(|entry| {
                let info = fs::read_to_string(entry.path().join("info")).ok()?;
                let point = Point::from_line(info.trim_end())?;
                (entry.path().join("raiz").is_dir()
                    && entry.file_name().to_str() == Some(point.id.as_str()))
                .then_some(point)
            })
            .collect();
        points.sort_by(|a, b| b.id.cmp(&a.id));
        points
    }

    fn new_point(&self, kind: Kind, label: &str) -> Result<Point> {
        let mut created = now();
        while self.dir(&id_from_epoch(created)).exists() {
            created += 1;
        }
        let point = Point {
            id: id_from_epoch(created),
            kind,
            created,
            label: clean_label(label),
        };
        let dir = self.dir(&point.id);
        fs::create_dir_all(&dir).map_err(|err| io_err("criar", &dir, err))?;
        Ok(point)
    }

    /// Grava a descrição por último: um ponto sem `info` não é listado.
    fn finish_point(&self, point: &Point) -> Result<()> {
        let raiz = self.dir(&point.id).join("raiz");
        rewrite_fstab(&raiz, &point_subvolume(&point.id))?;
        let info = self.dir(&point.id).join("info");
        fs::write(&info, point.to_line() + "\n").map_err(|err| io_err("gravar", &info, err))
    }

    pub fn create(&self, kind: Kind, label: &str) -> Result<Point> {
        let point = self.new_point(kind, label)?;
        let target = self.dir(&point.id).join("raiz");
        let result = run(
            "btrfs",
            &[
                "subvolume",
                "snapshot",
                &self.root.to_string_lossy(),
                &target.to_string_lossy(),
            ],
        )
        .and_then(|_| self.finish_point(&point));
        if let Err(err) = result {
            let _ = run("btrfs", &["subvolume", "delete", &target.to_string_lossy()]);
            let _ = fs::remove_dir(self.dir(&point.id));
            return Err(err);
        }
        self.refresh()?;
        Ok(point)
    }

    /// Ponto antes de uma atualização. `Ok(None)` quando não há o que fazer.
    pub fn create_auto(&self, label: &str) -> Result<Option<Point>> {
        if self.booted_point().is_some() {
            return Ok(None);
        }
        let points = self.points();
        let recent = points
            .iter()
            .find(|point| point.kind == Kind::Auto)
            .is_some_and(|point| now().saturating_sub(point.created) < AUTO_INTERVAL);
        if recent {
            return Ok(None);
        }
        // Guarda lugar para o ponto que vai entrar.
        for old in expired(&points, KEEP_AUTO - 1) {
            self.delete(&old.id)?;
        }
        while free_bytes(&self.top)? < LOW_SPACE {
            let Some(oldest) = expired(&self.points(), 1).into_iter().next() else {
                break;
            };
            self.delete(&oldest.id)?;
            // O btrfs devolve o espaço em segundo plano; esperar para medir.
            run("btrfs", &["subvolume", "sync", &self.top.to_string_lossy()])?;
        }
        if free_bytes(&self.top)? < NO_SPACE {
            return Err("pouco espaço em disco; nenhum ponto de volta foi criado".to_string());
        }
        self.create(Kind::Auto, label).map(Some)
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        let path = self.snapshot_path(id)?;
        if self.booted_point() == Some(id) {
            return Err("o sistema foi iniciado por este ponto; reinicie antes de apagar".into());
        }
        // Sem `info` o ponto some da lista mesmo que a remoção pare no meio.
        let info = self.dir(id).join("info");
        fs::remove_file(&info).map_err(|err| io_err("apagar", &info, err))?;
        run("btrfs", &["subvolume", "delete", &path.to_string_lossy()])?;
        let dir = self.dir(id);
        fs::remove_dir(&dir).map_err(|err| io_err("apagar", &dir, err))?;
        self.refresh()
    }

    /// Faz do ponto `id` o sistema do próximo boot. O sistema em uso vira um
    /// novo ponto, então voltar também pode ser desfeito.
    pub fn restore(&self, id: &str) -> Result<Point> {
        let source = self.snapshot_path(id)?;
        if newest_kernel(&source.join("boot")).is_none() {
            // Com /boot em outra partição, os módulos voltariam e o kernel não:
            // o próximo boot ficaria sem teclado, rede ou disco.
            return Err(
                "este ponto não tem um kernel em /boot; com /boot em partição separada não dá para voltar"
                    .to_string(),
            );
        }
        let label = self
            .points()
            .into_iter()
            .find(|point| point.id == id)
            .map(|point| point.label)
            .unwrap_or_default();
        let system = self.top.join(SYSTEM);
        if !system.is_dir() {
            return Err(format!("o subvolume {SYSTEM} não existe"));
        }

        let fresh = self.top.join("@voltar-novo");
        if fresh.exists() {
            // Sobra de uma tentativa interrompida; nunca chegou a ser usada.
            run("btrfs", &["subvolume", "delete", &fresh.to_string_lossy()])?;
        }
        run(
            "btrfs",
            &["subvolume", "snapshot", &source.to_string_lossy(), &fresh.to_string_lossy()],
        )?;
        let prepared = rewrite_fstab(&fresh, SYSTEM)
            .and_then(|()| keep_grub_modules(&system, &fresh))
            .and_then(|()| run("sync", &[]).map(|_| ()));
        if let Err(err) = prepared {
            let _ = run("btrfs", &["subvolume", "delete", &fresh.to_string_lossy()]);
            return Err(err);
        }

        let point = self.new_point(Kind::Return, &format!("Antes de voltar para: {label}"))?;
        exchange(&fresh, &system)?;
        // A partir daqui o boot já é o do ponto; o resto só guarda o anterior.
        let kept = self.dir(&point.id).join("raiz");
        fs::rename(&fresh, &kept).map_err(|err| io_err("guardar", &kept, err))?;
        self.finish_point(&point)?;
        run("sync", &[])?;
        self.refresh()?;
        Ok(point)
    }

    /// Atualiza a lista pública e o menu do GRUB.
    pub fn refresh(&self) -> Result<()> {
        let points = self.points();
        write_public_list(&points)?;

        let cmdline = fs::read_to_string("/proc/cmdline").unwrap_or_default();
        let (root, extra) = boot_parameters(&cmdline);
        let uuid = run("blkid", &["-s", "UUID", "-o", "value", &self.mount.source])?;
        let root = root.unwrap_or_else(|| format!("UUID={uuid}"));
        let entries: Vec<GrubEntry> = points
            .iter()
            .take(GRUB_ENTRIES)
            .filter_map(|point| {
                let subvolume = point_subvolume(&point.id);
                let (kernel, initrd) = newest_kernel(&self.top.join(&subvolume).join("boot"))?;
                Some(GrubEntry {
                    title: format!("{} - {}", local_date(point.created), point.label),
                    subvolume,
                    kernel,
                    initrd,
                })
            })
            .collect();
        let grub = self.top.join(SYSTEM).join("boot/grub");
        if grub.is_dir() {
            let path = grub.join("roseus-voltar.cfg");
            let temp = grub.join("roseus-voltar.cfg.novo");
            fs::write(&temp, render_grub(&entries, &uuid, &root, &extra))
                .and_then(|()| fs::rename(&temp, &path))
                .map_err(|err| io_err("gravar", &path, err))?;
        }
        Ok(())
    }
}

/// Lista legível sem senha, para a janela abrir sem pedir autorização.
fn write_public_list(points: &[Point]) -> Result<()> {
    let path = Path::new(RUN_DIR).join("pontos");
    let mut text: String = points.iter().map(|point| point.to_line() + "\n").collect();
    text.insert_str(0, "# roseus-voltar 1\n");
    fs::write(&path, text)
        .and_then(|()| fs::set_permissions(&path, fs::Permissions::from_mode(0o644)))
        .map_err(|err| io_err("gravar", &path, err))
}

/// Lê a lista pública. `None` se o serviço ainda não a gravou.
pub fn read_public_list() -> Option<Vec<Point>> {
    let text = fs::read_to_string(Path::new(RUN_DIR).join("pontos")).ok()?;
    Some(text.lines().filter_map(Point::from_line).collect())
}

fn rewrite_fstab(root: &Path, subvolume: &str) -> Result<()> {
    let path = root.join("etc/fstab");
    let fstab = fs::read_to_string(&path).map_err(|err| io_err("ler", &path, err))?;
    fs::write(&path, fstab_with_root(&fstab, subvolume)).map_err(|err| io_err("gravar", &path, err))
}

/// Leva para o ponto os módulos de GRUB do sistema em uso.
///
/// O início do GRUB fica fora do btrfs (MBR ou partição EFI) e não volta junto.
/// Módulos de outra versão ao lado dele param o boot em "symbol not found".
fn keep_grub_modules(from: &Path, to: &Path) -> Result<()> {
    for name in ["i386-pc", "x86_64-efi"] {
        let source = from.join("boot/grub").join(name);
        if !source.is_dir() {
            continue;
        }
        let target = to.join("boot/grub").join(name);
        if target.is_dir() {
            fs::remove_dir_all(&target).map_err(|err| io_err("trocar", &target, err))?;
        }
        run(
            "cp",
            &["-a", "--reflink=auto", &source.to_string_lossy(), &target.to_string_lossy()],
        )?;
    }
    Ok(())
}

/// Data local no formato brasileiro.
pub fn local_date(epoch: u64) -> String {
    let time = epoch as libc::time_t;
    // SAFETY: localtime_r só escreve em `tm`, que vive durante a chamada.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&time, &mut tm) }.is_null() {
        return id_from_epoch(epoch);
    }
    format!(
        "{:02}/{:02}/{} {:02}:{:02}",
        tm.tm_mday,
        tm.tm_mon + 1,
        tm.tm_year + 1900,
        tm.tm_hour,
        tm.tm_min
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(id: &str, kind: Kind) -> Point {
        Point { id: id.into(), kind, created: 1, label: "teste".into() }
    }

    #[test]
    fn id_segue_a_data_em_utc() {
        assert_eq!(id_from_epoch(0), "19700101-000000");
        assert_eq!(id_from_epoch(951_782_400), "20000229-000000");
        assert_eq!(id_from_epoch(1_798_761_599), "20261231-235959");
    }

    #[test]
    fn id_invalido_nunca_vira_caminho() {
        for bad in ["", "../@", "-rf", "2026/x", "20261221-1 ", "a", "@"] {
            assert!(!valid_id(bad), "{bad}");
        }
        assert!(valid_id("20261221-234455"));
    }

    #[test]
    fn linha_do_ponto_vai_e_volta_e_limpa_a_descricao() {
        let mut original = point("20261221-234455", Kind::Manual);
        original.label = "antes\tda\nplaca  nova".into();
        let line = original.to_line();
        assert_eq!(line.lines().count(), 1);
        let back = Point::from_line(&line).unwrap();
        assert_eq!(back.label, "antes da placa nova");
        assert_eq!(back.kind, Kind::Manual);
        assert_eq!(Point::from_line("../x\tauto\t1\ty"), None);
    }

    #[test]
    fn reconhece_a_raiz_da_roseus() {
        let info = "\
22 1 0:20 / /proc rw - proc proc rw
30 1 0:26 /@ / rw,noatime shared:1 - btrfs /dev/mapper/roseus-crypt rw,subvol=/@
31 30 0:26 /@home /home rw - btrfs /dev/mapper/roseus-crypt rw,subvol=/@home";
        let root = parse_root_mount(info, "/").unwrap();
        assert_eq!(root.source, "/dev/mapper/roseus-crypt");
        assert_eq!(root.subvolume, "@");
        assert_eq!(check_support(Some(&root)), Ok(()));
    }

    #[test]
    fn explica_por_que_nao_ha_suporte() {
        let mut root = RootMount {
            fstype: "ext4".into(),
            source: "/dev/sda2".into(),
            subvolume: String::new(),
        };
        assert!(check_support(Some(&root)).unwrap_err().contains("ext4"));
        root.fstype = "overlay".into();
        assert!(check_support(Some(&root)).unwrap_err().contains("sessão ao vivo"));
        root.fstype = "btrfs".into();
        root.subvolume = "root".into();
        assert!(check_support(Some(&root)).unwrap_err().contains("layout"));
        root.subvolume = "@voltar/20261221-234455/raiz".into();
        assert_eq!(check_support(Some(&root)), Ok(()));
        assert_eq!(point_of_subvolume(&root.subvolume), Some("20261221-234455"));
        assert_eq!(point_of_subvolume("@voltar/../raiz"), None);
    }

    #[test]
    fn fstab_muda_so_a_raiz() {
        let fstab = "# UUID=x / btrfs subvol=@ 0 0\n\
                     UUID=x / btrfs subvol=@,compress=zstd:1,noatime 0 0\n\
                     UUID=x /home btrfs subvol=@home,noatime 0 0\n";
        let changed = fstab_with_root(fstab, "@voltar/1/raiz");
        assert!(changed.contains("UUID=x / btrfs subvol=@voltar/1/raiz,compress=zstd:1,noatime 0 0\n"));
        assert!(changed.contains("/home btrfs subvol=@home,noatime"));
        assert!(changed.starts_with("# UUID=x / btrfs subvol=@ 0 0\n"));
        assert_eq!(fstab_with_root(&changed, "@"), fstab);
    }

    #[test]
    fn limpeza_so_alcanca_os_automaticos_mais_antigos() {
        let points = [
            point("5", Kind::Auto),
            point("4", Kind::Manual),
            point("3", Kind::Auto),
            point("2", Kind::Return),
            point("1", Kind::Auto),
        ];
        let ids = |keep| -> Vec<String> {
            expired(&points, keep).into_iter().map(|p| p.id).collect()
        };
        assert_eq!(ids(1), ["1", "3"]);
        assert!(ids(3).is_empty());
    }

    #[test]
    fn menu_do_grub_escapa_titulos() {
        let entries = [GrubEntry {
            title: "antes de 'apt'".into(),
            subvolume: "@voltar/1/raiz".into(),
            kernel: "vmlinuz-6.12".into(),
            initrd: "initrd.img-6.12".into(),
        }];
        let cfg = render_grub(&entries, "abcd", "UUID=abcd", "quiet noresume");
        assert!(cfg.contains(r"menuentry 'antes de '\''apt'\''' "));
        assert!(cfg.contains(
            "linux /@voltar/1/raiz/boot/vmlinuz-6.12 root=UUID=abcd ro \
             rootflags=subvol=@voltar/1/raiz quiet noresume"
        ));
        assert_eq!(cfg.matches('{').count(), cfg.matches('}').count());
        assert!(!render_grub(&[], "a", "b", "c").contains("submenu"));
    }

    #[test]
    fn parametros_do_boot_nao_levam_a_hibernacao() {
        let (root, extra) = boot_parameters(
            "BOOT_IMAGE=/@/boot/vmlinuz root=/dev/mapper/roseus-raiz ro rootflags=subvol=@ quiet splash resume=UUID=1",
        );
        assert_eq!(root.as_deref(), Some("/dev/mapper/roseus-raiz"));
        assert_eq!(extra, "quiet splash noresume");
    }

    #[test]
    fn versoes_de_kernel_em_ordem_numerica() {
        assert!(version_key("6.12.100+deb13-amd64") > version_key("6.12.9+deb13-amd64"));
    }
}
