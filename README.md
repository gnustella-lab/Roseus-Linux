<img width="150" height="150" alt="roseus-mark" src="https://github.com/gnustella-lab/Roseus-Linux/blob/main/roseus-mark.svg" />

# Roseus Linux

> [!CAUTION]
> **Projeto descontinuado em 28 de dezembro de 2026.** A Roseus Linux não recebe
> mais atualizações, correções nem suporte, e este repositório está arquivado
> (somente leitura). A 0.8.0 é a última versão e continua disponível para consulta;
> não é recomendada para instalações novas.
>
> **Se você usa a Roseus:** a assinatura do repositório APT vence em 11 de janeiro
> de 2027 e, a partir daí, o `apt update` acusa erro nele. Para removê-lo:
>
> ```sh
> grep -rl 'roseus.stella404.tech/apt' /etc/apt/sources.list.d/ | xargs -r sudo rm
> sudo apt update
> ```
>
> Os pacotes do Debian continuam sendo atualizados pelos repositórios do próprio
> Debian. Os aplicativos da Roseus ficam na versão instalada.

Uma distribuição Linux baseada no Debian trixie, com Cinnamon e uma toolchain de
desenvolvimento pronta para usar. O objetivo é simples: instalar, abrir o terminal e
programar sem passar uma tarde configurando ambiente.

**Versão:** 0.8.0 (Centifolia) · **Base:** Debian 13 trixie · **Arquitetura:** amd64

## Rust em primeiro lugar

A Roseus prioriza Rust onde há escolha. É uma preferência declarada que decide
o que entra na imagem e em que linguagem os apps da distro são escritos.

- **Toolchain pronta na imagem:** `rustc` e `cargo` 1.85 vêm instalados, junto
  de GCC/Clang/LLVM, para quem quer comparar ou portar código.
- **Aplicativos próprios em Rust:** os apps da distro —
  `roseus-welcome`, `roseus-monitor`, `roseus-disk`, a calculadora padrão
  (Roseus Calculator), os pontos de volta (`roseus-voltar`) e o instalador
  (`roseus-setup` + motor `roseus-setup-engine`) — são Rust com GTK4 e
  libadwaita. O `roseus-ambiente` é Rust, para o terminal. A fonte de todos vive neste repositório, em `resources/`.
- **Build travado:** cada app declara `rust-version = "1.85"` e fixa as
  dependências no `Cargo.lock` (o workspace do instalador gera/valida o lock no
  CI); os scripts compilam com `--locked` quando o lock está versionado, sobre
  gtk4 0.10.3 (feature `v4_10`) e libadwaita 0.8.1 (feature `v1_4`). É o que
  evita que o build local e o da release resolvam árvores diferentes.
- **Versão única:** `VERSION` é a fonte da verdade. Os `Cargo.toml` dos
  apps, os `.deb` e os metapacotes acompanham o mesmo número — não existe
  versão paralela de aplicativo para dessincronizar.
- **Escolha de apps de terceiros:** quando existe um cliente nativo em Rust que
  cobre o caso de uso, ele tem precedência sobre o equivalente em C++ ou
  Electron. É o motivo de o Flectar Mail ocupar o lugar do Thunderbird.

Portar um app para Rust não é objetivo em si. O critério é o resultado: menos
memória em repouso, abertura instantânea e menos superfície de ataque.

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
- **`roseus-voltar`**: guarda o sistema antes de cada atualização e volta por um
  aplicativo, pelo terminal ou pelo menu do GRUB. Usa snapshots btrfs, o padrão
  do instalador; a pasta pessoal não muda.
- **`roseus-ambiente`**: um contêiner Podman por projeto, com o Node, Python,
  Rust ou Go que ele pede e sem acesso ao resto da pasta pessoal.
- **Roseus Calculator** como calculadora padrão (substitui o gnome-calculator),
  com a fonte em `resources/calculator/`.
- **Flatpak com Flathub registrado no sistema** e `gnome-software` na imagem: a
  loja abre com o Flathub listado e instala aplicativos sem `apt`.
- **`roseus-setup`** como instalador gráfico em Rust/GTK4/libadwaita: fluxo
  offline em português (ou inglês), instalação ao lado de outro sistema, LUKS1/LVM/btrfs,
  hibernação, GRUB BIOS/UEFI e remoção dos pacotes live. A interface roda sem privilégio e chama
  o motor `roseus-setup-engine` via `pkexec`; o log fica em
  `/var/log/roseus-setup.log`.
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
  reinstalar a ISO. Publicado e reassinado pelo CI (workflow `apt-publish`)
  com `./scripts/repo-publish.sh`.
- pt_BR, teclado ABNT2 e fuso America/Sao_Paulo por padrão.
- Modo claro e escuro em Configurações > Temas, seguidos pelos aplicativos da
  distro, GTK e libadwaita.
- ISO híbrida: inicia em BIOS e UEFI, inclusive a partir de pendrive.

### Atualizar da 0.7.1

```sh
sudo apt update && sudo apt upgrade
sudo apt install pipewire-audio
```

O segundo comando troca o PulseAudio pelo PipeWire e corrige o som por
Bluetooth; reinicie a sessão depois dele. A troca é separada porque remove
pacotes, o que o `apt` não faz numa atualização comum. O
firewall não é ligado em instalações existentes (`sudo ufw enable`), e os pontos
de volta exigem a raiz em btrfs no layout do instalador.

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
│   ├── voltar/              fonte do roseus-voltar (cargo, Rust/GTK4)
│   ├── ambiente/            fonte do roseus-ambiente (cargo, Rust)
│   ├── system/              pacotes roseus-theme, roseus-island e roseus-settings
│   ├── calculator/          fonte do Roseus Calculator (cargo, Rust/GTK4)
│   ├── setup/               fonte do roseus-setup (workspace cargo, Rust/GTK4)
│   └── metapackages/        listas que geram roseus-desktop/dev/installer
├── scripts/
│   ├── build.sh             gera metapacotes e .debs, roda lb build, empacota o ISO
│   ├── build-metapackages.sh  gera os três metapacotes (determinístico)
│   ├── build-welcome-deb.sh   compila o roseus-welcome e gera o .deb
│   ├── build-monitor-deb.sh   compila o roseus-monitor e gera o .deb
│   ├── build-disk-deb.sh      compila o roseus-disk e gera o .deb
│   ├── build-app-deb.sh       compila voltar ou ambiente e gera o .deb
│   ├── build-system-debs.sh   empacota tema, ilha e configurações
│   ├── qa/                    instala a ISO em VM e usa o sistema (CI)
│   ├── build-calculator-deb.sh  compila resources/calculator e gera o .deb
│   ├── build-setup-deb.sh   compila resources/setup e gera o .deb do instalador
│   ├── gen-setup-tokens.py  gera/valida os tokens do design pack no tema do instalador
│   ├── repo-publish.sh      publica e assina o repositório em docs/apt/
│   ├── fetch-flectar-mail.sh  baixa o .deb do Flectar (release ou CI)
│   ├── make-zsync.sh        gera .zsync de um arquivo, se zsyncmake existir
│   ├── docker-build.sh      build completo dentro de container
│   ├── gen-assets.py        gera wallpaper, logos e ícones da marca
│   ├── test-qemu.sh         inicializa o ISO no QEMU
│   ├── checks/              fragmentos de verificação por área
│   └── verify.sh            valida scripts, assets, chaves e YAML
├── overlay/
│   ├── package-lists/       listas por domínio (as três primeiras delegam
│   │                        aos metapacotes)
│   ├── packages.chroot/     .deb locais: welcome, monitor, disk, calculator,
│   │                        setup, Flectar e metapacotes
│   ├── archives/            repositórios externos (Helium, Roseus)
│   ├── hooks/normal/        hooks executados no chroot
│   └── includes.chroot/     arquivos copiados para o rootfs
│       ├── etc/flatpak/     flathub.flatpakrepo (remote de sistema)
│       ├── etc/lightdm/     autologin/sessão e greeter
│       ├── etc/dconf/       tema, ícones e wallpaper padrão do Cinnamon
│       └── usr/share/
│           ├── themes/Roseus/   tema Cinnamon/GTK/metacity
│           ├── icons/Roseus/    icon theme da distro
│           └── backgrounds/roseus/  wallpaper padrão
└── docs/                    site (GitHub Pages), arquitetura e roadmap
    ├── setup/               contratos, design, UX, QA e segurança do instalador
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
dist/roseus-0.8.0-amd64.iso
dist/roseus-0.8.0-amd64.iso.sha256
dist/roseus-0.8.0-amd64.iso.zsync   (se zsyncmake estiver instalado)
```

`ROSEUS_EDICAO=essencial ./scripts/docker-build.sh` gera a edição essencial
(`roseus-<versão>-essencial-amd64.iso`): a mesma distro sem o `roseus-dev`, que
se instala depois pelo apt. Na release, a edição que couber em 2 GiB sobe num
arquivo só, sem precisar juntar partes.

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
- instalador: menu de aplicativos → **Install Roseus**, ou `roseus-setup`

Para diagnosticar o instalador, rode `roseus-setup` num terminal; a interface
mostra o log e as mensagens de erro, e o motor grava o registro em
`/var/log/roseus-setup.log` (root, `0600`). Para inspecionar os discos sem
abrir a janela: `/usr/libexec/roseus-setup-engine --probe`.

## Comandos

| Comando | O que faz |
| --- | --- |
| `make assets` | Regenera wallpaper, logos e ícones da marca |
| `make welcome` | Compila o `roseus-welcome` e gera o `.deb` da imagem |
| `make monitor` | Compila o `roseus-monitor` e gera o `.deb` da imagem |
| `./scripts/build-disk-deb.sh` | Compila o `roseus-disk` e gera o `.deb` da imagem |
| `make voltar` | Compila o `roseus-voltar` e gera o `.deb` da imagem |
| `make ambiente` | Compila o `roseus-ambiente` e gera o `.deb` da imagem |
| `make system` | Empacota tema, ilha e configurações |
| `make theme` | Roda os geradores de tema e ícones que existirem em `scripts/` |
| `make metapackages` | Gera os três metapacotes em `overlay/packages.chroot/` |
| `make calculator` | Compila `resources/calculator` e gera o `.deb` da imagem |
| `make setup` | Compila o instalador `roseus-setup` (UI + motor) e gera o `.deb` da imagem |
| `make flectar` | Baixa o `.deb` do Flectar Mail (release ou artefato do CI) |
| `make config` | Gera os metapacotes, roda `lb config` e aplica o overlay |
| `make build` | Gera o ISO (precisa de root) |
| `make verify` | Valida scripts, assets, metapacotes, chaves e YAML |
| `make release-check` | Roda `verify` e os builds de `.deb`, sem publicar nada |
| `make test` | Inicializa o ISO existente no QEMU |
| `make clean` | Remove artefatos de build |

Os builds de app usam `cargo build --release --locked` quando o `Cargo.lock` está
versionado — no workspace do instalador o lock é gerado/validado no CI —, então a
resolução de crates não muda entre máquinas.

O `make release-check` é o último passo antes de taguear: ele roda o `verify`,
compila e confere que os `.deb` de welcome, monitor, disk, calculator, setup e
metapacotes estão na versão do `VERSION`, que o Flectar está presente e que as
listas e chaves existem; também exige a seção `[VERSION]` no `CHANGELOG` (o
workflow extrai as notas dela). Não usa rede, GPG nem `lb build`.

O workflow `apt-publish` publica o repositório a cada tag `v*` e o reassina
toda semana. Para publicar à mão (fora do `make`, porque exige a chave GPG):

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
- **Instalador:** o código vive em `resources/setup/` (UI, motor e crates);
  telas e copy em `docs/setup/UX.md`; design pack e tokens em
  `resources/setup/design/` e `docs/setup/DESIGN.md`; build com `make setup`.
- **Tema e ícones:** o tema vive em
  `overlay/includes.chroot/usr/share/themes/Roseus/` e o icon theme em
  `overlay/includes.chroot/usr/share/icons/Roseus/`. Ambos derivam da paleta de
  `scripts/gen-assets.py` — tinta, grafite e rosa. Trocar a cor da distro é
  editar a paleta e regerar (veja [docs/CUSTOMIZING.md](docs/CUSTOMIZING.md)).
- **Boas-vindas:** as páginas do `roseus-welcome` ficam em
  `resources/welcome/`. O autostart só existe no live; o módulo `cleanup` do
  `roseus-setup-engine` o remove no sistema instalado.
- **Apps próprios:** o código de cada um fica em `resources/<app>/`; a UI fala
  pt-BR e foi desenhada para funcionar a partir de 1024 × 600.
- **Marca:** o wordmark é o `r` em rosa `#e978a0`, sem ponto, ao lado de
  "Roseus Linux" em Inter. Edite `scripts/gen-assets.py` e rode `make assets`;
  o ícone do instalador é `resources/setup/data/roseus-setup.svg`.
- **Versão:** altere `VERSION` e `CODENAME`; o build propaga para os-release,
  nome do ISO, versão dos metapacotes e dos `.deb`, e os `Cargo.toml` dos
  cinco apps acompanham o mesmo número. Depois de bumpar, publique o repositório **antes**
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
- [Instalador Roseus — contratos e design](docs/setup/CONTRACT.md)

## Licença

MIT. Veja [LICENSE](LICENSE).
