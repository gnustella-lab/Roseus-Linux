# Contrato de implementação — instalador Roseus (`roseus-setup`)

Documento de trabalho da branch `feat/instalador-roseus`. Fonte de verdade para
os workers das ondas 0–3. Leia antes de editar.

## Decisões congeladas

- Stack: Rust 1.85, GTK4 0.10.3 (feature `v4_10`), libadwaita 0.8.1 (feature `v1_4`),
  como em `resources/disk`, `resources/welcome`, `resources/monitor`.
- Nome do pacote/binário da UI: `roseus-setup` (`/usr/bin/roseus-setup`).
- Motor: `roseus-setup-engine` (`/usr/libexec/roseus-setup-engine`).
- O metapacote `roseus-installer` NÃO muda de nome e continua sendo o pacote
  agregador. O app `roseus-setup` entra em `resources/metapackages/roseus-installer/recommends`.
- Privilégio: **fallback pkexec via stdio** (escolha de implementação; evita
  dependência zbus/D-Bus). A UI roda sem privilégio; ao clicar em instalar,
  executa `pkexec /usr/libexec/roseus-setup-engine --stdio`, envia o plano e as
  senhas por stdin (JSON em uma linha) e lê eventos JSON por stdout. Nenhuma
  senha em argv, ambiente, arquivo temporário ou log.
- Instalação offline; sem rede obrigatória. A origem é
  `/run/live/medium/live/filesystem.squashfs` (ou caminho detectado).
- Calamares permanece no repositório durante as ondas 0–2 (oculto como fallback
  de desenvolvimento) e só é removido no cutover final (Onda 3 / T5-02).
- Não editar `.github/workflows/build-iso.yml` (o login não tem permissão de
  workflow). O CI é acionado como está.
- Workers NÃO executam `git add`, `git commit`, `git push`, `git checkout`
  destrutivo ou `git reset`. O orquestrador aplica/revisa e commita.
- Workers NÃO rodam `cargo`, `make`, `lb` nem QEMU local (máquina de 3,6 GB,
  sem toolchain Rust). Validação local permitida: `python3`, `bash -n`, `sh -n`,
  leitura de arquivos, `rg`. A compilação acontece no GitHub Actions.
- Não criar scripts/targets em `/tmp` (tmpfs com ~186 MB livres). Nada de
  binários/artefatos grandes no repositório.

## Layout do workspace

```
resources/setup/
├── Cargo.toml                  # workspace (T1-08)
├── Cargo.lock                  # gerado/validado no CI; versionar quando existir
├── crates/
│   ├── setup-plan/             # T1-07: tipos do plano + validação pura
│   ├── setup-ipc/              # T1-06: protocolo stdio (depende de setup-plan)
│   ├── setup-i18n/             # T1-04: catálogo compartilhado pt_BR/en_US
│   ├── setup-ui-kit/           # T1-01 (theme) + T1-02 (widgets)
│   ├── setup-engine/           # T2: armazenamento; T3: configuração/boot/orquestração
│   └── setup-ui/               # T4: aplicativo GTK4/libadwaita
├── design/                     # snapshot tokens/ícones + licenças (T1-01)
└── data/                       # desktop, ícone, etc. (T1-08/T5-02)
```

Binários:
- `setup-engine` gera binário `roseus-setup-engine` (raiz do workspace em
  `target/release` ou `CARGO_TARGET_DIR`).
- `setup-ui` gera binário `roseus-setup`.

### Dependências permitidas

- `setup-plan`: `serde` (derive), `serde_json`, `sha2`.
- `setup-ipc`: `serde`, `serde_json`, `setup-plan = { path = "../setup-plan" }`.
- `setup-engine`: `serde`, `serde_json`, `setup-plan`, `setup-ipc`; sem GTK.
- `setup-ui`: `gtk = { package = "gtk4", version = "0.10.3", default-features = false, features = ["v4_10"] }`,
  `libadwaita = { version = "0.8.1", default-features = false, features = ["v1_4"] }`,
  `setup-plan`, `setup-ipc`, `setup-ui-kit`, `setup-i18n`, `serde`, `serde_json`, `async-channel = "2"`.
- `setup-ui-kit`: gtk4 0.10.3/libadwaita 0.8.1 (para widgets), sem crates extras.
- `setup-i18n`: sem dependências (Rust puro).
- Fixar versões exatas onde necessário para não puxar crates com MSRV > 1.85:
  `serde = "=1.0.219"`, `serde_json = "=1.0.140"`, `sha2 = "=0.10.8"` (se uma
  versão não resolver no trixie/1.85, ajustar no build script e registrar).
- `rust-version = "1.85"` em todos os Cargo.toml; `edition = "2021"`;
  versão do pacote = valor de `VERSION` (0.7.1 no momento).

## Tipos congelados — `setup-plan`

```rust
pub const PLAN_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallMode { EraseDisk, Alongside, Manual }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Firmware { Uefi, Bios }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Filesystem { Ext4, Btrfs, Xfs, F2fs, Swap, Vfat }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SwapKind { None, Small, Suspend, File }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RootPolicy { SameAsUser, Locked }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartitionRole { Efi, BiosGrub, Boot, Root, Home, Swap, Data }

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskIdentity {
    pub path: String,
    pub size_bytes: u64,
    pub model: String,
    pub serial: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartitionPlan {
    pub role: PartitionRole,
    pub device: Option<String>,      // Some = partição existente (manual/alongside); None = criar
    pub size_mib: Option<u64>,       // None = usar o restante (erase) / padrão
    pub filesystem: Filesystem,
    pub mount_point: Option<String>,
    pub encrypted: bool,             // só root
    pub lvm: bool,                   // só root; cria PV/VG/LV
    pub btrfs_subvolume: Option<String>,
    pub format: bool,                // manual: formatar a partição existente
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResizePlan {
    pub partition: String,
    pub new_size_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallPlan {
    pub version: u32,
    pub mode: InstallMode,
    pub disk: DiskIdentity,
    pub firmware: Firmware,
    pub filesystem: Filesystem,
    pub encrypt: bool,
    pub lvm: bool,
    pub swap: SwapKind,
    pub partitions: Vec<PartitionPlan>,
    pub alongside_resize: Option<ResizePlan>,
    pub locale: String,
    pub timezone: String,
    pub keyboard_layout: String,
    pub keyboard_variant: String,
    pub hostname: String,
    pub full_name: String,
    pub username: String,
    pub root_policy: RootPolicy,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbePartition {
    pub path: String,
    pub size_bytes: u64,
    pub fstype: Option<String>,
    pub mountpoint: Option<String>,
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbeDisk {
    pub path: String,
    pub size_bytes: u64,
    pub model: String,
    pub serial: String,
    pub removable: bool,
    pub transport: Option<String>,
    pub partitions: Vec<ProbePartition>,
    pub free_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbeResult {
    pub disks: Vec<ProbeDisk>,
    pub firmware: Firmware,
    pub total_ram_mib: u64,
    pub live_squashfs: Option<String>,
    pub is_live: bool,
    pub secure_boot: bool,
}
```

Funções públicas obrigatórias em `setup_plan`:
- `impl InstallPlan { pub fn canonical_json(&self) -> Result<String, String>; pub fn confirmation_hash(&self) -> String; pub fn validate(&self) -> Result<(), String>; }`
- `pub fn default_erase_partitions(firmware: Firmware, filesystem: Filesystem, encrypt: bool, lvm: bool, swap: SwapKind, total_ram_mib: u64) -> Vec<PartitionPlan>` — com `encrypt`, a swap também é cifrada
- `pub fn partition_device(disk: &str, index: u32) -> String` (ex.: `/dev/sda1`, `/dev/nvme0n1p1`).
- Validação: username `^[a-z_][a-z0-9_-]{0,31}$`, hostname RFC-ish, locale/timezone não vazios, `version == PLAN_VERSION`, disco começa com `/dev/`, UEFI exige partição EFI, modo EraseDisk não aceita `device: Some`, modos manuais exigem `device: Some` para partições existentes, soma dos tamanhos não excede o disco quando conhecida.

## Protocolo — `setup-ipc`

JSON por linha (NDJSON), UTF-8, uma mensagem por linha.

```rust
pub const PROTOCOL_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StartRequest {
    pub version: u32,
    pub plan: InstallPlan,
    pub password: String,
    pub root_password: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiMessage {
    Start(StartRequest),
    Cancel,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EngineMessage {
    Started { steps: Vec<String> },
    Step { step: String, title: String, percent: u8, message: String },
    Log { line: String },
    Finished { message: String },
    Error { step: Option<String>, message: String, detail: Option<String> },
}
```

Helperse: `read_ui_message(line: &str)`, `write_engine_message` não são obrigatórios;
serialização direta com `serde_json` é suficiente.

## Motor — CLI e módulos

```
roseus-setup-engine --version     # "roseus-setup-engine X"
roseus-setup-engine --probe       # imprime ProbeResult JSON e sai 0
roseus-setup-engine --stdio       # lê UiMessage::Start numa linha, emite EngineMessage
```

No `--stdio`, o processo roda como root via pkexec. Deve:
1. Ler a primeira linha JSON (`Start`); validar protocolo/plano.
2. Responder `Started`, depois `Step` e `Log` durante o trabalho.
3. Em sucesso: `Finished`; em falha: `Error` com mensagem curta e detalhe; sair 0 se emitiu Finished, 1 se Error.
4. Log em `/var/log/roseus-setup.log` (root, 0600), sem senhas.
5. Aceitar `Cancel` em thread leitora de stdin; marcar AtomicBool e cancelar em pontos seguros (antes de gravar partição não há cancelamento).

Módulos sugeridos (T2 e T3 preenchem; manter nomes):
- `src/main.rs`, `src/lib.rs` (T3-08/T3-09)
- `src/probe.rs` (T2-01)
- `src/planner.rs` ou reexportar `setup-plan` (T2-02)
- `src/disk.rs` (T2-03), `src/fs.rs` (T2-04/T2-05), `src/crypto.rs` (T2-06), `src/lvm.rs` (T2-07), `src/unpack.rs` (T2-08), `src/mounts.rs` (T2-09)
- `src/exec.rs`: helper `run(cmd, args, stdin: Option<&str>) -> Result<String, String>` sem shell.
- `src/configure.rs`, `src/boot.rs`, `src/packages.rs`, `src/cleanup.rs` (T3)
- `src/orchestrator.rs` (T3-08/T3-09)
- `src/tests.rs` ou `#[cfg(test)]` por módulo (T2-10/T3-10).

O engine pode chamar ferramentas do sistema já presentes em `roseus-installer`:
`lsblk`, `sgdisk`, `sfdisk`, `partprobe`, `udevadm`, `wipefs`, `mkfs.*`, `mkswap`, `swapon`,
`cryptsetup`, `pvcreate/vgcreate/lvcreate`, `mount/umount`, `blkid`, `unsquashfs`, `chroot`,
`chpasswd`, `useradd`, `locale-gen`, `update-locale`, `update-grub`, `grub-install`,
`update-initramfs`, `apt-get`, `dpkg-query`. Alvo de montagem: `/target`.

## UI — kit e aplicativo

- Janela `adw::ApplicationWindow` / `adw::Application` com application id `org.roseus.Setup`.
- Tema: T1-01 fornece `setup_ui_kit::theme::install()` e os `@define-color` listados
  no tema existente (`resources/welcome/src/theme.rs`): `ROSE, ROSE_STRONG, ROSE_SOFT,
  INK, PAPER, CREAM, BG_WINDOW, BG_CHROME, BG_CONTENT, BG_SIDEBAR, BG_CARD, BG_FIELD,
  BG_ELEVATED, BG_HOVER, BG_SELECTED, TEXT, TEXT_2, TEXT_3, TEXT_4, GREEN, AMBER, CORAL, RED`.
  Nada de hex solto fora de `theme.rs`/tokens gerados.
- T1-02 fornece widgets/classes de `setup-ui-kit`; T4 pode usar widgets do kit ou
  widgets GTK diretos com as classes CSS definidas no kit (documentar API em
  `crates/setup-ui-kit/README.md`).
- T4 usa `setup_i18n::tr(locale, key)` para strings compartilhadas e tabelas
  locais `(key, pt, en)` por página para strings específicas. Idioma inicial:
  pt_BR (padrão do live) com opção en_US.
- Fluxo mínimo: Boas-vindas → Idioma/Região/Teclado → Disco → Opções avançadas →
  Conta → Resumo/Confirmar → Instalação → Fim/Erro. Pode agrupar telas, desde que
  todas as informações e ações existam.
- A UI chama `roseus-setup-engine --probe` (caminho: `/usr/libexec/roseus-setup-engine`
  se existir, senão `roseus-setup-engine` no PATH) para dados reais dos discos.
- No resumo, exibir o que será apagado, disco, modo, criptografia, usuário,
  hostname e aviso de Secure Boot quando UEFI+secure_boot.
- O botão instalar dispara `pkexec /usr/libexec/roseus-setup-engine --stdio`
  (ou caminho de desenvolvimento configurável por `ROSEUS_SETUP_ENGINE`).
- Cancelamento: só habilitar antes do commit; durante/após partição, mostrar
  aviso e desabilitar. Em erro, mostrar mensagem, detalhe técnico e botão copiar log.
- Tamanho mínimo 1024×600; testar dark/light; não usar emoji; não usar hex solto.

## Empacotamento e integração

- `scripts/build-setup-deb.sh`: compila workspace (release, `--locked` se
  `Cargo.lock` existir; senão sem `--locked`), roda `cargo test --release` se
  `GITHUB_ACTIONS=true`, valida versão dos dois binários contra `VERSION`, monta
  `overlay/packages.chroot/roseus-setup_${VERSION}_amd64.deb` determinístico com:
  - `/usr/bin/roseus-setup`
  - `/usr/libexec/roseus-setup-engine`
  - `/usr/share/applications/install-roseus.desktop` (Exec=roseus-setup, Icon=roseus-setup)
  - `/usr/share/icons/hicolor/scalable/apps/roseus-setup.svg`
  - `/usr/share/roseus-setup/version` (marcador de versão)
  - docs/licença.
  Depends mínimo: `libc6 (>= 2.34), libglib2.0-0t64 (>= 2.80), libgtk-4-1 (>= 4.10), libadwaita-1-0 (>= 1.4), pkexec, parted, gdisk, fdisk, dosfstools, e2fsprogs, xfsprogs, btrfs-progs, f2fs-tools, ntfs-3g, cryptsetup, lvm2, mdadm, squashfs-tools, rsync, util-linux, grub-common, grub2-common, grub-pc-bin, grub-efi-amd64-bin, efibootmgr, os-prober`.
- `resources/metapackages/roseus-installer/recommends`: adicionar `roseus-setup`
  (junto de calamares até o cutover; na Onda 3 remover `calamares`).
- `overlay/includes.chroot/usr/share/applications/install-roseus.desktop`: atualizar
  `Exec=roseus-setup`, `Icon=roseus-setup`; remover duplicata na Onda 3 (o pacote
  passa a fornecer o .desktop).
- `resources/welcome/src/system.rs`: detectar `roseus-setup` primeiro e lançá-lo
  sem pkexec; manter fallback `pkexec calamares` só enquanto Calamares existir.
- Hook `scripts/build-disk-deb.sh`: quando `GITHUB_ACTIONS=true`, ao final,
  chamar `./scripts/build-setup-deb.sh` antes de `make metapackages verify`.
- `Makefile`: alvo `setup`, incluir em `release-check`; `scripts/build.sh`: loop
  de apps inclui `setup` (release simples, sem epoch).
- `scripts/verify.sh` / `scripts/checks/setup.sh`: validar .deb, versão, desktop,
  ícone, engine, tokens, ausência de hex solto e, no cutover, ausência do Calamares.
- Calamares NÃO deve ser removido do repositório antes do cutover (T5-02).

## Design pack — regras de bolso

- Cores: rosa #E978A0 é assinatura/CTA (~2%); texto sobre rosa é tinta #0E0E10;
  superfícies escuras grafite; verde conclusão, âmbar atenção, coral/vermelho perigo.
- Tipografia: Inter na UI; JetBrains Mono só em dados técnicos (disco, tamanho, log).
  Títulos com tracking negativo leve; sentence case; sem exclamações/emoji.
- Espaço base 4/8/12/16/24/32; cartões raio 10–12; janela/overlay 14–16; botões 6–8.
- Movimento curto (120–180ms), respeitar redução de movimento.
- Uma janela manda; sem dock/pill decorativos; evidência > decoração; sem lorem ipsum.
- Textos em português calmo e direto; inglês equivalente.
