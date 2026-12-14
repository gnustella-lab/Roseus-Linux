# roseus-welcome

Aplicativo de boas-vindas da **Roseus Linux 0.5.1** (edição Centifolia).
GTK4 + libadwaita, escrito em Rust, com navegação responsiva e dados reais do
sistema — nenhuma tela é mockup.

Abre sozinho na sessão ao vivo pelo autostart (`data/roseus-welcome-autostart.desktop`,
instalado em `/etc/xdg/autostart/`) e fica no menu depois de instalar. O
motor do `roseus-setup` remove o autostart no sistema instalado; o
`.desktop` do menu permanece.

## Páginas

| Id | Página | Conteúdo |
|---|---|---|
| `inicio` | Início | Marca, sessão ao vivo, instalação confirmada, resumo da máquina e primeiros passos |
| `drivers` | Drivers | Vídeo, rede, DKMS e firmware, só leitura e em segundo plano |
| `aplicativos` | Aplicativos | Catálogo real da imagem, busca e abertura da loja |
| `atalhos` | Atalhos | Atalhos do Cinnamon com busca por função ou tecla |
| `sobre` | Sobre | Versão, links, detalhes técnicos e licença |

Os ids são contrato público: `--page=<id>`, os atalhos Alt+1..5 e os links
internos dependem deles.

## Navegação responsiva

- Acima de 900 px: as cinco seções ficam no cabeçalho (`AdwViewSwitcher`).
- Abaixo de 900 px: o seletor do cabeçalho sai e uma barra inferior entra,
  via `AdwBreakpoint`. Nada de barra lateral fixa apertando o conteúdo.
- A janela padrão é 1000×600 e continua utilizável a 1024×600; todo conteúdo
  é rolável e limitado por `AdwClamp` (máximo de 900 px).

O wordmark é sempre `roseus` em minúsculas, sem ponto final, com apenas o `r`
em rosa (`#e978a0`). O quadrado da marca é grafite com o `r` rosa.

## Instalação na sessão ao vivo

A página Início detecta a sessão ao vivo por `/run/live/medium`,
`/lib/live/mount/medium` ou `/run/casper` (`system::live_session`). O botão
**Instalar a Roseus** abre um `AdwMessageDialog` que explica o risco de
particionamento e só então chama o instalador.

`system::installer_available` e `system::launch_installer` preferem o
instalador próprio: se `roseus-setup` existe no `PATH`, ele é executado
diretamente, sem `pkexec` — a UI roda como usuário e só o motor
(`roseus-setup-engine --stdio`) pede privilégio via `pkexec`. Se
`roseus-setup` não existir e `calamares` existir, o app mantém o fallback
`pkexec calamares`. Se nenhum dos dois estiver na imagem, o app avisa em vez
de falhar.

Nada eleva privilégio ao abrir a janela. No sistema instalado, o botão vira
“Reabrir instalador” e o texto muda para o contexto de reinstalação.

## Drivers sem bloquear

`system::spawn_driver_scan` roda a varredura numa thread e envia um retrato por
etapa (`lspci -k`, `dkms status`, `fwupdmgr get-devices`) por canal. A UI
consome com polling curto no loop principal, mostra spinner e preenche vídeo,
rede, DKMS e firmware conforme cada etapa termina. Um comando lento (limite de
12 s por processo) não congela a janela.

As consultas rodam como o usuário, sem shell, com `LC_ALL=C.UTF-8`. As
sugestões de instalação são texto para revisar e copiar; o botão
**Atualizações** apenas abre o app de firmware. A página também copia o
diagnóstico completo para a área de transferência.

## Resumo do sistema

Lido em tempo de execução de:

- `/usr/lib/os-release` (com queda para `/etc/os-release` e `--os-release`);
- `/proc/sys/kernel/osrelease`, `/proc/sys/kernel/hostname`;
- `/proc/meminfo` (`MemTotal`) e `/proc/cpuinfo` (`model name`);
- `XDG_CURRENT_DESKTOP` e `XDG_SESSION_TYPE`;
- arquitetura de compilação (`std::env::consts::ARCH`).

Parsers puros (`parse_os_release`, `parse_meminfo_mib`, `parse_cpu_model`,
`parse_lspci`, `pretty_accel`, `filter_apps`) têm testes unitários que não
dependem do hardware nem de display.

## Linha de comando

```text
roseus-welcome [--page=<página>] [--os-release=<arquivo>]
roseus-welcome --version
roseus-welcome --help
```

- `--page` aceita `inicio`, `drivers`, `aplicativos`, `atalhos`, `sobre` e
  também a forma separada (`--page drivers`).
- `--os-release` aponta para outro arquivo os-release (útil em teste).
- Página inválida cai em `inicio` com aviso no stderr.
- `GtkApplication` usa `NON_UNIQUE`: cada invocação abre a própria janela.

Atalhos do app: `Alt+1`..`Alt+5` trocam de página, `Ctrl+I` abre a confirmação
do instalador e `Ctrl+Q` fecha a janela.

## Estrutura

```text
resources/welcome/
├── Cargo.toml / Cargo.lock      # versão e dependências geridas pelo release
├── README.md                    # este arquivo
├── data/                        # .desktop, autostart e ícone do app
└── src/
    ├── main.rs                  # CLI, janela, navegação responsiva, ações
    ├── theme.rs                 # tokens canônicos Roseus + CSS do app
    ├── system.rs                # os-release, /proc, probes, drivers
    └── pages/
        ├── mod.rs               # Ctx, helpers, marca, ids e testes
        ├── inicio.rs            # instalação live, resumo, primeiros passos
        ├── drivers.rs           # varredura incremental e diagnóstico
        ├── aplicativos.rs       # catálogo, busca, loja
        ├── atalhos.rs           # tabela com filtro e chips de tecla
        └── sobre.rs             # marca, links, detalhes, licença
```

## Identidade visual

- Grafite `#24262a` como superfície, tinta `#0e0e10` para texto sobre rosa.
- Rosa `#e978a0` como acento; rosa suave `#f4a9c6` para texto secundário.
- Inter na interface e JetBrains Mono em kernel, memória, comandos e teclas.
- Tokens canônicos do pack replicados em `theme.rs`; as regras específicas do
  welcome ficam depois do bloco de tokens.

## Build e testes

Requisitos: Rust 1.85, GTK 4.10+ e libadwaita 1.4+ (trixie). O app usa
`gtk4 0.10.3` (feature `v4_10`) e `libadwaita 0.8.1` (feature `v1_4`), já
fixados no `Cargo.toml`.

```sh
cargo build --release --locked
cargo test --release --locked
```

O empacotamento `.deb` e a publicação do repositório APT são feitos pelos
scripts do repositório (`scripts/build-welcome-deb.sh`), fora desta árvore de
fonte. Este README não fixa a versão do pacote: ela vem de `Cargo.toml` e é
sincronizada com `VERSION` no release.

## O que o app não faz

- Não instala driver, não altera módulo do kernel e não usa sudo na abertura.
- Não mantém loja própria: usa o GNOME Software com Debian e Flathub.
- Não guarda dados do usuário; a única escrita é a cópia explícita para o
  clipboard.