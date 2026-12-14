# setup-ui-kit — kit visual do instalador Roseus

Crate de biblioteca do instalador (`setup-ui-kit`) usada pelo aplicativo
`setup-ui` (T4). Reúne:

- `theme` (T1-01): tokens de cor `@ROSE`, `@INK`, `@TEXT`, `@BG_*`,
  `@GREEN`, `@AMBER`, `@CORAL`, `@RED` etc. e `theme::install()`;
- `widgets` (T1-02): widgets GTK4/libadwaita reutilizáveis e
  `widgets.css`, com classes `.setup-*` sem cores literais.

## Instalação no T4

Dentro de `connect_activate` do `adw::Application`, antes de construir a
janela:

```rust
setup_ui_kit::install_kit();
// ou, separadamente:
// setup_ui_kit::install();              // reexporta theme::install()
// setup_ui_kit::widgets::install_css(); // registra widgets.css
```

`install_kit()` chama `theme::install()` e depois
`widgets::install_css()`. Requer um `gdk::Display` padrão já inicializado.
Se o T4 chamar apenas `setup_ui_kit::install()`, os widgets continuam
funcionando, mas as classes `.setup-*` só ganham estilo completo depois de
`widgets::install_css()` (ou `install_kit()`).

## Convenções

- Todo widget tem `widget()` (ou `content()`/`entry()`) que devolve um
  **clone** barato do widget GTK. Clone os widgets antes de mover para
  closures `move` (`connect_clicked`, `connect_changed`, etc.).
- Os construtores e textos padrão estão em pt_BR ("Voltar", "Continuar",
  "Mostrar", "Ocultar"). Para en_US, use os setters de rótulo
  (`set_back_label`, `set_next_label`, `set_toggle_labels`, ...) ou
  passe as strings traduzidas pelo catálogo do T4.
- Nenhum hex literal é usado fora de `theme.rs`.

## API de `setup_ui_kit::widgets`

### Página — `Page`

```rust
let page = Page::new("Idioma e região", "Escolha como o sistema deve falar.");
page.content().append(&titled_card("Idioma", None, &field.widget()));

let back = page.back_button();
let next = page.next_button();
let window_c = window.clone();
next.connect_clicked(move |_| {
    // valida e avança
    let _ = &window_c;
});
back.connect_clicked(move |_| { /* volta */ });
window.set_content(Some(&page.widget()));
```

Métodos:

- `Page::new(title, subtitle) -> Page` — cabeçalho + `ScrolledWindow`
  com conteúdo limitado por `AdwClamp` (880 px) + rodapé fixo.
- `widget() -> gtk::Box` — raiz da página.
- `content() -> gtk::Box` — caixa vertical (espaçamento 14) para cards e
  campos.
- `footer_extra() -> gtk::Box` — espaço à esquerda no rodapé (dica, botão
  extra); o rodapé já contém **Voltar** (secundário) e **Continuar** (primário).
- `back_button() -> gtk::Button`, `next_button() -> gtk::Button`.
- `title_label()`, `subtitle_label()`.
- `set_title`, `set_subtitle` (subtítulo vazio esconde o rótulo).
- `set_back_label`, `set_next_label` (ex.: "Cancelar", "Instalar agora").
- `set_back_kind(ButtonKind)`, `set_next_kind(ButtonKind)`.
- `set_back_sensitive(bool)`, `set_next_sensitive(bool)`.
- `set_back_visible(bool)`, `set_next_visible(bool)`.

### Trilha de etapas — `StepRail`, `Step`, `StepState`

```rust
let rail = StepRail::new(&[
    Step::new("Boas-vindas").state(StepState::Done),
    Step::new("Disco").subtitle("Disco de destino").state(StepState::Current),
    Step::new("Conta"),
    Step::new("Instalação"),
]);
rail.set_state(0, StepState::Done);
rail.set_subtitle(1, "NVMe de 512 GiB");
sidebar.append(&rail.widget());
```

- `StepState::{Pending, Current, Done, Error}`, com
  `css_class()` público.
- `Step::new(titulo)`, `.subtitle(texto)`, `.state(estado)` (builder).
- `StepRail::new(&[Step])`, `widget() -> gtk::Box`.
- `set_steps(&[Step])` reconstrói a lista.
- `set_state(indice, StepState)` e `set_subtitle(indice, texto)`.

### Cards — `card`, `titled_card`

- `card() -> gtk::Box`: card vazio com padding/raio; use `append`.
- `titled_card(title, Option<&str>, &impl IsA<gtk::Widget>) -> gtk::Box`:
  card com título, subtítulo opcional e corpo.

### Avisos — `Callout`, `CalloutKind`

```rust
let aviso = Callout::danger(
    "O disco será apagado",
    "Todos os dados do disco selecionado serão removidos.",
);
aviso.set_visible(false); // até o usuário escolher o disco
page.content().append(&aviso.widget());

// Atualizações dinâmicas:
aviso.set_kind(CalloutKind::Warn);
aviso.set_title("Atenção");
aviso.set_body("...");
```

- `Callout::new(CalloutKind, title, body)`.
- Atalhos: `Callout::info`, `Callout::warn`, `Callout::danger`,
  `Callout::success`.
- `CalloutKind::{Info, Warn, Danger, Success}`.
- `widget()`, `set_kind`, `set_title`, `set_body`, `set_visible`.
- Título/corpo vazio ficam ocultos; o corpo é selecionável.

### Botões — `ButtonKind`, `button`, `style_button`

- `button(label, ButtonKind) -> gtk::Button`.
- Atalhos: `primary_button(label)`, `secondary_button(label)`,
  `destructive_button(label)`.
- `style_button(&gtk::Button, ButtonKind)` reaplica o estilo a um botão
  existente (usado por `Page::set_next_kind`, por exemplo).
- `ButtonKind::{Primary, Secondary, Destructive}` — mapeia para as
  classes do tema `.setup-primary`, `.setup-secondary` e
  `.setup-destructive`.

### Campos — `TextField` e `PasswordField`

```rust
let usuario = TextField::new("Nome de usuário", "ex.: maria");
usuario.connect_changed({
    let usuario = usuario.clone();
    let next = page.next_button();
    move |texto| {
        let valido = !texto.trim().is_empty();
        next.set_sensitive(valido);
        usuario.set_error(if valido { None } else { Some("Informe um usuário.") });
    }
});
page.content().append(&usuario.widget());

let senha = PasswordField::with_toggle_labels(
    "Senha", "Mínimo de 8 caracteres", "Show", "Hide",
);
page.content().append(&senha.widget());
let valor = senha.text();
```

`TextField`:

- `new(label, placeholder)`, `widget() -> gtk::Box`, `entry() -> gtk::Entry`.
- `text() -> String`, `set_text`, `set_label`, `set_placeholder`.
- `set_error(Option<&str>)` / `clear_error()` — mostra erro em `.setup-field-error`
  e marca a entrada com `.setup-field-error` (estilo do tema).
- `set_sensitive(bool)`, `set_input_purpose(gtk::InputPurpose)`,
  `set_visibility(bool)`.
- `connect_changed(|texto: &str| ...)`.

`PasswordField`:

- `new(label, placeholder)` (rótulos "Mostrar"/"Ocultar") ou
  `with_toggle_labels(label, placeholder, show_label, hide_label)`.
- Mesmos métodos de texto/erro/sensibilidade/`connect_changed` do
  `TextField`.
- `toggle_button() -> gtk::Button`, `is_revealed()`, `set_revealed(bool)`,
  `set_toggle_labels(show, hide)`.
- A entrada começa oculta com `InputPurpose::Password`; o botão alterna a
  visibilidade sem modificar o texto.

### Progresso — `ProgressPanel`

```rust
let progresso = ProgressPanel::new("Preparando o disco…");
progresso.set_percent(35);
progresso.set_label("Copiando o sistema…");
// evento Step chegou:
progresso.set_fraction(evento.percent as f64 / 100.0);
```

- `new(label)`, `widget() -> gtk::Box`, `bar() -> gtk::ProgressBar`.
- `set_label(texto)`.
- `set_fraction(f64)` (limitada a 0.0–1.0; atualiza o percentual).
- `set_percent(u8)` (limitado a 100).
- `pulse()` para estado indeterminado.

### Log — `log_line` e `LogView`

```rust
let log = LogView::new(140, 260);
log.append_line("[1/8] Particionando /dev/nvme0n1");
for linha in linhas {
    log.append_line(&linha);
}
page.content().append(&log.widget());
```

- `log_line(texto) -> gtk::Label`: linha monoespaçada, quebrável e
  selecionável (classes `.setup-log-line` e `.setup-mono`).
- `LogView::new(min_height, max_height)`: `ScrolledWindow` rolável com
  linhas em caixa `.setup-log` (estilo do tema).
- `widget() -> gtk::ScrolledWindow`, `append_line(texto)` (rola até o fim),
  `clear()`.

## Classes CSS públicas (`widgets.css`)

Use estas classes também em widgets GTK diretos quando precisar (ex.:
`label.add_css_class("setup-page-title")`):

- Página: `.setup-page`, `.setup-page-header`, `.setup-page-title`,
  `.setup-page-subtitle`, `.setup-page-content`, `.setup-page-footer`,
  `.setup-page-footer-inner`.
- Etapas: `.setup-steps`, `.setup-step`, `.setup-step-marker`,
  `.setup-step-title`, `.setup-step-subtitle`, `.setup-step-pending`,
  `.setup-step-current`, `.setup-step-done`, `.setup-step-error`.
- Cards: `.setup-card` (do tema), `.setup-card-title`,
  `.setup-card-subtitle`.
- Avisos: `.setup-callout`, `.setup-callout-title`,
  `.setup-callout-body`, `.setup-callout-info`, `.setup-callout-warn`,
  `.setup-callout-danger`, `.setup-callout-success`.
- Botões (do tema, usados por `ButtonKind`): `.setup-primary`,
  `.setup-secondary`, `.setup-destructive`.
- Campos: `.setup-field`, `.setup-field-label`, `.setup-field-row`,
  `.setup-entry`, `.setup-field-error` (do tema; também marca a entrada
  inválida), `.setup-password-toggle`.
- Progresso: `.setup-progress`, `.setup-progress-header`,
  `.setup-progress-label`, `.setup-progress-percent`,
  `.setup-progress-bar`.
- Log: `.setup-log` (do tema), `.setup-log-line`, `.setup-mono`.

Regra: `widgets.css` não contém hex; qualquer cor usa os tokens do tema
(`@ROSE`, `@ROSE_STRONG`, `@ROSE_SOFT`, `@INK`, `@CREAM`, `@TEXT`,
`@TEXT_2`, `@TEXT_3`, `@BG_*`, `@GREEN`, `@AMBER`, `@CORAL`,
`@RED`) e `alpha(...)`. As classes de card, log, erro de campo e botões
vêm de `theme.rs`; por isso chame `install_kit()` (tema + kit).

## Validação local

Sem toolchain Rust, rode:

```sh
scripts/checks/setup-kit.sh
```

O script confere os arquivos do kit, versões/features do `Cargo.toml`,
reexportação em `lib.rs` e ausência de hex em `widgets.css`.
