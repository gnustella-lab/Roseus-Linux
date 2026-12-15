//! Contexto compartilhado e shell GTK4/libadwaita do instalador Roseus.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use setup_plan::RootPolicy;
use setup_ui_kit::widgets::{Step, StepRail, StepState};

use crate::engine::{self, EngineEvent, EngineHandle};
use crate::pages;
use crate::state::{AppState, InstallOutcome, PageId};

struct Inner {
    state: RefCell<AppState>,
    window: adw::ApplicationWindow,
    content: gtk::Box,
    rail: StepRail,
    engine: RefCell<Option<EngineHandle>>,
}

/// Contexto entregue às páginas e usado pelo shell da janela.
///
/// É barato de clonar: internamente compartilha o mesmo `Rc`. Sempre clone
/// antes de mover para closures `move` de sinais GTK.
#[derive(Clone)]
pub struct AppContext {
    inner: Rc<Inner>,
}

impl AppContext {
    pub(crate) fn new(
        window: adw::ApplicationWindow,
        content: gtk::Box,
        rail: StepRail,
    ) -> Self {
        Self {
            inner: Rc::new(Inner {
                state: RefCell::new(AppState::default()),
                window,
                content,
                rail,
                engine: RefCell::new(None),
            }),
        }
    }

    /// Cópia do estado atual da sessão.
    pub fn state(&self) -> AppState {
        self.inner.state.borrow().clone()
    }

    /// Atualiza o estado com uma closure; não mantenha o empréstimo além dela.
    pub fn update<F: FnOnce(&mut AppState)>(&self, f: F) {
        let mut state = self.inner.state.borrow_mut();
        f(&mut state);
    }

    /// Troca a página exibida, reconstrói o conteúdo e atualiza rail e título.
    pub fn navigate(&self, page: PageId) {
        self.inner.state.borrow_mut().page = page;

        while let Some(child) = self.inner.content.first_child() {
            self.inner.content.remove(&child);
        }

        let widget = match page {
            PageId::Welcome => pages::welcome::build(self),
            PageId::Locale => pages::locale::build(self),
            PageId::Disk => pages::disk::build(self),
            PageId::Advanced => pages::advanced::build(self),
            PageId::Account => pages::account::build(self),
            PageId::Summary => pages::summary::build(self),
            PageId::Progress => pages::progress::build(self),
            PageId::Finish => pages::finish::build(self),
        };
        self.inner.content.append(&widget);

        self.update_rail();
        self.update_window_title();
    }

    /// Volta na sequência do fluxo; não faz nada em Progress e Finish.
    pub fn back(&self) {
        let page = self.inner.state.borrow().page;
        let target = match page {
            PageId::Locale => Some(PageId::Welcome),
            PageId::Disk => Some(PageId::Locale),
            PageId::Advanced => Some(PageId::Disk),
            PageId::Account => Some(PageId::Disk),
            PageId::Summary => Some(PageId::Account),
            PageId::Welcome | PageId::Progress | PageId::Finish => None,
        };
        if let Some(target) = target {
            self.navigate(target);
        }
    }

    /// Janela principal do instalador.
    pub fn window(&self) -> adw::ApplicationWindow {
        self.inner.window.clone()
    }

    /// Locale atual da interface (`pt_BR` ou `en_US`).
    pub fn locale(&self) -> String {
        self.inner.state.borrow().locale.clone()
    }

    /// `true` quando a interface está em português.
    pub fn is_pt(&self) -> bool {
        let locale = self.locale();
        setup_i18n::is_pt(&locale)
    }

    /// Traduz uma chave compartilhada via `setup_i18n::tr`.
    pub fn tr(&self, key: &str) -> String {
        let locale = self.locale();
        setup_i18n::tr(&locale, key).to_string()
    }

    /// Recarrega o probe do sistema e atualiza `probe`/`probe_error`.
    pub fn refresh_probe(&self) -> Result<(), String> {
        match engine::probe_system() {
            Ok(probe) => {
                let mut state = self.inner.state.borrow_mut();
                state.probe = Some(probe);
                state.probe_error = None;
                Ok(())
            }
            Err(error) => {
                let mut state = self.inner.state.borrow_mut();
                state.probe = None;
                state.probe_error = Some(error.clone());
                Err(error)
            }
        }
    }

    /// Valida o plano, inicia o motor via pkexec e vai para a página Progress.
    pub fn begin_install(&self) -> Result<(), String> {
        let state = self.state();
        let plan = state.build_plan()?;
        let root_password = if state.root_policy == RootPolicy::SameAsUser {
            Some(state.password.clone())
        } else {
            None
        };
        let handle = engine::start_install(&plan, &state.password, root_password.as_deref())?;

        *self.inner.engine.borrow_mut() = Some(handle);
        {
            let mut current = self.inner.state.borrow_mut();
            current.log_lines.clear();
            current.install_outcome = InstallOutcome::Running;
        }
        self.navigate(PageId::Progress);
        Ok(())
    }

    /// Canal de eventos da instalação atual, quando houver uma em andamento.
    pub fn install_events(&self) -> Option<async_channel::Receiver<EngineEvent>> {
        self.inner
            .engine
            .borrow()
            .as_ref()
            .map(|handle| handle.events())
    }

    /// Envia pedido de cancelamento ao motor atual, se houver.
    pub fn cancel_install(&self) {
        if let Some(handle) = self.inner.engine.borrow().as_ref() {
            handle.cancel();
        }
    }

    /// Descarta a alça da instalação, o log e o resultado anterior.
    pub fn clear_install(&self) {
        *self.inner.engine.borrow_mut() = None;
        {
            let mut state = self.inner.state.borrow_mut();
            state.log_lines.clear();
            state.install_outcome = InstallOutcome::None;
        }
        self.update_rail();
    }

    /// Pede ao sistema para reiniciar via `pkexec systemctl reboot`.
    pub fn restart_system(&self) {
        let pkexec = if std::path::Path::new("/usr/bin/pkexec").is_file() {
            "/usr/bin/pkexec"
        } else {
            "pkexec"
        };
        let _ = std::process::Command::new(pkexec)
            .args(["systemctl", "reboot"])
            .spawn();
    }

    /// Fecha a janela principal.
    pub fn close_window(&self) {
        self.inner.window.close();
    }

    fn update_rail(&self) {
        let steps = {
            let state = self.inner.state.borrow();
            build_steps(&state.locale, state.page, &state.install_outcome)
        };
        self.inner.rail.set_steps(&steps);
    }

    fn update_window_title(&self) {
        let (locale, page) = {
            let state = self.inner.state.borrow();
            (state.locale.clone(), state.page)
        };
        let title = window_title(&locale, page);
        self.inner.window.set_title(Some(&title));
    }
}

fn step_titles(pt: bool) -> [&'static str; 7] {
    if pt {
        [
            "Boas-vindas",
            "Idioma e região",
            "Disco",
            "Conta",
            "Resumo",
            "Instalação",
            "Fim",
        ]
    } else {
        [
            "Welcome",
            "Language and region",
            "Disk",
            "Account",
            "Summary",
            "Installation",
            "Finish",
        ]
    }
}

fn page_step(page: PageId) -> usize {
    match page {
        PageId::Welcome => 0,
        PageId::Locale => 1,
        PageId::Disk | PageId::Advanced => 2,
        PageId::Account => 3,
        PageId::Summary => 4,
        PageId::Progress => 5,
        PageId::Finish => 6,
    }
}

fn build_steps(locale: &str, page: PageId, outcome: &InstallOutcome) -> Vec<Step> {
    let pt = setup_i18n::is_pt(locale);
    let current = page_step(page);
    let failed = matches!(outcome, InstallOutcome::Failed { .. });
    let success = matches!(outcome, InstallOutcome::Success(_));

    step_titles(pt)
        .iter()
        .enumerate()
        .map(|(index, title)| {
            let state = if failed && index == current {
                StepState::Error
            } else if (success && index <= current) || index < current {
                StepState::Done
            } else if index == current {
                StepState::Current
            } else {
                StepState::Pending
            };
            Step::new(*title).state(state)
        })
        .collect()
}

fn window_title(locale: &str, page: PageId) -> String {
    let pt = setup_i18n::is_pt(locale);
    let step = step_titles(pt)[page_step(page)];
    if pt {
        format!("{step} — Instalar Roseus")
    } else {
        format!("{step} — Roseus Installer")
    }
}

/// Monta a janela principal do instalador (chamado em `connect_activate`).
pub fn build_ui(app: &adw::Application) {
    setup_ui_kit::install_kit();

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Instalar Roseus")
        .default_width(1120)
        .default_height(720)
        .build();
    window.set_size_request(1024, 600);

    let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    root.set_hexpand(true);
    root.set_vexpand(true);

    let sidebar = gtk::Box::new(gtk::Orientation::Vertical, 0);
    sidebar.set_width_request(252);
    sidebar.set_margin_top(24);
    sidebar.set_margin_bottom(24);
    sidebar.set_margin_start(20);
    sidebar.set_margin_end(20);

    let brand = gtk::Label::new(Some("roseus."));
    brand.add_css_class("setup-title");
    brand.set_xalign(0.0);
    brand.set_margin_bottom(18);
    sidebar.append(&brand);

    let rail = StepRail::new(&[]);
    sidebar.append(&rail.widget());

    let separator = gtk::Separator::new(gtk::Orientation::Vertical);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_hexpand(true);
    content.set_vexpand(true);

    root.append(&sidebar);
    root.append(&separator);
    root.append(&content);
    window.set_content(Some(&root));

    let ctx = AppContext::new(window.clone(), content, rail);
    let _ = ctx.refresh_probe();
    ctx.navigate(PageId::Welcome);

    // Não deixa a janela sumir no meio de uma instalação em andamento: o
    // usuário precisa ver o resultado ou cancelar com segurança pela tela de
    // progresso.
    let ctx_close = ctx.clone();
    window.connect_close_request(move |_| {
        if matches!(ctx_close.state().install_outcome, InstallOutcome::Running) {
            return gtk::glib::Propagation::Stop;
        }
        gtk::glib::Propagation::Proceed
    });

    window.present();
}
