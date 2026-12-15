# QA visual e aderência ao Roseus Design Pack — instalador Roseus

Documento da Equipe 5 (T5-07) para a branch `feat/instalador-roseus`.
Auditoria **estática** de `setup-ui/src/**`, `setup-ui-kit/src/{theme.rs,widgets.rs,widgets.css}`,
`design/tokens.json`, `design/tokens.css`, `docs/setup/DESIGN.md` e `docs/setup/UX.md`.
Não houve build, execução GTK, QEMU nem captura de tela neste host (sem toolchain Rust e
sem sessão gráfica). O roteiro para validar o que só aparece renderizado está na seção 8.

Referência de commit: `dc6acee` (`setup: equipe 4 (interface GTK4 completa) e icone do instalador`).

---

## 1. Veredito da auditoria estática

| Área | Resultado estático | Observação |
|---|---|---|
| Tokens e ausência de hex solto | **Passa** | Checagens de workspace, hex solto, desktop/cutover, tokens e `gen-setup-tokens.py --check` passam; única falha do `setup.sh` é o `.deb` ainda não construído neste host (ver seção 2) |
| Rosa como CTA e tinta sobre rosa | **Passa com ressalvas** | `INK` sobre `ROSE` = 7,03:1; hover 9,65:1; ativo 5,61:1. Área rosa não foi medida em pixels (limitação) |
| Inter / JetBrains Mono | **Passa com ressalva de tokens** | Inter é a primeira família da UI; JetBrains Mono só em dados técnicos; pacotes `fonts-inter` e `fonts-jetbrains-mono` estão em `roseus-desktop`. Tracking negativo e peso 800 do CSS não seguem os tokens do pack |
| Espaçamento, raios, cartões e callouts | **Passa em grande parte** | Raios e paddings principais dentro do pack; sombra de cartão hardcoded diverge dos shadow tokens; rail sem a classe de tema |
| Copy calma | **Passa** | Nenhum `!` nem emoji em literais de `setup-ui/src`, `setup-ui-kit/src` e `setup-i18n/src`; sem lorem ipsum |
| Janela única sem dock/pílula decorativa | **Passa com ressalva** | Uma `adw::ApplicationWindow`, sem dock/slideshow; sidebar funcional de 252 px não usa a classe de rail e diverge do shell de coluna única do UX |
| Estados, foco, erro e sucesso | **Falha em tema claro e no foco** | Vários pares de texto/estado ficam abaixo de 4,5:1 no tema claro; foco customizado de entrada fica abaixo de 3:1 nos dois temas |
| Tamanhos 1024x600–1920x1080 | **Parcial (estático)** | Scroll vertical + Clamp 880 px existem e não há largura mínima além de 1024x600; rodapé fixo com 4 botões, sidebar não rolável e rótulos sem quebra são riscos em 1024x600 com fonte ampliada |
| Dark/light via libadwaita | **Passa estático** | `StyleManager::default().is_dark()` + `connect_dark_notify`; sem forçar `ForceDark`; troca em tempo real precisa de teste visual |

**Bloqueios de qualidade visual antes da captura final:** P1-01 a P1-04 (seção 5).
As medições de contraste que sustentam o parecer estão na seção 4.

---

## 2. Evidências dos checks estáticos executados

Comandos executados nesta auditoria (sem `cargo`, `make`, `lb` ou QEMU):

```sh
./scripts/checks/setup.sh
# exit 1; todas as checagens ok (workspace, sem hex solto, desktop/icone,
# overlay sem duplicata, cutover do Calamares, recommends, pkexec, engine sem
# sh -c/bash -c, tokens em sincronia, bash -n do build) e UMA falha esperada
# neste host sem build:
# FALHA overlay/packages.chroot/roseus-setup_0.5.1_amd64.deb ausente

./scripts/checks/setup-kit.sh
# setup-kit: ok (exit 0)

python3 scripts/gen-setup-tokens.py --check
# gen-setup-tokens: snapshot válido, theme.rs sincronizado, sem hex solto fora dos tokens (exit 0)

bash -n scripts/checks/setup.sh
bash -n scripts/checks/setup-kit.sh
python3 -c 'compile(open("scripts/gen-setup-tokens.py").read(), "gen", "exec")'
python3 -c 'compile(open("scripts/qa-setup-capture.py").read(), "qa", "exec")'
# todos sem saída de erro

# varredura independente de cores literais em setup-ui/src e nos CSS do kit:
# nenhum `#rgb`/`#rrggbb`/`rgb()`/`rgba()` fora do bloco gerado de theme.rs/tokens

# varredura de copy em literais Rust de setup-ui/src, setup-ui-kit/src e setup-i18n/src:
# nenhum `!` e nenhum emoji encontrados
```

Arquivos esperados de outros workers estavam presentes nesta checagem:
`resources/setup/crates/setup-ui/src/pages/{mod,welcome,locale,disk,advanced,account,summary,progress,finish}.rs`,
`scripts/qa-setup-capture.py`, `scripts/checks/setup-kit.sh` e `scripts/build-setup-deb.sh`.
Não há arquivo de worker faltante a registrar. O `.deb` ainda não existe porque não foi
construído neste host (limitação de build, não de implementação).

---

## 3. Conformidade com o Roseus Design Pack

### 3.1 Tokens e ausência de hex solto

- `theme.rs` é gerado por `scripts/gen-setup-tokens.py` a partir de
  `design/tokens.json`; o `--check` confirma JSON, espelho `tokens.css`,
  licenças (Inter, JetBrains Mono, Lucide), bloco de tokens sincronizado,
  `@define-color` obrigatórias e classes base.
- `setup-ui/src/**` não contém CSS inline, `rgb()/rgba()` nem hex. O hex aparece
  apenas no bloco gerado de `theme.rs` (`theme::tokens` e `*_TOKENS_CSS`).
- `widgets.css` usa somente `@TOKEN` e `alpha(@TOKEN, ...)`. `setup.sh` e a
  varredura independente não acharam hex.
- Observação: os valores de espaço/raio/fonte no CSS são literais (`12px`,
  `16px`, `28px`, `1.7em`), embora existam `SPACE_*`/`RADIUS_*` em
  `theme::tokens`. Hoje batem com o pack, mas não são amarrados ao gerador.

### 3.2 Rosa como assinatura/CTA (~2%) e tinta sobre rosa

- Tokens de marca iguais nos dois temas: `ROSE #e978a0`, `ROSE_STRONG #a83e63`,
  `ROSE_SOFT #f2a0ba`, `INK #0e0e10`.
- Botão primário: `theme.rs:447-466` usa `background @ROSE` e `color @INK`; hover
  `@ROSE_SOFT`/`@INK`; pressionado `@ROSE_STRONG`/`@CREAM`. O par aprovado
  tinta sobre rosa é usado inclusive no `accent_bg_color/accent_fg_color` do
  libadwaita (`theme.rs:196-198` e `:296-298`).
- Outros usos de rosa são funcionais: trilha ativa (fundo 14–18%, borda/inset),
  barra de progresso (`@ROSE`), callout informativo (fundo 7%, borda 20%),
  toggle de senha (texto `@ROSE_SOFT`) e `selection` (35%).
- Estimativa estática de área rosa: CTA ~0,8% de uma janela 1024x600; progresso
  ~0,6%; realces da trilha e callouts somam tipicamente 1–3% dependendo da
  tela. A tela Avançado mantém `encrypt_info` sempre visível (callout informativo
  rosa, `advanced.rs:220-227`) e pode se aproximar ou passar de 2%; isso precisa
  de medição por pixels em screenshot, não sendo possível afirmar com o código
  apenas. Não há bloco decorativo grande de rosa (o `.setup-hero` nem é usado
  pelas páginas).
- Observação de identidade: a marca textual `roseus.` na sidebar usa
  `.setup-title` com `@TEXT` (`app.rs:313-317`), não rosa. O rosa como
  assinatura aparece principalmente no CTA; validar na captura se isso é
  intencional ou se a marca deve receber o acento.

### 3.3 Tipografia

- `window, .background` e `.setup-title`/`subtitle`/`section` usam Inter como
  primeira família (`theme.rs:335-369`); mono usa JetBrains Mono em
  `.setup-mono`, `.setup-log`, `.setup-log-line` e `.setup-progress-percent`
  (`theme.rs:370-373`, `:434-439`; `widgets.css:202-205`, `:220-224`).
- Fallbacks são Cantarell/sans para UI e Fira Code/monospace para mono; não
  substituem o primeiro nome. `fonts-inter`, `fonts-jetbrains-mono` e
  `fonts-firacode` estão no metapacote desktop
  (`resources/metapackages/roseus-desktop/packages:63-65`), então o live deve
  tê-las instaladas.
- Dados técnicos usam mono de forma consistente: caminho/tamanho/partições em
  `disk.rs`, linhas de partição/hash em `summary.rs`, etapa/detalhe em
  `finish.rs`, percentual/log em `progress.rs`. Texto de UI não usa mono.
- **Divergência de tokens (P2-08):** o pack define `letter-spacing` display
  `-0.025em`/tight `-0.035em`, `line-height` e pesos 400/500/600/700; o CSS
  não aplica `letter-spacing` nem `line-height`, e `.setup-page-title` usa
  `font-weight: 800` (`widgets.css:18-19`), fora dos pesos exportados.

### 3.4 Espaçamento, raios, cartões e callouts

- Raios: botões 8 px, campos 8 px, cartões 12 px, callouts/log 10 px, hero 16 px,
  trilha 8 px, progresso 999 px (`theme.rs:376-388, 447-518`;
  `widgets.css:42-45, 104-120, 163-179`). Faixas do pack atendidas (botões
  6–8; cartões 10–12; janela/overlay 14–16).
- Espaçamentos: base 2/4/6/8/10/12/14/16/20/24/28/32 em uso; ritmo principal
  4/8/12/16/24 aceitável. `Page` usa margens fixas 28 px no cabeçalho, conteúdo
  e rodapé e 20/10/8/24 px verticais (`widgets.rs:89-145`).
- Cartões: `setup-card` com `BG_CARD`, borda `BORDER`, padding 16, raio 12
  (`theme.rs:376-382`); `titled_card` usa título/subtítulo com quebra
  (`widgets.rs:444-481`).
- Callouts: base com borda esquerda 3 px e variantes info/warn/danger/success
  com fundo e borda derivados de tokens (`widgets.css:115-154`); título/corpo
  com quebra, corpo selecionável (`widgets.rs:505-545`). A cor nunca é o único
  sinal: sempre há título e corpo textuais.
- **Ressalvas:** a sombra de cartão é `0 8px 24px alpha(@INK, 0.22)` nos dois
  temas (`theme.rs:381`), enquanto o pack tem sombras distintas (luz 0.08 no
  cartão; escuro 0.25). O rail `.setup-step-rail` definido em
  `theme.rs:392-409` não é aplicado pela sidebar em `app.rs:306-320` (P2-01).

### 3.5 Copy calma

- Nenhum ponto de exclamação e nenhum emoji nos literais de UI, kit e catálogo
  compartilhado; sem lorem ipsum, sem `TODO/FIXME` visível.
- Títulos e botões em sentence case/imperativo curto ("Escolha o disco",
  "Revise e confirme", "Instalar Roseus", "Voltar", "Continuar").
- Textos de erro e confirmação descrevem efeito e próxima ação sem promessas
  falsas (ex.: `welcome.rs:267-274`, `summary.rs:53-91`, `account.rs:216-229`).
- Placeholders e dados dinâmicos usam trechos traduzíveis próprios; não foi
  observada concatenação de fragmentos problemática nas telas revisadas.
- O único ponto de estilo é cosmético: mistura de reticências ASCII (`...` em
  `welcome.rs:340`, `locale` etc.) com o caractere `…` em `progress.rs:81-82`;
  não viola o tom, mas pode ser uniformizado.

### 3.6 Janela única, sem dock/pílula decorativa

- `main.rs` cria `adw::Application` `id org.roseus.Setup`; `app.rs:294-331` cria
  uma única `adw::ApplicationWindow` com sidebar + separador + conteúdo. Não há
  `GtkOverlay` decorativo, dock, slideshow, glass/blur ou animação contínua.
- A trilha de etapas usa marcadores circulares numerados de 22 px
  (`widgets.css:42-45`) — funcionais para orientação, não pílulas decorativas;
  porém o rail não recebe a classe de tema (P2-01).

### 3.7 Dark/light via libadwaita

- `theme::install()` (`theme.rs:533-548`) obtém `adw::StyleManager::default()`,
  carrega `DARK_TOKENS_CSS` ou `LIGHT_TOKENS_CSS` e escuta
  `connect_dark_notify` para trocar o provider em tempo real. Não força
  `ColorScheme::ForceDark`.
- `app.rs:292` chama `setup_ui_kit::install_kit()`, que instala tema e
  `widgets.css` (nessa ordem, mesma prioridade `USER`; o CSS do kit é o último e
  sobrescreve classes homônimas como esperado).
- As 22 cores obrigatórias do contrato estão `@define-color` nos dois temas, e
  os named colors do libadwaita mapeiam para os tokens do pack. A troca real
  claro/escuro, inclusive com widgets nativos (DropDown, Switch, CheckButton,
  scrollbar, seleção), só pode ser verificada em sessão GTK.

### 3.8 Movimento e redução

- Não há `transition`, `animation` nem `@keyframes` em `theme.rs`/`widgets.css`.
  As constantes `MOTION_FAST_MS`/`BASE`/`SLOW` existem em `theme::tokens`,
  mas não são usadas pelo CSS.
- Isso evita animações longas, mas não há tratamento explícito de
  `gtk-enable-animations=false`/`enable-animations`: widgets nativos do
  GTK/libadwaita (switch, progresso, foco) ainda dependem do comportamento do
  toolkit. Validar na matriz A-05/Q-10 visual.

---

## 4. Evidências numéricas de contraste (WCAG 2.1)

Metodologia: luminância relativa sRGB de `resources/setup/design/tokens.json`,
razão `(L1+0,05)/(L2+0,05)`. Para cores com alfa, o valor foi composto sobre a
superfície indicada (por exemplo, `alpha(@ROSE, 0.65)` sobre `BG_CARD`).
Limiares: **4,5:1** texto normal; **3:1** texto grande, componentes/ícones e
foco. Valores calculados em 2026-12-14.

### 4.1 Pares principais — tema escuro

| Par (frente sobre fundo) | Razão | Limiar | Resultado |
|---|---:|---:|---|
| `INK` sobre `ROSE` (botão primário / accent) | 7,03:1 | 4,5 | Passa |
| `INK` sobre `ROSE_SOFT` (hover primário) | 9,65:1 | 4,5 | Passa |
| `CREAM` sobre `ROSE_STRONG` (primário ativo) | 5,61:1 | 4,5 | Passa |
| `INK` sobre `RED` / `CORAL` (destrutivo) | 5,66:1 / 6,32:1 | 4,5 | Passa |
| `TEXT` sobre `BG_CONTENT` / `BG_CARD` / `BG_WINDOW` | 14,17 / 10,89 / 13,65 | 4,5 | Passa |
| `TEXT` sobre `BG_FIELD` (entrada) | 11,54:1 | 4,5 | Passa |
| `TEXT_2` sobre `BG_CONTENT` / `BG_WINDOW` | 5,74 / 5,53 | 4,5 | Passa |
| `TEXT_2` sobre `BG_CARD` (dicas/subtítulos em cartão) | **4,41:1** | 4,5 | **Falha** |
| `TEXT_3` sobre `BG_CONTENT` / `BG_SIDEBAR` | 3,28 / 3,36 | 4,5 | Falha |
| `TEXT_3` no marcador pendente (`alpha(TEXT,0.05)` sobre sidebar) | **2,92:1** | 4,5 | Falha |
| `ERROR_FG` sobre `BG_CONTENT` / `BG_CARD` | 6,40 / 4,92 | 4,5 | Passa |
| `WARNING_FG` sobre `BG_CONTENT` / `BG_CARD` | 10,01 / 7,69 | 4,5 | Passa |
| `SUCCESS_FG` sobre `BG_CONTENT` / `BG_CARD` | 8,56 / 6,58 | 4,5 | Passa |
| `CREAM` sobre `BG_CARD` / `BG_SIDEBAR` | 11,41 / 15,21 | 4,5 | Passa |
| `ROSE_SOFT` sobre `BG_CARD` / `BG_SIDEBAR` | 6,05 / 8,07 | 4,5 | Passa |
| Marcador atual `ROSE_SOFT` sobre `alpha(ROSE,0.18)`+sidebar | 6,04:1 | 3,0 | Passa |
| Marcador concluído `GREEN` sobre `alpha(GREEN,0.16)`+sidebar | 5,40:1 | 4,5 | Passa |
| Marcador erro `CORAL` sobre `alpha(RED,0.18)`+sidebar | **4,33:1** | 4,5 | **Falha (margem)** |
| Corpo de callout `TEXT_2` sobre info/warn/danger/success/neutro | 4,97 / 4,70 / 4,99 / 4,81 / 5,03 | 4,5 | Passa |
| `ROSE` sobre `BG_FIELD` (preenchimento da barra) | 4,67:1 | 3,0 | Passa |
| `ROSE` sobre `BG_CONTENT` / `BG_SIDEBAR` | 5,74 / 5,88 | 3,0 | Passa |
| Foco de entrada `alpha(ROSE,0.65)` sobre `BG_CARD` / `BG_FIELD` | **2,71 / 2,82** | 3,0 | **Falha** |
| Sombra de foco `alpha(ROSE,0.35)` sobre `BG_CARD` / `BG_FIELD` | **1,70 / 1,73** | 3,0 | **Falha** |
| Borda de erro `CORAL` sobre `BG_FIELD` / `BG_CARD` | 4,20 / 3,96 | 3,0 | Passa |
| `accent_color` (`ROSE_SOFT`) sobre `BG_WINDOW`/`BG_CONTENT` | 7,59 / 7,88 | 4,5 | Passa |
| `TEXT` sobre seleção (`alpha(ROSE,0.35)` sobre `BG_CONTENT`) | 7,71:1 | 4,5 | Passa |

### 4.2 Pares principais — tema claro

| Par (frente sobre fundo) | Razão | Limiar | Resultado |
|---|---:|---:|---|
| `INK` sobre `ROSE` (botão primário / accent) | 7,03:1 | 4,5 | Passa |
| `INK` sobre `ROSE_SOFT` (hover primário) | 9,65:1 | 4,5 | Passa |
| `CREAM` sobre `ROSE_STRONG` (primário ativo) | 5,61:1 | 4,5 | Passa |
| `INK` sobre `RED` / `CORAL` (destrutivo) | 5,66:1 / 6,32:1 | 4,5 | Passa |
| `TEXT` sobre `BG_CONTENT` / `BG_CARD` / `BG_WINDOW` | 16,83 / 16,83 / 15,16 | 4,5 | Passa |
| `TEXT` sobre `BG_FIELD` (entrada) | 14,00:1 | 4,5 | Passa |
| `TEXT_2` sobre `BG_CONTENT` / `BG_CARD` | 5,07 / 5,07 | 4,5 | Passa |
| `TEXT_2` sobre `BG_WINDOW` | 4,57:1 | 4,5 | Passa (limite) |
| `TEXT_2` sobre `BG_SIDEBAR` (título de etapa pendente) | **4,37:1** | 4,5 | **Falha** |
| `TEXT_3` sobre `BG_CONTENT` / `BG_SIDEBAR` | 2,80 / 2,41 | 4,5 | Falha |
| `TEXT_3` no marcador pendente (`alpha(TEXT,0.05)` sobre sidebar) | **2,19:1** | 4,5 | Falha |
| `ERROR_FG` sobre `BG_CONTENT` / `BG_CARD` | **2,46 / 2,46** | 4,5 | **Falha** |
| `WARNING_FG` sobre `BG_CONTENT` / `BG_CARD` | **1,57 / 1,57** | 4,5 | **Falha** |
| `SUCCESS_FG` sobre `BG_CONTENT` / `BG_CARD` | **1,84 / 1,84** | 4,5 | **Falha** |
| `RED` / `CORAL` / `GREEN` / `AMBER` usados como texto sobre `BG_CONTENT` | 3,41 / 3,05 / 2,22 / 1,80 | 4,5 | Falha (todos) |
| `CREAM` sobre `BG_CARD` (título de cartão) | **1,06:1** | 4,5 | **Falha crítica** |
| `CREAM` sobre `BG_SIDEBAR` (título de etapa atual) | **1,10:1** | 4,5 | **Falha crítica** |
| `ROSE_SOFT` sobre `BG_CARD` (toggle de senha) | **2,00:1** | 4,5 | **Falha** |
| `ROSE_SOFT` sobre `BG_SIDEBAR` / marcador atual composto | **1,72 / 1,48** | 4,5 / 3,0 | **Falha** |
| Marcador concluído `GREEN` sobre `alpha(GREEN,0.16)`+sidebar | **1,71:1** | 4,5 | Falha |
| Marcador erro `CORAL` sobre `alpha(RED,0.18)`+sidebar | **2,12:1** | 4,5 | Falha |
| Corpo de callout `TEXT_2` sobre info/warn/danger/success/neutro | **4,29 / 4,39 / 4,05 / 4,30 / 4,29** | 4,5 | **Falha** |
| `ROSE` sobre `BG_FIELD` (preenchimento da barra) | **2,28:1** | 3,0 | **Falha** |
| `ROSE` sobre `BG_CONTENT` / `BG_CARD` (limite do CTA) | 2,74 / 2,74 | 3,0 | Falha (componente) |
| Foco de entrada `alpha(ROSE,0.65)` sobre `BG_CARD` / `BG_FIELD` | **1,90 / 1,71** | 3,0 | **Falha** |
| Sombra de foco `alpha(ROSE,0.35)` sobre `BG_CARD` / `BG_FIELD` | **1,40 / 1,33** | 3,0 | **Falha** |
| Borda de erro `CORAL` sobre `BG_FIELD` / `BG_CARD` | **2,54** / 3,05 | 3,0 | Falha no campo / passa no cartão |
| `accent_color` (`ROSE_STRONG`) sobre `BG_CONTENT`/`BG_CARD`/`BG_WINDOW`/`BG_FIELD` | 5,94 / 5,94 / 5,35 / 4,94 | 4,5 | Passa |
| `TEXT` sobre seleção (`alpha(ROSE,0.35)` sobre `BG_CONTENT`) | 12,05:1 | 4,5 | Passa |

---

## 5. Achados priorizados e correções propostas

Classificação usada: **P1** = quebra requisito obrigatório de leitura/uso em tema
suportado ou bloqueia aceite visual; **P2** = desvio importante de design pack,
responsividade, consistência ou polimento que deve ser corrigido antes do
release ou justificado.

### P1 — bloqueadores

| ID | Arquivo:linha | Achado | Evidência | Correção proposta |
|---|---|---|---|---|
| **P1-01** | `resources/setup/crates/setup-ui-kit/src/widgets.css:104-107` e `:79-81` | `.setup-card-title` e `.setup-step-title.setup-step-current` usam `@CREAM`. No tema claro, `CREAM #fbf8f2` fica praticamente invisível sobre `BG_CARD #ffffff` (1,06:1) e `BG_SIDEBAR #eceef2` (1,10:1). Afeta todos os títulos de cartão (`titled_card`), o card de boas-vindas/requisitos, o título do log e a etapa atual. | Tabela 4.2; `widgets.rs:444-481` aplica `.setup-card-title`; `welcome.rs:50,95`; `progress.rs:112`. | Trocar a cor para `@TEXT` nesses dois seletores (e revisar qualquer outro uso de `@CREAM` como texto; `CREAM` deve ser superfície/realce, não texto em tema claro). Reexecutar captura 1024x600 light. |
| **P1-02** | `theme.rs:367-369`, `:410-411`, `:510-515`; `widgets.css:63-100`, `:181-193` | Cores de estado usadas como texto no tema claro não passam AA: `ERROR_FG 2,46:1`, `WARNING_FG 1,57:1`, `SUCCESS_FG 1,84:1` sobre branco; `CORAL/GREEN` nos marcadores e títulos de etapa ficam 1,71–2,63:1; `ROSE_SOFT` no toggle de senha fica 2,00:1 e no marcador atual 1,48:1. Isso atinge erros de campo (`.setup-field-error`), força de senha (`.setup-danger/success/warning-text` em `account.rs:270-292`), etapas concluídas/com erro e botão Mostrar/Ocultar. | Tabelas 4.1/4.2; tokens de acento são iguais nos dois temas e foram calibrados para fundo escuro. | Definir tokens semânticos de frente para o tema claro (ex.: `LIGHT_ERROR_FG`, `LIGHT_WARNING_FG`, `LIGHT_SUCCESS_FG` suficientemente escuros, ou usar `@TEXT`/texto principal + ícone/rótulo) no design pack/`gen-setup-tokens.py`; usar `@accent_color`/`@ROSE_STRONG` no toggle em claro e `@ROSE_SOFT` no escuro; não usar `GREEN`/`AMBER`/`CORAL`/`RED` puros como texto em tema claro. |
| **P1-03** | `resources/setup/crates/setup-ui-kit/src/widgets.css:128-130` (com fundos `:115-120,132-154`) | Corpo de todos os callouts usa `@TEXT_2`. No tema claro, qualquer variante tingida reduz o contraste para 4,05–4,39:1 (info 4,29, warn 4,39, danger 4,05, success 4,30, neutro 4,29), abaixo de 4,5:1 para texto normal. Os avisos de apagamento e Secure Boot no Resumo/Disco dependem desse corpo. | Tabela 4.2; `Callout` em `widgets.rs:505-545` usado em `welcome.rs:223-315`, `disk.rs:713-723`, `summary.rs:59-104`. | Usar `@TEXT` no corpo do callout (ou um token de texto secundário mais forte validado no claro) e/ou reduzir a opacidade do tingimento no tema claro. Revalidar todos os 4 tipos em ambos os temas. |
| **P1-04** | `resources/setup/crates/setup-ui-kit/src/widgets.css:171-174` | Foco de entrada customizado usa borda `alpha(@ROSE,0.65)` e brilho `alpha(@ROSE,0.35)`. Contraste contra a superfície adjacente: 2,71/2,82:1 (escuro) e 1,90/1,71:1 (claro); sombra 1,33–1,73:1. Fica abaixo dos 3:1 exigidos por UX/ACCESSIBILITY. Botões/checks/dropdowns não têm regra de foco própria no CSS do kit (dependem do padrão libadwaita). | Tabelas 4.1/4.2; `ACCESSIBILITY.md` seção 1 exige anel visível ≥3:1. | Definir um token de foco sólido e opaco por tema (`ROSE_SOFT` no escuro e `ROSE_STRONG` no claro, ou `@accent_color`) com `outline/border 2px` e `box-shadow` opcional; verificar `:focus-visible` em botões, `entry`, `CheckButton`, `DropDown` e `Switch` em ambos os temas. |

### P2 — ajustes importantes

| ID | Arquivo:linha | Achado | Evidência | Correção proposta |
|---|---|---|---|---|
| **P2-01** | `resources/setup/crates/setup-ui/src/app.rs:306-320`; `theme.rs:392-409` | A sidebar é um `gtk::Box` simples com margens; nunca recebe `.setup-step-rail`. As regras de fundo `BG_SIDEBAR`, borda direita `SEPARATOR` e padding do rail ficam mortas, e a hierarquia visual fica plana (fundo igual ao `BG_WINDOW`). | Busca de classes em `setup-ui/src` não encontra `setup-step-rail`; `StepRail` só aplica `.setup-steps`. | Adicionar `sidebar.add_css_class("setup-step-rail")` (ajustando margens/padding para não duplicar 16/20 px) ou remover as classes mortas e documentar a sidebar real. Validar contraste/visual da trilha. |
| **P2-02** | `widgets.css:42-70`, `:109-112`, `:157-161`; `theme.rs:357-366` | Textos hierárquicos pequenos usam tokens abaixo de AA: `TEXT_3` no marcador pendente 2,19:1 (claro) / 2,92:1 (escuro) e em legendas 2,41–3,36:1; `TEXT_2` em cartão escuro 4,41:1 e no título de etapa pendente claro sobre sidebar 4,37:1. | Tabelas 4.1/4.2. | Reservar `TEXT_3` a detalhes não essenciais/tamanhos grandes; usar `TEXT_2` ou `TEXT` para textos pequenos com significado; se o design pack mantiver `TEXT_3`, ajustar o valor do token no pack ou a combinação de superfície. |
| **P2-03** | `resources/setup/crates/setup-ui/src/pages/finish.rs:132-137,245-250,294-298`; `disk.rs:726-739`; `setup-ui-kit/src/widgets.rs:124-147` | No rodapé, ações de Fim/Erro/ocioso são anexadas ao `footer_extra` (que tem `hexpand(true)` e empacota à esquerda); como `back`/`next` estão ocultos, os botões primários ficam à esquerda, fora do padrão "ação primária à direita". Em Disco, dois botões extras + Voltar + Continuar ficam na mesma linha sem quebra, com risco de estouro em 1024x600 com fonte ampliada/en_US. | `widgets.rs:124-126` (espaçamento 8, `hexpand`), `:133-141`; `finish.rs` e `disk.rs` acima. | Criar área de ações alinhada ao fim (ou usar `back`/`next` ocultos/visíveis em conjunto) e permitir quebra/empilhamento do rodapé em largura estreita; mover ações secundárias de Disco para o conteúdo ou para um menu/segunda linha. |
| **P2-04** | `app.rs:294-311`; `widgets.rs:89-145` | Dimensões fixas: janela mínima 1024x600 (correto como piso), sidebar `width_request(252)` + margens 20+20, e `Page` com margens fixas 28 start/end em cabeçalho/conteúdo/rodapé. Em 1024x600 sobram cerca de 650–700 px úteis de conteúdo (estimativa: 1024 − 252 − 40 − separador − 56) e o padding não cai para 16 px como pede UX §9. O rail lateral persistente também diverge do shell "coluna única centralizada" de UX §2.1/§9. | Leitura de `app.rs` e `widgets.rs`; `Docs UX.md` §9. | Reduzir/adaptar margens para 16 px em 1024x600 (ou adotar 16–24 px fixos), considerar rail colapsável/oculto em largura estreita e alinhar UX/DESIGN com a decisão final. Nenhuma largura mínima >1024 foi encontrada no código. |
| **P2-05** | `widgets.rs:123-135,591-600,766-790`; `account.rs:492-496`; `summary.rs:288-290,483-497`; `app.rs:306-320` | Riscos de corte em 1024x600 / fonte 125–150% / en_US: labels de `TextField`/`PasswordField` não têm `set_wrap(true)`; `CheckButton` de root e confirmação usam texto longo sem quebra; chaves do grid do Resumo não quebram; sidebar não é rolável e a trilha tem 7 etapas + marca. | Código citado; `widgets.rs:98-122` (Clamp/Scroll só no conteúdo). | Adicionar quebra (`WordChar`) aos labels/checks/grid, envolver sidebar em `ScrolledWindow` ou reduzir rail em 600 px de altura; validar com `text-scaling-factor 1.5` e en_US. |
| **P2-06** | `widgets.css:171-179,208-217`; `theme.rs:421-424` | Componentes não textuais no tema claro: preenchimento da barra `ROSE` sobre trilho `BG_FIELD` 2,28:1 (<3:1); borda de erro `CORAL` sobre `BG_FIELD` 2,54:1 (<3:1); limite do botão primário `ROSE` sobre `BG_CONTENT` 2,74:1 (<3:1, embora o rótulo continue legível). | Tabela 4.2. | Usar variante mais escura de rosa/vermelho para componentes no tema claro (ex.: `ROSE_STRONG`/`accent_color` no trilho/progresso, token de erro escuro para borda) ou aumentar contraste do trilho; validar visualmente. |
| **P2-07** | `theme.rs:381` vs `design/tokens.json` seção `shadow` | Sombra de cartão é literal `0 8px 24px alpha(@INK,0.22)` nos dois temas; o pack define sombra clara 0.08 e escura 0.25/0.55. O gerador não exporta shadow tokens. | `tokens.json` (`shadow.light.card`, `shadow.dark.card`); `gen-setup-tokens.py` só exporta cores/raio/espaço/movimento. | Exportar sombras/superfícies do pack ou aproximar valores por tema; evitar literal não rastreado. |
| **P2-08** | `widgets.css:18-19`; `theme.rs:352-356` | Tipografia diverge parcialmente do pack: falta `letter-spacing` negativo dos títulos e `line-height`; `.setup-page-title` usa peso `800`, ausente dos tokens de peso (400–700). | `tokens.json` typography; CSS não contém `letter-spacing`/`line-height`. | Aplicar tracking display/tight e line-height dos tokens; usar peso 700 no máximo ou adicionar token de peso 800 no pack; conferir Inter renderizada. |
| **P2-09** | `theme.rs:383-409`; `widgets.rs:70-166` | Classes `.setup-hero`, `.setup-step-active` e `.setup-step-rail` são definidas/documentadas, mas não há uso em `setup-ui/src`; o welcome usa `card()` neutro e o rail usa `.setup-steps`. Além de CSS morto, o hero de boas-vindas previsto no DESIGN não aparece. | Busca de classes: só `.setup-card-title`, `.setup-title`, `.setup-steps`, `.setup-step-*` do kit; nenhuma ocorrência de `setup-hero`/`setup-step-rail`. | Decidir: aplicar `.setup-hero` no card de marca do welcome (e validar área rosa) ou remover/documentar as classes não usadas; manter DESIGN/README sincronizados com o CSS. |
| **P2-10** | `theme.rs`/`widgets.css` (ausência de regras) | Sem transições declaradas, mas também sem tratamento explícito de redução de movimento para widgets nativos; tokens `MOTION_*` não são aplicados. | `rg` não encontra `transition/animation`; `theme::tokens` tem `MOTION_*_MS`. | Confirmar em sessão com `gtk-enable-animations=false` e `enable-animations=false`; se necessário aplicar duração 0/ajustar barra e spinners no kit, documentar dependência do toolkit. |

### Achados positivos registrados

- CTA rosa com texto `INK` atende AA com folga (7,03:1) e não usa branco sobre rosa.
- A paleta escura de texto/superfícies atende AA na maior parte dos pares principais
  (`TEXT` 13,65–14,17:1; `TEXT_2` 5,53–5,74:1; estados `ERROR/WARNING/SUCCESS_FG` 6,40–10,01:1).
- `widgets.css` e `theme.rs` não têm hex solto; o gerador está sincronizado e as
  licenças Inter/JetBrains Mono/Lucide estão presentes.
- O foco padrão do libadwaita (quando não sobrescrito) tende a usar
  `accent_color`: `ROSE_SOFT` no escuro (7,59:1 sobre `BG_WINDOW`) e
  `ROSE_STRONG` no claro (5,35:1), adequado se o destaque não for anulado pelo
  CSS de entrada.

---

## 6. Tamanhos e layout responsivo (1024x600 a 1920x1080)

Verificação estática de wrappers e restrições:

- **Janela:** `default_width(1120)`/`default_height(720)`,
  `set_size_request(1024, 600)` (`app.rs:294-300`). O piso é exatamente o mínimo
  exigido pelo contrato; não há largura/altura mínima fixa maior que 1024x600
  nos widgets de página. A janela não é maximizada automaticamente; em
  1920x1080 permanece 1120x720 até o usuário redimensionar/maximizar, e nesse
  caso o `AdwClamp` de 880 px centraliza o conteúdo na área à direita da sidebar.
- **Scroll e Clamp:** `Page::new` usa `AdwClamp` com `maximum_size=880` e
  `tightening_threshold=620` no cabeçalho, conteúdo e rodapé
  (`widgets.rs:98-147`); o conteúdo fica em `GtkScrolledWindow` vertical
  automático e horizontal **Never** (`:118-122`), impedindo rolagem horizontal.
  O cabeçalho e o rodapé ficam fixos fora do scroll — correto para manter ações
  visíveis, mas reduz a altura útil do conteúdo em 600 px.
- **Larguras úteis estimadas em 1024x600:** com sidebar 252 + margens 20/20
  (46–52 px de folga) + separador + margens de página 28+28, o conteúdo útil
  fica em torno de 650–700 px (o Clamp de 880 não é atingido); em 1920x1080 o
  conteúdo para em 880 px, sem esticar. Não há largura mínima proibitiva
  encontrada no código, mas o rodapé de Disco com quatro botões e os labels sem
  quebra podem forçar largura maior que 1024 (P2-03/P2-05).
- **Alturas densas:** o conteúdo rola verticalmente; `LogView` tem altura mínima
  e máxima (120–260 px conforme tela) e rolagem própria; a lista de etapas não
  tem scroll próprio na sidebar. Em 1024x600, Welcome/Disco/Resumo têm bastante
  conteúdo e dependem de rolagem vertical; o cabeçalho e o rodapé continuam
  visíveis, mas os botões do rodapé podem ficar apertados com escala de fonte.
- **Diálogos:** não há `adw::MessageDialog` nesta implementação estática; o
  fluxo usa páginas e callouts. Se diálogos forem adicionados, seguir limite
  ~480 px e foco preso do UX §9.
- **Matriz pendente:** 1024x600, 1280x800, 1366x768 e 1920x1080 × claro/escuro
  × pt_BR/en_US, com fonte 125–150% e animações desligadas (seção 8).

---

## 7. Limitações desta auditoria

1. **Sem execução GUI local:** não houve screenshot, renderização GTK, QEMU ou
   sessão Xvfb nesta máquina; os achados de layout/overflow e de proporção de
   rosa são estáticos e precisam de confirmação visual.
2. **Sem toolchain Rust/build:** não foi possível compilar `roseus-setup`,
   validar CSS em runtime, verificar erros do parser GTK nem gerar o `.deb`.
   O `.deb` ausente em `overlay/packages.chroot/` é esperado neste host.
3. **Contraste calculado sobre tokens:** as razões usam os valores hex de
   `tokens.json` e composição alfa sobre a superfície indicada; antialiasing,
   arredondamento de tela, opacidade de widgets desabilitados e cores de
   widgets nativos do libadwaita não sobrescritos por `theme.rs` podem variar.
4. **Foco e estados nativos:** o GTK/libadwaita aplica estilos próprios para
   `DropDown`, `Switch`, `CheckButton`, `GtkProgressBar`, seleção e
   scrollbars; só a inspeção em execução confirma se o CSS do kit sobrescreve
   tudo que deveria.
5. **Fontes:** os pacotes `fonts-inter` e `fonts-jetbrains-mono` estão no
   metapacote do desktop, mas não foram renderizados aqui; fallback e
   carregamento real precisam de conferência na ISO live.
6. **Rosa ~2%:** área aproximada não foi medida pixel a pixel; `advanced` e
   telas com callout info precisam de medição em imagem.
7. **Fora do escopo/arquivo único:** não foram alterados código, DESIGN/UX,
   ACCESSIBILITY, scripts ou workflows; observações sobre divergência de
   documentação (`ACCESSIBILITY.md` não cobre o tema claro) ficam como
   recomendação de sincronização para quem editar esses arquivos.

---

## 8. Roteiro para QA visual futura com Xvfb

Pré-requisitos em um runner/CI com toolchain Rust e GTK4/libadwaita (o host
atual não tem): compilar `resources/setup` e instalar `xvfb`, um WM leve
(`openbox` ou similar), `x11-utils`, `imagemagick` (ou `scrot`) e, opcionalmente,
`xdotool`. Todos os artefatos devem ficar em `docs/evidencias/setup/visual/`.
Nunca usar `/tmp` para artefatos grandes.

```sh
# A partir da raiz do repositório, com o binário já compilado (ex.: build CI)
BIN="resources/setup/target/release/roseus-setup"   # ou /usr/bin/roseus-setup
EVID="docs/evidencias/setup/visual"
mkdir -p "$EVID"

# Sessão virtual + captura (repetir por resolução/tema/idioma numa sessão descartável)
Xvfb :99 -screen 0 1024x600x24 -nolisten tcp &
XVFB_PID=$!
export DISPLAY=:99
export GDK_BACKEND=x11
openbox --sm-disable >/dev/null 2>&1 &   # opcional; sem WM use import/scrot de root
sleep 1

# Tema claro/escuro via libadwaita (precisa de sessão D-Bus/gsettings funcional;
# em ambiente sem schema, use dbus-run-session e o mesmo comando)
gsettings set org.gnome.desktop.interface color-scheme prefer-dark
# gsettings set org.gnome.desktop.interface color-scheme default

# Movimento e escala de fonte (teste A-05/A-06)
gsettings set org.gnome.desktop.interface enable-animations false
# gsettings set org.gnome.desktop.interface text-scaling-factor 1.5

# Iniciar app e guardar stderr para detectar erros de CSS/GTK
G_MESSAGES_DEBUG=all "$BIN" 2> "$EVID/gtk-stderr-dark-1024x600.log" &
APP_PID=$!
sleep 2

# Captura por tela (scripts/qa-setup-capture.py tira screenshot e grava metadados)
# Repetir com --name 02-idioma, 03-disco, 04-opcoes, 05-conta,
# 06-resumo, 07-instalacao, 08-fim, 09-erro conforme a navegação.
python3 scripts/qa-setup-capture.py \
  --name 01-boas-vindas \
  --out "$EVID/1024x600/dark/pt_BR" \
  --note "tela inicial; 1024x600; dark; pt_BR"

# Conferir que o tema/CSS GTK não emitiu erro de parser
rg -n "Theme parser error|Gtk-WARNING|Gtk-CRITICAL" "$EVID/gtk-stderr-dark-1024x600.log" || true

kill "$APP_PID" 2>/dev/null || true
kill "$XVFB_PID" 2>/dev/null || true
```

Repetir o bloco acima para cada combinação da matriz:

- **Resoluções:** `1024x600`, `1280x800`, `1366x768`, `1920x1080` (trocar
  `-screen 0 WxHx24` do Xvfb; opcionalmente `xrandr`/modo do QEMU).
- **Temas:** `color-scheme prefer-dark` e `default` (claro); conferir também o
  botão/entrada em foco, hover, ativo e desabilitado.
- **Idiomas:** `pt_BR` e `en_US` (trocar na tela Idioma ou via automação de
  clique/teclado; `scripts/qa-setup-capture.py` captura a tela atual).
- **Telas:** Boas-vindas, Idioma/Região/Teclado, Disco, Opções avançadas, Conta,
  Resumo/Confirmar, Instalação (progresso/log), Fim e Erro (simulado). Salvar em
  `$EVID/<resolucao>/<tema>/<idioma>/<nn-tela>.png` e `.log`.
- **Estados extras:** foco/Tab em cada controle (validar anel >=3:1 em claro e
  escuro, inclusive entrada e botão primário); fonte 150% em 1024x600; animações
  desligadas; aba lateral/rolagem; diálogo de cancelamento quando existir.
- **Medição de rosa (~2%) e contraste real:** em cada PNG, medir pixels próximos
  de `#E978A0` (ex.: Pillow/ImageMagick) e registrar a porcentagem; usar o
  mesmo script para amostrar cores reais de foco/erro renderizadas, não só os
  tokens. Exemplo mínimo com Pillow (se disponível):

```sh
python3 - "$EVID/1024x600/dark/pt_BR/01-boas-vindas.png" <<'PY'
import sys
from PIL import Image
im = Image.open(sys.argv[1]).convert("RGB")
px = list(im.getdata())
target = (0xE9, 0x78, 0xA0)
# distância euclidiana simples para "rosa puro" (ajustar tolerância ao reconhecer antialias)
n = sum(1 for r, g, b in px if (r-target[0])**2 + (g-target[1])**2 + (b-target[2])**2 < 40**2)
print(f"rosa_puro={n}/{len(px)} = {100*n/len(px):.2f}%")
PY
```

Critérios de saída desse roteiro: nenhum texto cortado/sobreposto em 1024x600;
contraste AA real em claro e escuro (texto 4,5:1, foco/componentes 3:1);
rosa apenas em assinatura/CTA (medido, com atenção a Avançado); Inter/Mono
corretas; sem hex/emoji/exclamação; uma janela calma sem dock/pílula decorativa;
todas as 16 pastas da matriz visual preenchidas e referenciadas no relatório
final de QA.

---

## 9. Resumo executivo para o orquestrador

- **Pode seguir para a matriz visual?** Sim, com ressalvas: os checks estáticos
  passam e a estrutura de tema/kit está aderente ao pack na maior parte, mas
  **P1-01 a P1-04** devem ser corrigidos antes de considerar o critério visual
  aceito; o tema claro hoje esconde títulos e falha contraste em erros/estados/
  callouts, e o foco de entrada não atinge 3:1.
- **Correções concentradas em duas áreas:** `setup-ui-kit/src/widgets.css` e
  `setup-ui-kit/src/theme.rs` (cores de texto/estado/foco e shadow/rail);
  eixo de layout em `setup-ui/src/app.rs`/`pages/*` para rodapé, sidebar e
  quebra de texto em 1024x600.
- **Nenhum arquivo de outro worker faltou**; a única ausência é o `.deb` e as
  capturas reais, que dependem de build/GUI fora deste host.
