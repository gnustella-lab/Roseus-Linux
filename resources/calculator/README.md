# Roseus Calculator

Calculadora nativa da **Roseus Linux 0.7.1** (app ID `org.roseus.Calculator`),
em Rust. Substitui o `gnome-calculator` na imagem e é o aplicativo padrão do
atalho de calculadora do Cinnamon. O estado, o motor, o histórico e a CLI
vivem em `calc-core` (sem toolkit); a janela tem **duas UIs**:

- **vidro** (`roseus-calculator-glass`, em `resources/calculator-glass/`):
  Liquid Glass em `rust-glass`/wgpu (Rust 1.90+, toolchain própria);
- **GTK** (`roseus-calculator-gtk`): a janela GTK4/libadwaita original,
  congelada como fallback (Rust 1.85, a mesma toolchain dos demais apps).

O binário que o sistema chama (`/usr/bin/roseus-calculator`) é um launcher
leve que trata a CLI sem tocar em GPU/GTK e escolhe a UI da janela.

A identidade acompanha o restante do sistema: grafite `#24262a`, rosa
`#e978a0` e tinta `#0e0e10`, Inter e JetBrains Mono. O wordmark é apenas o
`r` rosa, sem ponto. Na janela de vidro o fundo é a composição ameixa → rosa
do papel de parede da sessão, para o vidro ter o que refratar.

## Estrutura

```
resources/calculator/                    workspace Cargo (rustc 1.85, edition 2021)
├── Cargo.toml                           workspace: membros + perfil release + versão
├── Cargo.lock                           travado (--locked)
├── data/org.roseus.Calculator.desktop
├── README.md
└── crates/
    ├── calc-core/                       lib std-only, sem dependências
    │   └── src/{lib.rs, engine.rs, state.rs, cli.rs}
    ├── calculator-launcher/             bin roseus-calculator
    │   └── src/{lib.rs, main.rs}
    └── calculator-gtk/                  bin roseus-calculator-gtk
        └── src/{main.rs, theme.rs}

resources/calculator-glass/              pacote à parte (rustc 1.90, edition 2024)
├── Cargo.toml / Cargo.lock              wgpu 30, rust-glass vendorizado
├── src/{main.rs, app.rs, probe.rs, theme.rs}
└── vendor/                              rust-glass v0.4.0 pinado + PATCHES.md
```

- **`calc-core`** — motor matemático (`engine.rs`), estado e ações
  (`state.rs`: `Calc`, `Act`, histórico em `$XDG_DATA_HOME/roseus-calculator/history.tsv`,
  memória, pré-visualização, cópia) e CLI (`cli.rs`: `parse_launch`, `--solve`,
  `--gcalccmd`, ajuda/versão). Sem GTK, wgpu, clipboard ou janela: as duas UIs
  chamam os mesmos métodos, por isso o comportamento é idêntico nas duas.
- **`calculator-launcher`** — `parse_launch` do core, escolha de UI e
  protocolo com o helper de vidro (ver abaixo). Também std-only.
- **`calculator-gtk`** — a UI GTK4/libadwaita congelada: mesma janela
  1000×540 (mínimo 900×500), mesmo CSS em `theme.rs` (bloco de tokens canônico),
  mesmo atalho F1. Só correção de bug entra aqui.
- **`calculator-glass`** — a UI de vidro (rust-glass/wgpu). Fica fora deste
  workspace porque exige Rust 1.90 (edition 2024), acima do `rustc` 1.85 do
  trixie; compila com toolchain própria e depende de `calc-core` por caminho.

## Escolha da UI e fallback

O launcher (`roseus-calculator`) resolve, nesta ordem:

1. flag `--ui=auto|glass|gtk` (também `--ui MODO`);
2. variável `ROSEUS_CALCULATOR_UI=auto|glass|gtk`;
3. padrão `auto`.

Em `auto` o launcher dispara `roseus-calculator-glass` (ao lado do executável,
ou em `ROSEUS_CALCULATOR_GLASS_BIN`) com `ROSEUS_CALCULATOR_LAUNCHER=1` no
ambiente e espera, no stdout do filho, a linha
`ROSEUS_CALCULATOR_GLASS_READY` (constante em `calc_core::protocol`). O glass
só a imprime ao pintar o primeiro quadro, depois de janela, adapter, superfície
e renderer criados. Se o glass sair antes disso com código **42**
(`EXIT_NO_GPU`: sem adapter Vulkan/DX12/Metal utilizável, ou só adapter de
CPU como o lavapipe de VM), não existir, falhar ao iniciar ou estourar o prazo
de 12 s, o launcher cai na janela GTK com os mesmos `--degrees`/`--radians`.

Depois de READY o launcher sai e a janela pertence ao glass: uma falha
posterior é do glass e **não** reabre o GTK (reabrir perderia expressão e
memória). `--ui=glass` força o vidro sem fallback (aceita adapter de CPU, útil
em VM); se não houver GPU, o erro fica claro no stderr. `--ui=gtk` pula o vidro.
`ROSEUS_CALCULATOR_GTK_BIN` sobrescreve o caminho do helper GTK (dev/teste).
A variável de ambiente com valor inválido vira aviso no stderr e `auto`.

Os códigos 42/README vêm de `calc_core::protocol`; `scripts/checks/calculator.sh`
confere que launcher e UI de vidro usam as mesmas constantes.

### Requisitos de GPU

A UI de vidro precisa de Vulkan (Linux), DirectX 12 (Windows) ou Metal (macOS).
O `.deb` declara `libvulkan1` e `mesa-vulkan-drivers` em `Depends`. Em QEMU
(`-vga virtio`, sem GPU 3D) ou máquina sem driver Vulkan, o adapter disponível
é o de CPU (lavapipe): o modo `auto` o recusa e abre o GTK, rápido e completo
(sem os efeitos de vidro). Em hardware com Vulkan utilizável (Intel, AMD,
NVIDIA proprietária com ICD Vulkan) a janela de vidro abre por padrão.

## Recursos (comuns às duas UIs, via calc-core)

- Interface compacta para **1024×600** (1000×540, mínimo 900×500).
- Teclado físico e teclado virtual, com **vírgula decimal** na interface.
- Modo científico: `sin cos tan asin acos atan ln log sqrt abs exp`, potência
  (`^`), fatorial (`!`), porcentagem pós-fixada (`%`), `pi` e `ans`.
- Alternância graus/radianos no selo `DEG`/`RAD`.
- Histórico persistente (até 40 cálculos), com reutilização por clique;
  painel escondível (`Ctrl+H` no vidro; botão/atalho no GTK).
- Memória com `MC`, `MR`, `M+`, `M−`, `MS`, indicada pelo selo `M`.
- Cópia do resultado (`Ctrl+C`), pré-visualização do resultado/erro.
- `--version`, `--solve EXPR` e modo console compatível com `gcalccmd`.

## Linha de comando

```sh
roseus-calculator --version
roseus-calculator --solve "2 + 3 * 4"          # 14
roseus-calculator --solve "sin(30)" --degrees  # 0.5
roseus-calculator --solve "sin(0.5235988)" --radians
printf '2 + 3 * 4\nsqrt(2)\nquit\n' | roseus-calculator --gcalccmd
# O pacote instala gnome-calculator e gcalccmd como symlinks do launcher:
printf '2^10\n' | gcalccmd
```

O parse é do launcher/core, então `--solve`, `--gcalccmd`, `--version` e
`--help` funcionam sem GPU, sem GTK e sem wgpu. O modo console lê uma
expressão por linha, mantém `ans` entre linhas e aceita `help`, `version`,
`clear`, `ans`, `degrees`, `radians`, `quit`, `exit`. Conversão de base
(`base`) e variáveis (`store`) não fazem parte.

### Atalhos

| Tecla | Ação |
|---|---|
| `0`–`9`, `,` ou `.` | dígitos e vírgula decimal |
| `+` `-` `*` `/` `^` | operadores |
| `%`, `!` | porcentagem e fatorial |
| `(` `)` | parênteses |
| `Enter` ou `=` | calcula |
| `BackSpace` | apaga o último caractere |
| `Esc` ou `Delete` | limpa a expressão (com modal/menu aberto, `Esc` fecha o modal/menu sem limpar) |
| `Ctrl+C` | copia o resultado |
| `Ctrl+H` | mostra ou oculta o histórico (UI de vidro) |
| `Ctrl+Q` | fecha a janela |
| `F1` | abre o Sobre |

Diferenças de teclado entre as UIs:

- No vidro, `Event::Text` é a fonte dos caracteres digitados (o teclado
  físico funciona em qualquer layout, inclusive ABNT2) e `Enter`, `Esc`,
  `BackSpace`, `Delete`, `F1` vêm das teclas nomeadas. `Ctrl+C`, `Ctrl+H`,
  `Ctrl+Q` são atalhos com `command` (Ctrl no Linux/Windows). `F1` depende do
  patch mínimo no vendor do rust-glass (`Key::F1`, ver `vendor/PATCHES.md`).
- Tecla com foco de teclado (`Tab`): no rust-glass um botão focado por `Tab`
  ativa com `Space`; `Enter` é sempre da calculadora (`=`) porque o atalho
  global o consome antes do botão ver o evento. O uso normal (digitar e `Enter`)
  não usa foco.
- No menu aberto ou com o Sobre aberto o teclado da calculadora não digita:
  `Esc` fecha o modal/menu. `Ctrl+V` (colar) não insere texto na expressão;
  use o campo de cálculo digitando (o clipboard de entrada não é suportado).

## Histórico

`$XDG_DATA_HOME/roseus-calculator/history.tsv` (ou
`~/.local/share/roseus-calculator/history.tsv`), uma linha por conta:
`expressão<TAB>resultado<TAB>ans_anterior` — o mesmo formato do app GTK, então
alternar entre as UIs preserva o histórico. A memória é de sessão.

## Compilar e testar

Toolchain do workspace (launcher, core, GTK): **Rust 1.85** (`cargo`/`rustc`
do trixie), com `--locked`. A UI de vidro exige **Rust 1.90+**:

```sh
# workspace principal (1.85): testes + build do launcher e da UI GTK
cargo test  --manifest-path resources/calculator/Cargo.toml --release --locked
cargo build --manifest-path resources/calculator/Cargo.toml --release --locked
# binários em resources/calculator/target/release/{roseus-calculator,roseus-calculator-gtk}

# UI de vidro (1.90): vendor + calc-core por caminho
ROSEUS_CALCULATOR_GLASS_TOOLCHAIN=/opt/rust-1.90.0/bin ./scripts/build-calculator-deb.sh
```

O tarball oficial do Rust 1.90.0 (x86_64-unknown-linux-gnu, sha256
`bff8974f2d3ee6c0e6ac926b533f65bbdd3697d2c2b925bdae5f45b9eed10a67`) é instalado
em `/opt/rust-1.90.0` pelo `docker/Dockerfile` e pelo CI; quem compila à mão
pode instalar a mesma toolchain em outro prefixo e apontar
`ROSEUS_CALCULATOR_GLASS_TOOLCHAIN` para o `bin/` dela (ou usar `+1.90.0` do
rustup; ou um `cargo` do PATH já >= 1.90). Sem isso,
`scripts/build-calculator-deb.sh` falha com a instrução.

No host trixie/CI o build GTK reaproveita `resources/welcome/target` quando
`GITHUB_ACTIONS=true`; fora disso cada workspace usa o próprio `target/`.

```sh
make calculator        # gera overlay/packages.chroot/roseus-calculator_1:0.7.1_amd64.deb
make verify            # valida manifests, vendor, protocolo, .deb (scripts/checks/calculator.sh)
make release-check     # verify + todos os .deb, sem publicar
```

O `.deb` leva `/usr/bin/{roseus-calculator,roseus-calculator-gtk,roseus-calculator-glass}`,
os symlinks `gnome-calculator` e `gcalccmd` → `roseus-calculator`, o ícone, o
`.desktop`, o marcador `usr/share/roseus-calculator/version` e, em
`usr/share/doc/roseus-calculator/third-party/rust-glass/`, as licenças
MIT/Apache-2.0 e a nota de origem do `rust-glass` vendorizado.

Evidências do piloto (testes, sonda, capturas headless e launcher de ponta a
ponta no host Windows/DX12) e o que ainda falta validar em Debian trixie,
X11/Cinnamon, Vulkan Linux, QEMU e Orca: `docs/evidencias/calculator-glass/`.

## Tema

O GTK usa o CSS canônico em `crates/calculator-gtk/src/theme.rs` (mesmo bloco
de tokens de welcome/monitor/disk). A UI de vidro usa a paleta equivalente em
`resources/calculator-glass/src/theme.rs`: `dark`, accent rosa, presets
regular/thick do rust-glass com dispersão levemente maior, cartão do visor
escuro de encaixe, teclas como preenchimentos sobre o painel de vidro. O
`rust-glass` escolhe Inter e JetBrains Mono pelas fontes instaladas no sistema
(o metapacote `roseus-desktop` traz `fonts-inter` e `fonts-jetbrains-mono`).

## Licença e código de terceiros

MIT para o código Roseus. A UI de vidro embute o `rust-glass` 0.4.0,
vendorizado em `resources/calculator-glass/vendor/rust-glass/`, licenciado
MIT OR Apache-2.0; origem, pin e patches em `vendor/UPSTREAM.md` e
`vendor/PATCHES.md`.
