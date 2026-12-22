# Roadmap

## 0.8.0 — uso diário (em desenvolvimento)

- [x] Pontos de volta em btrfs, com janela, terminal e menu do GRUB (`roseus-voltar`)
- [x] btrfs como padrão; Docker e máquinas virtuais em subvolumes próprios
- [x] Instalar ao lado de Windows ou outro Linux (UEFI/GPT)
- [x] Hibernação e swap cifrada
- [x] Tema, ilha e ajustes em pacotes atualizáveis
- [x] Atualizações automáticas de segurança, firewall ligado, chaves restritas
- [x] Assistente do driver NVIDIA, com registro da chave no Secure Boot
- [x] Kernel do backports como opção, com volta ao padrão
- [x] Aviso na ilha de reinício pendente
- [x] Contêiner isolado por projeto (`roseus-ambiente`)
- [x] ISO instalada em VM a cada build no CI: BIOS, UEFI, disco cifrado, Secure Boot e Windows ao lado
- [x] Sistema instalado inicia com Secure Boot ligado (medido em VM)
- [ ] Validar em hardware real: Secure Boot, suspensão, hibernação, NVIDIA, Bluetooth, digital
- [ ] Gestos do touchpad: o Cinnamon depende do `touchegg`, ausente do trixie
- [x] Edição essencial da ISO num arquivo só (2,05 GB; a completa segue em partes)
- [x] Carregador na partição EFI acompanha as atualizações do shim e do GRUB
- [ ] Certificado digital A3: falta um token para testar
- [x] Tema claro (aplicativos; painel, ilha e apps Qt seguem escuros)

## 0.7.1 — Centifolia (correção do instalador)

Correção de armazenamento sobre a 0.7.0, com a versão alinhada em todo o
projeto.

- [x] Liberar o disco-alvo antes de apagar: desmontar filesystems, desligar swap (inclusive swapfile no alvo) e desativar holders LUKS/LVM/MD
- [x] Recusar montagens do sistema/live, overmounts e montagens estrangeiras aninhadas antes de qualquer escrita
- [x] Criar partições numa única chamada ao `sgdisk` e conferir `/sys/class/block` contra `sfdisk -J` após apagar, criar e redimensionar
- [x] Erro detalhado com partições vistas/esperadas e bloqueios; orientação de reinício após alteração parcial
- [x] Declarar `mdadm` nas dependências do `roseus-setup` e cobrir os cenários com testes de regressão
- [x] Instalador aceita o symlink `/etc/default/locale -> ../locale.conf` do rootfs trixie: grava `etc/locale.conf` e preserva o link, recusando symlinks para qualquer outro destino (a 0.7.1 parava em `configure`; achado instalando numa VM, com testes de regressão)
- [x] Boot headless automatizado do ISO 0.7.1 em QEMU BIOS/UEFI e benchmark do sistema instalado numa VM (`docs/evidencias/vm-0.7.1/`) — referência de VM, não de hardware
- [ ] A ISO publicada da 0.7.1 ainda traz o bug do locale: a correção só chega aos usuários numa nova ISO/pacote `roseus-setup`
- [ ] Validação em hardware real e matriz de QA do instalador seguem abertas (ver seção 0.7.0 abaixo)

## 0.7.0 — Centifolia (desempenho)

Otimizações guiadas pelo estudo do Omarchy, com harness de medição e checagem
estática no `verify`. A ISO foi medida em QEMU BIOS/UEFI contra a 0.6.0; a
validação em hardware real segue como item aberto, porque esta máquina não tem
Roseus instalado.

- [x] Initramfs no padrão zstd 9 do trixie após medir o nível 3 no QEMU (sem ganho de boot; override removido)
- [x] Squashfs xz preservado após medição: zstd nível 6 gerou ISO 4,13 GB (3 partes) contra 3,65 GB (+13,1%)
- [x] GRUB com menu e recordfail em 1 s
- [x] zram (`zram-tools`, zstd, 50%, prioridade 100) e sysctl de memória
- [x] Journald limitado (64M/32M, 2 semanas)
- [x] Mascarar NetworkManager-wait-online, systemd-udev-settle e cups-browsed
- [x] Boas-vindas: leitura de drivers só ao abrir a página Drivers
- [x] Instalador: `unsquashfs -processors` (até 8)
- [x] Perfil release em `roseus-monitor` e `roseus-disk`
- [x] `scripts/benchmark.sh` + `scripts/checks/performance.sh`
- [x] Medição antes/depois em QEMU BIOS/UEFI (5 repetições por combinação, ISO 0.6.0 vs 0.7.0) com evidência em `docs/evidencias/otimizacao-0.7.0/qemu/`
- [ ] Rodar o benchmark em hardware real (quando houver Roseus instalado)
  - [x] Rodado no sistema instalado numa VM QEMU/WHPX: boot total mediano de 14,8 s, zram ativo e nenhuma unidade com falha (`docs/evidencias/vm-0.7.1/`). Não vale como hardware real.

## 0.6.0 — Centifolia (instalador Roseus)

O instalador próprio da Roseus (`roseus-setup`) substitui o Calamares na
imagem. A paridade completa de QA em QEMU/hardware real continua como item em
aberto abaixo; as limitações conhecidas estão em `docs/setup/STATUS.md`.

- [x] Instalador próprio da Roseus em Rust no lugar do Calamares
  - [x] UI GTK4/libadwaita (`roseus-setup`) e motor sem GTK
        (`roseus-setup-engine`), pacote `roseus-setup`
  - [x] Instalação offline a partir do squashfs da mídia, sem rede obrigatória
  - [x] Fluxo pt_BR/en_US em oito etapas, validação, confirmação destrutiva,
        progresso, log e cancelamento antes do commit
  - [x] Disco: EraseDisk (BIOS/UEFI), Manual com partições existentes,
        ext4/btrfs/xfs/f2fs, swap, LUKS1, LVM simplificado, GRUB BIOS/UEFI,
        initramfs, contas e configuração do sistema
  - [x] Privilégio mínimo: UI sem root e motor via
        `pkexec /usr/libexec/roseus-setup-engine --stdio`, senhas só por stdin,
        log `/var/log/roseus-setup.log` em `0600`
  - [x] Remoção segura de `calamares`/`live-*` no alvo por allowlist, sem
        `autoremove`, e limpeza do autostart do welcome e restos do Calamares
  - [x] Design pack, tokens, acessibilidade e aviso de Secure Boot
        (`docs/setup/`)
  - [x] Cutover: remoção do Calamares do repositório, do metapacote e da
        imagem (`overlay/includes.chroot/etc/calamares`, branding/slideshow,
        `scripts/gen-slideshow.py` e pacote nos `Recommends`)
  - [ ] Matriz de QA em QEMU BIOS/UEFI e loop devices com evidências
        registradas (`docs/setup/QA.md`)
  - [ ] Matriz visual 4×2×2 e checklist de acessibilidade completos em
        hardware/sessão real
  - [ ] Validação em hardware real (Secure Boot desligado, Wi-Fi, suspensão) e
        traduções completas além de pt_BR/en_US

## 0.3.2 — Centifolia (concluído)

Correção de processo sobre a 0.3.1, sem mudança na imagem: o build passou a
provar que o icon theme chega ao squashfs, em vez de depender de inspeção
manual. Detalhes no CHANGELOG.

## 0.3.0 — Experiência de primeiro boot

Marco "Centifolia": identidade visual própria, app de boas-vindas em Rust e loja
com Flathub no primeiro login.

- [x] Aplicativo `roseus-welcome` (boas-vindas, drivers, atalhos)
  - [x] App GTK4/libadwaita em Rust, com workspace cargo próprio em
        `resources/welcome/` (não é submodule)
  - [x] Cinco áreas: Início, Drivers, Aplicativos, Atalhos e Sobre
  - [x] Drivers em modo somente leitura (`lspci -k`, `dkms status`,
        `fwupdmgr get-devices`); elevação só no clique, por `pkexec`
  - [x] Aplicativos abre o `gnome-software` em vez de manter uma loja própria
  - [x] `.deb` 0.3.0 amd64 em `overlay/packages.chroot/`, com `Depends` nas
        versões do trixie (`libgtk-4-1 >= 4.10`, `libadwaita-1-0 >= 1.4`)
  - [x] Autostart só no live (`OnlyShowIn=X-Cinnamon;`); o Calamares remove
        `/etc/xdg/autostart/roseus-welcome.desktop` no target
- [x] Tema Cinnamon e ícones próprios
  - [x] Tema `Roseus` em `/usr/share/themes/Roseus/`: `index.theme` metatheme,
        `cinnamon.css`, `gtk-3.0`, `gtk-4.0` e `metacity-theme-3.xml`
        (sem o metacity o Cinnamon cai para o tema padrão)
  - [x] Icon theme `Roseus` em `/usr/share/icons/Roseus/`, derivado do
        `mint-y-icons` 1.8.3-1 por recoloração, com `Inherits=Adwaita,hicolor`
  - [x] Ícones próprios para welcome, calculator, Flectar, Helium, logo da
        distro, `start-here`, pastas e locais
  - [x] dconf aponta `org.cinnamon.theme`, `gtk-theme`, `icon-theme` e
        `wm.preferences theme` para o Roseus
  - [x] Cache de ícones no hook de build e no `postinst` do pacote
- [x] Slideshow do instalador com capturas reais
  - [x] `slide-01.png` … `slide-05.png` (1280×720) gerados por
        `scripts/gen-slideshow.py` a partir de `resources/slideshow/src/`
  - [x] Fundo, moldura e cabeçalho reusam as funções de `gen-assets.py`; a
        saída é determinística
  - [x] `show.qml` mantém `slideshowAPI: 1`, usa `DejaVu Sans` e traz legenda
        por slide (a legenda não é queimada no PNG)
  - [x] As cinco telas capturadas de uma sessão Cinnamon real em Xephyr, com
        tema e icon theme Roseus ativos: desktop, menu, welcome, Temas e Nemo
  - [x] Slides de tela inteira (desktop, menu, Nemo) levam só a borda; janelas
        de app (welcome, Temas) levam barra de título — a moldura diz o que a
        captura é
- [x] Integração com Flatpak e loja de aplicativos
  - [x] `flathub.flatpakrepo` oficial em `/etc/flatpak/remotes.d/`
  - [x] Hook `9940` registra o Flathub **no sistema**, antes de existir usuário
        (`flatpak remote-add --system`); `--user` exigiria script de primeiro
        login e falharia em silêncio
  - [x] `roseus-desktop` inclui `gnome-software` e
        `gnome-software-plugin-flatpak`; a loja abre com o Flathub listado
  - [x] `org.gnome.Platform` baixado no build quando o branch do
        `gnome-software` 48 aceita; senão o primeiro uso baixa
- [x] Documentação de Secure Boot e MOK
  - [x] `docs/SECURE-BOOT.md`: por que o live é assinado e o instalado não,
        MOK, `mokutil --import`, a tela azul do shim e o que acontece se a
        chave for perdida
  - [x] Caminho recomendado (desativar Secure Boot no firmware) e avançado
        (`sbsign`/`sign-file`, `/var/lib/shim-signed/mok/`) documentados
  - [x] Documentado, não automatizado: guardar a chave MOK no build
        transformaria um passo manual num risco de chave comprometida

## 0.2.0 — Repositório e metapacotes (concluído)

- [x] Repositório APT próprio (assinado) para os pacotes Roseus
  - [x] Gerado por `reprepro` em `docs/apt/`, servido pelo Pages em
        `https://roseus.stella404.tech/apt`
  - [x] Chave offline ed25519 (`59059ED0…`); privada fora do git
  - [x] by-hash e `Valid-Until` via hook (o reprepro não emite os dois)
  - [x] `scripts/repo-publish.sh` valida com o apt num sandbox sem root
- [x] Metapacotes `roseus-desktop`, `roseus-dev`, `roseus-installer`
  - [x] Gerados por `scripts/build-metapackages.sh`, determinísticos
  - [x] `calamares`/`live-*` em `Recommends`: em `Depends` o `try_remove` do
        Calamares cascatearia e o `autoremove` purgaria kernel e GRUB
- [x] Migrar listas de pacotes para dependências dos metapacotes
- [ ] Release automatizada com zsync e checksums no CI
  - [x] `.zsync` por parte, gerado no workflow; `paths-ignore` no repo
  - [x] Publicação do repo automática no CI desde 2026-12-20 (workflow
        `apt-publish`: reassinatura semanal e publicação a cada tag; antes era
        manual por decisão); documentado em `docs/ARCHITECTURE.md`
  - [x] Limitação documentada: o `zsync` 0.6.2 do trixie não linka TLS e o
        GitHub só serve HTTPS, então o `.zsync` só serve a clientes com TLS
- [x] Página de download e notas de release
  - [x] Seção de download corrigida (tamanho e hash da 0.1.2, etapa de zsync)
  - [x] Ordem de instalação do repo (chave → conferência da impressão digital → fonte → instalação) e retenção de versões na página

## 0.1.2 — Rosalia (concluído)

- [x] Troca do cliente de email padrão: Thunderbird sai, Flectar Mail (Rust,
      Slint, Blitz, sem WebView) entra via `.deb` em `overlay/packages.chroot/`
- [x] `x-scheme-handler/mailto` aponta para o Flectar em `/etc/xdg/mimeapps.list`
- [x] Calendário do Cinnamon deixa de apontar para `evolution -c calendar`
      (binário inexistente na imagem) e passa a abrir o Flectar
- [x] Ordem de precedência por Rust declarada no README como proposta da distro
- [x] Corrigido: `message/rfc822` e `text/calendar` não são declarados para o
      Flectar, que ignora caminhos na linha de comando e não importa `.ics`
      avulso — declarar faria o menu "Abrir com" prometer o que não funciona
- [x] CI falha se o Flectar faltar na imagem ou se o Thunderbird voltar

## 0.1.1 — Rosalia

- [x] Estrutura de build com live-build e overlay versionado
- [x] Base Debian trixie, amd64, ISO híbrida BIOS/UEFI
- [x] Cinnamon + LightDM com identidade Roseus
- [x] Calamares com branding, LUKS, LVM e btrfs
- [x] Toolchain de desenvolvimento e firmware não-livre
- [x] Build em container e workflow de CI
- [x] Primeiro ISO publicado — [v0.1.0](https://github.com/gnustella-lab/Roseus-Linux/releases/tag/v0.1.0),
      com o ISO dividido em partes e o `.sha256` nos assets
- [x] ISO da v0.1.1 nos assets da [release](https://github.com/gnustella-lab/Roseus-Linux/releases/tag/v0.1.1) —
      2 partes (3,4 GiB), `join.sh`, `COMO-JUNTAR.txt` e `.sha256`
- [ ] Matriz de teste completa (boot automatizado em QEMU — ver 0.4.0)
  - [x] Boot automatizado em QEMU BIOS/UEFI existe (0.4.0); falta a matriz de hardware
- [x] Roseus Calculator integrado e publicado na imagem
  - [x] App GTK4/libadwaita reescrito em Rust, sem código Vala
  - [x] `.deb` em `overlay/packages.chroot/` com
        `Conflicts`/`Replaces`/`Provides: gnome-calculator`
  - [x] Atalho do Cinnamon apontando para `roseus-calculator`
  - [x] CI falha se o app não estiver no manifesto da imagem
  - [x] Verificado no manifesto de `v0.1.1`: `roseus-calculator 51.1.0`
        presente, `gnome-calculator` ausente

## 0.4.0 — Outras arquiteturas

- [ ] Build arm64 (ISO e imagens para SBC)
- [ ] Pipeline de CI multi-arquitetura
- [x] Testes automatizados de boot em QEMU headless (`scripts/boot-test-qemu.sh`, `make boot-test`: BIOS e UEFI até o prompt de login; falha em panic, initramfs ou timeout)
  - [ ] Rodar no CI depois do build do ISO (o runner precisa de `/dev/kvm`)

## 1.0.0

- [ ] Matriz de QA em hardware real (Intel, AMD, NVIDIA, Wi-Fi)
- [ ] Upgrade path entre releases
- [ ] Traduções completas do instalador e do welcome para outros idiomas
- [ ] Site, fórum e política de suporte
- [ ] Repositório de pacotes com builds reprodutíveis

## Fora de escopo por enquanto

- Fork de pacotes do Debian sem necessidade
- Suporte a arquiteturas sem pipeline de teste

## Problemas conhecidos

### A v0.1.1 foi tagueada antes de a release existir — corrigido

O passo "Publicar release" só fazia upload dos assets; não criava a release.
Quando a tag `v0.1.1` rodou pela primeira vez, `gh release view v0.1.1` falhou, o
`||` engoliu o erro, e o job terminou verde com a mensagem
`sem release v0.1.1; envie o asset e crie a release depois` — deixando a release
com zero assets e o ISO apenas como artefato de CI.

Três causas, todas corrigidas no workflow:

- o passo não criava a release — agora usa `gh release create --verify-tag`
  quando ela não existe;
- o container não instalava o `gh` — agora está na lista de dependências
  (`gh` 2.46.0-3 existe no trixie);
- o `GITHUB_TOKEN` só tinha `Contents: read` — o job agora declara
  `permissions: contents: write`.

O passo também passou a falhar em vez de avisar: recusa tag que não casa com
`VERSION`, exige o `.sha256`, e ao final lê os assets publicados e sai com erro
se a parte 00 ou o checksum não estiverem na release.

A tag `v0.1.1` foi movida para o commit com o workflow corrigido e o run
47583990027 republicou tudo. A release tem agora 5 assets.

### O `join.sh` da 0.1.1 não validava o checksum — corrigido

Encontrado ao testar a release baixando e rodando o próprio `join.sh`. Ele
juntava as partes como `roseus-merged.iso`, mas o `.sha256` referencia
`roseus-0.1.1-amd64.iso`, então o `sha256sum -c` final falhava sempre com
`Arquivo ou diretório inexistente` — quem baixasse e seguisse as instruções
recebia um erro de verificação sem ter feito nada errado.

Agora o `join.sh` lê o nome do ISO de dentro do `.sha256` e junta com esse nome.
O `COMO-JUNTAR.txt` passou a recomendar o `join.sh` e a listar as partes reais,
em vez de um `roseus.iso` genérico.

Verificado de ponta a ponta: baixadas as duas partes (3,4 GiB) da release
republicada (run 47591295376), `sh join.sh` devolveu `SUCESSO` exit 0, o arquivo
saiu como `ISO 9660 ... 'ROSEUS_0_1_1' (bootable)` e o manifesto
`live/filesystem.packages` traz `roseus-calculator 51.1.0` com zero ocorrências
de `gnome-calculator`.

### A release v0.1.1 estava em rascunho — corrigido

`isDraft=true` e `publishedAt` zerado desde a criação. Os assets subiam e o job
ficava verde, mas a página da release só abria para quem estava logado como
dono: um visitante anônimo recebia 404 e não baixava nada. "Publicar release"
publicava os arquivos, não a release.

O passo agora desmarca o rascunho (`gh release edit --draft=false --latest`)
quando encontra `isDraft=true`, e a verificação final exige `isDraft=false` —
rascunho não passa mais. A v0.1.1 foi publicada manualmente e a API responde
200 sem autenticação.

### Matriz de teste — estado em 0.7.1

A afirmação de que "o ISO nunca foi bootado" valia até a 0.3.0 e caiu:

- a 0.7.0 foi bootada e medida em QEMU BIOS/UEFI (`docs/evidencias/otimizacao-0.7.0/qemu/`);
- a 0.7.1 foi instalada numa VM QEMU com o `roseus-setup-engine`, e o boot
  live headless BIOS/UEFI passa até o login pelo `scripts/boot-test-qemu.sh`
  (`docs/evidencias/vm-0.7.1/`).

O que segue aberto é o que uma VM não prova: instalação e primeiro boot em
hardware real (Intel, AMD, NVIDIA, Wi-Fi, suspensão, Secure Boot) e a matriz
de QA completa do instalador (`docs/setup/QA.md`). Desde a 0.8.0, o workflow
`instalacao` instala e inicia cada ISO em cinco VMs no CI.
