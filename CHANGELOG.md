# Changelog

Todas as mudanças relevantes desta distribuição. O formato segue
[Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e o projeto usa
[Versionamento Semântico](https://semver.org/lang/pt-BR/).

## [Não lançado]

## [0.8.0] - ainda não lançada

### Roseus Linux 0.8.0 — Centifolia (uso diário)

### Adicionado

- **Roseus Voltar** (`roseus-voltar`): em instalações btrfs, um ponto de volta
  do sistema é criado antes de cada atualização. Dá para voltar pela janela,
  pelo terminal ou pelo menu do GRUB. A pasta pessoal não muda e o sistema
  anterior também fica guardado.
- **Roseus Ambiente** (`roseus-ambiente`): um contêiner por projeto, sem root,
  com as versões de Node, Python, Rust e Go que ele pede. As dependências não
  alcançam as chaves SSH nem o resto da pasta pessoal.
- **Instalar ao lado de outro sistema** (UEFI): o instalador reduz uma partição
  NTFS ou ext4, ou usa espaço livre, e põe o outro sistema no menu do GRUB.
- **Hibernação**, com swap do tamanho da memória. Com disco cifrado, a swap
  também é cifrada; antes ela ficava em claro. Não funciona com Secure Boot,
  que o kernel bloqueia.
- **Pacotes `roseus-theme`, `roseus-island` e `roseus-settings`:** tema, ilha e
  padrões chegam por apt a quem já instalou, e uma atualização do Debian ou do
  Cinnamon não desfaz mais a identidade da distro.
- **Atualizações automáticas de segurança** (Debian, Roseus e navegador), sem
  reiniciar sozinho.
- **Driver da NVIDIA em um clique** em Boas-vindas > Drivers, inclusive com
  Secure Boot.
- **Kernel mais novo como opção** em Boas-vindas > Drivers, do Debian backports,
  para placas que o 6.12 não conhece. A troca pode ser desfeita no mesmo lugar.
- A ilha avisa quando uma atualização só vale depois de reiniciar.
- A ilha mostra a mídia em reprodução. Clique do meio pausa e a roda do mouse
  troca de faixa.
- A ilha mostra o andamento de instalações pela loja e avisa quando as
  atualizações automáticas estão rodando. O relógio na ilha é opcional e vem
  desligado, porque o dock já tem um.
- **Modo claro** (`Roseus-Claro`) em Configurações > Temas, para os aplicativos
  GTK, libadwaita e os da Roseus. O painel, o menu e a ilha continuam escuros,
  e aplicativos Qt também.
- **Edição essencial da ISO** (2,05 GB, um arquivo só), sem as ferramentas de
  desenvolvimento, que voltam com `apt install roseus-dev`. A completa caiu de
  3,69 para 3,20 GB: saíram fontes repetidas em outros pesos, firmware de
  datacenter e os papéis de parede do GNOME.
- Tela de abertura própria (Plymouth), perfis de energia, leitor de digital,
  leitor de tela, corretor em português, NTFS e impressoras HP.
- CI: testes dos crates a cada push e instalação da ISO em VM (BIOS, UEFI,
  disco cifrado, Secure Boot e Windows ao lado).

### Alterado

- **btrfs é o sistema de arquivos padrão** do instalador; Docker e máquinas
  virtuais ficam em subvolumes próprios, fora dos pontos de volta.
- O firewall vem ligado na imagem, com exceção para máquinas virtuais.
- O Docker só inicia no primeiro uso.
- As chaves de terceiros valem só para o próprio repositório.

### Corrigido

- Correções de segurança do shim e do GRUB agora chegam à partição EFI. Antes o
  pacote era atualizado, mas o computador seguia iniciando pela versão antiga.
- Os papéis de parede da Roseus aparecem em Configurações > Planos de fundo.
- O menu do GRUB mostra "Roseus" em vez de "GNU/Linux" e segue o idioma escolhido
  na instalação nos textos que o GRUB tem traduzidos.
- **Instalação em UEFI:** o motor recusava o identificador da partição EFI
  (`2014-CED2`, formato da FAT) ao gravar o `fstab`, e a instalação parava em
  "Falha ao gravar fstab e crypttab". O defeito existia desde a 0.6.0; os testes
  anteriores só tinham instalado em BIOS.
- **Aplicativos claros na área de trabalho escura:** o portal do Cinnamon não
  recebia a preferência pelo escuro, e o instalador, os Flatpaks e outros
  aplicativos libadwaita abriam claros.
- **Tela de login:** mostra as contas em vez de pedir o nome digitado, no centro
  da tela e com a fonte da distro.
- **Monitor do Sistema:** contava cada thread como um processo, com a memória
  repetida.
- O instalador mandava desligar o Secure Boot sem necessidade: o sistema
  instalado inicia com ele ligado.
- Boas-vindas sem a faixa vazia no rodapé, e o sino no centro da ilha.
- **Som por Bluetooth:** o `pulseaudio` vinha junto do PipeWire e disputava o
  dispositivo; saiu em favor do `pipewire-audio`.
- `docs/SECURE-BOOT.md` dizia que o lockdown permite hibernar e carregar módulo
  sem chave inscrita. Ele bloqueia os dois.

- **Instalador parava em `configure` no rootfs trixie:** `/etc/default/locale`
  é symlink para `../locale.conf` na imagem, e `write_file` recusa escrever em
  symlink ("Recusado escrever em symlink"). O motor agora grava
  `etc/locale.conf` como arquivo regular e preserva o link quando ele aponta
  para `../locale.conf` ou `/etc/locale.conf`. Qualquer outro destino continua
  recusado. Achado instalando a ISO 0.7.1 numa VM QEMU; tem testes de
  regressão.

### Adicionado

- `scripts/boot-test-qemu.sh` e `make boot-test`: boot headless do ISO em QEMU
  (BIOS e UEFI) até o prompt de login. Falha em kernel panic, queda no
  initramfs ou timeout. Evidências da 0.7.1 em `docs/evidencias/vm-0.7.1/`.
- Repositório APT automático: o workflow `apt-publish` reassina o índice toda
  semana (`scripts/repo-publish.sh --resign`, `Valid-Until` sempre renovado) e
  publica os `.deb` de cada tag `v*` a partir do artefato `roseus-debs` do
  `build-iso`. A chave fica no environment `apt-publish` (só `main` e `v*`).
- Página: ordem de instalação do repositório APT, com a impressão digital
  conferida antes de adicionar a fonte, e retenção de versões.

## [0.7.1] - 2026-12-16

### Roseus Linux 0.7.1 — Centifolia (correção do instalador)

Correção de armazenamento no instalador Roseus sobre a 0.7.0.

### Corrigido

- **Apagar disco com partições em uso:** `disk::wipe_disk` agora libera o
  disco-alvo antes do `sgdisk --zap-all`. Desmonta os sistemas de arquivos do
  disco (mais profundos primeiro), desliga swaps ativas — inclusive swapfiles
  dentro de partições do alvo — e desativa holders LUKS/LVM/MD de cima para
  baixo, percorrendo também partições de holders (`md0p1`, `dm-0p1`). Montagens
  do sistema/ambiente ao vivo, overmounts e montagens estrangeiras aninhadas
  são recusados; qualquer uso restante aborta antes de escrever no disco.
- **Tabela do kernel conferida:** as partições novas são criadas numa única
  chamada ao `sgdisk` (uma escrita de tabela). Depois de apagar, criar ou
  redimensionar, o motor compara `/sys/class/block` com o `sfdisk -J` e só
  aceita falha do `partprobe` quando o kernel já reflete a tabela esperada,
  com retry e erro detalhado indicando partições vistas, esperadas e o que
  ainda está em uso.
- **Dependência `mdadm`** declarada em `roseus-setup` para desativar holders
  MD; documentação do motor e contrato atualizados.
- **Testes de regressão** para desmontagem, holders, overmount, swapfile,
  geometria divergente, erro transitório de leitura e retry.
- Versão unificada 0.7.1 em `VERSION`, `Cargo.toml`/`Cargo.lock` de primeira
  parte, documentação, site e metapacotes.

## [0.7.0] - 2026-12-14

### Roseus Linux 0.7.0 — Centifolia (desempenho)

Otimizações de desempenho no caminho crítico de boot, sessão, memória e
instalação, guiadas pelo estudo do Omarchy e medidas por um harness novo.

### Desempenho

- **GRUB com 1 s de menu e 1 s de recordfail**
  (`overlay/includes.chroot/etc/default/grub.d/10-roseus.cfg`), em vez dos
  padrões de 5 s e 30 s.
- **zram como swap primário** (`zram-tools` no `roseus-desktop`, configurado
  pelo hook `9950-roseus-performance.hook.chroot`): `ALGO=zstd`, `PERCENT=50`,
  `PRIORITY=100`, com `zramswap.service` habilitado no `multi-user.target`.
- **Sysctl de memória para zram**
  (`overlay/includes.chroot/etc/sysctl.d/90-roseus-performance.conf`):
  `vm.swappiness=180`, `vm.page-cluster=0`, `vm.vfs_cache_pressure=50`,
  `vm.watermark_boost_factor=0`, `vm.watermark_scale_factor=125`.
- **Journald limitado e comprimido**
  (`overlay/includes.chroot/etc/systemd/journald.conf.d/10-roseus-performance.conf`):
  64 MiB persistentes, 32 MiB em memória, retenção de 2 semanas.
- **Serviços de espera mascarados** pelo hook de performance:
  `NetworkManager-wait-online.service`, `systemd-udev-settle.service` e
  `cups-browsed.service` (impressoras locais e configuração manual continuam).
- **Boas-vindas com leitura de drivers preguiçosa**: `lspci`, `dkms` e
  `fwupdmgr` só rodam quando a página Drivers fica visível, não em toda
  abertura do app (`resources/welcome/src/pages/drivers.rs`).
- **Instalador com `unsquashfs -processors`**: a extração do squashfs usa até
  8 processos de descompressão conforme a CPU disponível
  (`resources/setup/crates/setup-engine/src/unpack.rs`).
- **Perfil release nos apps que faltavam**: `lto = true`, `codegen-units = 1`,
  `strip = true`, `panic = "abort"` e `opt-level = "s"` em `roseus-monitor` e
  `roseus-disk`, alinhados aos demais apps.

### Medido e revertido

- **Initramfs em zstd nível 3**: testado no QEMU (10 execuções BIOS/UEFI), não
  mostrou ganho de boot e aumentava o initrd (155,8 MB na 0.7.0 contra 147,0 MB
  na 0.6.0). Removido o override; o trixie já usa zstd nível 9 por padrão.
- **Squashfs em zstd nível 6**: testado no CI (run 49451681318), gerou ISO de
  4.131.831.808 bytes contra 3.657.433.088 da 0.6.0 em xz (+13,0%), passando
  das duas partes de 1,8 GiB do workflow de release. Revertido para xz; a
  compressão rápida ficou no initramfs (zstd nível 3). A ISO final 0.7.0 em xz
  ficou em 3.674.210.304 bytes (+0,46%), ainda em duas partes.
  `scripts/checks/performance.sh` guarda a regressão.

### Adicionado

- **Harness de benchmark** `scripts/benchmark.sh`: coleta tempo de boot,
  `systemd-analyze`, unidades, memória, swap/zram, sysctl, journal, processos e
  tamanho/arranque dos apps próprios; grava com `--out`.
- **Checagem estática** `scripts/checks/performance.sh`, executada pelo
  `scripts/verify.sh`, cobrindo as otimizações e o perfil release.
- **Validação em QEMU** BIOS e UEFI, 5 repetições por combinação contra a ISO
  0.6.0, com resultados em `docs/evidencias/otimizacao-0.7.0/qemu/`. A medição
  comprovou zram, sysctl, máscaras e os binários menores; o tempo de boot ficou
  dentro da variação do QEMU.
- **Plano e registro da força-tarefa** em `docs/OTIMIZACAO-0.7.0.md`,
  `docs/OTIMIZACAO-0.7.0-RESULTADOS.md` e `docs/evidencias/otimizacao-0.7.0/`.

### Alterado

- Versão unificada 0.7.0 em `VERSION`, Cargo.toml/Cargo.lock de primeira parte,
  documentação, site e metapacotes.

## [0.6.0] - 2026-12-14

### Roseus Linux 0.6.0 — Centifolia

O instalador próprio da Roseus (`roseus-setup`) substitui o Calamares, e a
imagem passa a ter cinco apps próprios em Rust com versão única.

### Adicionado

- **Instalador próprio da Roseus (`roseus-setup`)**, em Rust com GTK4 e
  libadwaita, no lugar do Calamares. A interface (`/usr/bin/roseus-setup`,
  application id `org.roseus.Setup`) roda sem privilégio e o motor privilegiado
  (`/usr/libexec/roseus-setup-engine`) roda sob demanda via
  `pkexec /usr/libexec/roseus-setup-engine --stdio`. Plano e senhas trafegam
  somente por stdin em JSON (NDJSON); o log fica em `/var/log/roseus-setup.log`
  (`0600`, root) e nunca contém senhas.
- **Fluxo offline em pt_BR/en_US**: boas-vindas, idioma/região/teclado, disco,
  opções avançadas, conta, resumo/confirmação, instalação e fim/erro. Instala a
  partir do squashfs da mídia (`/run/live/medium/live/filesystem.squashfs`) em
  `/target`, com ext4/btrfs/xfs/f2fs, swap, LUKS1 (senha por stdin), LVM
  simplificado (um PV/VG/LV), GRUB BIOS (`grub-install` no disco) ou UEFI
  (`--bootloader-id=debian`), initramfs, contas, locale, teclado, fuso,
  hostname e remoção segura dos pacotes exclusivos do live por allowlist, sem
  `autoremove`.
- **Pacote `roseus-setup`** (workspace `resources/setup/` com seis crates),
  `.deb` determinístico gerado por `scripts/build-setup-deb.sh`, alvo
  `make setup` e inclusão no `make release-check` e no build do ISO. Inclui
  `/usr/share/applications/install-roseus.desktop`,
  `/usr/share/icons/hicolor/scalable/apps/roseus-setup.svg` e
  `/usr/share/roseus-setup/version`.
- **Design pack e acessibilidade**: tokens do `roseus-design-pack` em
  `resources/setup/design/` (gerados em `setup-ui-kit::theme` por
  `scripts/gen-setup-tokens.py`), tema claro/escuro, tamanho mínimo 1024×600,
  textos sem emoji/exclamações e aviso honesto de Secure Boot no resumo.
- **Documentação do instalador** em `docs/setup/` (contrato, ADRs, UX, design,
  acessibilidade, paridade, segurança, QA e build) e nas seções atualizadas de
  `README.md`, `docs/ARCHITECTURE.md`, `docs/BUILDING.md`,
  `docs/CUSTOMIZING.md`, `docs/RUST-MIGRATION.md`, `docs/ROADMAP.md` e
  `docs/SECURE-BOOT.md`.

### Alterado

- Cinco apps próprios em Rust com versão unificada por `VERSION`
  (`welcome`, `monitor`, `disk`, `calculator` e `setup`); o
  `make release-check` valida também o `.deb` do instalador.
- O autostart do `roseus-welcome` e o atalho do instalador no sistema
  instalado passam a ser removidos pelo módulo `cleanup` do
  `roseus-setup-engine`, junto com restos de `/etc/calamares` e
  `/usr/share/calamares` que tenham vindo do squashfs.
- `docs/SECURE-BOOT.md` descreve o comportamento do `roseus-setup`: GRUB UEFI
  com id `debian`, aviso de Secure Boot no resumo e nenhuma automação de MOK.

### Removido

- **Calamares** como instalador ativo: configuração em
  `overlay/includes.chroot/etc/calamares/`, branding/slideshow em
  `overlay/includes.chroot/usr/share/calamares/branding/roseus/`,
  `scripts/gen-slideshow.py`, `resources/slideshow/`, pacote `calamares` no
  `Recommends` do `roseus-installer` e as checagens/fallbacks de Calamares no
  verificador e no welcome. O histórico de releases anteriores neste arquivo
  permanece.

## [0.5.1] - 2026-12-14

### Roseus Linux 0.5.1 — Centifolia

Correção de consistência sobre a 0.5.0: o tema passa a seguir o
`roseus-design-pack` em vez de imitá-lo à mão.

- **Tokens do tema alinhados ao pack**: bordas neutras no lugar das coloridas,
  azul de sistema em links e seleção, semântica própria para erro, aviso e
  sucesso, sombras nas medidas do pack e assets do tema regenerados a partir
  dele.
- **Rosa da marca no lugar do laranja**: o laranja herdado do pack foi trocado
  por `#e978a0` no Cinnamon, no GTK e no branding do Calamares. O check de tema
  ganhou guarda no CI para o laranja não voltar.
- **Terminal Roseus definido como padrão**: o perfil agora entra em
  `ProfilesList`, então o terminal abre com a paleta ANSI dos acentos do pack e
  com a JetBrains Mono, em vez de ficar só disponível para escolher.
- **Pipeline do Calculator documentado e validado**: o workflow usa a toolchain
  real do trixie e confere o `.deb` gerado; não há mais build manual na máquina
  de desenvolvimento.

## [0.5.0] - 2026-12-13

### Roseus Linux 0.5.0 — Centifolia

- **Dynamic Island de notificações**: o sino no topo se expande para mostrar
  uma notificação por vez, com ações do Cinnamon, navegação e dispensa individual.
  O histórico da sessão e os atalhos Super+N e Shift+Super+C continuam disponíveis.
  Shift+Super+N dá foco aos controles da ilha.

## [0.4.0] - 2026-12-12

### Roseus Linux 0.4.0 — Centifolia

- Boas-vindas reescrito em Rust com navegação renovada, informações do sistema e acesso à instalação na sessão live.
- Calculadora nativa com expressões, funções científicas, histórico e memória. O novo motor usa ponto flutuante de 64 bits; não substitui a precisão arbitrária e todos os modos especializados da edição anterior.
- Monitor do Sistema refeito com gráficos de CPU e memória, rede, discos e busca de processos.
- Tema grafite e rosa, papel de parede Seda, novos ícones e central de notificações no topo do Cinnamon.
- Os quatro aplicativos Rust são compilados a partir deste repositório no GitHub Actions, com versões fixadas nos arquivos Cargo.lock.

## [0.3.4] - 2026-12-08

Segundo utilitário em Rust, e o CI passa a compilar os três apps próprios.

### Adicionado

- **`roseus-disk`**, analisador de uso de disco em Rust + GTK4/libadwaita.
  Substitui o `baobab` no metapacote `roseus-desktop`: ocupação de cada disco
  montado e, para a pasta escolhida, as maiores pastas e arquivos até 4 níveis,
  com varredura cancelável.

  Duas decisões que valem registro. A varredura roda em thread e manda dados
  por canal — widgets GTK não são `Send`, então capturá-los no closure da
  thread não compila; a UI é tocada só na main loop. E a soma deduplica
  hardlink por inode: o cargo cria hardlink do binário para `target/release/` e
  para `target/release/build/…/out/`, e somar os dois contava o mesmo arquivo
  duas vezes — 24 MB de diferença num `target/` de Rust. Agora bate **byte a
  byte** com o `du -sb`.

### Alterado

- **O CI compila os três apps Rust** (`welcome`, `monitor`, `disk`) antes do
  verify, em vez de só o welcome. O cache de `target/` passou a cobrir os três,
  com a chave nos três `Cargo.lock`.

- **O verify trata os apps que substituem pacote do Debian em bloco**, por uma
  tabela `nosso:substituído` (`roseus-monitor:gnome-system-monitor`,
  `roseus-disk:baobab`). Acrescentar um app à tabela é o que faz o verify
  cobrir o substituto; o metapacote sozinho não denuncia a troca esquecida.

## [0.3.3] - 2026-12-08

Primeiro utilitário da distro reescrito em Rust, e o levantamento do
que mais dá para trocar.

### Adicionado

- **`roseus-monitor`**, monitor de recursos em Rust + GTK4/libadwaita.
  Substitui o `gnome-system-monitor` no metapacote `roseus-desktop`: CPU, RAM,
  swap, ocupação dos discos e os processos que mais consomem, atualizando a
  cada 2 segundos. Lê `/proc` pela crate `sysinfo` em vez de reimplementar o
  parser. O `.deb` é determinístico (dois builds, mesmo sha256).

  O `verify.sh` ganhou quatro checagens para ele, inclusive uma que falha se o
  metapacote voltar a listar o `gnome-system-monitor` — os dois instalados
  abririam janelas diferentes para a mesma tarefa.

### Documentado

- `docs/RUST-MIGRATION.md` registra o inventário do que é viável, o que não é e
  por quê. Em resumo: **não** trocamos coreutils. O `rust-coreutils` do trixie é
  0.0.30 (2024) e o tracker do Debian lista 45 CVEs abertos nessa versão,
  incluindo bypass de `rm --preserve-root` por symlink (CVE-2026-35349) e TOCTOU
  em `install` (CVE-2026-35355). A versão corrigida (0.13.0) só existe em
  testing. O Ubuntu manteve `cp`, `mv` e `rm` em GNU no 26.04 LTS pelo mesmo
  motivo.

### Corrigido

- O primeiro bloco de verificação do monitor usava `dpkg-deb -c | grep -q`, que
  sob `set -o pipefail` reprova com o arquivo presente: o `grep -q` sai no
  primeiro match, o `dpkg-deb` leva SIGPIPE e morre com 141. É o mesmo falso
  negativo que já tinha aparecido no check do squashfs. Agora a listagem vai
  para um arquivo e a busca lê o arquivo.

## [0.3.2] - 2026-12-07

A 0.3.1 foi construída antes de o CI saber provar que o tema de ícones chega à
imagem. O conteúdo dela está correto: o squashfs foi inspecionado à mão e o
desenho do Fluent com a cor da distro está lá. O build daquela tag, porém, podia
passar verde com a imagem sem tema. Essa garantia precisa estar no build, não
depender de quem confere depois.

### Alterado

- **O build agora reprova se o icon theme não chegar ao squashfs.** O passo
  "Conferir o conteudo da imagem" extrai `live/filesystem.squashfs` do ISO e
  confere quatro coisas: mais de 1000 arquivos em `usr/share/icons/Roseus`,
  `index.theme` com `Name=Roseus`, `places/48/folder.svg` presente, e esse SVG
  com `fill="#e978a0"`. A última é a que distingue a camada Fluent da base: o
  PNG antigo do mint-y também era rosa, então cor sozinha não serve de prova.

  Um comentário no workflow afirmava que isso era impossível porque "o squashfs
  dentro do ISO é opaco ao 7z". Estava errado: o 7z abre SquashFS. Enquanto a
  frase ficou de pé, nenhuma etapa olhava o que realmente foi para a imagem.

### Corrigido

- A primeira versão dessa checagem reprovou o build dizendo que
  `places/48/folder.svg` estava ausente — com o arquivo presente. Era
  `7z l ... | grep -q` sob `set -o pipefail`: o `grep -q` sai no primeiro match,
  o 7z leva SIGPIPE e morre com 141, e o `pipefail` promove isso a falha do
  pipeline. A listagem passou a ser feita uma vez para um arquivo, e as buscas
  leem o arquivo.

Nenhuma mudança na imagem em si: os pacotes são os mesmos da 0.3.1.

## [0.3.1] - 2026-12-07

### Adicionado

- **Camada Fluent no tema de ícones.** Os ícones que o usuário mais vê
  (pastas, unidades, avisos, sessão, categorias do menu) passam a usar o
  desenho do **Fluent System Icons** (MIT, da Microsoft), no tamanho nativo
  de 24px e com o traço recolorido para o rosa da distro (`#e978a0`). Os
  simbólicos ficam em `currentColor`, então o painel escuro os tinge sozinho.
  O tema continua herdando de `Adwaita,hicolor` para tudo que não cobre.

  A camada é gerada por `resources/icons/generate-fluent.py` a partir de
  `vendor/fluent-svg-icons/` (21.847 SVGs, versionados com a licença MIT):
  o build não depende de rede nem de login. `--check` valida que todo nome do
  mapa existe no tema e que todo alvo existe no pacote — as duas formas de
  erro que passariam despercebidas numa folha de contato.

  Nada no produto menciona a origem Windows do desenho: o tema se chama
  `Roseus`, o `Comment` do `index.theme` fala em Fluent, e o crédito MIT está
  em `vendor/fluent-svg-icons/LICENSE`.

### Corrigido

- `resources/icons/contact-sheet.py`, a ferramenta que compara antes/depois
  do tema, passava o tamanho do render como segundo argumento posicional de
  `acha()` — que espera o diretório de tamanho. O resultado era procurar
  `places/30/` e desenhar a metade "depois" sempre vazia, dando a impressão
  falsa de que os ícones não tinham sido gerados.

## [0.3.0] - 2026-12-07

Marco "Experiência de primeiro boot": a distro ganha identidade visual própria,
um app de boas-vindas escrito em Rust e uma loja de aplicativos funcionando no
primeiro login.

### Adicionado

- **`roseus-welcome`**, app de boas-vindas em Rust com GTK4/libadwaita em
  `resources/welcome/` (workspace cargo próprio, não é submodule). Cinco áreas na
  sidebar: Início, Drivers, Aplicativos, Atalhos e Sobre.
  - **Drivers é somente leitura até o clique.** A detecção usa `lspci -k`,
    `dkms status` e `fwupdmgr get-devices` por subprocesso; nada roda como root
    ao abrir a janela. A elevação só acontece se o usuário clicar, via `pkexec`
    ou `xdg-open`. Um app que pede senha na abertura ensina o usuário a digitar
    a senha em qualquer coisa que apareça; esperar o clique não custa nada.
  - **Aplicativos não inventa uma loja própria.** O botão abre o
    `gnome-software` pelo `gtk::UriLauncher`/GIO, que é o gerenciador que a
    imagem já tem. Reescrever a lista de pacotes num app da distro envelhece na
    primeira atualização do repositório.
  - **Atalhos** lista os atalhos do Cinnamon e abre
    `cinnamon-settings keyboard` em vez de manter uma tabela paralela que
    divergiria da sessão real.
  - **Autostart só na sessão live.** O `.desktop` vai em
    `/etc/xdg/autostart/roseus-welcome.desktop`, com
    `X-GNOME-Autostart-enabled=true` e `OnlyShowIn=X-Cinnamon;`. O Calamares o
    remove no target pelo módulo `shellprocess`, então a janela aparece uma vez,
    no live, e não reaparece a cada login do sistema instalado. O pacote
    continua instalado: o app fica no menu e nos favoritos.
  - Pacote `roseus-welcome` 0.3.0 amd64, versionado como `.deb` em
    `overlay/packages.chroot/roseus-welcome_0.3.0_amd64.deb`, com
    `Depends: libc6 (>= 2.34), libglib2.0-0t64 (>= 2.80), libgtk-4-1 (>= 4.10),
    libadwaita-1-0 (>= 1.4)` — as versões que o trixie realmente tem.
- **Tema Cinnamon `Roseus`** em
  `overlay/includes.chroot/usr/share/themes/Roseus/`: `index.theme`
  (`Type=X-GNOME-Metatheme`, com `GtkTheme`, `MetacityTheme`, `IconTheme` e
  `CursorTheme`), `cinnamon/cinnamon.css`, `gtk-3.0/gtk.css` (com
  `gtk-dark.css`), `gtk-4.0/gtk.css`, `metacity-1/metacity-theme-3.xml` e
  `thumbnail.png` 512×288.
  - O `metacity-theme-3.xml` não é opcional: sem ele o Cinnamon cai para o tema
    padrão em algumas versões e a janela perde a decoração, mesmo com o
    `cinnamon.css` carregado. O `ButtonLayout` é `:minimize,maximize,close`,
    igual ao do dconf, para os botões não mudarem de lado conforme o tema.
  - `gtk-4.0/gtk.css` é um arquivo separado porque o GTK4 não lê o tema do
    GTK3: apps portados (e o próprio `gnome-software`) abririam com o Adwaita
    no meio de uma sessão Roseus.
- **Icon theme `Roseus`** em `overlay/includes.chroot/usr/share/icons/Roseus/`,
  derivado do `mint-y-icons` 1.8.3-1 do trixie por recoloração para a paleta da
  distro, com os SVGs mantidos editáveis. Cobre `apps/` (48, 64, 128, 256 e
  `scalable`), `places/`, `actions/`, `status/`, `categories/`, `devices/` e
  `mimetypes/`.
  - `Inherits=Adwaita,hicolor` é obrigatório: nenhum tema cobre 100% dos ícones
    do freedesktop, e sem herança o primeiro ícone não desenhado vira quadrado
    branco. A herança resolve o resto sem custo de manutenção.
  - Ícones próprios para `org.roseus.Welcome`, `org.roseus.Calculator`,
    `com.flectar.mail`, `helium`, `roseus-logo`, `distributor-logo`,
    `start-here`, `folder`, `user-home`, `computer` e `network-workgroup`.
  - O cache é reconstruído no hook de build (`9950`) e no `postinst` do pacote:
    o hook cobre a imagem, o `postinst` cobre instalação avulsa do `.deb` fora
    do build.
- **Slideshow do instalador** em
  `overlay/includes.chroot/usr/share/calamares/branding/roseus/slides/`
  (`slide-01.png` a `slide-05.png`, 1280×720) e `show.qml` atualizado.
  - Os slides são **gerados**, não desenhados à mão: `scripts/gen-slideshow.py`
    lê as capturas de `resources/slideshow/src/` (`01-desktop.png` …
    `05-arquivos.png`), recorta para 16:9, aplica a moldura de janela e o fundo
    na paleta (reusando as funções de `gen-assets.py`) e grava os cinco PNGs de
    forma determinística.
  - A legenda em pt-BR **não** é queimada no PNG: ela vive no `show.qml`, em
    `Text` com contorno, para continuar nítida em qualquer tamanho de janela.
    `--burn-captions` existe só para prévia e produziria texto duplicado.
  - `show.qml` mantém `slideshowAPI: 1` (Calamares 3.3.14), usa `DejaVu Sans`
    (que está na imagem) e uma legenda por slide.
  - **As cinco capturas são reais**, feitas de uma sessão Cinnamon em Xephyr com
    o tema e o icon theme Roseus ativos: desktop, menu de aplicativos,
    `roseus-welcome`, Temas e Nemo. Ficam em `resources/slideshow/src/`, com um
    `README.md` que registra o procedimento — em especial o isolamento do
    `dconf`, que numa das tentativas escreveu no banco do usuário real e trocou
    o tema do desktop do mantenedor.
  - **A moldura diz o que a captura é:** tela inteira (desktop, menu, Nemo) leva
    só a borda; janela de app (welcome, Temas) leva barra de título. Vestir um
    desktop com barra de janela, como fazia a primeira versão, sugeria um
    "Nemo" que ocupava a tela toda com o painel do Cinnamon dentro, o que não
    existe.
- **Flatpak com Flathub registrado no sistema.** O
  `flathub.flatpakrepo` oficial é copiado para
  `overlay/includes.chroot/etc/flatpak/remotes.d/flathub.flatpakrepo`, e o hook
  `9940-roseus-flatpak.hook.chroot` roda
  `flatpak remote-add --if-not-exists --system flathub
  file:///etc/flatpak/remotes.d/flathub.flatpakrepo` antes de qualquer usuário
  existir. O `roseus-desktop` passa a incluir `gnome-software` e
  `gnome-software-plugin-flatpak`, então a loja abre com o Flathub já listado.
  - O remote é de **sistema**, não por usuário: um remote `--user` só existe
    depois do primeiro login, e o hook roda no chroot, onde não há sessão. Fazer
    por usuário exigiria um script de primeiro login (ou um autostart) que
    falha em silêncio quando o usuário já configurou o Flatpak por conta própria.
  - O `org.gnome.Platform` é baixado no build quando o `gnome-software` 48 do
    trixie aceita o branch; se não der, o primeiro uso baixa. O build não pode
    depender de rede para um runtime de 1 GB.
- **`docs/SECURE-BOOT.md`** documenta a situação real: a mídia live dá boot
  assinado (shim e GRUB assinados pela Debian), o sistema instalado não — o
  módulo `bootloader` do Calamares instala o GRUB comum. Cobre MOK,
  `mokutil --import`, a tela azul do shim, o caminho recomendado (desativar
  Secure Boot no firmware) e o avançado (assinar GRUB/kernel com chave própria),
  com `sbsign`, `sign-file` e `/var/lib/shim-signed/mok/`.
- **`make release-check`** é o último passo antes de taguear: roda `verify` e
  os builds de `.deb`, e confere que a seção `[VERSION]` existe no `CHANGELOG`
  (o workflow extrai as notas dela), que os quatro `.deb` estão na versão do
  `VERSION` e que as listas e chaves existem. Sem rede, sem GPG e sem `lb build`
  — é o que separa "compila" de "está pronto para o CI".
- **`make welcome` e `make theme`** no Makefile. O primeiro compila
  `resources/welcome/` e falha se o `.deb` não aparecer; o segundo roda os
  geradores de tema/ícone por glob e falha se não houver nem gerador nem tema no
  overlay. `scripts/build.sh` chama o build do welcome sozinho quando o `.deb`
  está velho, mas o `make config` **não** — compilar Rust leva minutos e `make
  config` é o atalho de quem só quer rodar `lb config`.
- **Dependências de build do container.** O `docker/Dockerfile` passa a instalar
  `cargo`, `rustc`, `pkg-config`, `build-essential`, `libgtk-4-dev`,
  `libadwaita-1-dev` e `librsvg2-bin`. Sem elas o build em container falhava no
  meio, depois de baixar o chroot inteiro.
- **`scripts/checks/*.sh`**: um fragmento de verificação por área
  (`theme.sh`, `icons.sh`, `welcome.sh`, `flatpak.sh`, `slideshow.sh`,
  `secureboot.sh`), executados por `scripts/verify.sh` em ordem alfabética
  (`LC_ALL=C sort`). O `verify.sh` é do agente de QA e não é editado por quem
  entrega a funcionalidade: cada área falha com mensagem própria dizendo o que
  falta e por quê. Se nenhum fragmento existir, ele avisa em vez de passar em
  silêncio.

### Alterado

- **`roseus-desktop` inclui `gnome-software`, `gnome-software-plugin-flatpak` e
  `flatpak`.** A loja deixa de ser um pacote que o usuário precisa descobrir e
  instalar; numa distro que já registra o Flathub no sistema, ela é o caminho
  natural para instalar aplicativos que o Debian não empacota.
- **O dconf da imagem passa a fixar o tema e os ícones** (`org.cinnamon.theme`,
  `org.gnome.desktop.interface gtk-theme`/`icon-theme` e
  `org.gnome.desktop.wm.preferences theme`), em vez de herdar o padrão do
  Cinnamon. A fonte da verdade continua sendo o `index.theme` em
  `/usr/share/themes/Roseus`; o dconf só aponta para ele.
- **O Calamares remove `/etc/xdg/autostart/roseus-welcome.desktop`** no target,
  junto com o atalho `install-roseus.desktop` e o próprio Calamares. É o mesmo
  mecanismo que já apagava o instalador, sem módulo novo no `settings.conf`.
- **`gen-assets.py` passa a ser o único lugar da paleta.** Tema, ícones e
  slideshow derivam de `PLUM_DARK`, `PLUM`, `ROSE_DEEP`, `ROSE`, `ROSE_LIGHT`,
  `CREAM` e `MUTED`. Trocar a cor da distro é editar o dicionário e regerar — não
  há hexadecimal solto em CSS de tema nem em SVG de ícone.

### Notas

- **O autostart do welcome existe só no live, e isso é deliberado.** O app é uma
  apresentação de primeiro contato: drivers que faltam, o que já está instalado,
  onde ficam os atalhos. No sistema instalado quem já passou pelo instalador viu
  tudo isso, e uma janela que reabre a cada login é o tipo de coisa que faz o
  usuário desinstalar o pacote da distro na primeira semana. O pacote fica; o
  gatilho sai.
- **O Flathub é registrado a nível de sistema, e não por usuário.** O hook roda
  no chroot, antes de existir usuário; um remote `--user` dependeria de um
  script de primeiro login que só roda se o usuário nunca tiver usado Flatpak.
  O remote de sistema também é o que o `gnome-software` consulta para montar a
  lista de fontes sem sessão gráfica.
- **Secure Boot é documentado, não automatizado.** Assinar o GRUB e o kernel
  exigiria gerar e guardar uma chave MOK privada no build, e a chave precisaria
  ser a mesma em toda release — perdê-la invalida as instalações existentes.
  Automatizar isso num projeto de uma pessoa é trocar um passo manual no
  firmware por um risco de chave comprometida. O caminho recomendado na 0.3.0
  continua sendo desativar o Secure Boot; o avançado está documentado com os
  comandos reais.
- **O tema é próprio, não um fork do Mint-Y.** É derivado por cor das
  folhas do Cinnamon, porque o Mint-Y muda de estrutura entre versões e um fork
  congelado envelhece. Só os ícones partem do `mint-y-icons`: recolorir SVG é
  barato, reescrever um tema inteiro não.
- **A ISO 0.3.0 ainda não foi construída nem bootada.** Toda a verificação desta
  release é estática: arquivos no lugar, YAML válido, `verify.sh` verde. O teste
  de boot em QEMU continua pendente e é item da 0.4.0.

## [0.2.0] - 2026-12-06

Marco "Repositório e metapacotes": a distro passa a ter os três metapacotes e um
repositório APT próprio, assinado, publicado pelo GitHub Pages.

### Adicionado

- **Repositório APT assinado** em `docs/apt/`, servido em
  `https://roseus.stella404.tech/apt` pelo Pages que já publica a landing.
  Suite `roseus`, componente `main`, arch `amd64`, gerado por `reprepro` e
  assinado por `apt/hooks/sign.sh` (chave offline ed25519,
  fingerprint `59059ED0…`).
- **`scripts/repo-publish.sh`** publica todo o `overlay/packages.chroot/`,
  exporta o keyring público e valida a árvore com o apt num sandbox sem root.
  Testado: o apt resolve `roseus-desktop`, `roseus-dev` e `roseus-installer`
  em 0.1.2 a partir do `InRelease` assinado.
- **by-hash e `Valid-Until`** via hook de assinatura. O reprepro não emite
  nenhum dos dois, e os dois são necessários: o Pages responde
  `cache-control: max-age=600` (sem by-hash o apt recusa com
  `Hash Sum incorreto`), e sem `Valid-Until` um `InRelease` vazado vale para
  sempre. O hook usa `LC_ALL=C` porque nome de mês localizado derruba o repo.
- **`docs/.nojekyll`** — sem ele o Pages roda Jekyll e descarta caminhos com
  `_` ou `.`.
- **`overlay/archives/roseus.list` + `roseus.key`** levam o repositório à
  imagem e ao sistema instalado, com `signed-by` casando com
  `/etc/apt/trusted.gpg.d/roseus.key.asc`.
- `paths-ignore: ["docs/apt/**"]` no trigger de push: publicar o repo não
  rebuilda a ISO (20-25 min de runner por nada).

### Notas

- **A publicação do repositório é manual, por decisão.** A chave privada não vai
  para o GitHub: `./scripts/repo-publish.sh` roda na máquina do mantenedor e o
  que é commitado já está assinado. O CI não tem secret de GPG e não publica o
  repo. Ver `docs/ARCHITECTURE.md`.

### Corrigido

- O workflow instalava as dependências sem `reprepro` e `zsync`, então o CI não
  conseguiria publicar o repo nem gerar os `.zsync`.

## [0.1.2] - 2026-12-06

Release de correção: troca o cliente de email padrão do Thunderbird por um app
nativo em Rust e corrige a configuração de MIME da imagem.

### Alterado

- **Flectar Mail substitui o Thunderbird** como cliente de email da imagem.
  O app é escrito em Rust (UI Slint, HTML renderizado por Blitz, sem WebView) e
  entra como `.deb` local em `overlay/packages.chroot/`, o mesmo caminho do
  Roseus Calculator — não existe no Debian trixie. `scripts/fetch-flectar-mail.sh`
  (ou `make flectar`) baixa o pacote: da release oficial por padrão, ou de um
  run do CI do fork com `FLECTAR_SOURCE=artifact`.
- O `.deb` em uso (`flectar-mail_0.1.0~beta.1_amd64.deb`, sha256
  `5caa662d…`) foi construído pelo workflow `native-platforms` do fork, não pela
  release: carrega as correções de empacotamento dos PRs #622 e #623, que ainda
  não estão publicadas. Quando forem merged, `make flectar` volta a ser o caminho
  (a release trará os mesmos scripts de manutenção).
- `/etc/xdg/mimeapps.list` passa a definir `x-scheme-handler/mailto` para o
  Flectar Mail.
- `org.cinnamon.desktop.applications/office/calendar` em
  `/etc/dconf/db/local.d/00-roseus` aponta para `flectar-mail`, e o app entra
  nos favoritos do menu. Antes a chave apontava para `evolution -c calendar`,
  um binário que não existe na imagem.
- README passa a declarar a prioridade por Rust como proposta da distro.

### Removido

- `thunderbird` e `thunderbird-l10n-pt-br` saem de
  `40-roseus-apps.list.chroot`. A distro instala o pacote `cinnamon`, que não
  recomenda cliente de email; quem recomenda `thunderbird | evolution | geary`
  é o meta-pacote `cinnamon-desktop-environment`, que não entra na imagem.

### Adicionado

- `verify.sh` e o workflow do CI passam a exigir o Flectar Mail na imagem e a
  ausência do Thunderbird.

### Corrigido

- Removido o hook `9930-roseus-default-mail`, que rodava
  `update-desktop-database` sem necessidade. O `desktop-file-utils` tem o
  trigger `interest-noawait /usr/share/applications`, então o dpkg já reconstrói
  o cache ao instalar o `.desktop` do Flectar. O mantenedor do Flectar apontou o
  engano no PR #622, fechado por isso.

## [0.1.1] - 2026-12-05

Release de correção: conserta o build automatizado, que nunca havia produzido uma
ISO, e traz o Roseus Calculator como calculadora padrão da imagem.

### Adicionado

- **Roseus Calculator** na imagem, como calculadora padrão. O pacote entra por
  `overlay/packages.chroot/` (repositório local do live-build, pin 1001) e declara
  `Conflicts`/`Replaces`/`Provides: gnome-calculator`.
- Atalho do Cinnamon apontando para `roseus-calculator`
  (`org.cinnamon.desktop.default-applications.calculator`), com o app nos
  favoritos do menu.
- `scripts/build-calculator-deb.sh` e `make calculator` para regerar o `.deb` a
  partir do repositório do aplicativo.
- Passo de verificação no CI que extrai `live/filesystem.packages` do ISO e falha
  o job se o Roseus Calculator não estiver na imagem.
- Artefato `image-packages` (manifesto de pacotes, poucos KB) em cada build.
- Passo de publicação de release a partir de tags `v*`, com o ISO dividido em
  partes por causa do limite de 2 GiB por asset do GitHub.
- Este CHANGELOG.

### Corrigido

- **O build no GitHub Actions nunca funcionava.** As 17 execuções anteriores
  falhavam no checkout: o repositório usa SHA-256 e o `actions/checkout@v4`
  inicializa um repositório SHA-1, o que produz
  `mismatched algorithms: client sha1; server sha256`. O checkout passou a ser
  manual, com `git init --object-format=sha256`.
- `dubious ownership` no checkout: o `git init` roda como root e o workspace
  pertence ao runner; adicionado `safe.directory`.
- `verify.sh` agora falha se o `.deb` do Roseus Calculator estiver ausente, se o
  `control` estiver ilegível, se `auto/config` não copiar `packages.chroot` ou se
  o dconf não apontar para o binário novo.

### Notas

- O `gnome-calculator` aparecia na imagem apenas como *Suggests* do
  `cinnamon-settings-daemon`, que não é instalado; ou seja, a 0.1.0 saía sem
  calculadora nenhuma. Esta release corrige essa lacuna.

## [0.1.0] - 2026-12-03

Primeira release.

### Adicionado

- Debian 13 (trixie) amd64, kernel 6.12, firmware não-livre e microcode Intel/AMD.
- Cinnamon + LightDM (slick-greeter) com identidade visual Roseus.
- Calamares 3.3.14 com LUKS, LVM, btrfs e remoção dos pacotes live no target.
- Helium 0.22.5.1 como navegador padrão, via repositório APT oficial assinado.
- Thunderbird, LibreOffice, VLC e mpv.
- Toolchain: GCC/Clang/LLVM, Python, Node.js, Go, Rust, Java, Docker, Podman,
  Buildah, QEMU e libvirt.
- pt_BR, teclado ABNT2 e fuso America/Sao_Paulo por padrão.
- ISO híbrida: BIOS e UEFI, com Secure Boot na mídia live.
