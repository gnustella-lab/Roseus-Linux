# Arquitetura

## Visão geral

A Roseus é uma remasterização do Debian trixie construída com `live-build`. Não há
fork de pacotes: a distro é a base Debian + uma camada de curadoria, configuração e
marca.

```
Debian trixie (main contrib non-free non-free-firmware)
        │
        ├── live-boot / live-config        inicialização como sistema live
        ├── Cinnamon + LightDM             sessão gráfica
        ├── tema + icon theme Roseus       identidade visual (gerados)
        ├── roseus-welcome                 app de primeiro boot (Rust/GTK4)
        ├── Flatpak + Flathub (sistema)    loja de aplicativos
        ├── toolchain de desenvolvimento   pacotes curados
        ├── roseus-setup + motor           instalador para disco (Rust/GTK4)
        └── os-release / dconf / motd      identidade do sistema
```

## Pipeline de build

1. `make assets` executa `scripts/gen-assets.py` e gera wallpaper, logos e arte
   de marca em `overlay/`.
2. `auto/config` remove a configuração gerada anterior, roda `lb config` com as
   opções da distro e copia `overlay/` para `config/`.
3. Arquivos `*.in` são renderizados com `@VERSION@` e `@CODENAME@`.
4. Hooks recebem permissão de execução.
5. `lb build` executa os estágios do live-build:
   - **bootstrap:** `debootstrap` do Debian trixie;
   - **chroot:** instala os pacotes das `package-lists` e roda os hooks;
   - **binary:** gera o squashfs, os menus BIOS (syslinux) e UEFI (GRUB), e monta
     a ISO híbrida.
6. `scripts/build.sh` move o ISO para `dist/` e grava o SHA256.

Os artefatos de identidade têm geradores próprios, fora do `lb build`: os
geradores de tema e ícones em `scripts/` (o `make theme` roda por glob
`gen-theme*`/`gen-icons*` e aceita tema estático), o `.deb` do welcome sai de
`scripts/build-welcome-deb.sh` e o do instalador de
`scripts/build-setup-deb.sh`; os tokens do design pack do instalador vêm de
`scripts/gen-setup-tokens.py`. Os geradores de assets derivam da paleta de
`gen-assets.py` e escrevem em `overlay/`. O `overlay/` continua sendo a fonte
da verdade; parte dele é gerada em vez de escrita à mão.

O diretório `config/` é descartável. O `overlay/` é a fonte da verdade, o que
protege a customização de um `lb clean --all`.

## Camadas de customização

### Pacotes

Divididos por domínio em `overlay/package-lists/`:

| Arquivo | Conteúdo |
| --- | --- |
| `00-roseus-desktop.list.chroot` | instala o metapacote `roseus-desktop` (Cinnamon, LightDM, áudio, rede, impressão, utilitários) |
| `10-roseus-dev.list.chroot` | instala o metapacote `roseus-dev` (compiladores, runtimes, containers, virtualização, CLI) |
| `20-roseus-live.list.chroot` | instala o metapacote `roseus-installer` (live, roseus-setup, GRUB, LUKS/LVM, kernel) |
| `30-roseus-firmware.list.chroot` | firmware não-livre e microcode (nominal, sem metapacote) |
| `40-roseus-apps.list.chroot` | Helium, Flectar Mail, LibreOffice, VLC e mpv (nominal, sem metapacote) |

As três primeiras listas têm uma linha só: o conteúdo real está em
`resources/metapackages/<pacote>/packages`, e `scripts/build-metapackages.sh`
gera o `.deb` que a lista instala.

Além das listas, `overlay/packages.chroot/` guarda `.deb` locais que o
`live-build` instala no chroot como um repositório `file:` próprio (origin
`config/packages.chroot`, pin 1001). É assim que o **Roseus Calculator** entra na
imagem: `scripts/build-calculator-deb.sh` (ou `make calculator`) compila o app a
partir do repositório dele e deposita `roseus-calculator_<ver>_amd64.deb` ali.
O pacote declara `Conflicts`/`Replaces`/`Provides: gnome-calculator`, então
qualquer calculadora do Debian que viesse por dependência é substituída pelo app
da distro.

O atalho do Cinnamon (`org.cinnamon.desktop.default-applications.calculator`) é
apontado para `roseus-calculator` em `/etc/dconf/db/local.d/00-roseus`, e o app
entra nos favoritos do menu.

### Tema e icon theme

A 0.3.0 deixa de herdar o visual do Cinnamon. O tema `Roseus` vive em
`/usr/share/themes/Roseus/` e o icon theme em `/usr/share/icons/Roseus/`, ambos
em `overlay/includes.chroot/`.

O tema é um metatheme (`index.theme` com `Type=X-GNOME-Metatheme`) que aponta
para quatro folhas separadas porque o Cinnamon e o GTK não compartilham uma:

- `cinnamon/cinnamon.css` — painel, menu, applets e diálogos do próprio Cinnamon;
- `gtk-3.0/gtk.css` — apps GTK3 (Nemo, terminal, evince);
- `gtk-4.0/gtk.css` — apps GTK4 (o `gnome-software` 48 e o próprio welcome);
- `metacity-1/metacity-theme-3.xml` — a decoração de janela.

Três decisões do tema:

- **`metacity-theme-3.xml` é obrigatório.** Sem ele, algumas versões do Cinnamon
  aceitam o tema na lista e caem para o tema padrão na moldura da janela: o
  resultado é um desktop com controles Roseus e barra de título do Mint-Y.
- **`gtk-4.0` é um arquivo à parte.** O GTK4 não lê o tema do GTK3. Sem ele, todo
  app libadwaita abre no Adwaita no meio de uma sessão Roseus, e a inconsistência
  aparece justamente nos apps que a distro empurra (loja, welcome).
- **O dconf fixa o tema, o `index.theme` é a fonte.** `org.cinnamon.theme`,
  `gtk-theme`, `icon-theme` e `wm.preferences theme` apontam para `Roseus` em
  `/etc/dconf/db/local.d/00-roseus`. Se o tema faltar, o Cinnamon cai no padrão
  em vez de abrir sem decoração — falha visível e reversível.

O icon theme é derivado do `mint-y-icons` (1.8.3-1 no trixie) por recoloração
para a paleta, com os SVGs mantidos editáveis, e declara
`Inherits=Adwaita,hicolor`. Cobrir 100% dos ícones do freedesktop é impossível:
sem herança, o primeiro ícone não desenhado vira quadrado branco. A herança
resolve o resto sem custo de manutenção. Os ícones próprios obrigatórios são os
que identificam a distro e os apps dela: `org.roseus.Welcome`,
`org.roseus.Calculator`, `com.flectar.mail`, `helium`, `roseus-logo`,
`distributor-logo`, `start-here`, `folder`, `user-home`, `computer` e
`network-workgroup`.

O cache de ícones é reconstruído em dois lugares: o hook `9950` no build (cobre a
imagem) e o `postinst` do pacote (cobre instalação avulsa do `.deb`). Um sem o
outro deixa metade dos casos quebrada.

A paleta vive em um lugar só, no topo de `scripts/gen-assets.py`. Tema, ícones
e wallpaper derivam dela; não há hexadecimal solto em CSS de tema nem em SVG de
ícone. Trocar a cor da distro é editar sete valores e regerar. O instalador tem
o próprio snapshot do design pack em `resources/setup/design/`, gerado em
`setup-ui-kit::theme` por `scripts/gen-setup-tokens.py` e documentado em
`docs/setup/DESIGN.md`.

### `roseus-welcome`

O app de boas-vindas é Rust com GTK4 e libadwaita, em `resources/welcome/`
(workspace cargo próprio, não submodule). Ele abre antes de o usuário conhecer o
sistema e segue três regras de projeto:

- **Nenhum root implícito.** A aba Drivers lê `lspci -k`, `dkms status` e
  `fwupdmgr get-devices` por subprocesso, sem elevação. `pkexec` só é chamado no
  clique. Um app que pede senha ao abrir treina o usuário a digitá-la em
  qualquer diálogo que apareça; esperar o clique não custa nada.
- **Aplicativos delegam.** O botão abre o `gnome-software` pelo
  `gtk::UriLauncher`/GIO em vez de manter uma lista de pacotes própria. Uma
  lista embutida no app envelhece na primeira atualização do repositório e vira
  uma segunda fonte da verdade sobre o que a distro oferece.
- **Atalhos delegam.** Ele lista os atalhos do Cinnamon e abre
  `cinnamon-settings keyboard`; uma tabela paralela divergiria da sessão real.

O empacotamento segue o padrão dos outros apps da distro: `.deb` versionado em
`overlay/packages.chroot/roseus-welcome_<VERSION>_amd64.deb`, com `Depends` nas
versões do trixie (`libgtk-4-1 >= 4.10`, `libadwaita-1-0 >= 1.4`,
`libglib2.0-0t64 >= 2.80`). O `.desktop` é
`/usr/share/applications/org.roseus.Welcome.desktop`, com o ícone
`org.roseus.Welcome` no `hicolor`.

#### O autostart é só do live

`/etc/xdg/autostart/roseus-welcome.desktop` tem
`X-GNOME-Autostart-enabled=true` e `OnlyShowIn=X-Cinnamon;`. O motor do
`roseus-setup` remove o arquivo no target no módulo `cleanup` (junto com
`roseus-setup.desktop`, o atalho `install-roseus.desktop` e restos de
`/etc/calamares` e `/usr/share/calamares` que tenham vindo do squashfs):

```
etc/xdg/autostart/roseus-welcome.desktop
etc/xdg/autostart/roseus-setup.desktop
usr/share/applications/install-roseus.desktop
```

A remoção é do gatilho, não do pacote. No sistema instalado o app continua no
menu e nos favoritos do dconf; o que sai é a reabertura a cada login. Quem
instalou já viu a apresentação durante a instalação; uma janela que reaparece a
cada boot faz o usuário remover o pacote da distro na primeira semana. O
`cleanup` é parte do próprio instalador, então a limpeza não depende de outro
programa continuar existindo na imagem.

### Flatpak e a loja

A 0.3.0 registra o Flathub **no sistema** e coloca o `gnome-software` na imagem.

- `overlay/includes.chroot/etc/flatpak/remotes.d/flathub.flatpakrepo` é a cópia
  do arquivo oficial de `https://dl.flathub.org/repo/flathub.flatpakrepo`,
  incluindo a chave GPG do repositório;
- o hook `9940-roseus-flatpak.hook.chroot` roda
  `flatpak remote-add --if-not-exists --system flathub
  file:///etc/flatpak/remotes.d/flathub.flatpakrepo` antes de qualquer usuário
  existir;
- `roseus-desktop` passa a incluir `flatpak`, `gnome-software` e
  `gnome-software-plugin-flatpak`.

O remote é de sistema, e não por usuário, por três razões: o hook roda no
chroot, onde não há sessão nem `$HOME`; um remote `--user` dependeria de um
script de primeiro login que só roda se o usuário nunca tiver usado Flatpak; e é
o remote de sistema que o `gnome-software` consulta para montar a lista de
fontes. Registrar por usuário daria uma loja que funciona no primeiro login do
usuário criado pelo instalador e falha em silêncio para qualquer conta criada
depois.

O `org.gnome.Platform` é baixado no build quando o branch que o `gnome-software`
48 do trixie aceita está disponível; se não der, o primeiro uso baixa. O build
não pode depender de rede para um runtime de ~1 GB: um build que falha por
timeout do Flathub é pior que um primeiro uso que baixa 300 MB a mais.

### Cliente de email: Flectar Mail

O **Flectar Mail** substitui o Thunderbird como cliente de email da imagem. Não
está no Debian: só é publicado como release de terceiro no GitHub
(`flectar/mail`), então entra pelo mesmo caminho do Calculator — `.deb` em
`overlay/packages.chroot/`, versionado como binário. Para trocar de versão:

```sh
./scripts/fetch-flectar-mail.sh
```

O script tem duas origens. `FLECTAR_SOURCE=release` (o padrão) baixa o asset
oficial e confere o `SHA256SUMS` publicado junto. `FLECTAR_SOURCE=artifact`
baixa o `.deb` de um run do CI do fork:

```sh
FLECTAR_REPO=gnustella-lab/mail FLECTAR_SOURCE=artifact FLECTAR_RUN=<id> \
  ./scripts/fetch-flectar-mail.sh
```

A segunda origem existe porque o pacote da imagem carrega duas correções de
empacotamento que ainda não estão numa release: PR #622 (`postinst`/`postrm` que
reconstroem o cache de aplicativos) e PR #623 (`%post`/`%postun` do RPM). O
`.deb` em uso veio de um build do fork e tem o mesmo conteúdo do que a release
terá quando os PRs forem merged. Nome do arquivo difere entre as origens: a
release publica `flectar-mail_0.1.0.beta.1_amd64.deb`, o CI gera
`flectar-mail_0.1.0~beta.1_amd64.deb` (o empacotador usa `~` para pré-release).

O app é Rust com UI Slint e renderiza HTML com Blitz, sem WebView.

### Repositório APT

`docs/apt/` é um repositório APT assinado, servido pelo GitHub Pages que já
publica a landing em `https://roseus.stella404.tech`. Suite única `roseus`,
componente `main`, arch `amd64`.

```sh
export GNUPGHOME="$HOME/.gnupg-roseus-archive"
export ROSEUS_SIGN_KEY=59059ED0B14311617C52D9BD93C70133829DD6B8
./scripts/repo-publish.sh
```

O script publica todo o `overlay/packages.chroot/` (nunca um subconjunto: o
`roseus-desktop` depende de `roseus-calculator` e `flectar-mail`, então um
índice parcial deixa a instalação irresolvível), exporta o keyring público e
valida a árvore com o próprio apt num sandbox sem root.

Quatro detalhes obrigatórios:

- **`docs/.nojekyll`** — sem ele o Pages roda Jekyll na árvore e descarta
  caminhos com `_` ou `.`.
- **by-hash** — o Pages responde `cache-control: max-age=600`; sem by-hash um
  cliente com `InRelease` em cache busca o `Packages` novo e o apt recusa com
  `Hash Sum incorreto`. O hook `apt/hooks/sign.sh` gera os arquivos e poda os
  com mais de 24 h (o reprepro não apaga o que não gerencia).
- **`Valid-Until` com `LC_ALL=C`** — em locale pt_BR o campo sai
  `seg, 21 dez 2026` e o apt recusa o repositório inteiro com "fornece apenas
  informações fracas de segurança".
- **`apt/db/` fora do git** — é reconstruível a partir do `pool/`.

O repositório entra na imagem por `overlay/archives/roseus.list.chroot` + `roseus.key`
(sufixo `.list`, não `.list.chroot`: só o `.list` permanece no sistema
instalado). O `verify.sh` exige a chave PGP, o `signed-by` casando com
`roseus.key.chroot.asc`, a versão dos metapacotes igual ao `VERSION` e a presença do
`InRelease`.

No cliente instalado:

```sh
sudo install -d -m 755 /etc/apt/keyrings
sudo curl -fsSL https://roseus.stella404.tech/apt/roseus-archive-keyring.gpg \
  -o /etc/apt/keyrings/roseus-archive-keyring.gpg
echo 'deb [arch=amd64 signed-by=/etc/apt/keyrings/roseus-archive-keyring.gpg] https://roseus.stella404.tech/apt roseus main' \
  | sudo tee /etc/apt/sources.list.d/roseus.list
sudo apt update && sudo apt install roseus-desktop
```

A chave privada fica em `~/.gnupg-roseus-archive` (chmod 700) na máquina do
mantenedor e **nunca** entra no repositório. O backup
`~/roseus-archive-secret.asc` precisa estar fora da máquina: sem ele, perder o
chaveiro significa nunca mais publicar atualização para quem já instalou.

#### Publicação automática

Desde 2026-12-20 o workflow `.github/workflows/apt-publish.yml` publica e
reassina o repositório. Antes disso a publicação era manual, de propósito; a
decisão mudou porque o `Valid-Until` de 14 dias exige reassinar toda semana, e
esquecer um passo manual deixa todas as máquinas instaladas com `apt update`
quebrado.

- **Reassinatura semanal** (segunda, 06:17 UTC, e sob demanda por
  `workflow_dispatch`): `./scripts/repo-publish.sh --resign` reconstrói o banco
  do reprepro a partir do `Packages` já publicado, reexporta e assina. O índice
  não muda; o `Release` ganha `Valid-Until` novo. Uma semana de folga cobre um
  run que falhe.
- **Publicação de release**: quando o `build-iso` termina verde numa tag `v*`,
  ele deixa os `.deb` da imagem no artefato `roseus-debs`; o `apt-publish`
  baixa esse artefato e roda `./scripts/repo-publish.sh`. Publica exatamente os
  pacotes que entraram na ISO, sem recompilar.
- O job commita `docs/apt/` na `main` como `github-actions[bot]`. O
  `build-iso` ignora `docs/apt/**`, então isso não dispara build de ISO.

A chave fica no secret `ROSEUS_GPG_KEY` do environment `apt-publish`, liberado
só para a branch `main` e para tags `v*`: workflows de PR e de outros branches
não recebem o secret. O job confere a fingerprint importada contra
`59059ED0…D6B8` antes de assinar e apaga o chaveiro no fim. Não há aprovação
manual, para o cron rodar sozinho.

O risco que justificava o modo manual continua existindo e foi aceito: qualquer
admin do repositório, ou um commit na `main` que altere o workflow, pode
assinar em nome do projeto. Se a chave vazar, gere outra, publique o keyring
novo e revogue a antiga com o certificado de revogação guardado fora da máquina.

Duas consequências práticas:

- **Ordem importa.** A tag tem de sair depois do bump: o apt não rebaixa, então
  um repo com versão menor que a da ISO deixa o metapacote do sistema instalado
  travado para sempre, sem mensagem de erro. O `build-iso` recusa tag que não
  casa com `VERSION`.
- **O Pages tem cache de 10 minutos.** Depois do push, espere antes de anunciar
  a release; o by-hash cobre a janela para quem já tem o índice antigo.

A publicação manual continua possível na máquina do mantenedor (seção acima),
por exemplo para corrigir um índice sem esperar uma tag.


Três arquivos decidem o comportamento:

- `/etc/xdg/mimeapps.list` — `x-scheme-handler/mailto` aponta para
  `com.flectar.mail.desktop`. É `XDG_CONFIG_DIRS`, o único caminho em que o GLib
  respeita `[Default Applications]`; o `x-cinnamon-mimeapps.list` que vem no
  pacote `cinnamon` fica em `/usr/share/applications/` (`XDG_DATA_DIRS`) e é
  ignorado para esse fim.
- Nenhum hook para o cache de aplicativos. O `desktop-file-utils` declara
  `interest-noawait /usr/share/applications`, então o dpkg dispara o `postinst`
  dele ao instalar o `.desktop` do Flectar e roda `update-desktop-database`.
  Verificado no `desktop-file-utils` 0.28-1 do trixie, que está na imagem. Um
  hook que repetisse isso seria redundante, e foi removido depois que o
  mantenedor do Flectar apontou o engano no PR #622.
- `/etc/dconf/db/local.d/00-roseus` — `org.cinnamon.desktop.applications.office.calendar`
  aponta para `flectar-mail` (antes apontava para `evolution -c calendar`, um
  binário que não existe na imagem) e o app entra nos favoritos do menu.

O `.desktop` do pacote declara só `x-scheme-handler/mailto`, e isso é tudo que o
app aceita: `mailto_links::launch_links` descarta qualquer argumento que não seja
`mailto:`, e não há import de `.ics` avulso (o `.ics` só é reconhecido como
anexo dentro de uma mensagem). Por isso a distro **não** declara
`message/rfc822` nem `text/calendar`: faria o menu "Abrir com" oferecer o cliente
e o clique não faria nada. Esses tipos voltam a ser declarados quando o app
souber abrir arquivo pela linha de comando.


### Hooks

Executados dentro do chroot, em ordem alfabética:

- `9900-roseus-branding.hook.chroot` confere o `os-release` do `roseus-settings` e define
  `/etc/issue`, `/etc/motd`, locale pt_BR, teclado ABNT2, fuso e recompila o dconf.
- `9920-roseus-default-browser.hook.chroot` registra o Helium em `x-www-browser`.
- `9940-roseus-flatpak.hook.chroot` registra o Flathub no sistema
  (`flatpak remote-add --system`) e tenta baixar o `org.gnome.Platform`.
- `9910-roseus-panel.hook.chroot` aplica os padrões dos applets do Cinnamon pelo
  `roseus-apply-defaults`, o mesmo que o pacote `roseus-settings` repete quando o
  Cinnamon é atualizado.
- `9950-roseus-performance.hook.chroot` desliga esperas do boot e deixa o Docker
  iniciar pelo socket.
- `9960-roseus-firewall.hook.chroot` liga o ufw, com exceções para a `virbr0`.
- `9950-roseus-icons.hook.chroot` roda `gtk-update-icon-cache -f -t
  /usr/share/icons/Roseus`.
- `9990-roseus-cleanup.hook.chroot` limpa cache do apt, temporários e logs.

### Includes

`overlay/includes.chroot/` espelha o rootfs. O que é tema, ilha ou configuração
vira pacote (`roseus-theme`, `roseus-island`, `roseus-settings`; ver
[resources/system/README.md](../resources/system/README.md)) e chega à imagem por
ele. Os pontos principais:

- `/etc/lightdm/` — greeter e sessão Cinnamon;
- `/etc/dconf/` — tema, ícones e wallpaper padrão do usuário;
- `/etc/flatpak/remotes.d/flathub.flatpakrepo` — remote do Flathub;
- `/usr/share/themes/Roseus/` e `/usr/share/icons/Roseus/` — tema e ícones.

O atalho `/usr/share/applications/install-roseus.desktop` e o ícone
`/usr/share/icons/hicolor/scalable/apps/roseus-setup.svg` vêm do `.deb` do
`roseus-setup`, não do overlay.

O autostart do welcome **não** vive aqui: ele é instalado pelo `.deb` em
`/etc/xdg/autostart/roseus-welcome.desktop` e removido no target pelo módulo
`cleanup` do `roseus-setup-engine`. Manter o gatilho dentro do pacote garante
que remover o pacote remova o autostart junto.

### Navegador padrão

O Firefox foi removido da lista de apps. O Helium (`helium-bin`) vem do
repositório APT oficial do projeto, que é adicionado ao live e permanece no
sistema instalado para atualizações:

- `overlay/archives/helium.list.chroot` — linha `deb` com `signed-by`;
- `overlay/archives/helium.key.chroot` — chave pública em ASCII;
- `overlay/archives/helium.list.binary` — a linha que fica no sistema final;
- durante o build o live-build copia a chave para `/etc/apt/trusted.gpg.d/`, onde
  o APT a aceitaria para qualquer repositório; no fim ele a remove, e a linha
  final aponta para `/usr/share/keyrings/helium-archive-keyring.asc`, do pacote
  `roseus-settings`. A chave do navegador só vale para o navegador;
- `/etc/xdg/mimeapps.list` define o Helium para `http`, `https`, HTML e XML;
- `9920-roseus-default-browser.hook.chroot` registra o binário em
  `x-www-browser` e atualiza o cache de aplicativos.

O LibreOffice não depende do Firefox; ele apenas o sugere, e sugestões não são
instaladas pelo build.

O Thunderbird **não** faz parte da imagem: o cliente de email é o Flectar Mail
(ver a seção acima). O `cinnamon` recomenda `cinnamon-core` mas não um cliente de
email — quem recomenda `thunderbird | evolution | geary | mail-reader` é o
meta-pacote `cinnamon-desktop-environment`, que a distro não instala. Por isso a
remoção não é revertida por dependência.

## Inicialização live

Parâmetros definidos em `auto/config`:

```
boot=live components quiet splash
username=roseus hostname=roseus
locales=pt_BR.UTF-8 timezone=America/Sao_Paulo
keyboard-layouts=br keyboard-variants=abnt2
```

O componente `user-setup` do live-config cria o usuário `roseus`; o componente
`lightdm` configura o autologin na sessão live. A senha do usuário live é `live` e o
`sudo` é liberado sem senha pelo componente `sudo`.

No sistema instalado não há autologin: o motor do `roseus-setup` grava um
drop-in do LightDM (`/etc/lightdm/lightdm.conf.d/90-roseus-setup.conf`) que
limpa `autologin-user`.

## Instalador Roseus (`roseus-setup`)

O instalador ativo da distro é o `roseus-setup`, em Rust com GTK4 e libadwaita,
no workspace `resources/setup/`. Ele substitui o Calamares, que foi removido do
repositório, do metapacote e da imagem.

### Arquitetura

O workspace tem seis crates:

- `setup-plan`: tipos do `InstallPlan` (`EraseDisk`, `Alongside` e `Manual`),
  validação pura, JSON canônico e hash de confirmação;
- `setup-ipc`: protocolo NDJSON do stdio (`UiMessage`/`EngineMessage`,
  `PROTOCOL_VERSION = 1`);
- `setup-i18n`: catálogo compartilhado pt_BR/en_US;
- `setup-ui-kit`: tema do design pack Roseus e widgets GTK4/libadwaita;
- `setup-engine`: motor headless, sem GTK, que gera
  `/usr/libexec/roseus-setup-engine`;
- `setup-ui`: aplicativo GTK4/libadwaita, application id `org.roseus.Setup`, que
  gera `/usr/bin/roseus-setup`.

O pacote `roseus-setup` (gerado por `scripts/build-setup-deb.sh`/`make setup`)
instala os dois binários, `/usr/share/applications/install-roseus.desktop`, o
ícone `roseus-setup.svg` e `/usr/share/roseus-setup/version`. O metapacote
`roseus-installer` continua sendo o agregador; `roseus-setup` e os pacotes
`live-*` ficam em `Recommends`, não em `Depends`, porque o motor remove esses
pacotes do sistema instalado.

### Fluxo de etapas

A UI sempre roda como o usuário da sessão live, sem privilégio. Ao abrir, chama
`roseus-setup-engine --probe` (somente leitura, sem root) para obter discos,
firmware, RAM, squashfs e estado do Secure Boot. O fluxo visível é:

1. **Boas-vindas** — requisitos (RAM, disco, backup, energia) e ambiente live.
2. **Idioma e região** — idioma da UI/sistema, locale, fuso e teclado.
3. **Disco** — seleção do disco elegível e modo (`EraseDisk` ou `Manual`).
4. **Opções avançadas** — sistema de arquivos, criptografia LUKS, LVM e swap.
5. **Conta** — nome completo, usuário, hostname, senha e política de root.
6. **Resumo/confirmar** — o que será apagado, disco, modo, criptografia, conta e
   aviso de Secure Boot; a confirmação é obrigatória.
7. **Instalação** — progresso, etapas e log; cancelar só antes da primeira
   etapa destrutiva (`Step` com `step: "partition"`).
8. **Fim/erro** — sucesso com opção de reiniciar, ou erro com detalhe técnico e
   botão para copiar o log.

No botão de instalar, a UI executa
`pkexec /usr/libexec/roseus-setup-engine --stdio`, envia `UiMessage::Start`
(plano validado, senha e `root_password` quando aplicável) em uma linha JSON
pelo stdin e lê `EngineMessage` em NDJSON pelo stdout. O motor emite `Started`
e percorre as etapas `prepare`, `partition`, `filesystem`, `unpack`,
`configure`, `bootloader`, `packages`, `initramfs` e `cleanup`, emitindo
`Step` e `Log`, e termina com `Finished` (exit 0) ou `Error` (exit 1).

O motor executa a instalação **offline**: descompacta o squashfs da mídia
(`/run/live/medium/live/filesystem.squashfs`, ou o caminho detectado no probe)
em `/target` com `unsquashfs`; cria tabela GPT e partições (`sgdisk`/
`sfdisk`), formata (`mkfs.*`), configura LUKS1 (`cryptsetup` com senha por
stdin) e LVM simplificado (um PV/VG/LV), monta o target, escreve
`fstab`/`crypttab`, aplica locale/fuso/teclado, cria usuário e hostname,
configura LightDM sem autologin, remove os pacotes exclusivos do live, instala
GRUB BIOS (`grub-install` no disco) ou UEFI (`--target=x86_64-efi
--efi-directory=/boot/efi --bootloader-id=debian`), gera `grub.cfg` e
regenera o initramfs. Nada é baixado durante a instalação.

### Privilégio e segurança

O privilégio é o fallback **`pkexec` + stdio**, sem D-Bus/zbus, sem serviço de
sistema e sem arquivo de política próprio. As regras que sustentam o desenho
estão detalhadas em [docs/setup/SECURITY.md](setup/SECURITY.md) e nos
[ADRs](setup/ADR.md):

- a UI não chama `pkexec` ao abrir; só no clique de instalar, depois do resumo e
  da confirmação, com caminho absoluto e argv fixo
  `["/usr/libexec/roseus-setup-engine", "--stdio"]`;
- nenhuma senha vai em argv, ambiente, arquivo temporário ou log: plano e
  senhas vão somente pelo stdin do motor, e as ferramentas recebem segredo por
  stdin (`chpasswd`, `cryptsetup --key-file -`);
- o motor revalida o plano com `setup-plan`, não usa shell (`Command` com argv
  separado), recusa symlinks no alvo e abre caminhos com validações próprias;
- o log fica em `/var/log/roseus-setup.log` (root, `0600`, aberto sem seguir
  symlink), com redação defensiva de segredos.

O Secure Boot não é automatizado: o motor instala o GRUB com o id `debian` e a
cópia de fallback em `\EFI\BOOT\BOOTX64.EFI`, sem gerar nem inscrever chave
MOK. Quando o firmware é UEFI e o Secure Boot está ligado, o resumo mostra um
aviso explícito apontando para [SECURE-BOOT.md](SECURE-BOOT.md).

### Limitações conhecidas

- **Ao lado de outro sistema só em UEFI com GPT.** O instalador reduz uma
  partição NTFS ou ext4, ou usa espaço livre contíguo de 20 GiB ou mais. A
  partição EFI existente é reaproveitada sem formatar, e a raiz é sempre nova.
  BitLocker ativo, inicialização rápida do Windows e NTFS com erros são
  recusados antes de qualquer escrita.
- **Manual reutiliza partições existentes.** A UI escolhe uma partição raiz (e
  uma EFI em UEFI) já presentes no disco selecionado; a raiz é formatada e a EFI
  é preservada. Criar partições novas ou redimensionar livremente não faz parte
  do modo manual atual.
- **LUKS1 apenas**, com criptografia da raiz; LUKS2, TPM, clevis e criptografia
  de `/boot` separado ficam fora de escopo. LVM é o layout simplificado de um
  PV/VG/LV, sem RAID, múltiplos discos ou volumes aninhados.
- **Um único disco e amd64**, sem UEFI 32 bits; sem rollback depois do commit
  destrutivo (cancelar só é seguro antes da gravação de partições).
- **Sem D-Bus:** a UI não tem um serviço persistente; o ciclo de vida do motor é
  o do processo `pkexec`.
- **Sem atualização durante a instalação:** o sistema instalado herda exatamente
  o que está na ISO; atualizações vêm depois pelo repositório APT.

### Remoção do Calamares

O Calamares foi removido do repositório e da imagem: não há mais
`/etc/calamares/`, branding/slideshow do Calamares, `scripts/gen-slideshow.py`
nem pacote `calamares` no `Recommends` do `roseus-installer`. O módulo
`cleanup` do motor (`resources/setup/crates/setup-engine/src/cleanup.rs`)
remove do target restos de `/etc/calamares` e `/usr/share/calamares` que tenham
vindo do squashfs, além do autostart do welcome e do atalho do instalador, e o
módulo `packages` remove por allowlist `calamares`,
`calamares-settings-debian` e os pacotes `live-*`, sem `autoremove`.

## Identidade

A versão fica em dois arquivos: `VERSION` (0.7.1) e `CODENAME` (Centifolia). O
`auto/config` injeta os valores nos templates `*.in`:

- `/usr/lib/os-release` e `/etc/lsb-release`;
- `/etc/issue` e `/etc/issue.net`;
- `/etc/motd`, pelo hook de branding.

O ISO final é `dist/roseus-<VERSION>-amd64.iso`.

## Trade-offs atuais

- **amd64 apenas.** ARM64 exige outra pipeline de boot e está no roadmap.
- **Repositório próprio só com os pacotes da distro.** O `roseus-desktop` e
  companhia vêm do repo assinado em `docs/apt/`; o resto continua vindo do
  Debian trixie. Não há fork de pacotes: a curadoria é feita por listas.
- **`apt-recommends` ligado.** A imagem fica maior, mas o desktop e os drivers
  recebem dependências recomendadas que costumam importar.
- **Firmware não-livre incluído.** Necessário para Wi-Fi e GPUs comuns.
- **O tema é gerado, não desenhado.** Um gerador determinístico mantém a paleta
  coerente e o build reproduzível, ao custo de qualquer ajuste fino precisar
  entrar no gerador em vez de num CSS. É o trade-off certo enquanto o tema muda
  por cor; se um dia ele precisar de exceção por app, a exceção vira um arquivo
  separado no gerador, não um `!important` no CSS.
- **O icon theme herda do Adwaita.** Cobre 100% dos casos por herança em vez de
  por desenho. Os ícones próprios são os que identificam a distro; o resto é
  Adwaita recolorido ou não.
- **O Flathub é registrado no build, não no primeiro login.** O `.flatpakrepo`
  vai versionado em `overlay/`, então o hook não depende de rede para registrar
  o remote; só o `org.gnome.Platform` (quando baixado) usa rede.
- **O welcome só abre sozinho no live.** O app fica instalado no sistema
  instalado, mas sem autostart. É uma escolha de primeiro boot, não um serviço.

### Secure Boot: documentado, não automatizado

A mídia live inicia com Secure Boot ligado porque usa a cadeia assinada da Debian:
o `live-build` instala `shim-signed` e `grub-efi-amd64-signed` no chroot e grava
`shimx64.efi.signed` e `gcdx64.efi.signed` em `\EFI\boot` do ISO — os binários do
ISO são byte a byte os do pacote. No sistema instalado não há essa garantia: o
módulo `boot` do `roseus-setup-engine` chama `grub-install` e não confere qual
dos dois caminhos foi gravado, e a cópia de fallback grava o GRUB
(`\EFI\debian\grubx64.efi`, não o shim) em `\EFI\BOOT\BOOTX64.EFI`, que o
firmware recusa quando o Secure Boot está ligado. Nenhum ISO da distro foi
inicializado em hardware real até hoje, então o suporte é "não testado" antes de
ser "quebrado". O id `debian` passado ao `grub-install` existe porque o
`grubx64.efi` assinado tem `/EFI/debian` gravado como prefixo; instalar em
`\EFI\roseus\` cairia em prompt `grub>`. Quando o firmware é UEFI e o Secure
Boot está ligado, o resumo do instalador mostra um aviso explícito e aponta para o
guia; nenhuma chave MOK é gerada ou inscrita automaticamente.

A decisão é documentar, não automatizar. O guia completo — cadeia
shim→GRUB→kernel, o caminho recomendado (desligar o Secure Boot no firmware, com o
menu típico por fabricante), o caminho avançado com chave própria
(`/var/lib/shim-signed/mok/`, `mokutil --import`, a tela azul do shim, `sbsign`,
`sign-file`), a recuperação de um sistema que já não inicia e as armadilhas
(NVIDIA/DKMS, hibernação, MOK por máquina, atualização do shim) — está em
[SECURE-BOOT.md](SECURE-BOOT.md).

Automatizar MOK no instalador exigiria gerar e embutir uma chave privada no ISO:
a mesma chave em toda cópia publicada, e quem tem o ISO passa a poder assinar um
kernel que a sua máquina aceita, sem forma de revogar. É o mesmo argumento de
[Publicação automática](#publicação-automática), na forma original: o que
exige sigilo deveria ficar fora do CI e do repositório — e no caso do MOK nem
um secret resolve, porque a chave iria dentro do próprio ISO. Fazer
certo significa chave por instalação, gerada no primeiro boot e confirmada no
console, mais reassinatura de kernel e módulos a cada atualização — release
própria, e só depois de existir teste de boot com Secure Boot ligado na matriz de
QA. Enquanto isso, o roadmap continua com o item aberto e a documentação é o
entregável.
