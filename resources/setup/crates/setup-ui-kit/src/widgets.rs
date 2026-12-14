//! Widgets reutilizáveis do instalador Roseus.
//!
//! Todos os widgets usam apenas classes CSS definidas em `widgets.css` e
//! tokens de cor do tema (`@ROSE`, `@TEXT`, `@BG_CARD`, ...). Nenhuma cor
//! literal aparece aqui nem no CSS do kit.
//!
//! Padrão de uso no T4: os getters devolvem clones baratos dos widgets GTK;
//! clone antes de mover para qualquer closure `move`, como em
//! `resources/welcome` e `resources/disk`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

/// CSS do kit, embutido no binário.
pub const CSS: &str = include_str!("widgets.css");

/// Registra `widgets.css` no display padrão.
///
/// Deve ser chamado depois de `setup_ui_kit::theme::install()` (ou use
/// `setup_ui_kit::install_kit()`), quando já existe um `gdk::Display`
/// padrão. Chamar mais de uma vez é inofensivo.
pub fn install_css() {
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    let provider = gtk::CssProvider::new();
    // load_from_data está deprecado a partir do GTK 4.12 em favor de
    // load_from_string, mas o piso do pacote é libgtk-4-1 >= 4.10 (trixie):
    // o build usa a feature v4_10 e a chamada antiga funciona nos dois.
    #[allow(deprecated)]
    provider.load_from_data(CSS);
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_USER,
    );
}

// ---------------------------------------------------------------------------
// Página com cabeçalho, conteúdo rolável e rodapé de navegação
// ---------------------------------------------------------------------------

/// Página padrão do fluxo de instalação.
///
/// Estrutura vertical:
/// - cabeçalho com título e subtítulo (alinhados e limitados por `AdwClamp`);
/// - área de conteúdo rolável (`content()`) para os cards e campos;
/// - rodapé fixo (`setup-page-footer`) com um espaço livre à esquerda
///   (`footer_extra()`) e os botões **Voltar** e **Continuar** à direita.
///
/// Os botões já existem e vêm ligados às classes de botão secundário e
/// primário; o T4 apenas conecta `connect_clicked` e controla sensibilidade,
/// visibilidade e rótulos.
#[derive(Clone)]
pub struct Page {
    root: gtk::Box,
    title: gtk::Label,
    subtitle: gtk::Label,
    content: gtk::Box,
    footer_extra: gtk::Box,
    back: gtk::Button,
    next: gtk::Button,
}

impl Page {
    /// Cria a página com título, subtítulo e os botões "Voltar"/"Continuar".
    pub fn new(title: &str, subtitle: &str) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.add_css_class("setup-page");
        root.set_hexpand(true);
        root.set_vexpand(true);

        let title_label = gtk::Label::new(Some(title));
        title_label.add_css_class("setup-page-title");
        title_label.set_xalign(0.0);
        title_label.set_hexpand(true);
        title_label.set_wrap(true);

        let subtitle_label = gtk::Label::new(Some(subtitle));
        subtitle_label.add_css_class("setup-page-subtitle");
        subtitle_label.set_xalign(0.0);
        subtitle_label.set_hexpand(true);
        subtitle_label.set_wrap(true);
        subtitle_label.set_visible(!subtitle.is_empty());

        let header = gtk::Box::new(gtk::Orientation::Vertical, 4);
        header.add_css_class("setup-page-header");
        header.set_margin_top(20);
        header.set_margin_bottom(10);
        header.set_margin_start(28);
        header.set_margin_end(28);
        header.append(&title_label);
        header.append(&subtitle_label);

        let header_clamp = adw::Clamp::new();
        header_clamp.set_maximum_size(880);
        header_clamp.set_tightening_threshold(620);
        header_clamp.set_hexpand(true);
        header_clamp.set_child(Some(&header));

        let content = gtk::Box::new(gtk::Orientation::Vertical, 14);
        content.add_css_class("setup-page-content");
        content.set_hexpand(true);
        content.set_margin_top(8);
        content.set_margin_bottom(24);
        content.set_margin_start(28);
        content.set_margin_end(28);

        let content_clamp = adw::Clamp::new();
        content_clamp.set_maximum_size(880);
        content_clamp.set_tightening_threshold(620);
        content_clamp.set_hexpand(true);
        content_clamp.set_child(Some(&content));

        let scrolled = gtk::ScrolledWindow::new();
        scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scrolled.set_hexpand(true);
        scrolled.set_vexpand(true);
        scrolled.set_child(Some(&content_clamp));

        let footer_extra = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        footer_extra.set_hexpand(true);
        footer_extra.set_valign(gtk::Align::Center);

        let back = button("Voltar", ButtonKind::Secondary);
        let next = button("Continuar", ButtonKind::Primary);
        back.set_valign(gtk::Align::Center);
        next.set_valign(gtk::Align::Center);

        let footer_inner = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        footer_inner.add_css_class("setup-page-footer-inner");
        footer_inner.set_margin_top(12);
        footer_inner.set_margin_bottom(12);
        footer_inner.set_margin_start(28);
        footer_inner.set_margin_end(28);
        footer_inner.append(&footer_extra);
        footer_inner.append(&back);
        footer_inner.append(&next);

        let footer_clamp = adw::Clamp::new();
        footer_clamp.set_maximum_size(880);
        footer_clamp.set_tightening_threshold(620);
        footer_clamp.set_hexpand(true);
        footer_clamp.set_child(Some(&footer_inner));

        let footer_bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        footer_bar.add_css_class("setup-page-footer");
        footer_bar.append(&footer_clamp);

        root.append(&header_clamp);
        root.append(&scrolled);
        root.append(&footer_bar);

        Self {
            root,
            title: title_label,
            subtitle: subtitle_label,
            content,
            footer_extra,
            back,
            next,
        }
    }

    /// Raiz da página (clone do `gtk::Box`), para colocar no stack/janela.
    pub fn widget(&self) -> gtk::Box {
        self.root.clone()
    }

    /// Rótulo do título, caso o T4 queira alterá-lo dinamicamente.
    pub fn title_label(&self) -> gtk::Label {
        self.title.clone()
    }

    /// Rótulo do subtítulo.
    pub fn subtitle_label(&self) -> gtk::Label {
        self.subtitle.clone()
    }

    /// Caixa vertical onde o conteúdo da página é adicionado.
    pub fn content(&self) -> gtk::Box {
        self.content.clone()
    }

    /// Espaço à esquerda no rodapé (ex.: dica de etapa ou botão extra).
    pub fn footer_extra(&self) -> gtk::Box {
        self.footer_extra.clone()
    }

    /// Botão "Voltar".
    pub fn back_button(&self) -> gtk::Button {
        self.back.clone()
    }

    /// Botão "Continuar".
    pub fn next_button(&self) -> gtk::Button {
        self.next.clone()
    }

    /// Troca o título da página.
    pub fn set_title(&self, text: &str) {
        self.title.set_text(text);
    }

    /// Troca o subtítulo; string vazia esconde o rótulo.
    pub fn set_subtitle(&self, text: &str) {
        self.subtitle.set_text(text);
        self.subtitle.set_visible(!text.is_empty());
    }

    /// Troca o rótulo do botão Voltar (ex.: "Cancelar").
    pub fn set_back_label(&self, text: &str) {
        self.back.set_label(text);
    }

    /// Troca o rótulo do botão Continuar (ex.: "Instalar agora").
    pub fn set_next_label(&self, text: &str) {
        self.next.set_label(text);
    }

    /// Reaplica o estilo de botão ao "Voltar" (ex.: destrutivo no cancelar).
    pub fn set_back_kind(&self, kind: ButtonKind) {
        style_button(&self.back, kind);
    }

    /// Reaplica o estilo de botão ao "Continuar".
    pub fn set_next_kind(&self, kind: ButtonKind) {
        style_button(&self.next, kind);
    }

    /// Liga/desliga o botão "Voltar".
    pub fn set_back_sensitive(&self, sensitive: bool) {
        self.back.set_sensitive(sensitive);
    }

    /// Liga/desliga o botão "Continuar".
    pub fn set_next_sensitive(&self, sensitive: bool) {
        self.next.set_sensitive(sensitive);
    }

    /// Mostra/oculta o botão "Voltar".
    pub fn set_back_visible(&self, visible: bool) {
        self.back.set_visible(visible);
    }

    /// Mostra/oculta o botão "Continuar".
    pub fn set_next_visible(&self, visible: bool) {
        self.next.set_visible(visible);
    }
}

// ---------------------------------------------------------------------------
// Step rail (lista de etapas com estado)
// ---------------------------------------------------------------------------

/// Estado visual de uma etapa do instalador.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    Pending,
    Current,
    Done,
    Error,
}

impl StepState {
    /// Classe CSS aplicada ao marcador e ao título da etapa.
    pub fn css_class(self) -> &'static str {
        match self {
            StepState::Pending => "setup-step-pending",
            StepState::Current => "setup-step-current",
            StepState::Done => "setup-step-done",
            StepState::Error => "setup-step-error",
        }
    }
}

/// Descrição de uma etapa para o `StepRail`.
#[derive(Clone, Debug)]
pub struct Step {
    pub title: String,
    pub subtitle: Option<String>,
    pub state: StepState,
}

impl Step {
    /// Etapa pendente com título.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            state: StepState::Pending,
        }
    }

    /// Define o subtítulo opcional.
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Define o estado inicial.
    pub fn state(mut self, state: StepState) -> Self {
        self.state = state;
        self
    }
}

#[derive(Clone)]
struct StepRow {
    container: gtk::Box,
    marker: gtk::Label,
    title: gtk::Label,
    subtitle: gtk::Label,
}

/// Trilha vertical de etapas numeradas com estado (pendente, atual, concluída,
/// erro). O T4 pode recriar a lista com `set_steps` ou só atualizar uma etapa
/// com `set_state`.
#[derive(Clone)]
pub struct StepRail {
    root: gtk::Box,
    rows: Rc<RefCell<Vec<StepRow>>>,
}

impl StepRail {
    /// Cria a trilha já preenchida com as etapas informadas.
    pub fn new(steps: &[Step]) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 2);
        root.add_css_class("setup-steps");
        let rail = Self {
            root,
            rows: Rc::new(RefCell::new(Vec::new())),
        };
        rail.set_steps(steps);
        rail
    }

    /// Raiz da trilha (clone do `gtk::Box`).
    pub fn widget(&self) -> gtk::Box {
        self.root.clone()
    }

    /// Reconstrói a trilha inteira a partir de uma nova lista de etapas.
    pub fn set_steps(&self, steps: &[Step]) {
        while let Some(child) = self.root.first_child() {
            self.root.remove(&child);
        }
        self.rows.borrow_mut().clear();

        for (index, step) in steps.iter().enumerate() {
            let row_box = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            row_box.add_css_class("setup-step");
            row_box.set_valign(gtk::Align::Start);

            let marker = gtk::Label::new(Some(&(index + 1).to_string()));
            marker.add_css_class("setup-step-marker");
            marker.set_xalign(0.5);
            marker.set_yalign(0.5);
            marker.set_valign(gtk::Align::Start);

            let texts = gtk::Box::new(gtk::Orientation::Vertical, 1);
            texts.set_hexpand(true);
            texts.set_valign(gtk::Align::Center);

            let title = gtk::Label::new(Some(&step.title));
            title.add_css_class("setup-step-title");
            title.set_xalign(0.0);
            title.set_hexpand(true);
            title.set_wrap(true);

            let subtitle = gtk::Label::new(step.subtitle.as_deref());
            subtitle.add_css_class("setup-step-subtitle");
            subtitle.set_xalign(0.0);
            subtitle.set_hexpand(true);
            subtitle.set_wrap(true);
            subtitle.set_visible(
                step.subtitle
                    .as_deref()
                    .map(|text| !text.is_empty())
                    .unwrap_or(false),
            );

            texts.append(&title);
            texts.append(&subtitle);
            row_box.append(&marker);
            row_box.append(&texts);
            self.root.append(&row_box);

            self.rows.borrow_mut().push(StepRow {
                container: row_box,
                marker,
                title,
                subtitle,
            });
            self.apply_state(index, step.state);
        }
    }

    /// Atualiza o estado de uma etapa existente.
    pub fn set_state(&self, index: usize, state: StepState) {
        self.apply_state(index, state);
    }

    /// Atualiza o subtítulo de uma etapa existente.
    pub fn set_subtitle(&self, index: usize, subtitle: &str) {
        let rows = self.rows.borrow();
        if let Some(row) = rows.get(index) {
            row.subtitle.set_text(subtitle);
            row.subtitle.set_visible(!subtitle.is_empty());
        }
    }

    fn apply_state(&self, index: usize, state: StepState) {
        let rows = self.rows.borrow();
        let Some(row) = rows.get(index) else {
            return;
        };
        for candidate in [
            StepState::Pending,
            StepState::Current,
            StepState::Done,
            StepState::Error,
        ] {
            let class = candidate.css_class();
            row.container.remove_css_class(class);
            row.marker.remove_css_class(class);
            row.title.remove_css_class(class);
        }
        let class = state.css_class();
        row.container.add_css_class(class);
        row.marker.add_css_class(class);
        row.title.add_css_class(class);
    }
}

// ---------------------------------------------------------------------------
// Card
// ---------------------------------------------------------------------------

/// Cria um card vazio com o estilo do kit. Adicione conteúdo com `append`.
pub fn card() -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.add_css_class("setup-card");
    root.set_hexpand(true);
    root
}

/// Cria um card com título, subtítulo opcional e corpo.
///
/// `body` pode ser qualquer widget GTK (normalmente um `gtk::Box` vertical).
pub fn titled_card(
    title: &str,
    subtitle: Option<&str>,
    body: &impl IsA<gtk::Widget>,
) -> gtk::Box {
    let root = card();

    let heading = gtk::Label::new(Some(title));
    heading.add_css_class("setup-card-title");
    heading.set_xalign(0.0);
    heading.set_hexpand(true);
    heading.set_wrap(true);
    root.append(&heading);

    if let Some(subtitle) = subtitle {
        if !subtitle.is_empty() {
            let sub = gtk::Label::new(Some(subtitle));
            sub.add_css_class("setup-card-subtitle");
            sub.set_xalign(0.0);
            sub.set_hexpand(true);
            sub.set_wrap(true);
            root.append(&sub);
        }
    }

    root.append(body);
    root
}

// ---------------------------------------------------------------------------
// Callout / aviso
// ---------------------------------------------------------------------------

/// Tipo visual de um aviso (`Callout`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalloutKind {
    Info,
    Warn,
    Danger,
    Success,
}

impl CalloutKind {
    /// Classe CSS do tipo.
    pub fn css_class(self) -> &'static str {
        match self {
            CalloutKind::Info => "setup-callout-info",
            CalloutKind::Warn => "setup-callout-warn",
            CalloutKind::Danger => "setup-callout-danger",
            CalloutKind::Success => "setup-callout-success",
        }
    }
}

/// Aviso destacado com título e corpo (ex.: atenção sobre apagar o disco,
/// sucesso da instalação, erro com detalhe curto).
#[derive(Clone)]
pub struct Callout {
    root: gtk::Box,
    title: gtk::Label,
    body: gtk::Label,
}

impl Callout {
    /// Cria um aviso do tipo informado. Título ou corpo vazio ficam ocultos.
    pub fn new(kind: CalloutKind, title: &str, body: &str) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 3);
        root.add_css_class("setup-callout");
        root.add_css_class(kind.css_class());
        root.set_hexpand(true);

        let title_label = gtk::Label::new(Some(title));
        title_label.add_css_class("setup-callout-title");
        title_label.set_xalign(0.0);
        title_label.set_hexpand(true);
        title_label.set_wrap(true);
        title_label.set_visible(!title.is_empty());

        let body_label = gtk::Label::new(Some(body));
        body_label.add_css_class("setup-callout-body");
        body_label.set_xalign(0.0);
        body_label.set_hexpand(true);
        body_label.set_wrap(true);
        body_label.set_selectable(true);
        body_label.set_visible(!body.is_empty());

        root.append(&title_label);
        root.append(&body_label);

        Self {
            root,
            title: title_label,
            body: body_label,
        }
    }

    /// Atalho para aviso informativo.
    pub fn info(title: &str, body: &str) -> Self {
        Self::new(CalloutKind::Info, title, body)
    }

    /// Atalho para aviso de atenção.
    pub fn warn(title: &str, body: &str) -> Self {
        Self::new(CalloutKind::Warn, title, body)
    }

    /// Atalho para aviso de perigo.
    pub fn danger(title: &str, body: &str) -> Self {
        Self::new(CalloutKind::Danger, title, body)
    }

    /// Atalho para aviso de sucesso.
    pub fn success(title: &str, body: &str) -> Self {
        Self::new(CalloutKind::Success, title, body)
    }

    /// Raiz do aviso (clone do `gtk::Box`).
    pub fn widget(&self) -> gtk::Box {
        self.root.clone()
    }

    /// Troca o tipo visual do aviso.
    pub fn set_kind(&self, kind: CalloutKind) {
        for candidate in [
            CalloutKind::Info,
            CalloutKind::Warn,
            CalloutKind::Danger,
            CalloutKind::Success,
        ] {
            self.root.remove_css_class(candidate.css_class());
        }
        self.root.add_css_class(kind.css_class());
    }

    /// Troca o título; string vazia esconde o título.
    pub fn set_title(&self, title: &str) {
        self.title.set_text(title);
        self.title.set_visible(!title.is_empty());
    }

    /// Troca o corpo; string vazia esconde o corpo.
    pub fn set_body(&self, body: &str) {
        self.body.set_text(body);
        self.body.set_visible(!body.is_empty());
    }

    /// Mostra/oculta o aviso inteiro.
    pub fn set_visible(&self, visible: bool) {
        self.root.set_visible(visible);
    }
}

// ---------------------------------------------------------------------------
// Botões
// ---------------------------------------------------------------------------

/// Estilo de botão do kit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Destructive,
}

impl ButtonKind {
    /// Classe CSS do estilo, definida no tema (`theme.rs`).
    pub fn css_class(self) -> &'static str {
        match self {
            ButtonKind::Primary => "setup-primary",
            ButtonKind::Secondary => "setup-secondary",
            ButtonKind::Destructive => "setup-destructive",
        }
    }
}

/// Aplica o estilo do kit a um `gtk::Button` já existente.
pub fn style_button(button: &gtk::Button, kind: ButtonKind) {
    for candidate in [
        ButtonKind::Primary,
        ButtonKind::Secondary,
        ButtonKind::Destructive,
    ] {
        button.remove_css_class(candidate.css_class());
    }
    button.add_css_class(kind.css_class());
}

/// Cria um botão com rótulo e estilo do kit.
pub fn button(label: &str, kind: ButtonKind) -> gtk::Button {
    let widget = gtk::Button::with_label(label);
    style_button(&widget, kind);
    widget
}

/// Atalho para botão primário (ação principal, rosa sobre tinta).
pub fn primary_button(label: &str) -> gtk::Button {
    button(label, ButtonKind::Primary)
}

/// Atalho para botão secundário (ação neutra).
pub fn secondary_button(label: &str) -> gtk::Button {
    button(label, ButtonKind::Secondary)
}

/// Atalho para botão destrutivo (ação irreversível).
pub fn destructive_button(label: &str) -> gtk::Button {
    button(label, ButtonKind::Destructive)
}

// ---------------------------------------------------------------------------
// Campos de texto e senha com rótulo e erro
// ---------------------------------------------------------------------------

fn apply_field_error(entry: &gtk::Entry, error: &gtk::Label, message: Option<&str>) {
    match message.filter(|text| !text.is_empty()) {
        Some(text) => {
            error.set_text(text);
            error.set_visible(true);
            entry.add_css_class("setup-field-error");
        }
        None => {
            error.set_text("");
            error.set_visible(false);
            entry.remove_css_class("setup-field-error");
        }
    }
}

/// Campo de texto com rótulo acima e linha de erro abaixo.
#[derive(Clone)]
pub struct TextField {
    root: gtk::Box,
    label: gtk::Label,
    entry: gtk::Entry,
    error: gtk::Label,
}

impl TextField {
    /// Cria o campo com rótulo e texto de exemplo (placeholder).
    pub fn new(label: &str, placeholder: &str) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
        root.add_css_class("setup-field");
        root.set_hexpand(true);

        let label_widget = gtk::Label::new(Some(label));
        label_widget.add_css_class("setup-field-label");
        label_widget.set_xalign(0.0);

        let entry = gtk::Entry::new();
        entry.add_css_class("setup-entry");
        entry.set_placeholder_text(Some(placeholder));
        entry.set_hexpand(true);

        let error = gtk::Label::new(None);
        error.add_css_class("setup-field-error");
        error.set_xalign(0.0);
        error.set_hexpand(true);
        error.set_wrap(true);
        error.set_visible(false);

        root.append(&label_widget);
        root.append(&entry);
        root.append(&error);

        Self {
            root,
            label: label_widget,
            entry,
            error,
        }
    }

    /// Raiz do campo (clone do `gtk::Box`).
    pub fn widget(&self) -> gtk::Box {
        self.root.clone()
    }

    /// Entrada GTK subjacente, para ligar sinais ou ajustar propriedades.
    pub fn entry(&self) -> gtk::Entry {
        self.entry.clone()
    }

    /// Texto atual.
    pub fn text(&self) -> String {
        let text = self.entry.text();
        text.as_str().to_owned()
    }

    /// Define o texto.
    pub fn set_text(&self, text: &str) {
        self.entry.set_text(text);
    }

    /// Troca o rótulo.
    pub fn set_label(&self, text: &str) {
        self.label.set_text(text);
    }

    /// Troca o texto de exemplo.
    pub fn set_placeholder(&self, text: &str) {
        self.entry.set_placeholder_text(Some(text));
    }

    /// Exibe uma mensagem de erro e marca a entrada; `None` limpa o erro.
    pub fn set_error(&self, message: Option<&str>) {
        apply_field_error(&self.entry, &self.error, message);
    }

    /// Limpa a mensagem de erro.
    pub fn clear_error(&self) {
        self.set_error(None);
    }

    /// Liga/desliga o campo.
    pub fn set_sensitive(&self, sensitive: bool) {
        self.entry.set_sensitive(sensitive);
        self.label.set_sensitive(sensitive);
    }

    /// Ajusta o propósito de entrada (ex.: `gtk::InputPurpose::Email`).
    pub fn set_input_purpose(&self, purpose: gtk::InputPurpose) {
        self.entry.set_input_purpose(purpose);
    }

    /// Mostra/oculta o conteúdo digitado.
    pub fn set_visibility(&self, visible: bool) {
        self.entry.set_visibility(visible);
    }

    /// Liga um callback ao sinal `changed` recebendo o texto atual.
    pub fn connect_changed<F>(&self, callback: F)
    where
        F: Fn(&str) + 'static,
    {
        self.entry.connect_changed(move |entry| {
            let text = entry.text();
            callback(text.as_str());
        });
    }
}

/// Campo de senha com rótulo, erro e botão Mostrar/Ocultar.
///
/// A senha começa oculta (`visibility = false`). O botão alterna entre os
/// rótulos `show_label` e `hide_label`; os padrões são "Mostrar" e "Ocultar"
/// em pt_BR e podem ser trocados por `with_toggle_labels` para en_US.
#[derive(Clone)]
pub struct PasswordField {
    root: gtk::Box,
    label: gtk::Label,
    entry: gtk::Entry,
    toggle: gtk::Button,
    error: gtk::Label,
    revealed: Rc<Cell<bool>>,
    labels: Rc<RefCell<(String, String)>>,
}

impl PasswordField {
    /// Cria o campo de senha com rótulos "Mostrar"/"Ocultar" em pt_BR.
    pub fn new(label: &str, placeholder: &str) -> Self {
        Self::with_toggle_labels(label, placeholder, "Mostrar", "Ocultar")
    }

    /// Cria o campo de senha com rótulos de alternância customizados.
    pub fn with_toggle_labels(
        label: &str,
        placeholder: &str,
        show_label: &str,
        hide_label: &str,
    ) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
        root.add_css_class("setup-field");
        root.set_hexpand(true);

        let label_widget = gtk::Label::new(Some(label));
        label_widget.add_css_class("setup-field-label");
        label_widget.set_xalign(0.0);

        let entry = gtk::Entry::new();
        entry.add_css_class("setup-entry");
        entry.set_placeholder_text(Some(placeholder));
        entry.set_visibility(false);
        entry.set_input_purpose(gtk::InputPurpose::Password);
        entry.set_hexpand(true);

        let toggle = gtk::Button::with_label(show_label);
        toggle.add_css_class("flat");
        toggle.add_css_class("setup-password-toggle");
        toggle.set_valign(gtk::Align::Center);
        toggle.set_tooltip_text(Some(show_label));

        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        row.add_css_class("setup-field-row");
        row.set_hexpand(true);
        row.append(&entry);
        row.append(&toggle);

        let error = gtk::Label::new(None);
        error.add_css_class("setup-field-error");
        error.set_xalign(0.0);
        error.set_hexpand(true);
        error.set_wrap(true);
        error.set_visible(false);

        root.append(&label_widget);
        root.append(&row);
        root.append(&error);

        let revealed = Rc::new(Cell::new(false));
        let labels = Rc::new(RefCell::new((
            show_label.to_string(),
            hide_label.to_string(),
        )));

        {
            let entry = entry.clone();
            let toggle_c = toggle.clone();
            let revealed = revealed.clone();
            let labels = labels.clone();
            toggle.connect_clicked(move |_| {
                let now = !revealed.get();
                revealed.set(now);
                entry.set_visibility(now);
                let text = {
                    let pair = labels.borrow();
                    if now {
                        pair.1.clone()
                    } else {
                        pair.0.clone()
                    }
                };
                toggle_c.set_label(&text);
                toggle_c.set_tooltip_text(Some(&text));
            });
        }

        Self {
            root,
            label: label_widget,
            entry,
            toggle,
            error,
            revealed,
            labels,
        }
    }

    /// Raiz do campo (clone do `gtk::Box`).
    pub fn widget(&self) -> gtk::Box {
        self.root.clone()
    }

    /// Entrada GTK subjacente.
    pub fn entry(&self) -> gtk::Entry {
        self.entry.clone()
    }

    /// Botão Mostrar/Ocultar.
    pub fn toggle_button(&self) -> gtk::Button {
        self.toggle.clone()
    }

    /// Senha atual.
    pub fn text(&self) -> String {
        let text = self.entry.text();
        text.as_str().to_owned()
    }

    /// Define a senha.
    pub fn set_text(&self, text: &str) {
        self.entry.set_text(text);
    }

    /// Troca o rótulo.
    pub fn set_label(&self, text: &str) {
        self.label.set_text(text);
    }

    /// Troca o texto de exemplo.
    pub fn set_placeholder(&self, text: &str) {
        self.entry.set_placeholder_text(Some(text));
    }

    /// Exibe uma mensagem de erro e marca a entrada; `None` limpa o erro.
    pub fn set_error(&self, message: Option<&str>) {
        apply_field_error(&self.entry, &self.error, message);
    }

    /// Limpa a mensagem de erro.
    pub fn clear_error(&self) {
        self.set_error(None);
    }

    /// Liga/desliga o campo e o botão de alternância.
    pub fn set_sensitive(&self, sensitive: bool) {
        self.entry.set_sensitive(sensitive);
        self.toggle.set_sensitive(sensitive);
        self.label.set_sensitive(sensitive);
    }

    /// Estado atual de visibilidade da senha.
    pub fn is_revealed(&self) -> bool {
        self.revealed.get()
    }

    /// Define programaticamente a visibilidade da senha.
    pub fn set_revealed(&self, revealed: bool) {
        self.revealed.set(revealed);
        self.sync_toggle();
    }

    /// Troca os rótulos do botão de alternância.
    pub fn set_toggle_labels(&self, show_label: &str, hide_label: &str) {
        *self.labels.borrow_mut() = (show_label.to_string(), hide_label.to_string());
        self.sync_toggle();
    }

    /// Liga um callback ao sinal `changed` recebendo o texto atual.
    pub fn connect_changed<F>(&self, callback: F)
    where
        F: Fn(&str) + 'static,
    {
        self.entry.connect_changed(move |entry| {
            let text = entry.text();
            callback(text.as_str());
        });
    }

    fn sync_toggle(&self) {
        let revealed = self.revealed.get();
        self.entry.set_visibility(revealed);
        let text = {
            let pair = self.labels.borrow();
            if revealed {
                pair.1.clone()
            } else {
                pair.0.clone()
            }
        };
        self.toggle.set_label(&text);
        self.toggle.set_tooltip_text(Some(&text));
    }
}

// ---------------------------------------------------------------------------
// Barra de progresso com rótulo
// ---------------------------------------------------------------------------

/// Barra de progresso com título/status à esquerda e percentual à direita.
#[derive(Clone)]
pub struct ProgressPanel {
    root: gtk::Box,
    label: gtk::Label,
    percent: gtk::Label,
    bar: gtk::ProgressBar,
}

impl ProgressPanel {
    /// Cria o painel com rótulo inicial e progresso em 0%.
    pub fn new(label: &str) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 6);
        root.add_css_class("setup-progress");
        root.set_hexpand(true);

        let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        header.add_css_class("setup-progress-header");

        let label_widget = gtk::Label::new(Some(label));
        label_widget.add_css_class("setup-progress-label");
        label_widget.set_xalign(0.0);
        label_widget.set_hexpand(true);
        label_widget.set_wrap(true);

        let percent = gtk::Label::new(Some("0%"));
        percent.add_css_class("setup-progress-percent");
        percent.set_xalign(1.0);

        header.append(&label_widget);
        header.append(&percent);

        let bar = gtk::ProgressBar::new();
        bar.add_css_class("setup-progress-bar");
        bar.set_show_text(false);
        bar.set_fraction(0.0);

        root.append(&header);
        root.append(&bar);

        Self {
            root,
            label: label_widget,
            percent,
            bar,
        }
    }

    /// Raiz do painel (clone do `gtk::Box`).
    pub fn widget(&self) -> gtk::Box {
        self.root.clone()
    }

    /// Barra GTK subjacente, para `pulse()` ou ajustes finos.
    pub fn bar(&self) -> gtk::ProgressBar {
        self.bar.clone()
    }

    /// Troca o texto de status à esquerda.
    pub fn set_label(&self, text: &str) {
        self.label.set_text(text);
    }

    /// Define o progresso como fração de 0.0 a 1.0 (valores fora são limitados).
    pub fn set_fraction(&self, fraction: f64) {
        let value = if fraction.is_finite() {
            fraction.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.bar.set_fraction(value);
        self.percent.set_text(&format!("{:.0}%", value * 100.0));
    }

    /// Define o progresso em percentual inteiro de 0 a 100.
    pub fn set_percent(&self, percent: u8) {
        self.set_fraction(f64::from(percent.min(100)) / 100.0);
    }

    /// Avança a barra em modo indeterminado (chamado periodicamente).
    pub fn pulse(&self) {
        self.bar.pulse();
    }
}

// ---------------------------------------------------------------------------
// Log monoespaçado
// ---------------------------------------------------------------------------

/// Cria uma linha de log monoespaçada, quebrável e selecionável.
pub fn log_line(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("setup-log-line");
    label.add_css_class("setup-mono");
    label.set_xalign(0.0);
    label.set_hexpand(true);
    label.set_wrap(true);
    label.set_selectable(true);
    label
}

/// Área rolável que acumula linhas de log monoespaçadas.
#[derive(Clone)]
pub struct LogView {
    root: gtk::ScrolledWindow,
    lines: gtk::Box,
}

impl LogView {
    /// Cria a área de log com altura mínima e máxima em pixels.
    pub fn new(min_height: i32, max_height: i32) -> Self {
        let lines = gtk::Box::new(gtk::Orientation::Vertical, 2);
        lines.add_css_class("setup-log");
        lines.set_hexpand(true);
        lines.set_valign(gtk::Align::Start);

        let root = gtk::ScrolledWindow::new();
        root.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        root.set_min_content_height(min_height);
        root.set_max_content_height(max_height);
        root.set_hexpand(true);
        root.set_vexpand(true);
        root.set_child(Some(&lines));

        Self { root, lines }
    }

    /// Raiz rolável (clone do `gtk::ScrolledWindow`).
    pub fn widget(&self) -> gtk::ScrolledWindow {
        self.root.clone()
    }

    /// Acrescenta uma linha e rola até o fim.
    pub fn append_line(&self, text: &str) {
        self.lines.append(&log_line(text));
        let adjustment = self.root.vadjustment();
        let target = (adjustment.upper() - adjustment.page_size()).max(0.0);
        adjustment.set_value(target);
    }

    /// Remove todas as linhas.
    pub fn clear(&self) {
        while let Some(child) = self.lines.first_child() {
            self.lines.remove(&child);
        }
    }
}
