# QA de acessibilidade e i18n — instalador Roseus (T5-08)

Auditoria estática do instalador na branch `feat/instalador-roseus`
(`HEAD` `dc6acee` + alterações locais já presentes no working tree em
`resources/setup/crates/setup-ui/src/{main,state,pages/disk,pages/summary}.rs`,
não tocadas por este worker).

- **Escopo revisado:** `resources/setup/crates/setup-ui/src/**`,
  `resources/setup/crates/setup-ui-kit/src/widgets.rs` (e CSS/tema associados),
  `resources/setup/crates/setup-i18n/**`, `docs/setup/ACCESSIBILITY.md`,
  `docs/setup/UX.md` e `docs/setup/QA.md`.
- **Fora do escopo / não editado:** código Rust, `.github/workflows`, scripts,
  documentação de outros workers. Este documento é o único arquivo produzido.
- **Método:** leitura estática, `rg`, scripts Python de extração/comparação de
  chaves e cálculo de contraste WCAG. Não foram executados `cargo`, `make`,
  `lb` nem QEMU (restrição da máquina/onda). Portanto, os achados de foco,
  Orca e escala são estáticos e devem ser confirmados na sessão live/CI.
- **Referência visual:** `docs/setup/QA-VISUAL.md` **não existe** neste
  working tree no momento da auditoria; o contraste foi medido a partir dos
  tokens de `theme.rs` e comparado com `docs/setup/ACCESSIBILITY.md` §5 e
  `docs/setup/QA.md` §1.4.

## 1. Resumo executivo

- **7 achados P1** e **12 achados P2**.
- Bloqueios P1 principais: tema claro com títulos de cartão quase invisíveis e
  cores semânticas de erro/aviso/sucesso com contraste < 4,5:1; foco de entrada
  com contraste < 3:1; campos `TextField`/`PasswordField` sem associação
  label-entry/erro; ausência de foco inicial e de foco/uso em erros; erros e
  mensagens do motor em português mesmo em `en_US`; estado das etapas
  comunicado apenas por cor; progresso/log/callouts sem nomes/estados/live
  regions acessíveis.
- **Catálogo i18n:** 69 chaves em `setup-i18n`; 13 chaves distintas usadas via
  `ctx.tr(...)`; **0 chaves usadas ausentes do catálogo**; **56 chaves do
  catálogo não usadas** via `ctx.tr`; nenhuma exclamação/emoji encontrado nas
  strings Rust do escopo; nenhum hex solto em `setup-ui/src` ou
  `setup-ui-kit/src` fora de `theme.rs`.
- **Seletor de idioma:** a troca em `pages/locale.rs` atualiza o estado,
  reconstrói a página atual e, em `AppContext::navigate`, reconstrói a página
  seguinte, a trilha lateral e o título da janela a partir de `state.locale`.
  Os textos locais das páginas (`pick`/`if pt`) são bilíngues. **Porém** a
  cobertura não é total: erros de `engine.rs`, `state.rs`, `main.rs --help`,
  mensagens/títulos do motor (`setup-engine`) e os padrões pt_BR do kit
  (`Page::new`, `PasswordField::new`) continuam em português no `en_US`.
  Além disso, a reconstrução da página ao trocar o idioma perde o foco de
  teclado (ver P1-04/P2-01).

## 2. Checks estáticos executados

### 2.1 Extração de `ctx.tr("...")` × catálogo `setup-i18n`

Script Python usado (executado a partir da raiz do repositório):

```python
import re, pathlib
root = pathlib.Path("resources/setup/crates")
i18n = (root / "setup-i18n/src/catalog.rs").read_text()
keys_block = re.search(r"KEYS:.*?= &\[(.*?)\];", i18n, re.S).group(1)
keys = re.findall(r'"([^"]+)"', keys_block)
used = {}
for p in sorted((root / "setup-ui/src").rglob("*.rs")):
    text = p.read_text()
    for m in re.finditer(r'ctx(?:_[a-z]+)?\.tr\(\s*"([^"]+)"', text):
        ln = text[:m.start()].count("\n") + 1
        used.setdefault(m.group(1), []).append((str(p), ln))
print(len(keys), sorted(set(used) - set(keys)), sorted(set(keys) - set(used)))
```

Resultado:

- Chaves do catálogo: **69**.
- Chaves usadas via `ctx.tr`: **13** (`common.copy_log`, `common.restart`,
  `disk.advanced`, `disk.refresh`, `disk.secure_boot_hint`,
  `finish.error_detail`, `finish.subtitle`, `finish.title`, `nav.back`,
  `nav.continue`, `summary.subtitle`, `summary.title`, `welcome.title`).
- Usadas via `ctx.tr` e ausentes do catálogo: **nenhuma**.
- Chaves do catálogo não usadas via `ctx.tr`: **56** (por exemplo
  `account.*`, `app.title`, `common.error/loading/retry`, `disk.*`,
  `finish.copy_log/error_title/restart`, `nav.cancel/install`,
  `progress.*`, `summary.*`, `welcome.keyboard/language/locale/region/subtitle/timezone`).
- `docs/setup/UX.md` §5.13 define chaves `setup.a11y.*` (com placeholders
  `{current}`, `{total}`, `{percent}`, `{message}`, `{lines}`, etc.) que
  **não existem** no catálogo atual.

### 2.2 Varredura de texto e tema

- Strings Rust de `setup-ui/src`, `setup-ui-kit/src` e `setup-i18n/src`:
  **sem** `!` em texto de UI, **sem** emoji, **sem** `GB` isolado (usa GiB/MiB),
  **sem** "por favor".
- `rg '#[0-9a-fA-F]{6}' resources/setup/crates/setup-ui/src resources/setup/crates/setup-ui-kit/src -g '!theme.rs'`:
  nenhum hex solto.
- Testes de catálogo (`setup-i18n/src/lib.rs:172-191`) validam tamanho, ordem,
  vazio, `#` e `!`, mas **não** validam emoji, paridade de placeholders
  `{...}` nem cobertura das chaves efetivamente usadas.

## 3. Contraste AA (WCAG 2.1) — medição dos tokens atuais

Alvo de `ACCESSIBILITY.md` §5 / `QA.md` §1.4: texto normal ≥ 4,5:1;
componentes/foco/texto grande ≥ 3:1. Valores calculados com luminância
relativa WCAG a partir de `theme.rs:141-328`:

| Par | Tema escuro | Tema claro | Situação |
|---|---:|---:|---|
| `CREAM` sobre `BG_CARD` | 11,41:1 | **1,06:1** | P1 no claro (`.setup-card-title`) |
| `CREAM` sobre `BG_SIDEBAR` | 15,21:1 | **1,10:1** | P1 no claro (etapa atual) |
| `TEXT` sobre `BG_CARD` | 10,89:1 | 16,83:1 | ok |
| `TEXT_2` sobre `BG_CARD` | **4,41:1** | 5,07:1 | falha no escuro para texto pequeno (0,88–0,9 em) |
| `TEXT_2` sobre `BG_WINDOW` | 5,53:1 | 4,57:1 | ok (limite no claro) |
| `TEXT_2` sobre `BG_FIELD` | 4,67:1 | **4,22:1** | falha no claro |
| `TEXT_2` sobre `BG_SIDEBAR` | 5,88:1 | **4,37:1** | falha no claro para título de etapa 0,88–1 em |
| `TEXT_3` sobre `BG_SIDEBAR` | **3,36:1** | **2,41:1** | falha (subtítulo de etapa 0,84 em) |
| `ERROR_FG` sobre `BG_CARD` | 4,92:1 | **2,46:1** | falha no claro |
| `ERROR_FG` sobre `BG_WINDOW` | 6,17:1 | **2,21:1** | falha no claro |
| `ERROR_FG` sobre `BG_FIELD` | 5,21:1 | **2,04:1** | falha no claro |
| `WARNING_FG` sobre `BG_CARD` | 7,69:1 | **1,57:1** | falha no claro |
| `SUCCESS_FG` sobre `BG_CARD` | 6,58:1 | **1,84:1** | falha no claro |
| `ROSE` sobre `BG_FIELD` | 4,67:1 | **2,28:1** | borda de foco com alpha fica pior (ver P1-02) |
| `INK` sobre `ROSE` | 7,03:1 | 7,03:1 | ok |
| `INK` sobre `ROSE_STRONG` | **3,25:1** | **3,25:1** | `ACCESSIBILITY.md:83` diz 4,90:1 — divergente |
| `CREAM` sobre `ROSE_STRONG` | 5,61:1 | 5,61:1 | usado no `:active` do botão primário, ok |

Borda/sombra de foco atual de `entry.setup-entry:focus`
(`widgets.css:171-174`), misturando `ROSE` com alpha sobre `BG_FIELD`:
borda 0,65 → **2,82:1 no escuro / 1,71:1 no claro**; box-shadow 0,35 →
**1,73:1 / 1,33:1**. Abaixo dos 3:1 exigidos.

## 4. Achados P1 (bloqueadores ou críticos para acessibilidade/i18n)

### P1-01 — Tema claro com títulos de cartão quase invisíveis e cores de estado sem contraste AA

- **Locais:** `setup-ui-kit/src/theme.rs:235-328` (em especial `CREAM`
  linha 242, `ERROR_FG` 254, `WARNING_FG` 255, `SUCCESS_FG` 256,
  `TEXT_2/TEXT_3` 268-269); `setup-ui-kit/src/widgets.css:57-60,79-81,104-111,128-130,157-160,202-205`.
- **Problema:** `LIGHT_TOKENS_CSS` copia as cores semânticas do tema escuro:
  `CREAM #fbf8f2` sobre `BG_CARD #ffffff` = 1,06:1; sobre
  `BG_SIDEBAR #eceef2` = 1,10:1. `.setup-card-title` (usado por todos os
  `titled_card` e por `welcome::state_row`) e a etapa atual
  (`.setup-step-title.setup-step-current`) ficam praticamente ilegíveis no
  tema claro. `ERROR_FG/WARNING_FG/SUCCESS_FG` no claro ficam entre 1,57:1 e
  2,46:1 (usados em `.setup-field-error`, força de senha, etc.). No escuro,
  `TEXT_2` sobre `BG_CARD` = 4,41:1 em rótulos pequenos (0,88–0,9 em) e
  `TEXT_3` sobre `BG_SIDEBAR` = 3,36:1 no subtítulo de etapa (0,84 em).
- **Correção:** separar de fato os tokens semânticos claro/escuro: títulos de
  cartão e etapa atual devem usar `@TEXT` (ou token de tinta escura no claro);
  definir `ERROR_FG/WARNING_FG/SUCCESS_FG` escuros no tema claro (≥ 4,5:1 sobre
  `BG_CARD`/`BG_WINDOW`/`BG_FIELD`); trocar rótulos pequenos de `@TEXT_2`
  para `@TEXT` (ou aumentar tamanho/peso) onde sobre `BG_CARD`/`BG_FIELD`;
  não usar `@TEXT_3` em texto essencial pequeno. Adicionar teste/checagem de
  contraste dos pares usados nos dois temas e registrar a matriz em
  `QA-VISUAL.md`.

### P1-02 — Foco de entrada com contraste < 3:1 e ausência de `:focus-visible` explícito nos controles customizados

- **Locais:** `setup-ui-kit/src/widgets.css:171-174` (entrada),
  `181-194` (`.setup-password-toggle`), `theme.rs:447-507` (botões
  `setup-primary/secondary/destructive`), `theme.rs:531-549` (instalação do
  tema sem token/medida de foco).
- **Problema:** `entry.setup-entry:focus` usa borda `alpha(ROSE, 0.65)` e
  `box-shadow 1px alpha(ROSE, 0.35)`: contraste medido 2,82:1/1,73:1 no
  escuro e 1,71:1/1,33:1 no claro. Não há regra `:focus-visible` nem anel de
  foco definido para os botões do kit, toggle de senha, combos/switches; o foco
  fica dependente do tema base e não atende ao requisito de 2 px/3:1 de
  `ACCESSIBILITY.md` §1 e `UX.md` §8.1.
- **Correção:** definir um anel de foco explícito (ex.: `outline: 2px solid
  @ROSE_SOFT` ou token de foco de alto contraste com `outline-offset`) para
  `:focus-visible` em `entry.setup-entry`, botões do kit, toggle de senha,
  `dropdown`/`switch` e links; garantir ≥ 3:1 contra `BG_CONTENT`,
  `BG_CARD`, `BG_FIELD` e `BG_SIDEBAR` nos dois temas e em alto contraste;
  nunca remover `outline` sem substituto. Validar por teclado (A-01/A-04).

### P1-03 — `TextField` e `PasswordField` não associam label ao entry nem erro/descrição acessível

- **Locais:** `setup-ui-kit/src/widgets.rs:667-681` (`apply_field_error`),
  `693-716` (`TextField::new`), `818-860` (`PasswordField::with_toggle_labels`);
  uso em `setup-ui/src/pages/locale.rs:194-260`,
  `setup-ui/src/pages/account.rs:365-433`.
- **Problema:** o label é apenas um `gtk::Label` visualmente empilhado antes
  do `gtk::Entry`: não há `set_use_underline(true)`, `set_mnemonic_widget`,
  nem nome/relação acessível (`labelled-by`/`described-by`). O `placeholder`
  não substitui label (A-03). `apply_field_error` só altera texto/visibilidade
  e classe CSS: o erro não é descrito pelo campo, não é anunciado em região viva
  e não recebe foco/rolagem. O `PasswordField` repete o mesmo padrão, e o
  botão de alternância só tem tooltip/rótulo genérico (P2-01). A regra de
  `ACCESSIBILITY.md` §4 e `UX.md` §8.2 (label associado + descrição/hint +
  erro anunciado) não é atendida.
- **Correção:** no kit, ligar `label_widget.set_use_underline(true)` +
  `label_widget.set_mnemonic_widget(Some(&entry))`; expor nome/descrição
  acessível do entry (label + hint) e relação descritiva com o label de erro;
  anunciar a mensagem em região viva/status acessível quando o erro surgir
  (sem repetir a cada tecla); marcar `entry.set_accessible_label`/
  `update_property` equivalente quando o label não for suficiente; incluir
  estado inválido acessível. Adicionar testes/checklist Orca para cada campo.

### P1-04 — Foco inicial, foco após erro e foco após reconstrução de página ausentes/instáveis

- **Locais:** `setup-ui/src/app.rs:63-89` (`navigate` troca o conteúdo sem
  focar título/campo nem anunciar a etapa); `pages/welcome.rs:366-368` (único
  `grab_focus`, no botão Começar); `pages/locale.rs:332-344` (só foca campo
  inválido no clique de Continuar); `pages/disk.rs:333-335,745-760`
  (`error_callout` no topo, sem foco/rolagem); `pages/account.rs:682-687`
  (erro resumido sem foco; ver P2-12); `pages/summary.rs:325-343`
  (`install_error` sem foco/rolagem); `pages/finish.rs:48-...` (erro/sucesso
  sem foco inicial).
- **Problema:** `AppContext::navigate` remove e recria a página, mas não move
  o foco para o título (heading) nem para o primeiro campo, nem anuncia
  "Etapa N de 8: Título". O foco pode ficar no widget antigo removido ou
  perdido; com teclado, é preciso recomeçar o Tab a cada navegação/validação.
  Erros de Disco/Conta/Resumo/Resumo de instalação não recebem foco nem
  anúncio; o callout de Disco/Conta fica no topo, possivelmente fora da área
  visível. Trocar idioma (`locale.rs`), disco/modo (`disk.rs:374-388,502-512`)
  ou tipo de sistema reconstrói a página e também perde o foco. Na Conta,
  `next` fica insensível enquanto inválido, então o `else` que mostra
  `error_callout` em `account.rs:682-687` é inalcançável (ver P2-12).
- **Correção:** após `append`, agendar foco via `connect_map`/idle para o
  título da página ou primeiro campo (nunca ação destrutiva); anunciar a
  mudança de etapa com `setup.a11y.step_changed`. Em erro de validação,
  focar o primeiro campo inválido ou o resumo de erros e rolá-lo para a área
  visível; no Resumo, manter o foco seguro (checkbox/confirm/hint) e nunca
  disparar Instalar por Enter; em `Progress/Finish`, focar o título/status de
  erro/sucesso e anunciar. Preservar/restabelecer foco após reconstruções de
  Locale/Disco/idioma (focar o controle alterado ou o primeiro campo da página).

### P1-05 — Erros e mensagens de status permanecem em português no `en_US`

- **Locais:** `setup-ui/src/engine.rs:85,99,103,114-116,159,227,236,243,250,257,294,319,338-343`
  (todos os erros de probe/pkexec/stdin/stdout/evento são `String` só em
  pt_BR); `setup-ui/src/state.rs:137-197` (erros de `build_plan` só em
  pt_BR); `setup-ui/src/main.rs:14-19` (`--help` só pt_BR);
  `setup-ui/src/pages/progress.rs:196-205,245-255` e
  `setup-ui/src/pages/finish.rs:86,163` (exibem `title/message` do motor
  diretamente). O motor também emite texto pt_BR fixo:
  `setup-engine/src/main.rs:28` (`FINISHED_MESSAGE`),
  `setup-engine/src/orchestrator.rs:19,125-142,150,168-175,203,239,277,314,354-390`
  (fora do escopo de edição, mas afeta a UI).
- **Problema:** em `en_US`, falhas de probe/pkexec/validação do plano,
  títulos/mensagens das etapas de instalação, mensagem final de sucesso e
  `--help` aparecem em português. Isso quebra Q-12/F-11 e a expectativa de
  texto no idioma escolhido, inclusive em telas de erro e progresso.
- **Correção:** mover textos de erro/status para `setup_i18n::tr` com chaves e
  placeholders (ex.: `setup.error.probe.*`, `setup.error.pkexec.*`,
  `setup.error.plan.*`, `setup.install.step.*` do copy deck UX) ou fazer
  `state.rs`/`engine.rs` retornarem códigos estruturados + dados, traduzidos
  na camada de UI com o locale atual. Para o motor, manter `detail` técnico
  sem tradução, mas enviar `step` estável + código/param e traduzir título,
  mensagem e `Finished` na UI; `--help` deve respeitar `LANG`/`LC_MESSAGES`
  ou ser bilíngue. Adicionar teste U-17/Q-12 que exercite o fluxo em `en_US`.

### P1-06 — `StepRail` comunica estado das etapas apenas por cor

- **Locais:** `setup-ui-kit/src/widgets.rs:358-398` (marcador é só o número
  1..7; título sem estado textual) e `416-436` (`apply_state` só
  adiciona/remove classes CSS); `setup-ui-kit/src/widgets.css:63-101`
  (pendente/atual/concluída/erro diferem por cor de borda/fundo/texto);
  `setup-ui/src/app.rs:256-278` (passa apenas `StepState`).
- **Problema:** em escala de cinza/daltonismo, ou para leitor de tela, as
  etapas pendente/atual/concluída/erro não são distinguíveis: o número não
  muda e não há ícone, texto ("Concluído", "Em andamento", "Falhou") nem
  estado acessível. Isso contraria o critério de bloqueio "estado comunicado
  apenas por cor" (`ACCESSIBILITY.md` §7) e `UX.md` §8.2.
- **Correção:** acompanhar cada estado de texto/ícone distinto (check para
  concluída, indicador de erro com texto, marcador de atual) e expor nome/estado
  acessível por linha (ex.: "Etapa 3 de 7, Conta, atual" / "concluída" /
  "falhou"), além de marcar a trilha como lista/navegação com label acessível.

### P1-07 — Progresso, log e callouts sem nome/estado acessível nem anúncios ao leitor de tela

- **Locais:** `setup-ui-kit/src/widgets.rs:1004-1048,1066-1082`
  (`ProgressPanel`: `bar` sem label acessível, `show_text(false)`, percentual
  em label separado); `1105-1140` (`LogView` sem nome acessível/label
  associado); `511-590` (`Callout` sem role/descrição/nome acessível e tipo
  só em classe CSS); `454-480` (`titled_card` sem heading/grupo);
  `pages/progress.rs:79-119,196-239` (atualiza label/percentual e troca o
  callout para Danger sem anunciar; `log_title` é um label solto);
  `pages/finish.rs:224-271` (log/status de cópia sem live region);
  `pages/welcome.rs:340-352`, `pages/disk.rs:249-266,333-335`,
  `pages/account.rs:354-363` (callouts de status/erro sem anúncio).
- **Problema:** `ACCESSIBILITY.md` §4/§9 e `UX.md` §8.2 exigem barra de
  progresso com nome e valor, área de log com nome, avisos destrutivos/Secure
  Boot com nome acessível, erros anunciados de forma assertiva e progresso
  anunciado em marcos. Na implementação atual a barra não tem nome acessível,
  o log é uma pilha de labels sem rótulo, os callouts são apenas texto visual
  sem papel/estado, e não há live region nem anúncio de mudança de etapa,
  erro, conclusão ou "log copiado". O leitor de tela não é informado do que
  mudou em Progress/Finish.
- **Correção:** adicionar labels acessíveis via i18n (`setup.a11y.progress`,
  `setup.a11y.log`, `setup.a11y.error_alert`, `setup.a11y.log_expanded`,
  `setup.a11y.cancel_unavailable`, `setup.a11y.secureboot`, etc.) à barra,
  ao log/área rolável, ao callout e aos títulos de cartão (heading level);
  expor o percentual/etapa como valor/descrição acessível; anunciar marcos de
  etapa e transições para erro/sucesso (polite para progresso, assertive para
  erro) sem repetir a cada evento; associar o título do log ao `LogView`;
  anunciar o resultado de `Copiar log` (P2 também); dar papel/descrição
  acessível a avisos destrutivos e Secure Boot, com ícone/texto explícito além
  da cor.

## 5. Achados P2 (importantes, não bloqueantes isolados)

### P2-01 — Botão mostrar/ocultar senha com nomes genéricos duplicados, padrão pt_BR e estado não exposto

- **Locais:** `setup-ui-kit/src/widgets.rs:812-815,839-843,982-995`;
  `setup-ui/src/pages/account.rs:413-437` (dois botões recebem exatamente
  "Mostrar"/"Ocultar" via `set_toggle_labels`).
- **Problema:** no formulário de Conta existem dois botões com o mesmo nome
  acessível "Mostrar" / "Ocultar" (senha e confirmação), sem indicar qual
  campo controlam; o estado revelar/ocultar não é comunicado além da mudança
  do texto; `PasswordField::new` tem padrões pt_BR hardcoded se a página não
  chamar `with_toggle_labels`. `UX.md` §5.13/§8.2 pede nome "Mostrar
  senha"/"Ocultar senha" e estado comunicado; `account` tem
  `account.show_password = "Mostrar senha"` no catálogo, não usado.
- **Correção:** usar rótulos únicos e descritivos (ex.: "Mostrar senha",
  "Mostrar confirmação de senha", alternando para "Ocultar senha"/"Ocultar
  confirmação de senha"), com descrição/estado acessível (pressed/checked ou
  label + descrição) e tooltip; remover padrões pt_BR do construtor ou exigir
  labels explícitos; usar chaves do catálogo/UX.

### P2-02 — Mnemônicos ausentes em campos/checks e duplicados em Opções avançadas

- **Locais:** `setup-ui-kit/src/widgets.rs:693-716,818-860,642-661`
  (`TextField`/`PasswordField`/`button` não usam `use_underline` nem
  `_`); `setup-ui/src/pages/locale.rs:130-139` (label "Idioma" chama
  `set_mnemonic_widget` sem `_`/`set_use_underline(true)`; fuso/layout/
  variante via `TextField` sem mnemônico); `pages/account.rs:365-433,492-498`
  (campos e checkbox root sem mnemônico); `pages/summary.rs:288` (checkbox de
  confirmação sem mnemônico); `pages/advanced.rs:144,309` — **duplicidade
  `S`**: `_Sistema de arquivos` e `S_wap` na mesma tela (Alt+S ambíguo).
- **Problema:** `ACCESSIBILITY.md` §3 e `UX.md` §8.1 exigem mnemônico (`_`)
  visível em labels de campos/botões, `set_use_underline(true)`, ligação ao
  controle e sem duplicatas na mesma tela. Hoje só Disco/Opções avançadas têm
  mnemônicos parciais; faltam nos demais campos, checks e botões; "Idioma"
  chama mnemonic_widget mas não exibe/submete mnemônico.
- **Correção:** padronizar `_` + `set_use_underline(true)` +
  `set_mnemonic_widget` em labels de campos/checks (inclusive no kit);
  escolher mnemônicos únicos por tela (trocar `S_wap` por `_Swap` ou
  `S_swap`, e `_Sistema...` por `S_istema...`/outra letra); opcionalmente
  suportar mnemônico no helper `button`; validar em teste/checklist cada tela.

### P2-03 — Catálogo `setup-i18n` desalinhado do copy deck UX; 56 chaves órfãs e chaves `setup.a11y.*` ausentes

- **Locais:** `setup-i18n/src/catalog.rs:9-74` (69 chaves curtas);
  `setup-i18n/src/lib.rs:172-191` (testes não cobrem emoji/placeholders/
  cobertura); `docs/setup/UX.md:365-380` (chaves `setup.*` são contrato) e
  `UX.md:822-844` (`setup.a11y.*`); páginas usam tabelas locais `pick` em
  vez do catálogo (ex.: `pages/account.rs:351-433`,
  `pages/disk.rs:222-461`, `pages/summary.rs:17-260`,
  `pages/welcome.rs:69-355`).
- **Problema:** o catálogo tem 69 chaves, mas só 13 são usadas via
  `ctx.tr`; 56 ficam mortas/divergentes. Várias chaves do catálogo têm texto
  diferente da UI/UX (ex.: `account.title` "Conta" vs UI "Conta e
  computador"; `welcome.title` "Bem-vindo à Roseus Linux" vs UX
  "Boas-vindas"; `summary.confirm` "Confirmar e instalar" vs botão
  "Instalar Roseus"; `finish.restart` "Reiniciar agora" vs botão
  "Reiniciar"). Não há chaves `setup.a11y.*` para os anúncios exigidos, nem
  validação de placeholders `{...}` entre pt_BR/en_US. Embora o contrato
  permita tabelas locais por página, a duplicação facilita drift e impede uma
  revisão única de tradução.
- **Correção:** alinhar catálogo e UI ao copy deck `setup.*` do UX (ou criar
  um mapeamento explícito documentado), mover strings compartilhadas para
  `setup_i18n::tr`, remover/renomear chaves órfãs, adicionar as chaves
  `setup.a11y.*` com placeholders idênticos nos dois locales e ampliar os
  testes de catálogo (paridade de placeholders, emoji, exclamações, cobertura
  de chaves usadas via `ctx.tr`).

### P2-04 — Gênero, tom e inglês a revisar

- **Locais:** `setup-i18n/src/catalog.rs:165` (`welcome.title`:
  "Bem-vindo à Roseus Linux", masculino para a pessoa; UX usa
  "Boas-vindas"); `pages/advanced.rs:317` ("Swap pequena (2 GiB)") vs
  `pages/summary.rs:405` ("Swap pequeno") — gênero divergente para o mesmo
  conceito; `pages/finish.rs:88` ("Roseus instalada" feminino, alinhado a
  "a Roseus" em `finish.subtitle`, mas revisar consistência);
  `pages/finish.rs:133` (inglês "Continue in live", pouco natural);
  `pages/welcome.rs:354` ("Check again" vs `common.retry` "Try again");
  `pages/summary.rs:102-103` (texto de UI cita caminho interno
  "docs/SECURE-BOOT.md").
- **Problema:** o tom é majoritariamente calmo e sem exclamações/emoji (bom),
  mas há marca de gênero desnecessária na saudação, divergência de gênero para
  "swap" e pequenos desvios de inglês/UX. Referência: `UX.md` §1.1-1.2
  (tom calmo, sem culpar, sentence case, dados técnicos).
- **Correção:** trocar saudação por "Boas-vindas à Roseus Linux" (ou "Vamos
  preparar seu computador"); padronizar "Swap pequeno (2 GiB)" ou "Swap de
  2 GiB" em avançado/resumo; usar "Continue using the live system" (ou
  "Keep using the live system") em en_US; alinhar "Check again" com
  `common.retry`; remover caminho interno da UI ou substituir por orientação
  ao usuário.

### P2-05 — Separação decimal inconsistente no pt_BR e concatenação de fragmentos

- **Locais:** `pages/welcome.rs:23-31` (converte `.` em `,` no pt_BR);
  `pages/disk.rs:21-39` e `pages/summary.rs:353-361` (sempre usam `.`,
  ex.: "12.3 GiB" em pt_BR); `pages/locale.rs:160-165` e
  `pages/disk.rs:403-421` concatenam `format!("{}: {}", label, valor)`.
- **Problema:** a mesma tela/fluxo em pt_BR exibe "12,3 GiB" no Welcome e
  "12.3 GiB" em Disco/Resumo; além disso, a concatenação de fragmentos
  dificulta tradução/ordem (regra `UX.md` §1.2: usar chave inteira com
  placeholders).
- **Correção:** centralizar formatação de tamanho sensível a locale (vírgula
  no pt_BR, ponto no en_US) e reutilizar nas três páginas; usar chaves com
  placeholders ou linhas de grade label/valor com associação acessível em vez
  de concatenar texto.

### P2-06 — Redução de movimento não é respeitada/centralizada no kit

- **Locais:** `setup-ui-kit/src/theme.rs:531-549` (`install()` lê só
  `is_dark()`, não consulta `gtk-enable-animations`/`enable-animations`);
  constantes `MOTION_*` em `theme.rs:134-136` não usadas; barra de progresso
  em `pages/progress.rs:79-119,196-205`.
- **Problema:** `ACCESSIBILITY.md` §6 e `UX.md` §8.3 exigem detectar animações
  desligadas e usar duração 0/corte seco, além de não depender de animação
  para progresso. Não há helper no kit para isso; o tema base/GTK pode animar
  a barra/transições mesmo com a preferência desligada.
- **Correção:** em `setup_ui_kit::theme::install()` (ou helper próprio)
  consultar `GtkSettings::gtk_enable_animations`/preferência do ambiente e
  aplicar CSS com transições/durações 0 e atualização imediata da barra,
  substituindo spinners por texto de estado; documentar e testar com
  `gsettings set org.gnome.desktop.interface enable-animations false`.

### P2-07 — Layout em 1024×600/escala 2,0 e tamanho de alvo

- **Locais:** `setup-ui/src/app.rs:306-319` (sidebar com largura fixa 252 e
  `StepRail` fora de `ScrolledWindow`); `pages/summary.rs:288-305`
  (`CheckButton::with_label` com frase longa sem quebra/configuração de label
  com `wrap`); `setup-ui-kit/src/widgets.css:181-188`
  (`.setup-password-toggle` padding 6×8 sem `min-height/min-width`);
  `setup-ui-kit/src/theme.rs:447-507` (botões sem `min-height` próprio).
- **Problema:** com `text-scaling-factor` 1,5–2,0 em 1024×600, a barra lateral
  com 7 etapas pode estourar verticalmente e não tem rolagem; o texto do
  checkbox de confirmação pode cortar; alvos de botões/toggle dependem do tema
  e podem ficar abaixo do mínimo de 36×36 px (ideal 44 px) pedido em
  `UX.md` §9. Contra o critério de bloqueio de texto cortado em escala 2,0.
- **Correção:** envolver sidebar/StepRail em `ScrolledWindow` (ou layout
  responsivo/colapsável em altura baixa), permitir quebra do label do
  checkbox (usar `gtk::CheckButton` com label wrap ou linha label+check
  associados) e definir `min-height: 36px` (ideal 44 px) / `min-width` para
  botões e toggle; testar 1024×600 em 1,25/1,5/2,0.

### P2-08 — Padrões pt_BR embutidos no kit (`Page::new`, `PasswordField::new`)

- **Locais:** `setup-ui-kit/src/widgets.rs:128-129` (`button("Voltar")`,
  `button("Continuar")`) e `813-815` (`"Mostrar"`, `"Ocultar"`).
- **Problema:** o kit não depende de `setup-i18n` (correto pelo contrato), mas
  seus construtores criam rótulos pt_BR que só são corrigidos se cada página
  lembrar de chamar `set_back_label/set_next_label/set_toggle_labels`. Hoje
  todas as páginas visíveis sobrescrevem (Progress/Finish escondem os botões),
  mas é uma armadilha de i18n: qualquer nova página em `en_US` vaza
  português.
- **Correção:** exigir rótulos explícitos nos construtores do kit (ou criar
  variantes sem texto/rótulos neutros) e documentar no README do kit;
  adicionar teste/check estático contra literais pt_BR em componentes do kit.

### P2-09 — Papéis semânticos, headings, ícones de callout e nomes duplicados

- **Locais:** `setup-ui-kit/src/widgets.rs:76-87` (título da página é label
  comum, sem papel heading); `454-480` (`titled_card` sem heading/grupo);
  `519-590` + `widgets.css:115-154` (`CalloutKind` só CSS; sem ícone/role
  acessível; usa apenas borda/fundo coloridos para diferenciar tipo);
  `pages/finish.rs:31,165-173` (título da página e título do Callout de erro
  são ambos "A instalação não foi concluída", nomes duplicados para o
  leitor de tela); `pages/progress.rs:40-54,97-105` (subtítulo + Callout +
  detalhe repetem "Não desligue o computador"); `pages/summary.rs:468-496`
  (`details_grid` sem associação label/valor).
- **Problema:** `ACCESSIBILITY.md` §4/§7 e `UX.md` §8.2 pedem títulos como
  heading, grupos contextuais, avisos destrutivos/Secure Boot com nome
  acessível além do texto e ícone distinto + texto (não só cor). A página de
  erro de instalação repete o mesmo título no heading e no alerta, gerando
  leitura redundante; o grid do resumo não agrupa rótulo/valor.
- **Correção:** marcar títulos de página/cartão como heading (nível 1/2) e
  callouts como grupo/status com nome acessível; adicionar ícone simbólico por
  tipo + texto/estado acessível; remover duplicação de título (ex.: callout
  "Falha na instalação" ou heading "Detalhes do erro"); reduzir avisos
  repetidos em Progress; usar relações acessíveis no grid ou lista de
  descrição.

### P2-10 — Atalhos/teclado esperados e diálogos com foco preso não implementados

- **Locais:** `setup-ui/src/app.rs:291-337` (`build_ui` não instala
  `EventControllerKey`/`GtkShortcutsWindow`; sem Esc para voltar/cancelar
  com segurança, sem Enter padrão, sem Ctrl+C para log); `pages/summary.rs:288-343`
  (confirmação inline; sem diálogo de descarte/fechamento); `pages/progress.rs:121-158`
  (cancelamento sem diálogo de confirmação/foco preso); `pages/finish.rs:260-276`
  (cópia só por botão).
- **Problema:** `ACCESSIBILITY.md` §3 e `UX.md` §8.1/A-01/A-02/A-08 citam
  Esc, Enter previsível, Ctrl+C, janela de atalhos e diálogos com foco inicial
  seguro e retorno de foco. Nada disso existe no shell; fechar durante
  instalação também não tem diálogo de confirmação (além do requisito F-07).
  O fluxo ainda é possível por Tab/Enter nos botões, por isso P2, mas faltam
  os padrões de teclado documentados e a proteção de foco em diálogos.
- **Correção:** adicionar `EventControllerKey`/atalhos no shell (Esc =
  voltar/cancelar só quando seguro; Enter aciona ação padrão não destrutiva;
  Ctrl+C copia log/seleção), `GtkShortcutsWindow` documentando atalhos, e
  `adw::MessageDialog` para descarte/cancelamento/fechamento com foco preso,
  botão seguro inicial e retorno ao controle anterior; no Resumo, garantir que
  Enter não marque o checkbox nem dispare Instalar.

### P2-11 — `ACCESSIBILITY.md` tem medição divergente e não documenta o tema claro

- **Locais:** `docs/setup/ACCESSIBILITY.md:80-91` (tabela só de tokens
  escuros; linha 83 afirma `INK` sobre `ROSE_STRONG` = 4,90:1, mas o cálculo
  WCAG com `#0e0e10`/`#a83e63` dá **3,25:1**); `ACCESSIBILITY.md:104-105`
  pede verificar claro/escuro, mas não há pares do claro.
- **Problema:** a tabela induz a aprovar um par que reprova em AA para texto
  normal; o botão pressionado atual usa `CREAM` sobre `ROSE_STRONG`
  (5,61:1, ok), mas a documentação precisa refletir os tokens reais e cobrir o
  tema claro, onde os problemas P1-01 estão piores.
- **Correção:** corrigir a linha para 3,25:1 (e indicar que `INK` não deve ser
  usado sobre `ROSE_STRONG` para texto normal), adicionar colunas/linhas dos
  pares usados no tema claro (`CREAM`, `ERROR_FG`, `WARNING_FG`,
  `SUCCESS_FG`, `TEXT_2`/`TEXT_3` sobre superfícies) e vincular a
  `QA-VISUAL.md` quando existir.

### P2-12 — Resumo de erro da Conta inalcançável e validação agressiva a cada tecla

- **Locais:** `setup-ui/src/pages/account.rs:227-311` (`validate_fields`
  marca erro e desabilita `next` a cada alteração), `532-650`
  (`connect_changed` chama `validate_fields(..., true)` em todo caractere),
  `682-687` (callout "Revise os campos" só aparece no `else` de
  `next.connect_clicked`, mas o botão está insensível quando inválido).
- **Problema:** o resumo de erros nunca é mostrado (código morto) e, como o
  botão Continuar fica desabilitado, a pessoa não consegue acionar uma
  validação explícita/focar o primeiro erro; mensagens aparecem enquanto digita
  (potencial ruído para leitor de tela se houver live region). Também falta
  levar foco ao primeiro campo inválido.
- **Correção:** decidir o padrão: manter Continuar sensível para validar no
  clique e então mostrar resumo/focar primeiro inválido, ou manter
  desabilitado mas mostrar resumo/foco já na primeira interação/blur; não
  anunciar erro a cada tecla (validar no blur/submit ou debounce) e associar
  mensagem ao campo (P1-03/P1-04). Remover o caminho morto ou torná-lo
  alcançável.

## 6. Cobertura do seletor de idioma (verificação)

- `pages/locale.rs:121-180` atualiza `state.locale` e
  `state.target_locale` e chama `ctx.navigate(PageId::Locale)`; estado de
  fuso/teclado já foi atualizado via `connect_changed` e é preservado.
- `app.rs:63-89` reconstrói a página a partir de `state`, e
  `update_rail`/`update_window_title` (`app.rs:202-217`) usam `state.locale`;
  portanto trilha lateral, título da janela e todas as páginas visitadas depois
  usam o novo idioma.
- `app.rs:220-286` localiza títulos de etapas e título da janela por
  `locale`.
- **Cobertura dos textos locais das páginas:** os helpers `pick`/`text`/
  `if pt` de `welcome.rs`, `locale.rs`, `disk.rs`, `advanced.rs`,
  `account.rs`, `summary.rs`, `progress.rs`, `finish.rs` têm ramos pt/en
  para os textos visíveis; não encontrei string pt_BR sem ramo en_US nesses
  `pick`/tabela local. Porém os pontos listados em P1-05 (erros/estado,
  `engine.rs`, `state.rs`, `main.rs --help`, mensagens do motor) e P2-08
  (defaults do kit) não são traduzidos; e a troca de idioma reconstrói a
  página e perde o foco (P1-04).
- **Recomendação:** incluir no teste de UI um fluxo que troque para `en_US`,
  force erro de probe/pkexec/validação, veja Progress/Finish e confirme que
  nenhuma string pt_BR aparece (Q-12/U-17).

## 7. Itens verificados sem achado (para contraste com o checklist)

- Nenhum hex solto em `setup-ui/src`/`setup-ui-kit/src` fora de
  `theme.rs` (regra S-04/QA §2).
- Nenhuma exclamação ou emoji nas strings Rust do escopo; textos de UI usam
  "…" e pontuação calma; catálogo sem `!`/hex (testes de `lib.rs`).
- Catálogo `setup-i18n`: todas as 69 chaves existem em pt_BR e en_US, sem
  vazios/duplicatas, ordem alfabética (confirmado por leitura/testes
  existentes); **não** há chave usada via `ctx.tr` faltando (script §2.1).
- Páginas usam `Page` com rolagem vertical (`ScrolledWindow` em
  `widgets.rs:118-122`) e textos com `set_wrap(true)` na maioria dos
  labels; controles de formulário são alcançáveis por Tab (Entry, DropDown,
  Switch, CheckButton, Button têm foco por padrão), ressalvadas as falhas de
  foco/ordem/semântica acima.
- Tema tem tokens `accent_fg_color = @INK` e `@ROSE` para CTA, sem branco
  sobre rosa; botões primários usam `setup-primary`; o par `INK`/`ROSE`
  atende AA/AAA (7,03:1).

## 8. Limitações e pendências

- `docs/setup/QA-VISUAL.md` não existia no working tree; a matriz visual
  4×2×2 e a captura de contraste/tema claro precisam ser executadas quando o
  arquivo/roteiro existir. Referências usadas: `QA.md` §1.4 e
  `ACCESSIBILITY.md` §5.
- Sem `cargo`/`make`/`lb`/QEMU autorizados nesta tarefa, não foi possível
  confirmar compilação, nomes reais de API GTK4 para relações acessíveis,
  comportamento do Orca/foco no GTK4/libadwaita real, nem escala 2,0 em
  1024×600. Os achados estáticos de código e contraste são reprodutíveis pelos
  trechos/linhas citados.
- Há alterações locais não commitadas de outros workers em arquivos de
  `setup-ui` e no overlay; esta auditoria leu o working tree atual e não
  alterou nenhum desses arquivos. O worker T5-08 editou somente
  `docs/setup/QA-A11Y-I18N.md`.
