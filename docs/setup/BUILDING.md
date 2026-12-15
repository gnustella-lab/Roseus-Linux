# Compilando e empacotando o instalador Roseus

O instalador próprio da Roseus vive em `resources/setup/` como um workspace
Cargo com seis crates. O pacote Debian entregue à imagem é `roseus-setup` e
contém a interface (`/usr/bin/roseus-setup`) e o motor privilegiado
(`/usr/libexec/roseus-setup-engine`).

## Workspace

```
resources/setup/
├── Cargo.toml          # workspace; seis membros, perfil release comum
├── Cargo.lock          # versionado quando existir; o CI valida/gera
├── crates/
│   ├── setup-plan/     # tipos e validação pura do InstallPlan
│   ├── setup-ipc/      # protocolo NDJSON por stdio
│   ├── setup-i18n/     # catálogo pt_BR/en_US
│   ├── setup-ui-kit/   # tema e widgets GTK4/libadwaita
│   ├── setup-engine/   # binário roseus-setup-engine (sem GTK)
│   └── setup-ui/       # binário roseus-setup (GTK4/libadwaita)
├── design/             # tokens.json/tokens.css, ícones Lucide e licenças
└── data/
    ├── install-roseus.desktop
    └── roseus-setup.svg
```

O workspace está implementado: `setup-engine` é o motor privilegiado sem GTK
(`roseus-setup-engine`) e `setup-ui` é a aplicação GTK4/libadwaita
(`roseus-setup`); `setup-plan`, `setup-ipc`, `setup-i18n` e `setup-ui-kit`
concentram plano/validação, protocolo NDJSON, catálogo pt_BR/en_US e tema/widgets.
Todos os Cargo.toml declaram `edition = "2021"`, `rust-version = "1.85"` e a
versão atual de `VERSION` (0.7.0).

## Pré-requisitos de build

No host Debian 13 (trixie), com o rustc 1.85.1 do apt:

```
cargo rustc build-essential pkg-config libgtk-4-dev libadwaita-1-dev
```

O script também usa `dpkg-deb`, `gzip` e `sha256sum` (pacote `dpkg` e
`coreutils`, já presentes em qualquer host Debian). A UI (`setup-ui`) e o kit
(`setup-ui-kit`) precisam de GTK4 e libadwaita em tempo de compilação e link; o
motor e os crates de lógica não dependem de GTK.

## Build e pacote

```sh
./scripts/build-setup-deb.sh              # compila o workspace e grava o .deb
./scripts/build-setup-deb.sh --skip-build # reaproveita os binários compilados
./scripts/build-setup-deb.sh --check      # valida o .deb já existente
./scripts/build-setup-deb.sh --help       # mostra as opções
make setup                                # atalho para ./scripts/build-setup-deb.sh
```

O destino padrão é `overlay/packages.chroot/roseus-setup_${VERSION}_amd64.deb`.
Antes de gravar, o script remove qualquer `.deb` antigo do mesmo pacote.

Variáveis aceitas:

| Variável | Efeito |
|---|---|
| `ROSEUS_SETUP_SRC` | árvore do workspace (padrão `resources/setup`) |
| `BUILD_SETUP_DEST` | diretório de saída (padrão `overlay/packages.chroot`) |
| `ROSEUS_SETUP_TARGET_DIR` | define `CARGO_TARGET_DIR` (padrão `resources/setup/target`) |
| `ROSEUS_SETUP_TOOLCHAIN` | toolchain opcional do rustup (ex.: `+1.85.1`) |
| `CARGO_BUILD_JOBS` | paralelismo do cargo (padrão 2, para caber na RAM do runner) |
| `SOURCE_DATE_EPOCH` | epoch das entradas do pacote (padrão `1577836800`) |
| `GITHUB_ACTIONS` | quando `true`, roda `cargo test --release --workspace` antes de empacotar |

Se `resources/setup/Cargo.lock` existir, o build e os testes usam
`--locked`; se ainda não existir, rodam sem `--locked` (o lock é gerado na
primeira compilação e deve ser versionado). O script valida
`roseus-setup-engine --version` e `roseus-setup --version` contra `VERSION`
antes de montar o pacote.

## Conteúdo do .deb

- `/usr/bin/roseus-setup` — interface;
- `/usr/libexec/roseus-setup-engine` — motor privilegiado;
- `/usr/share/applications/install-roseus.desktop` — atalho (`Exec=roseus-setup`,
  `Icon=roseus-setup`);
- `/usr/share/icons/hicolor/scalable/apps/roseus-setup.svg` — ícone;
- `/usr/share/roseus-setup/version` — marcador legível da versão;
- `/usr/share/doc/roseus-setup/` — copyright e changelog.

O campo `Depends` lista as bibliotecas de runtime GTK4/libadwaita/GLib e as
ferramentas de disco, criptografia, LVM, squashfs, boot e rede exigidas pelo
motor. O `postinst` atualiza o cache de aplicativos
(`update-desktop-database`) e o cache de ícones (`gtk-update-icon-cache`)
quando essas ferramentas existem.

O `.deb` é determinístico: `SOURCE_DATE_EPOCH` fixo, dono root, `mtime` fixo
em todas as entradas, `changelog.Debian.gz` com `gzip -9n` e data fixa. Com
os mesmos binários, duas execuções produzem o mesmo SHA-256.

## Integração com o build da distro

- `Makefile`: alvo `setup`, incluído em `release-check` (junto da checagem do
  `.deb`).
- `scripts/build.sh`: o loop de apps prepara `setup` junto de `welcome`,
  `calculator`, `monitor` e `disk` antes de `auto/config` e `lb build`.
- `scripts/build-disk-deb.sh`: no bloco final com `GITHUB_ACTIONS=true`,
  chama `./scripts/build-setup-deb.sh` (que roda
  `cargo test --release --workspace`) antes de `make metapackages verify`.
- `resources/metapackages/roseus-installer/recommends`: lista
  `roseus-setup` e os pacotes `live-*` (sem `calamares`); o motor remove
  esses pacotes do alvo por allowlist, sem `autoremove`.
- `overlay/includes.chroot/usr/share/applications/install-roseus.desktop`:
  a duplicata do overlay foi removida; o atalho (`Exec=roseus-setup`,
  `Icon=roseus-setup`) vem do pacote `roseus-setup`.
- `scripts/verify.sh` / `scripts/checks/setup.sh`: validam o workspace, o
  `.deb`, o desktop, o ícone, o marcador de versão e a ausência de hex solto
  na UI.

O Calamares foi removido do repositório, do metapacote e da imagem no cutover
(Onda 3 / T5-02). O motor ainda limpa restos de `/etc/calamares` e
`/usr/share/calamares` caso apareçam no squashfs, e o atalho do instalador é
fornecido exclusivamente pelo pacote `roseus-setup`.
