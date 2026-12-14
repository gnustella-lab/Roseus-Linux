# Design do instalador Roseus (`roseus-setup`)

Este documento descreve o tema GTK4/libadwaita do instalador e como ele
consome o snapshot do **Roseus Design Pack**. A fonte de verdade é
`resources/setup/design/tokens.json` (com o espelho `tokens.css`); o tema
gerado fica em `resources/setup/crates/setup-ui-kit/src/theme.rs`.

## Arquivos

| Arquivo | Papel |
|---|---|
| `resources/setup/design/tokens.json` | snapshot DTCG do design pack (`gnustella-lab/roseus-design-pack`) |
| `resources/setup/design/tokens.css` | espelho CSS do mesmo snapshot (fontes, cores, raios, espaço, movimento) |
| `resources/setup/design/licenses/` | licenças Inter (OFL), JetBrains Mono (OFL) e Lucide (ISC) |
| `resources/setup/design/icons/lucide/` | subset Lucide usado pela UI; traços em `currentColor`, sem hex |
| `scripts/gen-setup-tokens.py` | gera o bloco de tokens em `theme.rs` e valida com `--check` |
| `resources/setup/crates/setup-ui-kit/src/theme.rs` | `pub fn install()`, named colors e classes base do instalador |

O snapshot foi baixado do repositório privado do design pack; `--check` não
usa rede. O tema embute o snapshot no binário (sem carregar arquivos em
tempo de execução), como fazem os demais apps Roseus.

## Paleta

A identidade usa rosa `#E978A0` como assinatura/CTA (~2% da tela), texto
sobre rosa em tinta `#0E0E10`, superfícies grafite no escuro e claras no
tema claro. Verde é conclusão, âmbar atenção, coral/vermelho perigo.

### Marca e acentos (iguais nos dois temas)

| Token | @define-color | Valor |
|---|---|---|
| `--roseus-rose` | `ROSE` | `#e978a0` |
| `--roseus-rose-strong` | `ROSE_STRONG` | `#a83e63` |
| `--roseus-rose-soft` | `ROSE_SOFT` | `#f2a0ba` |
| `--roseus-ink` | `INK` | `#0e0e10` |
| `--roseus-paper` | `PAPER` | `#f7f3ed` |
| `--roseus-cream` | `CREAM` | `#fbf8f2` |
| `--green` / `--amber` / `--coral` / `--red` | `GREEN` / `AMBER` / `CORAL` / `RED` | `#34c759` / `#ffb224` / `#ff5a5f` / `#ff453a` |
| `--error-fg` / `--warning-fg` / `--success-fg` | `ERROR_FG` / `WARNING_FG` / `SUCCESS_FG` | `#fa827b` / `#fbc663` / `#6dd488` |

Outros acentos do pack (`BLUE`, `VIOLET`, `TEAL`, `PINK`, `MINT`) também
são exportados, mas o instalador deve preferir rosa para marca/CTA e
verde/âmbar/coral/vermelho apenas para estado.

### Semânticos

| @define-color | Escuro (`.theme-dark`) | Claro (`.theme-light`) |
|---|---|---|
| `BG_WINDOW` | `#24262a` | `#f2f3f5` |
| `BG_CHROME` | `#232428` | `#eceef2` |
| `BG_CONTENT` | `#212327` | `#ffffff` |
| `BG_SIDEBAR` | `#1f2125` | `#eceef2` |
| `BG_CARD` | `#34363b` | `#ffffff` |
| `BG_FIELD` | `#303238` | `#e9eaee` |
| `BG_ELEVATED` | `#383a40` | `#ffffff` |
| `BG_HOVER` | `#2c2e33` | `#e5e7eb` |
| `BG_SELECTED` | `#3b3e45` | `#dadce0` |
| `TEXT` | `#f2f3f5` | `#1d1d1f` |
| `TEXT_2` | `#9a9ca3` | `#6e6e73` |
| `TEXT_3` | `#70727a` | `#9a9aa1` |
| `TEXT_4` | `#55575e` | `#b9b9bf` |
| `SEPARATOR` / `BORDER` / `BORDER_STRONG` | rgba branco 0.075 / 0.09 / 0.16 | rgba preto 0.075 / 0.09 / 0.16 |
| `OVERLAY` | rgba preto 0.45 | rgba preto 0.28 |

O pack também define `BG_INVERSE`, `TEXT_INVERSE`, `HIGHLIGHT`, `GLASS`,
`GLASS_STRONG`, `FLOAT_BG`, `TOOLTIP_BG`, `TOOLTIP_TEXT` e `ICON_MUTED`.
As cores do libadwaita (`window_bg_color`, `headerbar_bg_color`,
`card_bg_color`, `accent_bg_color`, `destructive_bg_color`, etc.) são
mapeadas para os mesmos tokens em ambos os temas.

## Tipografia

- **Inter** em toda a interface (`FONT_UI`), com tracking negativo leve nos
  títulos (o pack define `-0.025em` display e `-0.035em` tight); sentence
  case, sem exclamações e sem emoji.
- **JetBrains Mono** somente em dados técnicos (`FONT_MONO`): disco, tamanho,
  dispositivo, hostname, log.
- Escala do pack: 12/13/14 px para UI, 20/24/28 px para títulos; line-height
  tight 1.12, ui 1.32, body 1.55.

## Espaço, raios e movimento

- Espaço base do pack: 2, 4, 6, 8, 10, 12, 14, 16, 20, 24, 28, 32, 40, 48 px.
  Usar 4/8/12/16/24/32 como ritmo principal.
- Raios: botões 6–8 px (`RADIUS_SM`/`RADIUS_MD`), cartões 10–12 px
  (`RADIUS_LG`/`RADIUS_XL`), janela/overlay 14–16 px
  (`RADIUS_2XL`/`RADIUS_WINDOW`), pílulas 999 px.
- Movimento curto: 120 ms (`MOTION_FAST_MS`), 180 ms
  (`MOTION_BASE_MS`), 320 ms (`MOTION_SLOW_MS`); a UI deve evitar animações
  longas e respeitar redução de movimento quando houver.

## API do tema (`setup_ui_kit::theme`)

```rust
use setup_ui_kit::theme;

theme::install();
```

`install()` registra um `gtk::CssProvider` em
`gtk::STYLE_PROVIDER_PRIORITY_USER` para o display padrão, como em
`resources/welcome/src/theme.rs`, e escolhe `DARK_TOKENS_CSS` ou
`LIGHT_TOKENS_CSS` conforme `adw::StyleManager::default().is_dark()`.
Também escuta `connect_dark_notify`, então a UI acompanha a troca
claro/escuro em tempo real. O provider não força `ColorScheme::ForceDark`;
o live usa o esquema escuro do sistema e o app também funciona no claro.

O módulo gerado `setup_ui_kit::theme::tokens` expõe as cores (`ROSE`,
`DARK_BG_WINDOW`, `LIGHT_BG_WINDOW`, ...), `FONT_UI`, `FONT_MONO`,
espaçamento (`SPACE_*`), raios (`RADIUS_*`) e durações
(`MOTION_*_MS`). Widgets que precisem de cor em Rust devem usar essas
constantes em vez de literais.

### Classes CSS base

| Classe | Uso |
|---|---|
| `.setup-title` | título de página (Inter 700, ~1.85em) |
| `.setup-subtitle` | subtítulo/descrição de página (`TEXT_2`) |
| `.setup-section` | rótulo de seção/bloco |
| `.setup-card` | cartão de conteúdo (`BG_CARD`, borda, raio 12, padding 16) |
| `.setup-hero` | destaque de boas-vindas/resumo (realce suave de rosa) |
| `.setup-muted` | texto secundário (`TEXT_2`) |
| `.setup-danger-text` | mensagem de erro/perigo (`ERROR_FG`) |
| `.setup-success-text` | mensagem de conclusão (`SUCCESS_FG`) |
| `.setup-warning-text` | aviso/atenção (`WARNING_FG`) |
| `.setup-mono` | dados técnicos em JetBrains Mono |
| `.setup-step-rail` | barra lateral de etapas (`BG_SIDEBAR`) |
| `.setup-step-active` | etapa atual (realce rosa + borda esquerda) |
| `.setup-step-done` | etapa concluída (`SUCCESS_FG`) |
| `.setup-progress` | classe no `GtkProgressBar` do fluxo de instalação |
| `.setup-log` | `GtkTextView` do log técnico (mono, `BG_CONTENT`) |
| `.setup-primary` | botão de ação principal (`GtkButton`, rosa/CTA) |
| `.setup-secondary` | botão secundário (neutro com hover rosa) |
| `.setup-destructive` | botão destrutivo/perigo (`RED`/`CORAL`) |
| `.setup-field-error` | erro de campo em `GtkLabel`; em `GtkEntry` marca a borda |

Regras:

- Nada de hex solto fora de `design/tokens.*` e do bloco gerado de
  `theme.rs`; use `@define-color`, `alpha(@TOKEN, ...)` ou constantes de
  `theme::tokens`.
- Não usar emoji nem exclamações; textos calmos e diretos em pt_BR/en_US.
- Uma janela manda; sem dock/pílulas decorativas; evidência (dados reais)
  antes de decoração.

## Gerador e validação

```sh
python3 scripts/gen-setup-tokens.py          # regenera o bloco de tokens em theme.rs
python3 scripts/gen-setup-tokens.py --check  # valida snapshot, CSS e theme.rs (offline)
```

O bloco gerado fica entre `// >>> gen-setup-tokens:begin >>>` e
`// <<< gen-setup-tokens:end <<<`. `--check` verifica:

1. `tokens.json` é JSON válido, com as seções e cores obrigatórias.
2. `tokens.css` espelha os valores do JSON em `:root`, `.theme-dark` e
   `.theme-light`.
3. As licenças de Inter, JetBrains Mono e Lucide estão presentes.
4. `theme.rs` está sincronizado com o snapshot, contém todas as
   `@define-color` obrigatórias e todas as classes base, tem `pub fn install()`
   e não tem hex nem `rgb()/rgba()` literais fora do bloco de tokens.

## Licenças

- **Inter** — SIL Open Font License 1.1 (`design/licenses/LICENSE-Inter.txt`).
- **JetBrains Mono** — SIL Open Font License 1.1
  (`design/licenses/LICENSE-JetBrainsMono.txt`).
- **Lucide Icons** — ISC License (`design/licenses/LICENSE-Lucide.txt`),
  incluindo os ícones derivados de Feather listados no arquivo.
