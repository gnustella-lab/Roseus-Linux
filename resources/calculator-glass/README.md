# Roseus Calculator — UI de vidro (`calculator-glass`)

Janela Liquid Glass da Calculadora Roseus, construída sobre
[`rust-glass`](https://github.com/MasterKPG/rust-glass) 0.4.0 (vendorizado) e
wgpu 30. É a UI padrão quando há GPU utilizável; a janela GTK4/libadwaita de
`resources/calculator/` é o fallback automático. O estado, o motor, o
histórico, a memória e a CLI continuam em `calc-core` (por caminho,
`../calculator/crates/calc-core`), os mesmos do GTK: comportamento idêntico,
inclusive o arquivo `history.tsv`.

## Por que um pacote à parte

O `rust-glass` 0.4.0 exige **Rust 1.90+** (edition 2024, wgpu 30, winit 0.30),
acima do `rustc` 1.85 do Debian trixie que os cinco apps da distro usam como
piso. Manter este pacote fora do workspace `resources/calculator/` evita que
o Cargo resolva wgpu/winit/edition 2024 no workspace GTK: launcher, core e UI
GTK continuam compilando no cargo 1.85, e só este binário usa a toolchain
1.90 (tarball oficial pinado em `/opt/rust-1.90.0` no Docker/CI; ver
`scripts/build-calculator-deb.sh`). O `Cargo.lock` daqui é próprio e
versionado (`--locked`).

## Estrutura

```
resources/calculator-glass/
├── Cargo.toml / Cargo.lock      edition 2024, rust-version 1.90, wgpu 30
├── src/
│   ├── main.rs                  CLI, sonda de GPU, protocolo READY/42, --probe-gpu, --capture
│   ├── app.rs                   App rust-glass: layout, visor, teclas, histórico, menu, Sobre, captura BMP
│   ├── probe.rs                 sonda de adapter wgpu com prazo (3 s) e detecção de adapter de CPU
│   └── theme.rs                 paleta Roseus, tema do rust-glass e opções da janela
└── vendor/
    ├── UPSTREAM.md              origem, tag/commit, o que foi copiado, como atualizar
    ├── PATCHES.md               lista fechada dos patches locais
    ├── upstream.sha256          sha256 dos 49 arquivos pristinos do upstream
    └── rust-glass/              crates/rust-glass da tag v0.4.0 (Cargo.toml standalone)
```

## Janela e interação

- **Tamanho:** 1000×540 (mínimo 900×500), `low_power` preferindo GPU
  integrada; barra de título seguindo o tema escuro. Cabe em 1024×600 como o
  app GTK.
- **Fundo:** três gradientes nas cores do papel de parede da Roseus (ameixa
  `#1a0f16`, rosa profundo `#8e2f5a`, rosa `#e978a0`) para o vidro refratar.
- **Painéis de vidro:** barra superior (marca `r` + "Calculadora" + versão,
  botões `fx`, histórico, copiar e menu), corpo (visor + memória + 40 teclas)
  e histórico lateral (224 pt), com o material `thick` do tema escuro e
  dispersão levemente maior no `regular`/`thick`.
- **Visor:** cartão escuro de encaixe com legenda `EXPRESSÃO`, selo `DEG`/`RAD`
  clicável, selo `M` quando há memória, expressão em JetBrains Mono que
  encolhe de 28 pt até 14 pt (e corta o começo com `…` se ainda não couber) e
  prévia do resultado (`= 8`), do erro (coral) ou do último cálculo
  (`2^10 =`), com as mesmas regras do app GTK.
- **Teclas:** 4×5 científico + 4×5 básico, preenchimentos arredondados sobre o
  painel de vidro com o `PressEffect` do rust-glass (cresce/estica sob
  pressão), classes de cor iguais ao CSS do GTK (dígito, função rosa, operador,
  limpar coral, vírgula, `=` rosa com tinta preta), dicas (tooltips) da tecla
  com atraso de 0,45 s e rótulos de acessibilidade.
- **Memória:** `MC`, `MR`, `M+`, `M−`, `MS` em botões-texto pequenos; cada
  operação mostra o toast do `calc-core` (`Memória: 12`, `Memória vazia`…).
- **Histórico:** lista virtual com `ScrollArea::show_rows` (altura de linha
  46 pt + 2 de espaçamento; custo constante qualquer que seja o tamanho),
  expressão + resultado, clique restaura `expr` e `ans` anteriores via
  `Calc::restore_history`, lixeira limpa (com toast `Histórico limpo`),
  dica "Clique para reutilizar", rolagem ao topo quando entra conta nova e
  estado vazio com ícone e texto. O painel anima a largura em mola
  (`Tuning::SMOOTH`) ao esconder/mostrar, e o corpo ocupa o espaço.
- **Barra superior:** botões `Button`/`MenuButton` do rust-glass (com
  tooltip e `ctx.access_label`). O menu (`Icon::Ellipsis`) tem Copiar resultado
  (Ctrl+C), Limpar histórico, Sobre a Calculadora (F1) e Sair (Ctrl+Q); o
  modal `Sobre` é o `modal` do framework com marca `r`, nome, versão e texto.
- **Teclado:** ver a tabela em `resources/calculator/README.md`. Caracteres
  vêm de `ctx.input.text` (`Event::Text`) e são mapeados por
  `calc_core::act_for_char`; `Enter`, `Esc`, `Backspace`, `Delete` e `F1` vêm
  das teclas nomeadas. Com `command` (Ctrl no Linux/Windows) só valem os
  atalhos; texto (inclusive colar) não entra na expressão.

## Protocolo com o launcher

Definido em `calc_core::protocol` (as duas pontas usam as mesmas constantes):

| Constante | Valor | Papel |
|---|---|---|
| `READY_LINE` | `ROSEUS_CALCULATOR_GLASS_READY` | linha no stdout quando `LAUNCHER_ENV` está no ambiente, impressa no primeiro `update` |
| `EXIT_NO_GPU` | `42` | saída quando não há GPU utilizável antes da janela existir (ou `run()` falha antes do primeiro quadro) |
| `LAUNCHER_ENV` | `ROSEUS_CALCULATOR_LAUNCHER` | marca posta pelo launcher no filho glass; sem ela a linha READY não é impressa |

Fluxo em `main.rs`:

1. Modos internos primeiro: `--probe-gpu` e `--capture DIR`.
2. CLI do console (`--solve`, `--version`, `--help`, `--gcalccmd`) via
   `calc_core::cli`: sai sem tocar em GPU.
3. `probe::probe_adapter()` — thread com prazo de 3 s, mesmo
   `InstanceDescriptor`/`request_adapter` do `Gpu` do rust-glass. Sem adapter
   ou prazo estourado sai **42**. Adapter de CPU (`DeviceType::Cpu`, lavapipe/
   WARP) só é aceito quando o binário **não** foi chamado pelo launcher
   (`--ui=glass` forçado ou execução direta); no modo `auto` sai 42 para o
   launcher cair no GTK.
4. `rust_glass::run(options, app)`. No primeiro `update` (depois de `create`
   ter criado janela, adapter, superfície e renderer) a linha READY é impressa
   se `ROSEUS_CALCULATOR_LAUNCHER` existe, e `ready` (Arc<AtomicBool>) vira
   `true`. Se `run()` devolver `Err`, sai 42 quando `ready == false` e foi o
   launcher que chamou; caso contrário sai 1 com a mensagem no stderr.

O launcher (`resources/calculator/crates/calculator-launcher`) espera READY
com prazo de 12 s; sem ela e com código 42 (ou prazo estourado, binário
ausente ou falha antes de READY), executa `roseus-calculator-gtk`.

## Diagnóstico e QA sem janela

```sh
# Sonda de GPU: imprime o adapter e sai 0; sem GPU (ou só CPU) sai 42.
roseus-calculator-glass --probe-gpu

# Renders headless (Headless do rust-glass, qualidade Full, 1.0 ppp) gravados
# como BMP 24 bits em DIR: principal-1000x540, historico-oculto-1000x540,
# sobre-1000x540 e principal-900x500. Precisa de GPU (não abre janela).
roseus-calculator-glass --capture /tmp/glass-captures
```

As capturas usam `Calc::blank` (não leem nem gravam o histórico do usuário) e
um estado de demonstração com duas contas no histórico, memória 12 e
`3.5*2+1` em edição com prévia `= 8`. O BMP é escrito por `write_bmp` em
`src/app.rs`, sem dependências extras.

Testes sem GPU usam `Context::begin_frame`/`end_frame` (como o guia do
rust-glass): layout nos dois tamanhos, digitação/Enter, Escape/Backspace,
Ctrl+C/H/Q, F1/Sobre/Escape, clique na tecla `7`, clique no selo DEG e
cabeçalho do BMP. Testes do próprio framework (o `tests/interaction.rs` do
upstream não precisa de GPU): `cargo +1.90.0 test --manifest-path
resources/calculator-glass/Cargo.toml -p rust-glass --locked` (ou
`--workspace` a partir daqui; o vendor é membro do workspace, então não crie
`Cargo.lock` dentro de `vendor/`).

## Compilar e testar

```sh
# Com a toolchain 1.90 (ex.: /opt/rust-1.90.0/bin/cargo), de resources/calculator-glass:
cargo test --release --locked          # testes deste pacote (sem GPU)
cargo build --release --locked         # binário roseus-calculator-glass
ROSEUS_CALCULATOR_GLASS_TOOLCHAIN=/opt/rust-1.90.0/bin ../../scripts/build-calculator-deb.sh
```

O `.deb` (montado por `scripts/build-calculator-deb.sh`) instala
`/usr/bin/roseus-calculator-glass`, declara `libvulkan1` e
`mesa-vulkan-drivers` em `Depends`, e embute as licenças MIT/Apache-2.0 e a
nota de origem do rust-glass em
`/usr/share/doc/roseus-calculator/third-party/rust-glass/`.

## Vendor do rust-glass

Cópia da crate `crates/rust-glass` da tag `v0.4.0` (commit
`92ca11a5902f4804cac4dda4d287b0f44c18914d`), sem `examples/`, `preview/` nem
documentação de release. Somente três arquivos diferem do upstream, listados
em `vendor/PATCHES.md`:

1. `Cargo.toml` — metadados literais (`version = "0.4.0+roseus.1"`,
   `edition = "2024"`, `rust-version = "1.90"`, licença, repositório) para
   compilar como dependência de caminho fora do workspace original;
2. `src/input.rs` + `src/app.rs` — patch mínimo que expõe `Key::F1`
   (`NamedKey::F1 => Key::F1`) para o atalho F1 → Sobre da calculadora.

`vendor/upstream.sha256` guarda os hashes dos arquivos pristinos e
`scripts/checks/calculator.sh` reprova qualquer divergência fora desses três
arquivos. Atualizar para uma tag nova: ver `vendor/UPSTREAM.md`.

## Tema e fontes

`src/theme.rs` replica os tokens do pack (rosa `#e978a0`, rosa forte
`#cf5687`, rosa suave `#f4a9c6`, tinta `#0e0e10`, texto `#f2f3f5`/`#9a9ca3`/
`#72747c`, coral `#ff5a5f`, superfícies `#202126`/`#17181b` do visor e
`#2e3036`/`#373941` das teclas) e ajusta `Theme::dark`, `accent` e os
materiais. Os nomes de fonte ficam por conta do `TextEngine` do rust-glass:
ele prefere Inter e JetBrains Mono antes das fontes de fallback, e a Roseus
instala ambas via `fonts-inter`/`fonts-jetbrains-mono` (no metapacote
`roseus-desktop`). Em host sem essas fontes, cai em Segoe UI/Cantarell e
Cascadia/DejaVu sem tofu.

## Limitações conhecidas

- A janela de vidro não tem campo de texto editável (a edição é o teclado da
  calculadora; `Ctrl+V` não cola), como no app GTK.
- No X11, o winit usa o basename de `argv[0]` como `WM_CLASS`; o launcher
  inicia o glass (e o GTK) com `argv[0] = roseus-calculator` para o
  `WM_CLASS` bater com o `Exec=` do `.desktop` e o Cinnamon achar o ícone do
  tema. Invocar o binário glass direto usa `roseus-calculator-glass` como
  classe (ícone padrão). `Options.icon` do rust-glass não é usado.
- Em GPU fraca o próprio rust-glass reduz a qualidade do vidro (`Quality::Auto`)
  para manter o quadro; `info.gpu.quality` aparece no `RUST_GLASS_TRACE`.
- Em VM/sem Vulkan a janela de vidro não abre em `auto` (cai no GTK); com
  `--ui=glass` abre com adapter de CPU, lenta.
