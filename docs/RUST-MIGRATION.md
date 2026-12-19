# Migração dos utilitários para Rust

O que a distro usa hoje, o que dá para trocar por software Rust já existente,
o que exigiria escrita própria, e o que **não** vale a pena. Cada linha tem o
motivo.

Última revisão: 0.7.1 (2026-12-17, com a UI de vidro da calculadora).

## Contexto: por que não reescrevemos coreutils

A ideia de "tudo em Rust" tropeça no mesmo lugar: o pacote existe, mas a versão
que o **trixie** tem é velha.

| Versão | Onde | Estado |
|---|---|---|
| `rust-coreutils` **0.0.30-2** | trixie (stable) | 2024; **45 CVEs abertos** no tracker do Debian |
| `rust-coreutils` **0.13.0-1** | testing (forky) | CVEs corrigidos |

Entre os 45 abertos na 0.0.30:

- **CVE-2026-35349** — `rm --preserve-root` é checado por string de caminho, não
  por inode. Um symlink apontando para `/` escapa da proteção e `rm -rf` apaga o
  sistema.
- **CVE-2026-35355** — TOCTOU em `install`: entre o unlink e a criação, um
  atacante troca o caminho por um symlink e redireciona escrita privilegiada.
- **CVE-2026-35352** — TOCTOU em `mkfifo` com chmod por caminho.
- **CVE-2026-35368** — escape de chroot via carregamento de módulo NSS.

O Ubuntu 25.10 trouxe uutils como padrão, mas no **26.04 LTS manteve `cp`, `mv`
e `rm` em GNU** por causa de oito TOCTOU ainda abertos, com plano de 100% só no
26.10. Trocar no trixie com a 0.0.30 seria entregar aos usuários exatamente o que
o Ubuntu considerou inseguro.

**Veredito: coreutils fica em GNU até o trixie (ou um backport) trazer 0.13+.**

Se a decisão mudar, o caminho correto é backportar a 0.13.0 do forky — trabalho
de empacotamento, que é onde o projeto já tem prática — e **manter `rm`, `cp` e
`mv` em GNU** mesmo assim.

## Inventário

### 1. Já existe em Rust maduro — só instalar

| Hoje | Substituto | Nota |
|---|---|---|
| `gnome-terminal` (C, VTE) | **Ptyxis** (Rust, GTK4, GNOME) | Terminal padrão do GNOME 48. Precisa entrar no `xdg-terminal-exec`. |
| | ou **WezTerm** / **Rio** | GPU, configuráveis; pesam mais e trazem identidade própria, não a da distro. |

Substituir o terminal é a troca de maior impacto visual e a de menor risco:
Ptyxis é mantido dentro do próprio GNOME e usa VTE, então integração e
compatibilidade de terminal são as mesmas.

### 2. Não existe substituto Rust maduro — escrita própria necessária

| Hoje | Complexidade | Observação |
|---|---|---|
| `Calamares` (instalador) | **feito: `roseus-setup`** | Desde a 0.7.0: UI GTK4/libadwaita + motor `roseus-setup-engine` sem GTK, instalação offline, LUKS1/LVM/btrfs e GRUB BIOS/UEFI. O Calamares foi removido da imagem no cutover. |
| `gnome-system-monitor` | **feito: `roseus-monitor`** | Na 0.4.0. `sysinfo` + GTK4: tela de recursos completa (CPU por núcleo, memória e swap, rede, discos) e lista de processos com busca e encerrar. |
| `baobab` (uso de disco) | **feito: `roseus-disk`** | Na 0.4.0. Varredura em thread com cancelamento, dedupe de hardlink (bate com `du -sb`). Sem treemap: lista ordenada por tamanho. |
| `file-roller` (arquivos) | alta | Formatos, senhas, arrastar-e-soltar, integração com Nemo. Não é um fim de semana. |
| `gufw` (firewall) | baixa | É uma GUI sobre `ufw`; o custo é o polkit, não a lógica. |
| `blueman` (bluetooth) | média | Depende de D-Bus do BlueZ; reescrever a GUI é possível, o daemon não. |

### 3. Não vale reescrever

| Hoje | Por quê |
|---|---|
| `evince` (PDF) | Renderização é Poppler (C). Uma GUI Rust não elimina a dependência C; some só a parte visível. |
| `eog` (imagens) | Mesmo caso: gdk-pixbuf e librsvg fazem o trabalho. |
| `simple-scan` | Fala SANE, que é C. |
| `gparted` | Particionamento é `libparted`; a GUI é a parte fácil e a perigosa é a C. |
| `synaptic` | GUI sobre libapt. O valor está no APT, não na janela. |
| `timeshift` | Usa `rsync`/`btrfs`; a GUI é fina. |
| `xdg-utils`, `x11-xserver-utils` | Scripts shell pequenos; reescrever ganha nada. |

Regra geral: **reescrever a GUI de um app cujo trabalho real é feito por uma
biblioteca C não torna a distro "Rust"**; só muda a camada que ninguém tinha
problema.

### 4. Candidatos para as próximas versões

Em ordem de valor por esforço:

1. **Ptyxis** como terminal padrão (troca de pacote, não escrita).
2. **`roseus-firewall`** — GUI sobre `ufw`, com polkit. Alto valor para quem sai
   do Mint esperando o `gufw`.
3. **Treemap no `roseus-disk`** — a lista ordenada responde "qual pasta está
   grande"; o treemap responde "onde dentro dela". É incremento, não reescrita.
4. **Backport do `rust-coreutils` 0.13** — só depois de auditoria, e com
   `rm`/`cp`/`mv` ainda em GNU.

## A calculadora agora vive no repositório

Até a 0.3.4 o Roseus Calculator era construído a partir de um repositório
externo, apontado por `ROSEUS_CALCULATOR_SRC`. Isso produziu a pior classe de
erro de release: o `.deb` era rotulado com a versão da distro enquanto o
binário dentro dele carregava outra. O `mkdeb.py` empacotava o que estivesse em
`target/release/` sem conferir se o `cargo build` tinha dado certo, e o CI só
olhava o `control`.

Na 0.4.0 a fonte está em `resources/calculator/`, no mesmo repositório e no
mesmo fluxo de build dos demais apps. Três consequências práticas:

- **Um lugar só:** `make calculator` compila `resources/calculator/` e grava o
  `.deb` em `overlay/packages.chroot/`, sem caminho externo.
- **Versão conferida de fora:** o pacote leva
  `usr/share/roseus-calculator/version` com a versão que o app realmente
  compilou, e o `verify.sh` compara com o `VERSION`. O perfil release usa
  `strip = true`, então a string de `env!("CARGO_PKG_VERSION")` não sobrevive no
  ELF — daí o arquivo separado.
- **Mesma stack:** o app usa gtk4 0.10.3 (`v4_10`) e libadwaita 0.8.1 (`v1_4`),
  com `rust-version = "1.85"`, igual aos demais apps. Não há mais um app que só
  compila com Rust mais novo.

## Versionamento unificado

`VERSION` é a única fonte da verdade. Os `Cargo.toml` dos cinco apps
(`welcome`, `monitor`, `disk`, `calculator` e `setup`), os `.deb` e os
metapacotes acompanham o mesmo número. Antes, a calculadora podia declarar uma
versão e o pacote outra; hoje um bump é uma linha em `VERSION` e o build carimba
o resto, inclusive os dois binários do instalador
(`roseus-setup`/`roseus-setup-engine`) e o marcador
`/usr/share/roseus-setup/version`.

A calculadora usa epoch no `control` porque o repositório publicou
`roseus-calculator` 51.1.0 no passado: sem o epoch, o dpkg veria a versão nova
como downgrade e o apt recusaria a atualização. O `roseus-setup` não usa epoch,
porque nunca teve versão própria publicada.

## Build travado em Rust 1.85 (exceto a UI de vidro da calculadora)

O `rustc` do Debian trixie é o **1.85**, e é o piso declarado em cada
`Cargo.toml`. As dependências estão fixadas no `Cargo.lock` versionado, e os
scripts compilam com `cargo build --release --locked` quando o lock existe
(o workspace `resources/setup/` gera e versiona o próprio `Cargo.lock`; o da
calculadora foi promovido a workspace com `Cargo.lock` próprio):

- gtk4 **0.10.3**, feature `v4_10`;
- libadwaita **0.8.1**, feature `v1_4`;
- `sysinfo` 0.36.1 em monitor e disk;
- no instalador, `serde = "=1.0.219"`, `serde_json = "=1.0.140"`,
  `sha2 = "=0.10.8"` e `async-channel = "2"` para não puxar crates acima do
  piso 1.85.

O `--locked` é o que impede o build de resolver uma versão de crate diferente da
validada no CI. Sem ele, o host compila e a release quebra, ou compila com outra
árvore de dependências e ninguém percebe.

**A exceção:** o binário da UI de vidro da calculadora
(`resources/calculator-glass/`, `roseus-calculator-glass`) usa `rust-glass`
0.4.0 vendorizado, edition 2024, wgpu 30 e winit 0.30 — exige **Rust 1.90**,
acima do `rustc` do trixie. Launcher, `calc-core` e a UI GTK de fallback
continuam no piso 1.85 num workspace separado (`resources/calculator/`). O
build da calculadora tem, portanto, duas cadeias: a do trixie para tudo que
não é vidro, e uma toolchain 1.90 pinada (tarball oficial em
`/opt/rust-1.90.0` no `docker/Dockerfile` e no CI, sha256
`bff8974f…eed10a67`) só para o pacote glass, selecionada por
`ROSEUS_CALCULATOR_GLASS_TOOLCHAIN`. Nada dessa toolchain entra na imagem: o
`.deb` leva só o binário linkado, e os outros quatro apps não foram movidos.

Dependências da UI de vidro (fixadas em `resources/calculator-glass/Cargo.lock`):
`rust-glass` 0.4.0 (vendor, tag `v0.4.0`, commit `92ca11a…`), `wgpu` 30,
`winit` 0.30, `cosmic-text` 0.19, `accesskit` 0.25. O framework escolhe a UI
de vidro quando há GPU Vulkan/DX12/Metal; sem GPU (inclusive adapter de CPU
como lavapipe em VM) o launcher cai na janela GTK. A UI de vidro se comporta
como o app GTK:

- **uma fonte só de comportamento:** motor, estado (`Calc`), histórico e CLI
  vivem em `calc-core`, dependência comum das duas UIs;
- **fallback obrigatório:** `roseus-calculator` é um launcher std-only que
  trata `--solve`/`--gcalccmd`/`--version`/`--help` sem GPU, escolhe a UI
  (`--ui=auto|glass|gtk` > `ROSEUS_CALCULATOR_UI` > `auto`) e, em `auto`,
  só aceita o vidro depois de `ROSEUS_CALCULATOR_GLASS_READY` no stdout do
  glass; saída 42 sem GPU (ou prazo de 12 s) cai no GTK com os mesmos
  argumentos. O protocolo está em `calc_core::protocol` e é conferido pelo
  `verify`;
- **vendor auditável:** `resources/calculator-glass/vendor/rust-glass` copia
  a crate da tag `v0.4.0`; só três arquivos diferem do upstream (Cargo.toml
  literal e o patch `Key::F1` em `input.rs`/`app.rs`), listados em
  `vendor/PATCHES.md`, com `vendor/upstream.sha256` para os demais;
- **pacote único:** o `.deb` instala os três binários, mantém o epoch `1:`,
  os symlinks `gnome-calculator`/`gcalccmd`, o marcador de versão e passa a
  depender de `libvulkan1` e `mesa-vulkan-drivers`; as licenças MIT/Apache-2.0
  do rust-glass vão em `usr/share/doc/roseus-calculator/third-party/rust-glass/`.

Em campo, `ROSEUS_CALCULATOR_UI=gtk` (ou `--ui=gtk`) desvia para a janela GTK
na hora, sem reinstalar. `--ui=glass` força o vidro (aceita adapter de CPU,
útil em VM) e mostra o erro de GPU se não houver nenhum.

## Como este documento é verificado

O `roseus-monitor` tem quatro checagens no `verify.sh`, incluindo uma que falha
se o metapacote voltar a puxar o `gnome-system-monitor`. O `roseus-disk` tem o
equivalente contra o `baobab`; a calculadora tem `scripts/checks/calculator.sh`
(manifests e versão única, workspaces e toolchains 1.85/1.90, vendor pinado e
integridade via `upstream.sha256`, patches declarados, protocolo
launcher↔vidro, UI GTK sem motor próprio, `.deb` com os três binários,
symlinks, licenças do vendor e `Depends` de Vulkan) além do marcador de versão
no `.deb`; o instalador tem checagens próprias em `scripts/checks/setup.sh`
(workspace, `.deb`, ícone, desktop e ausência de hex solto na UI). O inventário
acima não é verificado automaticamente: ele envelhece, e a data no topo diz
quando foi revisado. Antes de agir sobre uma linha, confira a versão no tracker
do Debian.
