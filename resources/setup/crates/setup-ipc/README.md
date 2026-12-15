# setup-ipc

Protocolo NDJSON por stdio entre a UI (`roseus-setup`) e o motor
(`roseus-setup-engine`). Fonte de verdade: `docs/setup/CONTRACT.md`.

Cada mensagem é um objeto JSON UTF-8 em uma única linha. A UI escreve
`UiMessage` no stdin do motor; o motor escreve `EngineMessage` no stdout.

## Tipos

- `PROTOCOL_VERSION: u32 = 1`
- `StartRequest { version, plan, password, root_password }`
- `UiMessage`: `{"type":"start", ...}` | `{"type":"cancel"}`
- `EngineMessage`:
  - `{"type":"started","steps":[...]}`
  - `{"type":"step","step":"...","title":"...","percent":0,"message":"..."}`
  - `{"type":"log","line":"..."}`
  - `{"type":"finished","message":"..."}`
  - `{"type":"error","step":null|"...","message":"...","detail":null|"..."}`

## Helpers

- `encode_ui(&UiMessage) -> Result<String, String>`
- `decode_ui(&str) -> Result<UiMessage, String>`
- `encode_engine(&EngineMessage) -> Result<String, String>`
- `decode_engine(&str) -> Result<EngineMessage, String>`
- `log_line_safe(&str) -> String` — remove `\r` e `\n` de linhas de log

Depende de `setup-plan` (tipos do `InstallPlan`), `serde = 1.0.219` e
`serde_json = 1.0.140`.
