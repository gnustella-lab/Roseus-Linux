//! Orquestração do fluxo de instalação do Roseus.
//!
//! Conduz as etapas na ordem definida no contrato, emitindo eventos
//! `EngineMessage` para a UI e garantindo limpeza de montagens/armazenamento em
//! qualquer caminho de erro após a preparação do disco. Nenhuma senha é
//! colocada em argv, ambiente ou log; linhas de log conhecidas passam por
//! redação defensiva antes de virarem `EngineMessage::Log`.

use crate::{
    boot, cleanup, configure, fstab, initramfs, mounts, packages, planner, probe, storage, system,
    unpack, users,
};
use setup_ipc::{log_line_safe, EngineMessage};
use setup_plan::InstallPlan;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// Mensagem de erro quando o motor não está rodando como root.
pub const ROOT_ERROR_MESSAGE: &str = "O motor precisa ser executado como root via pkexec.";

/// Diretório fixo de montagem do sistema instalado.
const TARGET_DIR: &str = "/target";

/// Etapas anunciadas em `EngineMessage::Started`, na ordem do contrato.
const STARTED_STEPS: [&str; 9] = [
    "prepare",
    "partition",
    "filesystem",
    "unpack",
    "configure",
    "bootloader",
    "packages",
    "initramfs",
    "cleanup",
];

/// Erro de instalação com contexto da etapa e detalhe técnico.
#[derive(Clone, Debug)]
pub struct InstallError {
    pub step: Option<String>,
    pub message: String,
    pub detail: Option<String>,
}

impl std::fmt::Display for InstallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.step {
            Some(step) => write!(f, "{} (etapa {step})", self.message),
            None => f.write_str(&self.message),
        }
    }
}

impl std::error::Error for InstallError {}

/// Emissor com redação de segredos e log seguro para as etapas.
struct Emitter<'a> {
    emit: &'a mut dyn FnMut(EngineMessage),
    secrets: Vec<&'a str>,
}

impl<'a> Emitter<'a> {
    fn new(emit: &'a mut dyn FnMut(EngineMessage), secrets: Vec<&'a str>) -> Self {
        Self {
            emit,
            secrets: secrets.into_iter().filter(|s| !s.is_empty()).collect(),
        }
    }

    fn send(&mut self, msg: EngineMessage) {
        (self.emit)(msg);
    }

    fn started(&mut self) {
        self.send(EngineMessage::Started {
            steps: STARTED_STEPS.iter().map(|step| (*step).to_string()).collect(),
        });
    }

    fn step(&mut self, step: &str, percent: u8, title: &str, message: &str) {
        self.send(EngineMessage::Step {
            step: step.to_string(),
            title: title.to_string(),
            percent,
            message: message.to_string(),
        });
    }

    fn log_line(&mut self, line: &str) {
        let line = sanitize_log_line(line, &self.secrets);
        self.send(EngineMessage::Log { line });
    }

    /// Cria um adaptador `&mut dyn FnMut(String)` para os módulos que recebem
    /// callback de log, sem manter o empréstimo de `self` vivo após a chamada.
    fn with_log<R>(&mut self, f: impl FnOnce(&mut dyn FnMut(String)) -> R) -> R {
        let mut log = |line: String| self.log_line(&line);
        f(&mut log)
    }
}

/// Executa a instalação completa conforme o plano validado.
///
/// Nunca inclui `password` ou `root_password` em mensagens, detalhes ou logs.
/// O cancelamento é respeitado antes do início e durante a extração do
/// squashfs; depois do particionamento/gravação, o fluxo segue até o fim ou
/// até um erro tratado com limpeza.
pub fn run_install(
    plan: &InstallPlan,
    password: &str,
    root_password: Option<&str>,
    emit: &mut dyn FnMut(EngineMessage),
    cancel: &AtomicBool,
) -> Result<(), InstallError> {
    // 1. Privilégio e validação antes de qualquer efeito colateral.
    if !is_root() {
        return Err(InstallError {
            step: None,
            message: ROOT_ERROR_MESSAGE.to_string(),
            detail: None,
        });
    }

    if let Err(err) = plan.validate() {
        return Err(step_error("prepare", "Plano de instalação inválido.", err));
    }

    // Senhas inválidas são recusadas antes de qualquer escrita no disco.
    for secret in std::iter::once(password).chain(root_password) {
        if secret.contains(['\n', '\r', '\0']) {
            return Err(step_error(
                "prepare",
                "Senha inválida.",
                "As senhas não podem conter quebras de linha nem caracteres de controle.",
            ));
        }
    }

    let probe = match probe::probe() {
        Ok(value) => value,
        Err(err) => {
            return Err(step_error(
                "prepare",
                "Não foi possível sondar os discos.",
                err,
            ))
        }
    };

    if let Err(err) = planner::validate_storage_plan(plan, &probe) {
        return Err(step_error(
            "prepare",
            "O plano não é válido para o sistema atual.",
            err,
        ));
    }

    if cancel.load(Ordering::Acquire) {
        return Err(InstallError {
            step: Some("prepare".to_string()),
            message: "Instalação cancelada.".to_string(),
            detail: None,
        });
    }

    // 2. Início do protocolo e 3. callback de log redigido.
    let mut secrets: Vec<&str> = vec![password];
    if let Some(root) = root_password {
        secrets.push(root);
    }
    let mut emitter = Emitter::new(emit, secrets);
    emitter.started();
    emitter.log_line(&format!("plan_hash={}", plan.confirmation_hash()));

    // 4. Preparação do disco (primeira etapa destrutiva: "partition").
    emitter.step(
        "prepare",
        2,
        "Preparando a instalação",
        "Validando disco e imagem do sistema.",
    );
    // Re-sonda imediatamente antes da primeira escrita: se o disco mudou desde
    // a validação inicial, aborta sem tocar em nada.
    if cancel.load(Ordering::Acquire) {
        return Err(InstallError {
            step: Some("prepare".to_string()),
            message: "Instalação cancelada.".to_string(),
            detail: None,
        });
    }
    let fresh_probe = match probe::probe() {
        Ok(value) => value,
        Err(err) => {
            return Err(step_error(
                "prepare",
                "Não foi possível reconfirmar os discos.",
                err,
            ))
        }
    };
    if let Err(err) = planner::validate_storage_plan(plan, &fresh_probe) {
        return Err(step_error(
            "prepare",
            "O disco mudou antes de iniciar a instalação.",
            err,
        ));
    }

    // Último ponto de cancelamento antes da primeira escrita no disco.
    if cancel.load(Ordering::Acquire) {
        return Err(InstallError {
            step: Some("prepare".to_string()),
            message: "Instalação cancelada.".to_string(),
            detail: None,
        });
    }

    emitter.step(
        "partition",
        5,
        "Preparando o disco",
        "Partições e sistemas de arquivos.",
    );

    let mounted = match emitter.with_log(|log| {
        storage::prepare_storage(plan, &fresh_probe, password, log)
    }) {
        Ok(mounted) => mounted,
        Err(err) => {
            return Err(step_error(
                "partition",
                "Falha ao preparar o disco.",
                err,
            ));
        }
    };

    emitter.step(
        "filesystem",
        22,
        "Formatando",
        "Sistemas de arquivos prontos.",
    );

    // 5. Extração do sistema (único ponto destrutivo com cancelamento seguro).
    if cancel.load(Ordering::Acquire) {
        emitter.with_log(|log| storage::cleanup_storage(&mounted, log));
        return Err(InstallError {
            step: Some("unpack".to_string()),
            message: "Instalação cancelada.".to_string(),
            detail: None,
        });
    }

    emitter.step(
        "unpack",
        32,
        "Copiando o sistema",
        "Extraindo a imagem da Roseus.",
    );

    let unpack_result = emitter.with_log(|log| {
        unpack::unpack_squashfs(
            Path::new(&mounted.target_dir),
            Path::new(&mounted.squashfs),
            log,
            cancel,
        )
    });

    match unpack_result {
        Ok(()) => {
            emitter.step(
                "unpack",
                68,
                "Sistema copiado",
                "Arquivos da Roseus gravados no disco.",
            );
        }
        Err(err) => {
            let cancelled = unpack_was_cancelled(&err, cancel.load(Ordering::Acquire));
            emitter.with_log(|log| storage::cleanup_storage(&mounted, log));
            return Err(InstallError {
                step: Some("unpack".to_string()),
                message: if cancelled {
                    "Instalação cancelada.".to_string()
                } else {
                    "Falha ao copiar o sistema.".to_string()
                },
                detail: Some(err),
            });
        }
    }

    // 6–7. Configuração, pacotes, limpeza, boot e initramfs.
    let result = run_after_mount(
        &mut emitter,
        plan,
        password,
        root_password,
        &mounted,
    );

    if let Err(err) = result {
        cleanup_after_error(&mut emitter, &mounted);
        return Err(err);
    }

    Ok(())
}

/// Etapas executadas depois que o squashfs foi copiado para `/target`.
fn run_after_mount(
    emitter: &mut Emitter<'_>,
    plan: &InstallPlan,
    password: &str,
    root_password: Option<&str>,
    mounted: &storage::MountedTarget,
) -> Result<(), InstallError> {
    emitter.step(
        "configure",
        72,
        "Configurando o sistema",
        "Idioma, contas e serviços.",
    );

    validate_target_dir(&mounted.target_dir)
        .map_err(|detail| step_error("configure", "Destino de instalação inválido.", detail))?;
    let target = Path::new(&mounted.target_dir);

    emitter
        .with_log(|log| {
            fstab::write_fstab_and_crypttab(
                plan,
                mounted,
                // None: o UUID da partição LUKS é obtido via blkid a partir de
                // `mounted.luks_source` (caminho do dispositivo, não UUID).
                None,
                log,
            )
        })
        .map_err(|err| step_error("configure", "Falha ao gravar fstab e crypttab.", err))?;

    mounts::mount_chroot_binds(target)
        .map_err(|err| step_error("configure", "Falha ao montar os diretórios do sistema.", err))?;

    emitter
        .with_log(|log| configure::apply_locale_time(target, plan, log))
        .map_err(|err| step_error("configure", "Falha ao aplicar idioma e fuso horário.", err))?;

    emitter
        .with_log(|log| users::apply_users(target, plan, password, root_password, log))
        .map_err(|err| step_error("configure", "Falha ao configurar as contas.", err))?;

    emitter
        .with_log(|log| system::apply_system(target, plan, log))
        .map_err(|err| step_error("configure", "Falha ao configurar o sistema.", err))?;

    if let Err(err) =
        emitter.with_log(|log| initramfs::apply_swapfile(target, plan, log))
    {
        emitter.log_line(&format!(
            "Aviso: não foi possível configurar o swap em arquivo: {err}"
        ));
    }

    emitter
        .with_log(|log| initramfs::apply_resume(target, plan, mounted, log))
        .map_err(|err| step_error("configure", "Falha ao configurar a hibernação.", err))?;

    emitter.step(
        "configure",
        80,
        "Sistema configurado",
        "Idioma, contas e rede prontos.",
    );

    emitter.step(
        "packages",
        82,
        "Removendo pacotes do modo live",
        "Removendo pacotes do modo live.",
    );
    emitter
        .with_log(|log| packages::purge_live_packages(target, log))
        .map_err(|err| {
            step_error(
                "packages",
                "Falha ao remover os pacotes do modo live.",
                err,
            )
        })?;
    emitter
        .with_log(|log| packages::verify_protected_packages(target, log))
        .map_err(|err| {
            step_error(
                "packages",
                "Falha ao verificar os pacotes protegidos.",
                err,
            )
        })?;

    emitter.step(
        "cleanup",
        86,
        "Limpando o sistema",
        "Removendo arquivos temporários.",
    );
    emitter
        .with_log(|log| cleanup::cleanup_target(target, log))
        .map_err(|err| step_error("cleanup", "Falha ao limpar o sistema instalado.", err))?;

    emitter.step(
        "bootloader",
        90,
        "Instalando o carregador de inicialização",
        "Instalando o carregador de inicialização.",
    );
    emitter
        .with_log(|log| boot::install_bootloader(target, plan, mounted, log))
        .map_err(|err| {
            step_error(
                "bootloader",
                "Falha ao instalar o carregador de inicialização.",
                err,
            )
        })?;

    emitter.step(
        "initramfs",
        94,
        "Finalizando o initramfs",
        "Finalizando o initramfs.",
    );
    emitter
        .with_log(|log| initramfs::apply_initramfs(target, plan, log))
        .map_err(|err| step_error("initramfs", "Falha ao gerar o initramfs.", err))?;

    emitter.step(
        "cleanup",
        98,
        "Finalizando",
        "Instalação concluída.",
    );

    mounts::unmount_chroot_binds(target);
    emitter.with_log(|log| storage::finish_storage(mounted, log));

    Ok(())
}

/// Limpeza best-effort após erro com o sistema já montado.
fn cleanup_after_error(emitter: &mut Emitter<'_>, mounted: &storage::MountedTarget) {
    let target = Path::new(&mounted.target_dir);
    mounts::unmount_chroot_binds(target);
    emitter.with_log(|log| storage::cleanup_storage(mounted, log));
}

fn step_error(step: &str, message: &str, detail: impl Into<String>) -> InstallError {
    InstallError {
        step: Some(step.to_string()),
        message: message.to_string(),
        detail: Some(detail.into()),
    }
}

fn is_root() -> bool {
    match std::fs::read_to_string("/proc/self/status") {
        Ok(status) => is_root_status(&status),
        Err(_) => false,
    }
}

/// Verifica se `/proc/self/status` traz uma linha `Uid:` com quatro números e
/// uid real/efetivo iguais a zero.
fn is_root_status(status: &str) -> bool {
    for line in status.lines() {
        let Some(rest) = line.strip_prefix("Uid:") else {
            continue;
        };
        let parts: Vec<&str> = rest.split_whitespace().collect();
        if parts.len() != 4 {
            return false;
        }
        let mut ids = [0u32; 4];
        for (slot, part) in ids.iter_mut().zip(parts.iter()) {
            match part.parse::<u32>() {
                Ok(value) => *slot = value,
                Err(_) => return false,
            }
        }
        return ids[0] == 0 && ids[1] == 0;
    }
    false
}

fn validate_target_dir(target_dir: &str) -> Result<(), String> {
    if target_dir == TARGET_DIR {
        Ok(())
    } else {
        Err(format!(
            "Diretório alvo inesperado: '{target_dir}' (esperado '{TARGET_DIR}')."
        ))
    }
}

fn unpack_was_cancelled(err: &str, cancel_requested: bool) -> bool {
    cancel_requested || err.trim().eq_ignore_ascii_case("cancelado")
}

/// Remove segredos conhecidos e quebras de linha antes de emitir um log.
fn sanitize_log_line(line: &str, secrets: &[&str]) -> String {
    let mut ordered: Vec<&str> = secrets.iter().copied().filter(|s| !s.is_empty()).collect();
    ordered.sort_by(|a, b| b.len().cmp(&a.len()));
    let mut clean = line.to_string();
    for secret in ordered {
        if clean.contains(secret) {
            clean = clean.replace(secret, "[redacted]");
        }
    }
    log_line_safe(&clean)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_status_accepts_four_zero_ids() {
        let status = "Name:\troseus-setup-engine\nUid:\t0\t0\t0\t0\nGid:\t0\t0\t0\t0\n";
        assert!(is_root_status(status));
    }

    #[test]
    fn root_status_rejects_non_root_or_malformed() {
        assert!(!is_root_status("Uid:\t1000\t1000\t1000\t1000\n"));
        assert!(!is_root_status("Uid:\t1000\t0\t0\t0\n"));
        assert!(!is_root_status("Uid:\t0\t0\t0\n"));
        assert!(!is_root_status("Uid:\t0\t0\t0\t0\t0\n"));
        assert!(!is_root_status("Uid:\t0\t0\tx\t0\n"));
        assert!(!is_root_status("Name:\tteste\nGid:\t0\t0\t0\t0\n"));
        assert!(!is_root_status(""));
    }

    #[test]
    fn target_dir_must_be_exact() {
        assert!(validate_target_dir("/target").is_ok());
        assert!(validate_target_dir("/target/").is_err());
        assert!(validate_target_dir("/target2").is_err());
        assert!(validate_target_dir("/").is_err());
        assert!(validate_target_dir("").is_err());
    }

    #[test]
    fn log_lines_are_redacted_and_single_line() {
        let secrets = ["senha-muito-segura", "root-segredo"];
        let out = sanitize_log_line(
            "usando senha-muito-segura e root-segredo\npronto",
            &secrets,
        );
        assert_eq!(out, "usando [redacted] e [redacted]pronto");
        assert_eq!(sanitize_log_line("linha normal", &secrets), "linha normal");
        assert_eq!(sanitize_log_line("sem segredos aqui", &[]), "sem segredos aqui");
    }

    #[test]
    fn cancel_detection_checks_flag_and_marker() {
        assert!(unpack_was_cancelled("cancelado", false));
        assert!(unpack_was_cancelled("erro qualquer", true));
        assert!(unpack_was_cancelled("  CANCELADO ", false));
        assert!(!unpack_was_cancelled("unsquashfs falhou", false));
    }

    #[test]
    fn step_error_sets_step_message_and_detail() {
        let err = step_error("configure", "Falha curta.", "detalhe longo");
        assert_eq!(err.step.as_deref(), Some("configure"));
        assert_eq!(err.message, "Falha curta.");
        assert_eq!(err.detail.as_deref(), Some("detalhe longo"));
        assert!(err.to_string().contains("configure"));
    }

    #[test]
    fn started_steps_follow_contract_order() {
        assert_eq!(
            STARTED_STEPS.to_vec(),
            vec![
                "prepare",
                "partition",
                "filesystem",
                "unpack",
                "configure",
                "bootloader",
                "packages",
                "initramfs",
                "cleanup",
            ]
        );
    }

    #[test]
    fn emitter_redacts_log_and_emits_messages() {
        let mut received: Vec<EngineMessage> = Vec::new();
        {
            let mut emit = |msg: EngineMessage| received.push(msg);
            let mut emitter = Emitter::new(&mut emit, vec!["segredo123"]);
            emitter.started();
            emitter.step("prepare", 2, "Preparando", "Mensagem.");
            emitter.with_log(|log| log("valor segredo123 no log".to_string()));
        }
        assert!(matches!(&received[0], EngineMessage::Started { steps } if steps.len() == 9));
        assert!(matches!(
            &received[1],
            EngineMessage::Step { step, percent: 2, .. } if step == "prepare"
        ));
        match &received[2] {
            EngineMessage::Log { line } => assert_eq!(line, "valor [redacted] no log"),
            other => panic!("esperava Log, veio {:?}", other),
        }
    }
}
