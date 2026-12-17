# Evidências — UI de vidro da calculadora (rust-glass)

Data: 2026-12-17. Estas são as verificações possíveis no host de
desenvolvimento (Windows 11) durante a implementação do piloto. O que depende
de Debian trixie, X11/Cinnamon, Vulkan Linux, QEMU ou Orca está listado no
fim como **pendente** — não foi executado aqui.

## Ambiente

- Windows 11 (10.0.26300), `x86_64-pc-windows-gnu`.
- Rust 1.90.0 (toolchain própria do piloto) e Rust 1.85.1 (mesmo piso do
  trixie) via rustup; `cargo --locked` nos dois workspaces.
- `w64devkit` 2.12.1 (GCC 16.2 / mingw-w64) como linker do alvo GNU.
- GPU: `Intel(R) UHD Graphics (Dx12, IntegratedGpu)` — adapter retornado pela
  sonda (`--probe-gpu`) via wgpu 30/DirectX 12; o headless também renderizou
  por esse adapter.
- Testes em `dev`; também foi compilado o perfil `release` (`cargo +1.90.0
  build --release --locked`, 8m07s no host, sem avisos) e o launcher `release`
  no Rust 1.85.1 (`cargo +1.85.1 build --release --locked`). Os `Cargo.lock`
  versionados são os mesmos (`--locked`).
- Para compilar a UI GTK neste host: MSYS2 portátil (`C:\tools\msys64`) com
  `mingw-w64-ucrt-x86_64-gtk4` 4.24.2, `mingw-w64-ucrt-x86_64-libadwaita`
  1.10.0 e `mingw-w64-ucrt-x86_64-pkgconf`; w64devkit GCC 16.2 como linker;
  `PKG_CONFIG` do ucrt64 no PATH (o MSYS2 atual só publica GTK4/libadwaita em
  `ucrt64`/`clang64`, não mais em `mingw64`/msvcrt). O código usa gtk4-rs
  0.10.3 (`v4_10`) e libadwaita 0.8.1 (`v1_4`), os mesmos pinos do
  `Cargo.lock`.

## 1. Testes automatizados

| Suíte | Resultado |
|---|---|
| `cargo +1.85.1 test --manifest-path resources/calculator/Cargo.toml -p roseus-calc-core -p roseus-calculator --locked` | 28 `calc-core` + 9 `calculator-launcher`, 0 falhas |
| `cargo +1.85.1 test --manifest-path resources/calculator/Cargo.toml --release --locked` (workspace, GTK real via MSYS2 ucrt64 — seção 4) | 28 `calc-core` + 9 launcher, 0 falhas; `roseus-calculator-gtk` compilado e executado |
| `cargo +1.90.0 test --manifest-path resources/calculator-glass/Cargo.toml --locked` | 12 testes do app glass, 0 falhas |
| `cargo +1.90.0 test --manifest-path resources/calculator-glass/Cargo.toml -p rust-glass --locked` | vendor: 46 unitários + 30 `tests/interaction.rs` + 37 doctests, 0 falhas |

Cobertura do app glass sem GPU (`Context::begin_frame`/`end_frame`): layout
1000×540 e 900×500 (teclas >= 40 pt), modo básico ocupando a coluna, histórico
oculto alargando o corpo, digitação + Enter no mesmo lote, Escape/Backspace/
Delete, Ctrl+C (resultado com vírgula), Ctrl+H, Ctrl+Q, F1→Sobre com Escape
fechando sem limpar a conta, clique na tecla `7` e no selo DEG, cabeçalho BMP.

## 2. Sonda de GPU e capturas headless

`roseus-calculator-glass.exe --probe-gpu`:

```text
Intel(R) UHD Graphics (Dx12, IntegratedGpu)
```

(exit 0). Sem adapter, ou com apenas adapter de CPU, o comando sai 42 com o
motivo no stderr; não há lavapipe neste host, então a classificação de CPU do
`probe` não foi exercitada em runtime — o caminho de saída 42 do launcher foi
exercitado com um glass falso que sai 42 (item 3).

`roseus-calculator-glass.exe --capture DIR` gravou os quatro BMPs (24 bits,
via `write_bmp` do app) e eles foram convertidos para PNG com
`System.Drawing` só para inspeção:

| Arquivo | Estado |
|---|---|
| `principal-1000x540.png` | janela padrão: histórico com duas contas, memória 12, `3,5 × 2 + 1` com prévia `= 8` |
| `principal-900x500.png` | tamanho mínimo; teclas com ~41,6 pt de altura, tudo dentro da janela |
| `historico-oculto-1000x540.png` | painel de histórico escondido, corpo centralizado na largura |
| `sobre-1000x540.png` | modal Sobre aberto (vidro espesso + véu) |

As capturas usam `Calc::blank` (não leem nem gravam o histórico real do
usuário) e `Headless::new(..., 1.0)` (qualidade `Full`). Os frames mostram o
tema escuro Roseus, os três painéis de vidro, o visor com selos DEG/M, as 40
teclas com as mesmas classes de cor do CSS GTK, o histórico virtual, o menu
fechado e o modal Sobre.

## 3. Launcher de ponta a ponta (Windows)

- **Auto, GPU presente:** copiados `roseus-calculator.exe` e
  `roseus-calculator-glass.exe` (release) lado a lado e executado o launcher
  sem argumentos. O launcher disparou o glass com
  `ROSEUS_CALCULATOR_LAUNCHER=1`, recebeu `ROSEUS_CALCULATOR_GLASS_READY` e
  saiu com código 0 em ~6,0 s (build release; o debug com cache quente saiu
  em 3–6 s e na primeira execução fria chegou perto do prazo de 12 s do
  launcher); o processo `roseus-calculator-glass` continuou como dono da
  janela (encerrado à mão no teste). `--probe-gpu` isolado leva ~126 ms: o
  tempo restante no Windows é a criação da janela/DX12 e o primeiro quadro do
  wgpu (o upstream reporta ~0,3 s no primeiro frame em Vulkan/Intel Linux, a
  medir no ISO/hardware). `--capture` release (4 renders headless, cada um
  com device próprio) levou ~10,9 s.
- **Auto, sem GPU:** com `ROSEUS_CALCULATOR_GLASS_BIN` apontando para um
  script que sai 42 e `ROSEUS_CALCULATOR_GTK_BIN` para um script que registra
  `GTK-FALLBACK-RAN` e sai 7, o launcher imprimiu
  `UI de vidro indisponível (sem GPU Vulkan/DX12/Metal utilizável); abrindo a
  janela GTK.`, executou o helper GTK e propagou o código 7.
- **CLI:** `--version` → `roseus-calculator 0.7.1`; `--solve "2+3*4"` → `14`
  (launcher e glass); `--ui` com valor inválido → stderr + código 2.
  `printf '2^10\n' | roseus-calculator --gcalccmd` → `1024`.
- **Validação estática:** `bash -n` nos scripts alterados e
  `bash scripts/checks/calculator.sh` — todas as checagens de fontes,
  manifests (versão única, 1.85/1.90, perfis), vendor (pin v0.4.0, patch F1,
  49 arquivos de `upstream.sha256` com só os 3 declarados divergindo),
  protocolo compartilhado e documentação passaram; a única falha foi
  `overlay/packages.chroot/roseus-calculator_1:0.7.1_amd64.deb (ausente)`,
  esperada porque este host não tem `dpkg-deb`/Debian para montar o pacote.

## 4. UI GTK de fallback compilada e executada (Windows, GTK4 real)

- `cargo +1.85.1 test --manifest-path resources/calculator/Cargo.toml --release
  --locked` (com o GTK4/libadwaita do MSYS2 ucrt64 no PATH): compilou todo o
  workspace, incluindo `gtk4` 0.10.3, `libadwaita` 0.8.1 e
  `roseus-calculator-gtk`; resultados: `calc-core` 28/28,
  `calculator-launcher` 9/9, `roseus-calculator-gtk` 0/0 (compilou), doc-tests
  0. O build levou alguns minutos em 2 jobs (host de 4 GB).
- `cargo +1.85.1 build --manifest-path resources/calculator/Cargo.toml
  --release --locked` (2m47s): gerou `resources/calculator/target/release/
  roseus-calculator-gtk.exe` (o mesmo comando gera o launcher).
  `roseus-calculator-gtk.exe --version` → `roseus-calculator 0.7.1`;
  `--solve "2+3*4"` → `14`; `--solve "sin(30)" --degrees` → `0.5`;
  `printf '2^10\n' | ... --gcalccmd` → `1024`.
- Janela real: executado `roseus-calculator-gtk.exe --degrees` com o
  `ucrt64/bin` no PATH; depois de 7 s o processo continua vivo, `Responding =
  True`, `MainWindowTitle = "Calculadora"`, stderr vazio (encerrado à mão).
- Fallback do launcher com a GTK real: launcher `release` + `.cmd` falso como
  glass (sai 42) e `ROSEUS_CALCULATOR_GTK_BIN` apontando para o
  `roseus-calculator-gtk.exe`; o launcher imprimiu
  `UI de vidro indisponível (sem GPU Vulkan/DX12/Metal utilizável); abrindo a
  janela GTK.`, abriu a janela real `Calculadora` e ficou aguardando (no
  Windows `run_gtk` espera o filho; no Unix é `exec`).
- Isto valida tipos, API gtk4-rs/libadwaita-rs, link e execução da UI GTK
  contra GTK 4.24.2/libadwaita 1.10 no Windows. **Não** substitui o build em
  Debian trixie (GTK 4.18/libadwaita 1.7, headers diferentes) nem a sessão
  X11/Cinnamon; por isso os itens abaixo continuam pendentes.

## Pendente (rodar em Debian trixie/CI/hardware)

- `make calculator` (com `ROSEUS_CALCULATOR_GLASS_TOOLCHAIN`), `make verify`,
  `make release-check` em trixie, incluindo `dpkg-deb` do `.deb` e as
  checagens novas de `scripts/checks/calculator.sh` sobre o pacote montado.
  (Este host é Windows sem admin, sem WSL/Docker/QEMU e com 4 GB de RAM; não
  há como rodar um Debian trixie real aqui.)
- Workflow `build-iso.yml` com a instalação da toolchain 1.90.0 pinada e o
  cache de `resources/calculator-glass/target`.
- Sessão X11/Cinnamon real: janela de vidro no hardware, ícone na barra de
  tarefas (WM_CLASS via `argv[0] = roseus-calculator`), tooltips, menu aberto
  e clique fora fechando, teclado ABNT2, F1, `Ctrl+H`/`Ctrl+C`/`Ctrl+Q`.
- GPU Linux com Vulkan (Intel/AMD/NVIDIA proprietária) e VM/QEMU sem GPU com
  lavapipe: `--probe-gpu` deve sair 42, o `auto` deve abrir o GTK e
  `--ui=glass` deve abrir o vidro lento com adapter de CPU.
- Orca (acessibilidade) sobre os botões/teclas e o modal.
- Medição de tempo de abertura e uso de GPU com `RUST_GLASS_TRACE` no ISO
  final; tamanho do `.deb`/ISO antes e depois.
