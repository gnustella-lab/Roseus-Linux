# Customização

## Pacotes

O desktop, a toolchain e o sistema live vêm de **metapacotes**, não de listas
nominais. Para adicionar um pacote a uma dessas áreas, edite a lista do
metapacote e regenere:

```
# resources/metapackages/roseus-dev/packages
gimp
```

```sh
make metapackages
```

`scripts/build-metapackages.sh` monta o `.deb` a partir dessa lista,
determinístico, e o live-build o instala via `overlay/packages.chroot/`. O
`verify.sh` gera os metapacotes sozinho antes de checá-los, então não há ordem
de chamada a respeitar.

As listas em `overlay/package-lists/` que correspondem a um metapacote têm uma
linha só (`roseus-desktop`, `roseus-dev`, `roseus-installer`): elas instalam o
metapacote, não nomes soltos. Editar essas listas para adicionar um pacote não
funciona como esperado — o conteúdo real está em `resources/metapackages/`.

Duas listas continuam nominais, porque não têm metapacote por decisão do
roadmap:

- `30-roseus-firmware.list.chroot` — firmware não-livre e microcode;
- `40-roseus-apps.list.chroot` — Helium, Flectar Mail, LibreOffice, VLC e mpv.

Regras:

- o arquivo precisa terminar em `.list.chroot`;
- use nomes exatos do Debian trixie. `./scripts/build-metapackages.sh
  --verify-index <dir>` falha se um nome não existir no índice;
- para remover algo do sistema instalado, ajuste a allowlist do motor em
  `resources/setup/crates/setup-engine/src/packages.rs` (`LIVE_ONLY_PACKAGES`,
  para pacotes exclusivos do live) ou os metapacotes; o instalador não usa mais
  listas externas de remoção;
- `./scripts/build-metapackages.sh --audit-lists` compara o metapacote com a
  lista antiga e aponta divergência;
- pacotes de sessão live (`roseus-setup`, `live-boot`, `live-config` e
  `live-tools`) ficam em `Recommends` do `roseus-installer`, não em `Depends`:
  o motor remove esses pacotes do sistema instalado por allowlist, sem
  `autoremove`, e em `Depends` a remoção levaria o metapacote junto (com risco
  de o `autoremove` seguinte purgar kernel e GRUB).

## Repositórios de terceiros

Para pacotes fora do Debian, use `overlay/archives/`:

- `nome.list.chroot` — linha `deb` usada só durante o build;
- `nome.list.binary` — linha `deb` que fica no sistema final;
- `nome.key.chroot` — chave pública, usada só durante o build.

O live-build copia chaves ASCII para `/etc/apt/trusted.gpg.d/nome.key.chroot.asc`
antes do `apt update` e as retira no fim. No sistema final a chave vem do pacote
`roseus-settings`, em `/usr/share/keyrings/`, e o `signed-by` da linha
`.binary` aponta para lá: assim ela só assina o próprio repositório. Exemplo atual, o Helium:

```
# overlay/archives/helium.list.chroot
deb [arch=amd64 signed-by=/etc/apt/trusted.gpg.d/helium.key.chroot.asc] https://pkg.helium.computer/deb stable main
```

```sh
# overlay/package-lists/40-roseus-apps.list.chroot
helium-bin
```

O repositório da própria distro usa o mesmo mecanismo, com a diferença de que a
árvore é gerada por `reprepro` e servida pelo GitHub Pages:

```
# overlay/archives/roseus.list.chroot
deb [arch=amd64 signed-by=/etc/apt/trusted.gpg.d/roseus.key.chroot.asc] https://roseus.stella404.tech/apt roseus main
```

`overlay/archives/roseus.key.chroot` é `gpg --armor --export <fingerprint>`. Para
publicar ou atualizar a árvore, veja `scripts/repo-publish.sh` e a seção
"Repositório APT" em [ARCHITECTURE.md](ARCHITECTURE.md).

## Navegador padrão

O Helium é o navegador padrão por três mecanismos:

1. `/etc/xdg/mimeapps.list` define `helium.desktop` para `http`, `https`,
   HTML e XML — é o que `xdg-open` e o Cinnamon usam;
2. `overlay/hooks/normal/9920-roseus-default-browser.hook.chroot` registra o
   binário em `x-www-browser` via `update-alternatives`;
3. o pacote `helium-bin` instala `/usr/share/applications/helium.desktop`.

Para trocar o navegador, ajuste o `mimeapps.list`, o hook e a lista de pacotes.
Para adicionar um navegador do Debian, basta trocar o pacote e o nome do
`.desktop`; não use `update-alternatives` para algo que o pacote já registra.


## Arquivos no rootfs

Coloque o arquivo no caminho espelhado em `overlay/includes.chroot/`:

```
overlay/includes.chroot/etc/skel/.config/minha-config
overlay/includes.chroot/usr/local/bin/minha-ferramenta
```

Permissões são preservadas. Para arquivos que dependem da versão, use a extensão
`.in` e os placeholders `@VERSION@` e `@CODENAME@`; o `auto/config` renderiza o
arquivo no `config/` final.

## Hooks

Hooks rodam no chroot, em ordem alfabética, durante o estágio `chroot`:

```
overlay/hooks/normal/0200-meu-hook.hook.chroot
```

```sh
#!/bin/sh
set -e

# exemplo: habilitar um serviço
systemctl enable meu-servico.service
```

Mantenha `set -e` para que uma falha interrompa o build. Hooks só do live usam
`overlay/hooks/live/*.hook.binary`, executados no estágio binário.

## Tema e ícones

A 0.3.0 traz tema Cinnamon e icon theme próprios. Nenhum dos dois é editado à
mão: ambos são **gerados** a partir de uma paleta, e o gerador sobrescreve o que
estiver em `overlay/`.

### Onde ficam

```
overlay/includes.chroot/usr/share/themes/Roseus/
├── index.theme                 metatheme (GtkTheme, MetacityTheme, IconTheme…)
├── cinnamon/cinnamon.css       painel, menu, applets, diálogos
├── gtk-3.0/gtk.css             apps GTK3 (Nemo, terminal, evince)
├── gtk-3.0/gtk-dark.css
├── gtk-4.0/gtk.css             apps GTK4 (gnome-software, welcome)
├── metacity-1/metacity-theme-3.xml   decoração de janela
└── thumbnail.png               512×288, o que o cinnamon-settings mostra

overlay/includes.chroot/usr/share/icons/Roseus/
├── index.theme                 Inherits=Adwaita,hicolor
├── apps/  places/  actions/  status/  categories/  devices/  mimetypes/
└── ...
```

O dconf (`/etc/dconf/db/local.d/00-roseus`) aponta o Cinnamon para os dois:

```
[org/cinnamon/theme]
name='Roseus'

[org/gnome/desktop/interface]
gtk-theme='Roseus'
icon-theme='Roseus'

[org/gnome/desktop/wm/preferences]
theme='Roseus'
button-layout=':minimize,maximize,close'
```

### Como regenerar

```sh
make theme
```

O alvo procura `scripts/gen-theme*.py`, `scripts/gen-icons*.py` e
`resources/icons/generate*.py` por glob e roda todos que encontrar — assim o nome
do gerador pode variar sem quebrar o `make`. Se não houver gerador nenhum e o
tema já estiver versionado no `overlay/`, ele avisa que o tema é estático e sai
com sucesso; se não houver gerador **nem** tema, ele falha. Um "ok" falso aqui
esconderia um gerador que sumiu.

`make verify` roda os fragmentos de `scripts/checks/` — as checagens de tema e
ícones estão lá (`theme.sh` e `icons.sh`) e falham se um arquivo obrigatório do
tema ou do icon theme estiver ausente.

Para testar sem gerar ISO, aponte um Cinnamon em Xephyr para o tema:

```sh
Xephyr :7 -screen 1366x768 -noreset &
DISPLAY=:7 dbus-run-session -- cinnamon --replace &
DISPLAY=:7 gsettings set org.cinnamon.theme name 'Roseus'
DISPLAY=:7 gsettings set org.gnome.desktop.interface gtk-theme 'Roseus'
```

O Cinnamon **não falha** com CSS inválido: ignora a folha e cai no padrão. Testar
é olhar a janela e o `~/.xsession-errors`, não o código de saída do comando.

### Como trocar a paleta

A paleta vive em um lugar só, no topo de `scripts/gen-assets.py`:

```python
PLUM_DARK  = (26, 15, 22)      # #1a0f16  fundo
PLUM       = (58, 29, 45)      # #3a1d2d  fundo elevado
ROSE_DEEP  = (142, 47, 90)     # #8e2f5a  acento escuro
ROSE       = (233, 120, 160)   # #e978a0  acento
ROSE_LIGHT = (255, 196, 214)   # #ffc4d6  acento claro
CREAM      = (247, 240, 242)   # #f7f0f2  texto
MUTED      = (196, 160, 178)   # #c4a0b2  texto secundário
```

O fluxo é: **editar a paleta → `make theme` → conferir em Xephyr → `make verify`**.
Tema, ícones e wallpaper derivam todos desses sete valores; não há hexadecimal
solto em CSS de tema nem em SVG de ícone. Se precisar de uma variação (um hover,
uma borda), derive por mistura — `mix(ROSE, PLUM, 0.4)` — em vez de inventar um
oitavo tom, senão o tema perde a coerência na primeira tela que você não olhou.

O site (`docs/`) tem a própria cópia da paleta em `docs/assets/tokens.css`,
convertida para OKLCH. Ela não é gerada pelo script: ao mudar a paleta da distro,
atualize os tokens à mão e confira o contraste.

### Tokens e design pack do instalador

O instalador Roseus (`roseus-setup`) não lê o CSS do tema Cinnamon: ele tem um
snapshot próprio do `roseus-design-pack` em `resources/setup/design/`:

- `tokens.json` (formato DTCG) e `tokens.css` (espelho para consulta);
- `licenses/` (Inter OFL, JetBrains Mono OFL, Lucide ISC) e `icons/lucide/`;
- `scripts/gen-setup-tokens.py` gera o bloco de tokens e as classes base em
  `resources/setup/crates/setup-ui-kit/src/theme.rs`.

Fluxo para mudar cores, tipografia, espaçamento, raios ou movimento do
instalador:

1. edite `resources/setup/design/tokens.json` e reflita o mesmo valor em
   `tokens.css`;
2. rode `python3 scripts/gen-setup-tokens.py`;
3. confira com `python3 scripts/gen-setup-tokens.py --check` (offline) e
   `make verify`;
4. teste a janela em `roseus-setup` nos temas claro e escuro, em 1024×600.

As regras e a API do tema estão em
[docs/setup/DESIGN.md](setup/DESIGN.md). Não coloque hex solto em
`setup-ui/src` nem em `setup-ui-kit/src` fora do bloco gerado de `theme.rs`: o
`scripts/checks/setup.sh` reprova. O rosa `#e978a0` continua sendo a assinatura
(CTA e detalhes, ~2% da tela), com tinta `#0e0e10` sobre rosa; verde, âmbar e
coral/vermelho são apenas estado.

### Trocar o tema por outro

Se a ideia é usar um tema pronto em vez do Roseus:

1. remova (ou ignore) `overlay/includes.chroot/usr/share/themes/Roseus/`;
2. troque as chaves de tema no `00-roseus` do dconf;
3. ajuste `IconTheme` no `index.theme` se o tema trouxer o próprio ícone;
4. rode `make verify` — as checagens de tema vão falhar de propósito, então
   remova `scripts/checks/theme.sh` junto com o tema.

Manter o dconf apontando para um tema que não existe não quebra a sessão: o
Cinnamon cai no padrão. O problema é silencioso, e é por isso que o `verify.sh`
checa o `index.theme`.

## Boas-vindas

O `roseus-welcome` é o app de primeiro contato da distro. Fonte em
`resources/welcome/` (workspace cargo próprio, Rust + GTK4 + libadwaita); o `.deb`
é versionado em `overlay/packages.chroot/roseus-welcome_<VERSION>_amd64.deb` e o
`.desktop` instalado é `/usr/share/applications/org.roseus.Welcome.desktop`.

### As páginas

| Área | O que mostra | De onde vem o conteúdo |
| --- | --- | --- |
| Início | o que é a distro e o que já está instalado | texto do app + checagem de presença |
| Drivers | hardware e drivers detectados | `lspci -k`, `dkms status`, `fwupdmgr get-devices` |
| Aplicativos | abre a loja para instalar mais | `gtk::UriLauncher` → `gnome-software` |
| Atalhos | atalhos do Cinnamon | abre `cinnamon-settings keyboard` |
| Sobre | versão, base, links | lê `os-release` |

Para editar texto, ícone ou ordem das páginas, mexa em `resources/welcome/` e
rode `make welcome`. Não edite o `.deb` nem o binário: o `.deb` é gerado.

Duas regras que o app segue e que uma alteração não deve quebrar:

- **nada de root implícito.** A detecção de drivers é somente leitura; elevação
  só acontece no clique do usuário, por `pkexec`. Um app que pede senha ao abrir
  ensina o usuário a digitar a senha em qualquer coisa;
- **não duplicar a loja.** A aba Aplicativos abre o `gnome-software` em vez de
  manter uma lista de pacotes própria, que envelheceria a cada atualização do
  repositório.

### O autostart e a remoção pelo motor do instalador

O app abre sozinho **apenas na sessão live**. O gatilho é
`/etc/xdg/autostart/roseus-welcome.desktop`:

```
[Desktop Entry]
Type=Application
Name=Boas-vindas à Roseus
Exec=roseus-welcome
Icon=org.roseus.Welcome
OnlyShowIn=X-Cinnamon;
X-GNOME-Autostart-enabled=true
```

No sistema instalado, o módulo `cleanup` do `roseus-setup-engine` remove o
arquivo no target (`resources/setup/crates/setup-engine/src/cleanup.rs`, lista
`OBSOLETE_FILES`), junto com o autostart do instalador e o atalho
`install-roseus.desktop`. O pacote **continua instalado** — o app fica no menu e
nos favoritos do dconf — mas não reabre a cada login.

Para desligar o autostart no live também, remova o `.desktop` do caminho
`/etc/xdg/autostart/` na imagem (pacote do welcome ou arquivo de overlay, seja
qual for o que o build usar) e a remoção no target deixa de ter efeito — sem
quebrar nada. Para fazer o app reaparecer no instalado, é o contrário: remova a
entrada de `/etc/xdg/autostart/roseus-welcome.desktop` da lista
`OBSOLETE_FILES` em `cleanup.rs`, e aceite que o usuário vai ver a janela em
todo login.

O caminho é `XDG_CONFIG_DIRS`, não `~/.config/autostart`: o autostart vale para
qualquer usuário criado no live, inclusive o do instalador, sem depender de
`skel` nem de primeiro login.

## Trocar o ambiente gráfico

Para trocar Cinnamon por outro desktop:

1. substitua os pacotes em `resources/metapackages/roseus-desktop/packages`
   (a lista `00-roseus-desktop.list.chroot` só instala o metapacote);
2. ajuste `overlay/includes.chroot/etc/lightdm/lightdm.conf.d/60-roseus.conf`
   (`user-session=...`);
3. garanta que o overlay `/etc/lightdm/` e o pacote do desktop escolhido
   configurem a sessão padrão; o motor do `roseus-setup` copia o squashfs e só
   grava o drop-in `90-roseus-setup.conf` para desativar o autologin;
4. ajuste o dconf do wallpaper, se o desktop usar outro schema;
5. rode `make verify` e teste a sessão live antes de gerar o ISO final.

## Marca e imagens

As imagens da marca vêm de `scripts/gen-assets.py`:

- wallpaper 1920x1080;
- `roseus-logo.png` e ícone em `hicolor`;
- arte de boot do GRUB e do syslinux.

O ícone do instalador é versionado à parte em
`resources/setup/data/roseus-setup.svg`, e o `.desktop`
(`resources/setup/data/install-roseus.desktop`) é empacotado pelo `.deb` do
`roseus-setup`. O instalador não usa imagens de abertura nem branding próprio:
a UI mostra etapas, progresso e log em tempo real.

Para mudar cores ou o desenho da rosa, edite `scripts/gen-assets.py` e rode:

```sh
make assets
```

O tema e os tokens do instalador vivem em `resources/setup/design/` e são
regenerados por `python3 scripts/gen-setup-tokens.py`; veja a seção
"Tokens e design pack do instalador" acima e
[docs/setup/DESIGN.md](setup/DESIGN.md).

## Instalador Roseus (`roseus-setup`)

O instalador ativo vive em `resources/setup/` (workspace Cargo com seis crates)
e é documentado em `docs/setup/`:

- **UI (telas e fluxo):** `resources/setup/crates/setup-ui/src/pages/` e os
  textos compartilhados em `resources/setup/crates/setup-i18n/src/catalog.rs`.
  O inventário de telas, a copy deck pt_BR/en_US e os estados estão em
  [docs/setup/UX.md](setup/UX.md); acessibilidade em
  [docs/setup/ACCESSIBILITY.md](setup/ACCESSIBILITY.md).
- **Design pack e tokens:** `resources/setup/design/tokens.json`/`tokens.css`,
  `resources/setup/crates/setup-ui-kit/` (tema e widgets) e
  `resources/setup/crates/setup-ui-kit/src/theme.rs` gerado por
  `scripts/gen-setup-tokens.py`. Regras em
  [docs/setup/DESIGN.md](setup/DESIGN.md).
- **Motor:** `resources/setup/crates/setup-engine/src/` — módulos de
  armazenamento (`disk`, `fs`, `btrfs`, `crypto`, `lvm`, `unpack`,
  `mounts`, `fstab`), configuração (`configure`, `users`, `system`, `boot`,
  `initramfs`), remoção de pacotes (`packages.rs`, allowlist
  `LIVE_ONLY_PACKAGES`), limpeza (`cleanup.rs`, lista
  `OBSOLETE_FILES`/`OBSOLETE_DIRS`) e orquestração (`orchestrator.rs`).
- **Contrato e protocolo:** [docs/setup/CONTRACT.md](setup/CONTRACT.md) e
  [docs/setup/ADR.md](setup/ADR.md) (UI sem root; motor via
  `pkexec /usr/libexec/roseus-setup-engine --stdio`, senhas só por stdin, log em
  `/var/log/roseus-setup.log`). Segurança em
  [docs/setup/SECURITY.md](setup/SECURITY.md) e paridade/limitações em
  [docs/setup/PARITY.md](setup/PARITY.md).
- **Build e testes:** `make setup` (ou `./scripts/build-setup-deb.sh`);
  detalhes em [docs/setup/BUILDING.md](setup/BUILDING.md) e
  [docs/setup/QA.md](setup/QA.md).

Para testar uma mudança no instalador sem rebuild completo, compile o
workspace/`.deb` e, no live, rode `roseus-setup` a partir do terminal; o motor
grava o log em `/var/log/roseus-setup.log`. Sem interface, o motor responde a
`--version`, `--probe` e `--stdio` (root, via `pkexec`).

## Parâmetros de boot

Ficam em `auto/config`, na opção `--bootappend-live`. Opções do live-config são
aplicadas na sessão live, não no sistema instalado:

```
username=roseus
hostname=roseus
locales=pt_BR.UTF-8
timezone=America/Sao_Paulo
keyboard-layouts=br
keyboard-variants=abnt2
```

O locale também é gerado no chroot pelo hook de branding, para que o instalador e o
target tenham pt_BR disponível.

## Versão e codinome

Checklist para um novo release:

1. atualize `VERSION`;
2. atualize `CODENAME`, se houver;
3. rode `make verify`;
4. gere o ISO e valide o nome final em `dist/`;
5. teste a matriz mínima: BIOS, UEFI, disco inteiro e LUKS.

O `VERSION` propaga para o nome do ISO, `os-release`, `lsb-release`,
`/etc/issue`, `/etc/motd`, metapacotes, `.deb` e os `Cargo.toml`/marcadores
dos cinco apps (inclusive `/usr/share/roseus-setup/version`).

## Kernel, backports e espelhos

- Kernel padrão: `linux-image-amd64` + `linux-headers-amd64`.
- Espelhos e componentes: opções `--mirror-*` e `--archive-areas` em `auto/config`.
- Para backports, habilite `--backports true` e adicione os pacotes desejados com
  cuidado: backports não substituem automaticamente os pacotes da base.

## Integração contínua

`.github/workflows/build-iso.yml` builda a ISO em um container Debian trixie
privilegiado, compila os cinco apps (o `setup` com `cargo test --release` quando
`GITHUB_ACTIONS=true`), roda `scripts/verify.sh` e publica `dist/*` como
artefato. O job tem timeout de 6 horas e não publica releases automaticamente.
