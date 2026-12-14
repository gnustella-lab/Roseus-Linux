//! Protocolo NDJSON por stdio entre a UI (`roseus-setup`) e o motor
//! (`roseus-setup-engine`), conforme `docs/setup/CONTRACT.md`.
//!
//! Cada mensagem é um único objeto JSON UTF-8 em uma linha. A UI envia
//! [`UiMessage`] por stdin; o motor responde com [`EngineMessage`] por stdout.

use serde::{Deserialize, Serialize};
use setup_plan::InstallPlan;

/// Versão do protocolo de mensagens.
pub const PROTOCOL_VERSION: u32 = 1;

/// Pedido inicial de instalação enviado pela UI.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StartRequest {
    pub version: u32,
    pub plan: InstallPlan,
    pub password: String,
    pub root_password: Option<String>,
}

/// Mensagens enviadas pela UI ao motor.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiMessage {
    Start(StartRequest),
    Cancel,
}

/// Eventos enviados pelo motor à UI.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EngineMessage {
    Started { steps: Vec<String> },
    Step { step: String, title: String, percent: u8, message: String },
    Log { line: String },
    Finished { message: String },
    Error { step: Option<String>, message: String, detail: Option<String> },
}

/// Serializa uma mensagem da UI em uma linha JSON (sem quebra de linha).
pub fn encode_ui(msg: &UiMessage) -> Result<String, String> {
    serde_json::to_string(msg).map_err(|e| format!("falha ao serializar mensagem da UI: {e}"))
}

/// Interpreta uma linha JSON recebida da UI.
pub fn decode_ui(line: &str) -> Result<UiMessage, String> {
    serde_json::from_str(line.trim())
        .map_err(|e| format!("mensagem da UI inválida: {e}"))
}

/// Serializa um evento do motor em uma linha JSON (sem quebra de linha).
pub fn encode_engine(msg: &EngineMessage) -> Result<String, String> {
    serde_json::to_string(msg)
        .map_err(|e| format!("falha ao serializar mensagem do motor: {e}"))
}

/// Interpreta uma linha JSON recebida do motor.
pub fn decode_engine(line: &str) -> Result<EngineMessage, String> {
    serde_json::from_str(line.trim())
        .map_err(|e| format!("mensagem do motor inválida: {e}"))
}

/// Remove caracteres de quebra de linha (`\r` e `\n`) de uma linha de log,
/// garantindo que cada registro ocupe uma única linha.
pub fn log_line_safe(line: &str) -> String {
    line.chars().filter(|c| *c != '\r' && *c != '\n').collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use setup_plan::{
        DiskIdentity, Filesystem, Firmware, InstallMode, InstallPlan, PartitionRole,
        PartitionPlan, RootPolicy, SwapKind,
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
            partitions: vec![
                PartitionPlan {
                    role: PartitionRole::Efi,
                    device: None,
                    size_mib: Some(512),
                    filesystem: Filesystem::Ext4,
                    mount_point: Some("/boot/efi".to_string()),
                    encrypted: false,
                    lvm: false,
                    btrfs_subvolume: None,
                    format: true,
                },
                PartitionPlan {
                    role: PartitionRole::Root,
                    device: None,
                    size_mib: None,
                    filesystem: Filesystem::Ext4,
                    mount_point: Some("/".to_string()),
                    encrypted: false,
                    lvm: false,
                    btrfs_subvolume: None,
                    format: true,
                },
            ],
            alongside_resize: None,
            locale: "pt_BR.UTF-8".to_string(),
            timezone: "America/Sao_Paulo".to_string(),
            keyboard_layout: "br".to_string(),
            keyboard_variant: String::new(),
            hostname: "roseus".to_string(),
            full_name: "Usuária Teste".to_string(),
            username: "user".to_string(),
            root_policy: RootPolicy::Locked,
        }
    }

    fn sample_start() -> StartRequest {
        StartRequest {
            version: PROTOCOL_VERSION,
            plan: sample_plan(),
            password: "senha-segura".to_string(),
            root_password: None,
        }
    }

    #[test]
    fn roundtrip_ui_start() {
        let msg = UiMessage::Start(sample_start());
        let encoded = encode_ui(&msg).expect("encode start");
        let decoded = decode_ui(&encoded).expect("decode start");
        let reencoded = encode_ui(&decoded).expect("re-encode start");
        assert_eq!(encoded, reencoded);
        let value: serde_json::Value = serde_json::from_str(&encoded).unwrap();
        assert_eq!(value["type"], "start");
        assert_eq!(value["version"], 1);
        assert!(value["root_password"].is_null());
        match decoded {
            UiMessage::Start(req) => {
                assert_eq!(req.version, PROTOCOL_VERSION);
                assert_eq!(req.plan.username, "user");
                assert_eq!(req.password, "senha-segura");
            }
            other => panic!("esperava Start, veio {:?}", other),
        }
    }

    #[test]
    fn roundtrip_ui_cancel() {
        let msg = UiMessage::Cancel;
        let encoded = encode_ui(&msg).expect("encode cancel");
        assert_eq!(encoded, r#"{"type":"cancel"}"#);
        let decoded = decode_ui(&encoded).expect("decode cancel");
        assert!(matches!(decoded, UiMessage::Cancel));
    }

    #[test]
    fn roundtrip_engine_started() {
        let msg = EngineMessage::Started {
            steps: vec!["partition".to_string(), "unpack".to_string()],
        };
        let encoded = encode_engine(&msg).expect("encode started");
        let decoded = decode_engine(&encoded).expect("decode started");
        let value: serde_json::Value = serde_json::from_str(&encoded).unwrap();
        assert_eq!(value["type"], "started");
        match decoded {
            EngineMessage::Started { steps } => {
                assert_eq!(steps, vec!["partition".to_string(), "unpack".to_string()]);
            }
            other => panic!("esperava Started, veio {:?}", other),
        }
    }

    #[test]
    fn roundtrip_engine_step() {
        let msg = EngineMessage::Step {
            step: "unpack".to_string(),
            title: "Copiando o sistema".to_string(),
            percent: 42,
            message: "Extraindo a imagem squashfs".to_string(),
        };
        let encoded = encode_engine(&msg).expect("encode step");
        let decoded = decode_engine(&encoded).expect("decode step");
        let value: serde_json::Value = serde_json::from_str(&encoded).unwrap();
        assert_eq!(value["type"], "step");
        match decoded {
            EngineMessage::Step { step, title, percent, message } => {
                assert_eq!(step, "unpack");
                assert_eq!(title, "Copiando o sistema");
                assert_eq!(percent, 42);
                assert_eq!(message, "Extraindo a imagem squashfs");
            }
            other => panic!("esperava Step, veio {:?}", other),
        }
    }

    #[test]
    fn roundtrip_engine_log() {
        let msg = EngineMessage::Log { line: "mkfs.ext4 /dev/sda2".to_string() };
        let encoded = encode_engine(&msg).expect("encode log");
        let decoded = decode_engine(&encoded).expect("decode log");
        let value: serde_json::Value = serde_json::from_str(&encoded).unwrap();
        assert_eq!(value["type"], "log");
        match decoded {
            EngineMessage::Log { line } => assert_eq!(line, "mkfs.ext4 /dev/sda2"),
            other => panic!("esperava Log, veio {:?}", other),
        }
    }

    #[test]
    fn roundtrip_engine_finished() {
        let msg = EngineMessage::Finished { message: "Instalação concluída".to_string() };
        let encoded = encode_engine(&msg).expect("encode finished");
        let decoded = decode_engine(&encoded).expect("decode finished");
        let value: serde_json::Value = serde_json::from_str(&encoded).unwrap();
        assert_eq!(value["type"], "finished");
        match decoded {
            EngineMessage::Finished { message } => assert_eq!(message, "Instalação concluída"),
            other => panic!("esperava Finished, veio {:?}", other),
        }
    }

    #[test]
    fn roundtrip_engine_error() {
        let msg = EngineMessage::Error {
            step: Some("unpack".to_string()),
            message: "Falha ao extrair a imagem".to_string(),
            detail: Some("unsquashfs retornou 1".to_string()),
        };
        let encoded = encode_engine(&msg).expect("encode error");
        let decoded = decode_engine(&encoded).expect("decode error");
        let value: serde_json::Value = serde_json::from_str(&encoded).unwrap();
        assert_eq!(value["type"], "error");
        match decoded {
            EngineMessage::Error { step, message, detail } => {
                assert_eq!(step.as_deref(), Some("unpack"));
                assert_eq!(message, "Falha ao extrair a imagem");
                assert_eq!(detail.as_deref(), Some("unsquashfs retornou 1"));
            }
            other => panic!("esperava Error, veio {:?}", other),
        }

        let bare = EngineMessage::Error { step: None, message: "erro".to_string(), detail: None };
        let encoded_bare = encode_engine(&bare).expect("encode erro mínimo");
        let decoded_bare = decode_engine(&encoded_bare).expect("decode erro mínimo");
        match decoded_bare {
            EngineMessage::Error { step, message, detail } => {
                assert!(step.is_none());
                assert_eq!(message, "erro");
                assert!(detail.is_none());
            }
            other => panic!("esperava Error, veio {:?}", other),
        }
    }

    #[test]
    fn log_line_safe_strips_line_breaks() {
        assert_eq!(log_line_safe("linha um\r\nlinha dois\n"), "linha umlinha dois");
        assert_eq!(log_line_safe("sem quebra"), "sem quebra");
    }

    #[test]
    fn decode_rejects_invalid() {
        assert!(decode_ui("não é json").is_err());
        assert!(decode_engine(r#"{"type":"desconhecido"}"#).is_err());
    }
}
