# setup-ui — aplicativo do instalador Roseus (`roseus-setup`)

Crate binário GTK4/libadwaita da Onda 1 da Equipe 4. O binário `roseus-setup`
usa o tema e os widgets de `setup-ui-kit`, o plano de `setup-plan`, o
protocolo de `setup-ipc` e os textos de `setup-i18n`.

Este esqueleto funcional centraliza o estado, o shell da janela, a ponte com o
motor e as páginas placeholder. Cada worker T4-02..09 substitui apenas o seu
arquivo em `src/pages/`; T4-10 substitui `src/engine.rs` mantendo a API.

## Estrutura

- `src/main.rs`: argumentos `--version`/`-V` e `--help`/`-h`; cria
  `adw::Application` id `org.roseus.Setup` e chama `app::build_ui`.
- `src/app.rs`: `AppContext` e shell da janela (sidebar com marca `roseus.`,
  `StepRail` com 7 etapas, separador, área de conteúdo e título da janela).
- `src/state.rs`: `AppState`, `PageId`, `InstallOutcome` e `build_plan`.
- `src/engine.rs`: ponte real de probe e instalação por `pkexec --stdio`
  (esqueleto da Onda 1; T4-10 refina e testa).
- `src/pages/mod.rs` e `src/pages/<nome>.rs`: contrato de páginas e
  placeholders substituíveis.

## `AppState`

Estado clonável (`Clone + Debug`) da sessão, com campos públicos:

- `locale` (`pt_BR` por padrão, ou `en_US`) e `target_locale`
  (`pt_BR.UTF-8` por padrão): idioma da UI e locale do sistema instalado.
- `timezone` (`America/Sao_Paulo`), `keyboard_layout` (`br`) e
  `keyboard_variant` (`abnt2`).
- `probe: Option<ProbeResult>`, `probe_error: Option<String>` e
  `selected_disk: Option<usize>` (índice em `probe.disks`).
- `mode: InstallMode` (`EraseDisk`), `filesystem: Filesystem` (`Ext4`),
  `encrypt`, `lvm`, `swap: SwapKind` (`Small`), `manual_root` e
  `manual_efi` (`Option<String>` para o modo Manual).
- `full_name`, `username`, `hostname`, `password`, `confirm_password` e
  `root_policy: RootPolicy` (`Locked`).
- `log_lines: Vec<String>`, `install_outcome: InstallOutcome` e
  `page: PageId`.

`PageId`: `Welcome`, `Locale`, `Disk`, `Advanced`, `Account`,
`Summary`, `Progress`, `Finish`.

`InstallOutcome`: `None`, `Running`, `Success(String)` e
`Failed { step, message, detail }`.

Métodos de `AppState`:

- `build_plan() -> Result<InstallPlan, String>`: exige probe e disco
  selecionado; em `EraseDisk` usa `default_erase_partitions`; em `Manual`
  valida `manual_root` (e `manual_efi` em UEFI) contra as partições do disco
  selecionado e gera apenas EFI (`format = false`, vfat, `/boot/efi`) e raiz
  (`format = true`, `/`, criptografia/LVM e subvolume `@` em btrfs);
  `Alongside` retorna erro de indisponibilidade. Preenche o restante do plano,
  chama `plan.validate()` e devolve o plano validado.
- `selected_disk_info() -> Option<&ProbeDisk>`: disco selecionado no probe.
- `effective_locale() -> &str`: `target_locale`, ou `locale` se vazio.

## `AppContext`

Clonável (`Rc` interno), entregue a cada página. Clone antes de mover para
closures de sinais GTK; não segure empréstimos de `RefCell` ao chamar
`navigate` ou `build`.

- `state() -> AppState`: cópia do estado atual.
- `update<F: FnOnce(&mut AppState)>(f: F)`: altera o estado.
- `navigate(page: PageId)`: grava `state.page`, limpa a área de conteúdo,
  reconstrói `pages::<page>::build(&ctx)`, atualiza o `StepRail` e o título
  da janela. `Advanced` usa a etapa 2 (Disco) como atual.
- `back()`: Welcome <-> Locale <-> Disk <-> Account <-> Summary; em
  `Advanced` volta para `Disk`; não faz nada em `Progress` e `Finish`.
- `window() -> adw::ApplicationWindow`: janela principal.
- `locale() -> String`: locale da UI.
- `is_pt() -> bool`: verdadeiro para português.
- `tr(key: &str) -> String`: tradução via `setup_i18n::tr`.
- `refresh_probe() -> Result<(), String>`: executa `engine::probe_system()`
  e atualiza `probe`/`probe_error`.
- `begin_install() -> Result<(), String>`: valida `state.build_plan()`,
  define `root_password` como `Some(state.password)` apenas em
  `RootPolicy::SameAsUser`, chama `engine::start_install`, guarda a alça,
  limpa `log_lines`, marca `InstallOutcome::Running` e navega para `Progress`.
- `install_events() -> Option<async_channel::Receiver<EngineEvent>>`: canal da
  instalação atual.
- `cancel_install()`: envia `UiMessage::Cancel` ao motor atual.
- `clear_install()`: descarta a alça, limpa o log e volta o resultado a
  `InstallOutcome::None`.
- `restart_system()`: executa `pkexec systemctl reboot` sem shell.
- `close_window()`: fecha a janela principal.

## Contrato de páginas

Cada módulo em `src/pages/<nome>.rs` expõe:

```rust
pub fn build(ctx: &AppContext) -> gtk::Widget
```

A página normalmente cria `setup_ui_kit::widgets::Page::new(titulo, subtitulo)`,
anexa conteúdo em `page.content()`, conecta `page.back_button()` e
`page.next_button()` usando clones de `ctx`, e devolve `page.widget().upcast()`.
Use apenas classes do kit/tema, sem hex literal, e siga
`docs/setup/UX.md` e `docs/setup/ACCESSIBILITY.md`.

### Propriedade dos arquivos

| Arquivo | Worker | Conteúdo |
| --- | --- | --- |
| `src/pages/welcome.rs` | T4-02 | Boas-vindas e requisitos |
| `src/pages/locale.rs` | T4-03 | Idioma, região, fuso e teclado |
| `src/pages/disk.rs` | T4-04 | Escolha de disco e modo |
| `src/pages/advanced.rs` | T4-05 | Sistema de arquivos, LUKS, LVM e swap |
| `src/pages/account.rs` | T4-06 | Conta, hostname e senha |
| `src/pages/summary.rs` | T4-07 | Revisão, confirmação e início |
| `src/pages/progress.rs` | T4-08 | Progresso, log e cancelamento |
| `src/pages/finish.rs` | T4-09 | Sucesso e erro |
| `src/engine.rs` | T4-10 | Implementação/testes do motor e protocolo |

## API de `engine.rs` (congelada para T4-10)

```rust
pub enum EngineEvent {
    Message(setup_ipc::EngineMessage),
    Failed(String),
}

pub struct EngineHandle { /* rx, stdin/cancel */ }

impl EngineHandle {
    pub fn events(&self) -> async_channel::Receiver<EngineEvent>;
    pub fn cancel(&self);
}

pub fn engine_binary_path() -> std::path::PathBuf;
pub fn probe_system() -> Result<setup_plan::ProbeResult, String>;
pub fn start_install(
    plan: &setup_plan::InstallPlan,
    password: &str,
    root_password: Option<&str>,
) -> Result<EngineHandle, String>;
```

`engine_binary_path` resolve `ROSEUS_SETUP_ENGINE`, depois
`/usr/libexec/roseus-setup-engine` se existir, senão `roseus-setup-engine`.
`probe_system` executa `--probe` e faz parse do JSON. `start_install` executa
`pkexec <engine> --stdio`, envia `UiMessage::Start` em uma linha JSON pelo
stdin, lê eventos do stdout em thread e devolve `EngineEvent::Message` pelo
canal `async_channel`; `cancel` envia `UiMessage::Cancel` pelo mesmo stdin.

## Validação local (sem cargo)

- `python3` para conferir balanceamento de delimitadores e ausência de hex
  literal em `src/**/*.rs`;
- `rg` para conferir imports, API congelada e contrato de páginas;
- não rode `cargo`, `make`, `lb` nem QEMU nesta máquina.
