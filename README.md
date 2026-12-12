<img width="150" height="150" alt="roseus-mark" src="https://github.com/gnustella-lab/Roseus-Linux/blob/main/roseus-mark.svg" />

# Roseus Linux

Uma distribuição Linux baseada no Debian trixie, com Cinnamon e uma toolchain de
desenvolvimento pronta para usar. O objetivo é simples: instalar, abrir o terminal e
programar sem passar uma tarde configurando ambiente.

**Versão:** 0.4.0 (Centifolia) · **Base:** Debian 13 trixie · **Arquitetura:** amd64

## Rust em primeiro lugar

A Roseus prioriza Rust onde há escolha. Não é uma promessa de reescrever o
desktop: é uma preferência declarada que decide o que entra na imagem e em que
linguagem os apps da distro são escritos.

- **Toolchain pronta na imagem:** `rustc` e `cargo` 1.85 vêm instalados, junto
  de GCC/Clang/LLVM, para quem quer comparar ou portar código.
- **Aplicativos próprios em Rust:** os três utilitários da distro —
  `roseus-welcome`, `roseus-monitor` e `roseus-disk` — são Rust com GTK4 e
  libadwaita, e a calculadora padrão (Roseus Calculator) também é Rust. A fonte
  dos quatro vive neste repositório, em `resources/`.
- **Build travado:** cada app declara `rust-version = "1.85"` e versiona o
  `Cargo.lock`; os scripts compilam com `cargo build --release --locked`, sobre
  gtk4 0.10.3 (feature `v4_10`) e libadwaita 0.8.1 (feature `v1_4`). É o que
  evita que o build local e o da release resolvam árvores diferentes.
- **Versão única:** `VERSION` é a fonte da verdade. Os `Cargo.toml` dos quatro
  apps, os `.deb` e os metapacotes acompanham o mesmo número — não existe
  versão paralela de aplicativo para dessincronizar.
- **Escolha de apps de terceiros:** quando existe um cliente nativo em Rust que
  cobre o caso de uso, ele tem precedência sobre o equivalente em C++ ou
  Electron. É o motivo de o Flectar Mail ocupar o lugar do Thunderbird.

Portar um app para Rust não é objetivo em si. O critério é o resultado: menos
memória em repouso, abertura instantânea e menos superfície de ataque — coisas
que a stack Rust entrega de forma mensurável.

## O que vem na imagem

- Debian trixie com kernel 6.12, firmware não-livre e microcode (Intel/AMD).
- Cinnamon + LightDM (slick-greeter) com identidade visual própria: grafite
  `#24262a` sobre tinta `#0e0e10`, rosa `#e978a0`, tipografia Inter e
  JetBrains Mono e o wordmark `r` em rosa, sem ponto. O tema `Roseus`
  (Cinnamon, GTK 3, GTK 4 e decoração de janela) e o icon theme `Roseus` são
  aplicados por dconf.
- **`roseus-welcome`**, app de boas-vindas em Rust/GTK4 que abre sozinho na
  sessão live: início, drivers detectados, atalhos, o que já vem instalado e
  links da distro. No sistema instalado ele fica no menu e nos favoritos, sem
  reabrir a cada login.
- **`roseus-monitor`** no lugar do `gnome-system-monitor`: CPU por núcleo,
  memória e swap, rede, discos e lista de processos com busca e encerrar.
- **`roseus-disk`** no lugar do `baobab`: ocupação de cada disco montado e as
  maiores pastas e arquivos da pasta escolhida, com varredura cancelável.
- **Roseus Calculator** como calculadora padrão (substitui o gnome-calculator),
  com a fonte em `resources/calculator/`.
- **Flatpak com Flathub registrado no sistema** e `gnome-software` na imagem: a
  loja abre com o Flathub listado e instala aplicativos sem `apt`.
- Calamares como instalador gráfico, com branding Roseus e slideshow das telas
  do sistema.
- Helium como navegador padrão, além de Flectar Mail, LibreOffice, VLC e mpv.
- Flectar Mail como cliente de email padrão (`mailto:`), escrito em Rust com UI
  Slint e renderização de HTML própria (Blitz), sem WebView. No lugar do
  Thunderbird, que não faz parte da imagem.
- Três metapacotes agregam as listas: `roseus-desktop`, `roseus-dev` e
  `roseus-installer`. São gerados por `scripts/build-metapackages.sh` a partir de
  `resources/metapackages/` e instalados pelo repositório local do live-build.
- Toolchain: GCC/Clang/LLVM, Python, Node.js, Go, Rust 1.85, Java, CMake/Meson,
  Docker, Podman, Buildah, Skopeo, QEMU e libvirt.
- Ferramentas de terminal: git, neovim, tmux, ripgrep, fd, fzf, btop, jq e afins.
- Repositório APT próprio, assinado, em `https://roseus.stella404.tech/apt`.
  Um `apt upgrade` no sistema instalado recebe as atualizações da distro sem
  reinstalar a ISO. Publicado pelo mantenedor com `./scripts/repo-publish.sh`.
- pt_BR, teclado ABNT2 e fuso America/Sao_Paulo por padrão.
- ISO híbrida: inicia em BIOS e UEFI, inclusive a partir de pendrive.

## Instalar pelo repositório

Em uma Roseus já instalada, o repositório está configurado e assinado. Para
adicioná-lo a outro sistema Debian:

```sh
sudo install -d -m 755 /etc/apt/keyrings
sudo curl -fsSL https://roseus.stella404.tech/apt/roseus-archive-keyring.gpg \
  -o /etc/apt/keyrings/roseus-archive-keyring.gpg

echo 'deb [arch=amd64 signed-by=/etc/apt/keyrings/roseus-archive-keyring.gpg] https://roseus.stella404.tech/apt roseus main' \
  | sudo tee /etc/apt/sources.list.d/roseus.list

sudo apt update && sudo apt install roseus-desktop
```

Confira a impressão digital antes de confiar — o `curl` da chave é o único passo
sem assinatura:

```sh
gpg --show-keys --with-fingerprint /etc/apt/keyrings/roseus-archive-keyring.gpg
# 5905 9ED0 B143 1161 7C52 D9BD 93C7 0133 829D D6B8
```

## Estrutura

```
.
├── auto/config              configura o live-build e aplica o overlay
├── VERSION / CODENAME       versão e codinome da distro (fonte da verdade)
├── Makefile                 atalhos de build, verificação e teste
├── docker/Dockerfile        ambiente Debian trixie para build reproduzível
├── apt/
│   ├── conf/distributions.in  template do repositório (o gerado é ignorado)
│   └── hooks/sign.sh        assina e acrescenta by-hash e Valid-Until
├── resources/
│   ├── welcome/             fonte do roseus-welcome (workspace cargo, Rust/GTK4)
│   ├── monitor/             fonte do roseus-monitor (workspace cargo, Rust/GTK4)
│   ├── disk/                fonte do roseus-disk (workspace cargo, Rust/GTK4)
│   ├── calculator/          fonte do Roseus Calculator (cargo, Rust/GTK4)
│   └── metapackages/        listas que geram roseus-desktop/dev/installer
├── scripts/
│   ├── build.sh             gera metapacotes e .debs, roda lb build, empacota o ISO
│   ├── build-metapackages.sh  gera os três metapacotes (determinístico)
│   ├── build-welcome-deb.sh   compila o roseus-welcome e gera o .deb
│   ├── build-monitor-deb.sh   compila o roseus-monitor e gera o .deb
│   ├── build-disk-deb.sh      compila o roseus-disk e gera o .deb
│   ├── build-calculator-deb.sh  compila resources/calculator e gera o .deb
│   ├── gen-slideshow.py     monta o slideshow do Calamares a partir das capturas
│   ├── repo-publish.sh      publica e assina o repositório em docs/apt/
│   ├── fetch-flectar-mail.sh  baixa o .deb do Flectar (release ou CI)
│   ├── make-zsync.sh        gera .zsync de um arquivo, se zsyncmake existir
│   ├── docker-build.sh      build completo dentro de container
│   ├── gen-assets.py        gera wallpaper, logos e imagens do Calamares
│   ├── test-qemu.sh         inicializa o ISO no QEMU
│   ├── checks/              fragmentos de verificação por área
│   └── verify.sh            valida scripts, assets, chaves e YAML
├── overlay/
│   ├── package-lists/       listas por domínio (as três primeiras delegam
│   │                        aos metapacotes)
│   ├── packages.chroot/     .deb locais: welcome, monitor, disk, calculator,
│   │                        Flectar e metapacotes
│   ├── archives/            repositórios externos (Helium, Roseus)
│   ├── hooks/normal/        hooks executados no chroot
│   └── includes.chroot/     arquivos copiados para o rootfs
│       ├── etc/calamares/   settings e módulos do instalador
│       ├── etc/flatpak/     flathub.flatpakrepo (remote de sistema)
│       ├── etc/lightdm/     autologin/sessão e greeter
│       ├── etc/dconf/       tema, ícones e wallpaper padrão do Cinnamon
│       └── usr/share/
│           ├── themes/Roseus/   tema Cinnamon/GTK/metacity
│           ├── icons/Roseus/    icon theme da distro
│           ├── backgrounds/roseus/  wallpaper padrão
│           └── calamares/branding/roseus/  marca, imagens e slideshow
└── docs/                    site (GitHub Pages), arquitetura e roadmap
    └── apt/                 repositório APT publicado e assinado
```

O diretório `config/` é gerado pelo `lb config` e está no `.gitignore`. A fonte da
verdade é `overlay/`; assim um `lb clean --all` nunca apaga a customização da distro.
Os metapacotes e o `docs/apt/` também são gerados, mas o segundo é versionado
porque é o que o Pages publica.

## Build

O caminho recomendado é container, porque `live-build` precisa rodar em Debian:

```sh
./scripts/docker-build.sh
```

Isso gera:

```
dist/roseus-0.4.0-amd64.iso
dist/roseus-0.4.0-amd64.iso.sha256
dist/roseus-0.4.0-amd64.iso.zsync   (se zsyncmake estiver instalado)
```

No host é preciso ter Docker ou Podman. O script aceita `CONTAINER_ENGINE=podman`.

Build nativo em um Debian trixie:

```sh
sudo apt install live-build debootstrap cpio apt-utils bzip2 file xorriso \
  squashfs-tools mtools dosfstools syslinux syslinux-common syslinux-utils \
  isolinux grub-common grub-pc-bin grub-efi-amd64-bin gnupg \
  debian-archive-keyring ca-certificates rsync zsync \
  cargo rustc pkg-config libgtk-4-dev libadwaita-1-dev
make assets
sudo ./scripts/build.sh
```

O `rustc` do trixie é o 1.85, que é exatamente o piso declarado pelos apps: não
é preciso rustup nem uma toolchain paralela. Para fixar uma toolchain do
rustup, os scripts de welcome, monitor e disk aceitam `ROSEUS_<APP>_TOOLCHAIN`.

## Testar

```sh
./scripts/test-qemu.sh
```

No sistema live:

- usuário: `roseus`
- senha: `live`
- `sudo` sem senha
- instalador: menu de aplicativos → **Install Roseus**, ou `pkexec calamares`

Para depurar o instalador, abra um terminal e rode `pkexec calamares -d`; o log fica
em `/var/log/calamares.log`.

## Comandos

| Comando | O que faz |
| --- | --- |
| `make assets` | Regenera wallpaper, logos e imagens do instalador |
| `make welcome` | Compila o `roseus-welcome` e gera o `.deb` da imagem |
| `make monitor` | Compila o `roseus-monitor` e gera o `.deb` da imagem |
| `./scripts/build-disk-deb.sh` | Compila o `roseus-disk` e gera o `.deb` da imagem |
| `make theme` | Roda os geradores de tema e ícones que existirem em `scripts/` |
| `make metapackages` | Gera os três metapacotes em `overlay/packages.chroot/` |
| `make calculator` | Compila `resources/calculator` e gera o `.deb` da imagem |
| `make flectar` | Baixa o `.deb` do Flectar Mail (release ou artefato do CI) |
| `make config` | Gera os metapacotes, roda `lb config` e aplica o overlay |
| `make build` | Gera o ISO (precisa de root) |
| `make verify` | Valida scripts, assets, metapacotes, chaves e YAML |
| `make release-check` | Roda `verify` e os builds de `.deb`, sem publicar nada |
| `make test` | Inicializa o ISO existente no QEMU |
| `make clean` | Remove artefatos de build |

Todos os builds de app usam `cargo build --release --locked`: o `Cargo.lock` é
versionado, então a resolução de crates não muda entre máquinas.

O `make release-check` é o último passo antes de taguear: ele confere que a
seção `[VERSION]` existe no `CHANGELOG` (o workflow extrai as notas dela), que
o welcome e os metapacotes estão na versão do `VERSION`, que a calculadora e o
Flectar estão presentes e que as listas e chaves existem. Não usa rede, GPG nem
`lb build`.

Publicar o repositório (fora do `make`, porque exige a chave GPG):

```sh
sudo apt install reprepro
export GNUPGHOME="$HOME/.gnupg-roseus-archive"
export ROSEUS_SIGN_KEY=<fingerprint>
./scripts/repo-publish.sh
```

O `reprepro` só é necessário para publicar o repositório: gerar a ISO não
depende dele.

## Customização rápida

- **Pacotes do desktop, do dev ou do sistema live:** edite
  `resources/metapackages/roseus-{desktop,dev,installer}/packages` e rode
  `make metapackages`. As listas em `overlay/package-lists/` só instalam o
  metapacote correspondente; `./scripts/build-metapackages.sh --audit-lists`
  acusa divergência entre os dois.
- **Firmware e aplicativos:** esses dois não têm metapacote; adicione em
  `overlay/package-lists/30-roseus-firmware.list.chroot` ou `40-roseus-apps`.
- **Arquivos:** coloque no caminho correspondente em `overlay/includes.chroot/`.
- **Scripts de build:** use `overlay/hooks/normal/*.hook.chroot`. Não rode
  `update-desktop-database`: o `desktop-file-utils` já tem trigger dpkg para o
  cache de aplicativos, e o `verify.sh` reprova hook que faça isso.
- **Instalador:** `overlay/includes.chroot/etc/calamares/`.
- **Tema e ícones:** o tema vive em
  `overlay/includes.chroot/usr/share/themes/Roseus/` e o icon theme em
  `overlay/includes.chroot/usr/share/icons/Roseus/`. Ambos derivam da paleta de
  `scripts/gen-assets.py` — tinta, grafite e rosa. Trocar a cor da distro é
  editar a paleta e regerar (veja [docs/CUSTOMIZING.md](docs/CUSTOMIZING.md)).
- **Boas-vindas:** as páginas do `roseus-welcome` ficam em
  `resources/welcome/`. O autostart só existe no live; o Calamares o remove no
  sistema instalado.
- **Apps próprios:** o código de cada um fica em `resources/<app>/`; a UI fala
  pt-BR e foi desenhada para funcionar a partir de 1024 × 600.
- **Marca:** o wordmark é o `r` em rosa `#e978a0`, sem ponto, ao lado de
  "Roseus Linux" em Inter. Edite `scripts/gen-assets.py` e `branding.desc.in`,
  depois `make assets`.
- **Versão:** altere `VERSION` e `CODENAME`; o build propaga para os-release,
  Calamares, versão dos metapacotes e dos `.deb`, e os `Cargo.toml` dos apps
  acompanham o mesmo número. Depois de bumpar, publique o repositório **antes**
  de anunciar a release: o apt não rebaixa, então um repo atrasado deixa o
  sistema instalado sem atualização e sem mensagem de erro.

Detalhes em [docs/CUSTOMIZING.md](docs/CUSTOMIZING.md).

## Documentação

- [Site do projeto](https://roseus.stella404.tech/)
- [Changelog](CHANGELOG.md)
- [Novidades (para quem usa a distro)](docs/NOVIDADES.md)
- [Arquitetura](docs/ARCHITECTURE.md)
- [Build e testes](docs/BUILDING.md)
- [Customização](docs/CUSTOMIZING.md)
- [Secure Boot](docs/SECURE-BOOT.md)
- [Roadmap](docs/ROADMAP.md)

## Licença

MIT. Veja [LICENSE](LICENSE).
