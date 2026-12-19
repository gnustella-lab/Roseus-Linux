# Build e testes

## Pré-requisitos

O `live-build` precisa rodar em Debian. O host de desenvolvimento pode ser qualquer
sistema com Docker ou Podman.

Para build nativo, use Debian trixie com:

```sh
sudo apt install live-build debootstrap cpio apt-utils bzip2 file xorriso \
  squashfs-tools mtools dosfstools syslinux syslinux-common syslinux-utils \
  isolinux grub-common grub-pc-bin grub-efi-amd64-bin gnupg \
  debian-archive-keyring ca-certificates rsync wget python3-pil fonts-inter \
  librsvg2-bin cargo rustc pkg-config libgtk-4-dev libadwaita-1-dev
```

### Toolchain dos artefatos próprios

Cinco aplicativos da imagem são construídos no repositório, todos em Rust com
GTK4 e libadwaita. Cada um tem o seu alvo:

| Artefato | Fonte | Comando |
| --- | --- | --- |
| `roseus-welcome` (.deb) | `resources/welcome/` | `make welcome` |
| `roseus-monitor` (.deb) | `resources/monitor/` | `make monitor` |
| `roseus-disk` (.deb) | `resources/disk/` | `./scripts/build-disk-deb.sh` |
| `roseus-calculator` (.deb) | `resources/calculator/` | `make calculator` |
| `roseus-setup` (.deb) | `resources/setup/` | `make setup` |

Todos exigem `cargo`/`rustc` **1.85**, `pkg-config` e os headers de GTK4 e
libadwaita (`libgtk-4-dev`, `libadwaita-1-dev`). O `rustc` do trixie é o 1.85,
que é o piso declarado em cada `Cargo.toml` (`rust-version = "1.85"`); não é
preciso rustup. Quem preferir fixar uma toolchain exporta
`ROSEUS_WELCOME_TOOLCHAIN`, `ROSEUS_MONITOR_TOOLCHAIN`,
`ROSEUS_DISK_TOOLCHAIN` ou `ROSEUS_SETUP_TOOLCHAIN`.

**Exceção: a UI de vidro da calculadora.** O `.deb` do `roseus-calculator` traz
três binários: o launcher e a UI GTK (workspace `resources/calculator/`, no
piso 1.85) e a UI de vidro `roseus-calculator-glass`
(`resources/calculator-glass/`, `rust-glass` 0.4.0 vendorizado, edition 2024,
wgpu 30), que exige **Rust >= 1.90**. O build (`scripts/build-calculator-deb.sh`)
seleciona a toolchain da UI de vidro nesta ordem: `ROSEUS_CALCULATOR_GLASS_TOOLCHAIN`
(diretório com `cargo`/`rustc`, ex.: `/opt/rust-1.90.0/bin`, ou `+1.90.0` do
rustup), o `cargo` do PATH se o `rustc` já for >= 1.90, ou o rustup com 1.90.0.
Sem nenhuma delas o script falha com a instrução. O `docker/Dockerfile` e o
workflow instalam o tarball oficial pinado
(`rust-1.90.0-x86_64-unknown-linux-gnu.tar.xz`, sha256
`bff8974f2d3ee6c0e6ac926b533f65bbdd3697d2c2b925bdae5f45b9eed10a67`) em
`/opt/rust-1.90.0`; para build nativo em trixie, instale a mesma toolchain
nesse prefixo ou exporte
`ROSEUS_CALCULATOR_GLASS_TOOLCHAIN=/opt/rust-1.90.0/bin` antes de
`make calculator`. A imagem final não leva a toolchain: só o binário linkado.
O `.deb` da calculadora passa a declarar `libvulkan1` e `mesa-vulkan-drivers`
em `Depends`; sem GPU Vulkan/DX12/Metal utilizável o launcher cai na UI GTK,
e `ROSEUS_CALCULATOR_UI=gtk` ou `--ui=gtk` forçam o fallback. Detalhes em
`resources/calculator/README.md`, `resources/calculator-glass/README.md` e
`docs/RUST-MIGRATION.md`.

As dependências estão fixadas no `Cargo.lock` de cada app — gtk4 0.10.3 com a
feature `v4_10` e libadwaita 0.8.1 com `v1_4` — e o build usa
`cargo build --release --locked` quando o lock está versionado (o workspace
`resources/setup/` gera e versiona o próprio `Cargo.lock`). Sem o `--locked`,
o cargo pode resolver uma versão de crate diferente da que foi validada, e aí o
build local passa enquanto o da release quebra. Os `.deb` saem em
`overlay/packages.chroot/` com a versão do `VERSION` — a calculadora leva epoch
`1:`, porque o repositório já publicou uma 51.1.0 e o apt recusaria a versão
nova sem ele; o instalador não usa epoch.

Compile com `CARGO_BUILD_JOBS=2` em máquina de 2 núcleos — o build do GTK4
consome memória e o paralelismo padrão do cargo estoura a RAM antes de terminar.

A versão é única: `VERSION` carimba os `.deb` e os `Cargo.toml` dos cinco apps
acompanham o mesmo número. Não existe versão paralela de aplicativo.

`scripts/build.sh` chama o build dos cinco apps sozinho quando o `.deb` está
ausente ou mais velho que a fonte em `resources/`, então o build completo não
depende de você lembrar do `make welcome` ou do `make setup`. O `make config`
**não** faz isso de propósito: compilar Rust leva minutos e `make config` é o
atalho de quem só quer rodar `lb config`.

O build do instalador é detalhado em
[docs/setup/BUILDING.md](setup/BUILDING.md): `scripts/build-setup-deb.sh`
compila o workspace, valida `--version` dos binários
(`roseus-setup-engine --version` e `roseus-setup --version`) contra `VERSION`
e, no CI (`GITHUB_ACTIONS=true`), roda `cargo test --release --workspace`
antes de montar o `.deb`. O workflow prepara o `setup` junto dos demais apps
antes do `make metapackages verify`, e o `make release-check` falha se o
`.deb` do instalador faltar ou estar em outra versão.

Tema, ícones e assets de marca também são **gerados**, não desenhados à mão: os
scripts em `scripts/` leem a paleta de `scripts/gen-assets.py` — tinta
`#0e0e10`, grafite `#24262a` e rosa `#e978a0` —, escrevem os arquivos em
`overlay/includes.chroot/` e são determinísticos: rodar duas vezes produz o
mesmo byte. Se você editar um CSS ou um SVG gerado à mão, a próxima execução
sobrescreve; a mudança precisa entrar no gerador. Os tokens do design pack do
instalador seguem o mesmo princípio: edite
`resources/setup/design/tokens.json` e regenere com
`python3 scripts/gen-setup-tokens.py`.

O alvo `make theme` procura `scripts/gen-theme*.py`, `scripts/gen-icons*.py` e
`resources/icons/generate*.py` por glob e roda todos que encontrar. Se não houver
gerador nenhum e o tema já estiver versionado em
`overlay/includes.chroot/usr/share/themes/Roseus/`, ele avisa que o tema é
estático e não falha. Se não houver nem gerador nem tema, ele falha — um "ok"
falso aqui esconderia um gerador que sumiu.

## Build em container (recomendado)

```sh
./scripts/docker-build.sh
# ou
CONTAINER_ENGINE=podman ./scripts/docker-build.sh
```

O script:

1. constrói a imagem `roseus-builder` a partir de `docker/Dockerfile`;
2. copia o repositório para dentro do container, sem `.git` e sem artefatos;
3. roda `scripts/build.sh` como root;
4. copia apenas o ISO e o SHA256 para `dist/` e ajusta o dono dos arquivos.

O repositório no host é montado somente leitura, então o build não contamina a
árvore de trabalho.

## Build nativo

```sh
make assets
sudo ./scripts/build.sh
```

`lb build` exige root. O script falha com mensagem clara se for chamado sem
privilégios. Os assets são gerados como usuário comum para evitar arquivos
pertencentes ao root em `overlay/`.

Para rodar apenas a configuração:

```sh
make config
```

## Saída

```
dist/roseus-0.7.1-amd64.iso
dist/roseus-0.7.1-amd64.iso.sha256
```

O ISO é híbrido: funciona em CD/DVD, em pendrive (`dd`) e em máquina virtual.

## Build incremental e limpeza

O live-build mantém cache entre execuções em `cache/`, `chroot/` e `binary/`. Para
forçar reconstrução total:

```sh
make clean
```

Isso remove `config/`, `chroot/`, `binary/`, `cache/`, `dist/` e logs. O `overlay/`
não é tocado.

## Regerar tema, ícones e apps

Os artefatos de identidade e os apps têm ciclos próprios e não precisam de um
`lb build` para serem testados:

```sh
make theme      # roda os geradores de tema/ícones que existirem (pode ser estático)
make welcome    # compila resources/welcome e escreve o .deb
make monitor    # compila resources/monitor e escreve o .deb
./scripts/build-disk-deb.sh   # compila resources/disk e escreve o .deb
make calculator # compila resources/calculator e escreve o .deb
make setup      # compila resources/setup (UI + motor) e escreve o .deb
make assets     # wallpaper, logos e ícones da marca (gen-assets.py)
```

- **`make theme`** roda os geradores e produz (ou confirma) `index.theme`,
  `cinnamon/cinnamon.css`, `gtk-3.0/`, `gtk-4.0/`,
  `metacity-1/metacity-theme-3.xml` e `thumbnail.png` em
  `overlay/includes.chroot/usr/share/themes/Roseus/`, mais o icon theme em
  `usr/share/icons/Roseus/`. A identidade é grafite `#24262a` sobre tinta
  `#0e0e10`, com rosa `#e978a0` como acento, Inter na interface e JetBrains
  Mono em números e código. Para conferir sem instalar, aponte `XDG_DATA_DIRS`
  para `overlay/includes.chroot/usr/share` numa sessão Xephyr.
- **Builds de app** montam o `.deb` determinístico com `dpkg-deb` (mesmo padrão
  de `scripts/build-metapackages.sh`: dono root, mtime fixo,
  `SOURCE_DATE_EPOCH`). O binário precisa de GTK4 e libadwaita em tempo de
  link; sem `libgtk-4-dev` o build falha no `pkg-config`, não no Rust. O
  `roseus-setup` entrega dois binários no mesmo pacote: a UI
  `/usr/bin/roseus-setup` e o motor sem GTK
  `/usr/libexec/roseus-setup-engine`.
- **`make assets`** continua sendo o gerador da marca. Ele não toca no tema nem
  nos ícones — são scripts separados porque o tema muda com muito mais
  frequência que o wallpaper.

Para validar o tema sem gerar ISO, inicie um Cinnamon num display Xephyr e
aponte o tema pelo `gsettings`:

```sh
Xephyr :7 -screen 1024x600 -noreset &
DISPLAY=:7 dbus-run-session -- cinnamon --replace &
DISPLAY=:7 gsettings set org.cinnamon.theme name 'Roseus'
DISPLAY=:7 gsettings set org.gnome.desktop.interface gtk-theme 'Roseus'
DISPLAY=:7 gsettings set org.gnome.desktop.interface icon-theme 'Roseus'
```

Se o tema tiver erro de CSS, o Cinnamon não falha: ele ignora a folha e cai no
padrão. A prova está em `~/.xsession-errors` e no visual, não no código de saída.
Por isso a tela de teste é 1024×600: é o menor tamanho em que a UI dos apps da
distro precisa continuar inteira.

## Teste em QEMU

```sh
./scripts/test-qemu.sh
# ou um ISO específico
./scripts/test-qemu.sh /caminho/roseus.iso
```

O script usa KVM quando `/dev/kvm` está disponível, 4 GB de RAM, rede NAT e display
GTK.

No live:

- usuário `roseus`, senha `live`, sudo sem senha;
- instalador no menu de aplicativos como **Install Roseus**, ou `roseus-setup`;
- log do instalador: `/var/log/roseus-setup.log` (root, `0600`); a própria
  janela mostra o log e o detalhe técnico de cada erro. Para testar o motor sem
  interface, rode `/usr/libexec/roseus-setup-engine --probe` no live.

## Matriz de teste sugerida

| Cenário | O que validar |
| --- | --- |
| BIOS legado | boot pelo syslinux e instalação do GRUB em `/dev/sda` |
| UEFI | boot pelo GRUB EFI e entrada `Roseus` no firmware |
| Disco inteiro (ext4) | instalação, reboot e login no Cinnamon |
| Btrfs | subvolumes `@`, `@home`, `@cache`, `@log` e swap |
| LUKS | senha na inicialização e boot do sistema cifrado |
| Particionamento manual | escolha de partições existentes para raiz/EFI; dados preservados quando a partição não é formatada |
| pt_BR/ABNT2 | locale, teclado e fuso no instalado |
| Wi-Fi | firmware carregado e conexão pelo NetworkManager |
| Áudio | PipeWire/WirePlumber e `pavucontrol` |
| Containers | `docker run hello-world` e `podman run hello-world` |
| Virtualização | `virt-manager` e rede libvirt `default` |
| Boas-vindas no live | `roseus-welcome` abre sozinho na sessão live; drivers listam hardware real; nenhum pedido de senha ao abrir |
| Boas-vindas no instalado | depois de instalar e logar, `roseus-welcome` **não** abre sozinho; continua no menu e nos favoritos |
| Monitor e disco | `roseus-monitor` lista processos e encerra um deles; `roseus-disk` bate com o `du -sb` numa pasta de teste |
| Calculadora | `roseus-calculator` faz uma conta encadeada e a janela "Sobre" mostra 0.7.1 |
| Tema aplicado | após instalar, `gsettings get org.cinnamon.theme name` devolve `'Roseus'`; janelas Nemo/terminal com a decoração e as cores da distro |
| Ícones aplicados | `gsettings get org.gnome.desktop.interface icon-theme` devolve `'Roseus'`; menu, pastas e applets sem ícone quebrado |
| Loja com Flathub | `gnome-software` abre com o Flathub listado em "Fontes"; `flatpak remote-list --system` mostra `flathub` |
| Instalador `roseus-setup` | janela em 1024×600 nos temas claro/escuro e idiomas pt_BR/en_US; fluxo até o fim; aviso de Secure Boot no resumo UEFI; motor via `pkexec` e log em `/var/log/roseus-setup.log` sem senhas |

## Problemas comuns

**Pacote não encontrado durante o `lb build`**
Confira o nome no Debian trixie e se o componente correto está habilitado. Firmware
não-livre exige `non-free-firmware` em `--archive-areas`.

**O instalador Roseus (`roseus-setup`) não abre**
Rode `roseus-setup` num terminal do live para ver o erro de inicialização. Para
isolar o motor da interface, teste `/usr/libexec/roseus-setup-engine --version`
e `--probe`. Se o diálogo de autenticação do `pkexec` não aparecer, confira o
agente polkit da sessão live; a UI trata a recusa/falha como erro e não inicia o
motor.

**O motor falha ao descompactar o sistema (`unpack`)**
Verifique se o squashfs está em `/run/live/medium/live/filesystem.squashfs` (ou
no caminho retornado por `/usr/libexec/roseus-setup-engine --probe`). Em builds
antigos do live-boot o caminho era `/lib/live/mount/medium/...`. O erro aparece
na tela com o detalhe técnico e em `/var/log/roseus-setup.log`.

**Sem sessão gráfica**
Verifique `slick-greeter` e `lightdm` instalados e os logs
`/var/log/lightdm/lightdm.log` e `~/.xsession-errors`. A sessão configurada é
`cinnamon`.

**Wi-Fi não aparece**
Confirme `firmware-iwlwifi`, `firmware-realtek` ou `firmware-atheros` na lista de
firmware e se o módulo foi carregado com `dmesg`.

**O tema Roseus não aparece em cinnamon-settings**
Confira se `overlay/includes.chroot/usr/share/themes/Roseus/index.theme` existe e
se `GtkTheme`/`MetacityTheme`/`IconTheme` valem `Roseus`. Sem
`metacity-1/metacity-theme-3.xml` o Cinnamon aceita o tema na lista mas cai para o
padrão na decoração de janela — a lista de temas não prova nada, olhe a janela.
Erro de sintaxe no `cinnamon.css` também é silencioso: aparece em
`~/.xsession-errors`.

**O icon theme abre com ícones em branco**
Falta o `Inherits=Adwaita,hicolor` no `index.theme`, ou o cache não foi
reconstruído: rode `gtk-update-icon-cache -f -t /usr/share/icons/Roseus`. O hook
`9950` faz isso no build; instalar o `.deb` à mão depende do `postinst`.

**`roseus-welcome` não abre no live**
Veja se `/etc/xdg/autostart/roseus-welcome.desktop` existe na imagem e se
`OnlyShowIn=X-Cinnamon;` casa com a sessão. O app não roda fora do Cinnamon por
desenho; para testar manualmente, execute `roseus-welcome` num terminal do live.

**`roseus-welcome` reaparece no sistema instalado**
O módulo `cleanup` do `roseus-setup-engine` precisa manter
`etc/xdg/autostart/roseus-welcome.desktop` na lista de arquivos obsoletos
removidos do target. Se essa entrada saiu, a janela volta a cada login — o pacote
continua instalado de propósito, mas o gatilho não.

**O `roseus-setup` reclama que o motor não foi encontrado**
Confira se o pacote `roseus-setup` está instalado na imagem
(`/usr/bin/roseus-setup` e `/usr/libexec/roseus-setup-engine`). Em
desenvolvimento, `ROSEUS_SETUP_ENGINE` pode apontar para o binário compilado em
`resources/setup/target/release/`. Se o `pkexec` estiver instalado fora do
caminho esperado, a UI mostra a falha de forma explícita.

**Falha do instalador em partição, LUKS, LVM ou GRUB**
Leia a etapa indicada na tela de erro (`partition`, `filesystem`, `unpack`,
`configure`, `bootloader`, `packages`, `initramfs`, `cleanup`) e o detalhe
técnico; o log completo fica em `/var/log/roseus-setup.log`, que nunca deve
conter senhas. Para reproduzir sem interface, chame o motor com um plano válido
via JSON em `--stdio` (ele exige root e revalida o plano).

**Build de app falha no `pkg-config`**
Instale `libgtk-4-dev` e `libadwaita-1-dev`, ou aponte `PKG_CONFIG_PATH` para um
sysroot do trixie. O erro cita `gtk4` ou `libadwaita-1`, não Rust — o código
compila, falta o `.pc` do sistema.

**O `cargo` tenta baixar crates mesmo com `--locked`**
O `Cargo.lock` versionado é a referência. Se o build acusar que o lock precisa
mudar, alguém editou um `Cargo.toml` sem regerar o lock; rode
`cargo update --workspace` no app e versione o `Cargo.lock` junto.

**O verify reprova a versão de um app**
O `.deb` carrega `usr/share/roseus-<app>/version` com a versão que o binário
realmente compilou. Se ela divergir do `VERSION`, regenere o `.deb` — o rótulo do
`control` não basta, porque o perfil release usa `strip` e a string de versão
sai do ELF.

**A loja não lista o Flathub**
Confira `/etc/flatpak/remotes.d/flathub.flatpakrepo` na imagem e se o hook `9940`
rodou (`flatpak remote-list --system`). O `gnome-software` só mostra a fonte se o
remote estiver registrado; um remote `--user` não serve para o primeiro boot,
porque ainda não existe usuário quando o hook roda.

**ISO não inicia em UEFI**
Confirme que o build incluiu `grub-efi` e que o host do build tem
`grub-efi-amd64-bin`. Com Secure Boot, use a cadeia assinada da Debian.

## Verificação estática

```sh
make verify
```

Valida existência dos assets, sintaxe dos scripts, listas de pacotes não vazias,
a versão declarada dentro dos `.deb` e as checagens do instalador
(`scripts/checks/setup.sh`: workspace, pacote, desktop, ícone, tema e ausência
de hex solto na UI).
