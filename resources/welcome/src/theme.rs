// Paleta Roseus aplicada por CSS provider (não widget por widget).
//
// Bloco de tokens canônico: mantenha idêntico em resources/disk, monitor e
// welcome (src/theme.rs). São pacotes Cargo independentes, então o CSS é
// replicado em vez de importado; só as regras específicas de cada app mudam
// no fim do arquivo.
//
// Identidade premium da 0.4.0: grafite #24262a, rosa #e978a0 e tinta #0e0e10.
// O rosa é acento, nunca fundo de texto corrido; a tinta aparece nos botões
// de destaque e no wordmark. Inter na interface, JetBrains Mono em dados
// técnicos (kernel, memória, comandos e atalhos).
use gtk::gdk;
use libadwaita as adw;

const CSS: &str = r#"
/* ---- tokens do pack ------------------------------------------------- */
@define-color ROSE        #e978a0;
@define-color ROSE_STRONG #cf5687;
@define-color ROSE_SOFT   #f4a9c6;
@define-color ROSE_LIGHT  #ffc4d6;
@define-color INK         #0e0e10;
@define-color PAPER       #f7f3ed;
@define-color CREAM       #fbf8f2;

/* --theme-dark */
@define-color BG_WINDOW   #24262a;
@define-color BG_CHROME   #232428;
@define-color BG_CONTENT  #212327;
@define-color BG_SIDEBAR  #1f2125;
@define-color BG_CARD     #34363b;
@define-color BG_FIELD    #303238;
@define-color BG_ELEVATED #383a40;
@define-color BG_HOVER    #2c2e33;
@define-color BG_SELECTED #3b3e45;

@define-color TEXT    #f2f3f5;
@define-color TEXT_2  #9a9ca3;
@define-color TEXT_3  #70727a;
@define-color TEXT_4  #55575e;

@define-color ACCENT      @ROSE;
@define-color ACCENT_SOFT @ROSE_SOFT;
@define-color GREEN       #34c759;
@define-color AMBER       #ffb224;
@define-color CORAL       #ff5a5f;
@define-color RED         #ff453a;

/* Cores do libadwaita mapeadas para os tokens. Tudo que o toolkit desenha
   (botões, entradas, listas, diálogos) sai daqui. */
@define-color window_bg_color          @BG_WINDOW;
@define-color window_fg_color          @TEXT;
@define-color view_bg_color            @BG_CONTENT;
@define-color view_fg_color            @TEXT;
@define-color headerbar_bg_color       @BG_CHROME;
@define-color headerbar_fg_color       @TEXT;
@define-color headerbar_border_color   alpha(@TEXT, 0.09);
@define-color headerbar_backdrop_color @BG_WINDOW;
@define-color headerbar_shade_color    rgba(0, 0, 0, 0.32);
@define-color sidebar_bg_color         @BG_SIDEBAR;
@define-color sidebar_fg_color         @TEXT;
@define-color sidebar_backdrop_color   @BG_WINDOW;
@define-color sidebar_shade_color      rgba(0, 0, 0, 0.32);
@define-color secondary_sidebar_bg_color @BG_WINDOW;
@define-color secondary_sidebar_fg_color @TEXT;
@define-color card_bg_color            @BG_CARD;
@define-color card_fg_color            @TEXT;
@define-color card_shade_color         rgba(0, 0, 0, 0.28);
@define-color dialog_bg_color          @BG_CONTENT;
@define-color dialog_fg_color          @TEXT;
@define-color popover_bg_color         @BG_ELEVATED;
@define-color popover_fg_color         @TEXT;
@define-color accent_bg_color          @ACCENT;
@define-color accent_fg_color          @INK;
@define-color accent_color             @ACCENT_SOFT;
@define-color destructive_bg_color     #c0333b;
@define-color destructive_fg_color     #ffffff;
@define-color destructive_color        @CORAL;
@define-color success_bg_color         #1f7a3d;
@define-color success_fg_color         #ffffff;
@define-color success_color            @GREEN;
@define-color warning_bg_color         #8a5a1f;
@define-color warning_fg_color         #ffffff;
@define-color warning_color            @AMBER;
@define-color error_bg_color           #a13340;
@define-color error_fg_color           #ffffff;
@define-color error_color              @RED;
@define-color borders                  alpha(@TEXT, 0.09);
@define-color shade_color              rgba(0, 0, 0, 0.32);
@define-color scrollbar_outline_color  rgba(0, 0, 0, 0.5);

/* Tokens específicos do welcome. */
@define-color WELCOME_BOTTOM #1e2024;
@define-color WELCOME_DIAG   #141518;

/* Inter em toda a interface, como no pack; JetBrains Mono nos dados. */
window {
  font-family: "Inter", "Cantarell", sans-serif;
  background-color: @BG_WINDOW;
  color: @TEXT;
}

headerbar {
  background-color: @BG_CHROME;
  border-bottom: 1px solid alpha(@TEXT, 0.07);
  box-shadow: none;
}

.bottom-bar {
  background-color: @WELCOME_BOTTOM;
  border-top: 1px solid alpha(@TEXT, 0.08);
  padding: 2px 8px 6px 8px;
}

/* ---- marca ---------------------------------------------------------- */
.wordmark { font-weight: 800; color: @CREAM; }
.wordmark-header { font-size: 1.06em; }
.wordmark-hero { font-size: 2.9em; }
.wordmark-about { font-size: 2.4em; }
.brand-tagline { color: @TEXT_3; font-size: 0.76em; }

.header-brand { padding: 2px 4px; }

.brand-mark {
  background-image: linear-gradient(145deg, #34363c 0%, #17181b 100%);
  border: 1px solid alpha(@ROSE, 0.48);
  border-radius: 9px;
  min-width: 30px;
  min-height: 30px;
}
.brand-mark-letter {
  color: @ROSE;
  font-size: 1.12em;
  font-weight: 800;
}

.emblem {
  background-image: linear-gradient(145deg, #2d2f34 0%, #191a1d 100%);
  border: 1px solid alpha(@ROSE, 0.34);
  border-radius: 999px;
  min-width: 104px;
  min-height: 104px;
  box-shadow: 0 12px 32px rgba(0, 0, 0, 0.35);
}
.emblem-letter {
  color: @ROSE;
  font-size: 2.6em;
  font-weight: 800;
}

/* ---- cabeçalho das páginas ----------------------------------------- */
.eyebrow {
  color: @ROSE_SOFT;
  font-size: 0.74em;
  font-weight: 700;
}
.page-title { font-size: 1.85em; font-weight: 800; color: @TEXT; }
.page-subtitle { color: @TEXT_2; font-size: 1.0em; }
.section-title { font-weight: 700; color: @CREAM; }
.footer { color: @TEXT_3; font-size: 0.85em; }
.mono { font-family: "JetBrains Mono", "Fira Code", monospace; font-size: 0.88em; }
.dim { color: @TEXT_2; }

/* ---- cartão de apresentação ---------------------------------------- */
.hero {
  background-image: linear-gradient(135deg, #2a2c31 0%, #24262a 55%, #2b2228 100%);
  border: 1px solid alpha(@ROSE, 0.22);
  border-radius: 18px;
  padding: 26px 28px;
  box-shadow: 0 10px 30px rgba(0, 0, 0, 0.22);
}
.hero-title { font-size: 1.7em; font-weight: 800; color: @TEXT; }
.hero-sub { color: @ROSE_SOFT; font-size: 1.0em; }
.hero-body { color: @TEXT_2; }

/* ---- pílulas -------------------------------------------------------- */
.pill {
  background-color: alpha(@ROSE, 0.14);
  color: @ROSE_SOFT;
  border-radius: 999px;
  padding: 3px 11px;
  font-size: 0.82em;
  font-weight: 600;
}
.pill.ok {
  background-color: alpha(@GREEN, 0.13);
  color: @GREEN;
}
.pill.warn {
  background-color: alpha(@AMBER, 0.13);
  color: @AMBER;
}
.pill.muted {
  background-color: alpha(@TEXT, 0.07);
  color: @TEXT_2;
}

/* ---- botões de destaque -------------------------------------------- */
button.suggested-action {
  background-image: none;
  background-color: @ROSE;
  border: 1px solid alpha(@ROSE_SOFT, 0.55);
  color: @INK;
  font-weight: 600;
}
button.suggested-action:hover {
  background-color: @ROSE_STRONG;
  color: @INK;
}

button.quick {
  background-image: none;
  background-color: alpha(@TEXT, 0.035);
  border: 1px solid alpha(@TEXT, 0.08);
  border-radius: 14px;
  padding: 15px 16px;
  color: @TEXT;
}
button.quick:hover {
  background-color: alpha(@ROSE, 0.08);
  border-color: alpha(@ROSE, 0.34);
}
button.quick:active {
  background-color: alpha(@ROSE, 0.13);
}
.quick-title { font-weight: 700; color: @CREAM; }
.quick-desc { color: @TEXT_2; font-size: 0.88em; }

/* ---- métricas do sistema ------------------------------------------- */
.metric {
  background-color: alpha(@TEXT, 0.035);
  border: 1px solid alpha(@TEXT, 0.07);
  border-radius: 12px;
  padding: 11px 13px;
}
.metric-value {
  font-family: "JetBrains Mono", "Fira Code", monospace;
  font-size: 0.98em;
  font-weight: 600;
  color: @CREAM;
}
.metric-label { color: @TEXT_3; font-size: 0.76em; }

/* ---- cartões de aplicativos ---------------------------------------- */
flowbox, flowboxchild { background: transparent; }
flowboxchild { padding: 0; }

.app-card {
  background-color: alpha(@TEXT, 0.035);
  border: 1px solid alpha(@TEXT, 0.08);
  border-radius: 14px;
  padding: 14px 15px;
}
.app-card:hover {
  background-color: alpha(@ROSE, 0.06);
  border-color: alpha(@ROSE, 0.30);
}
.app-name { font-weight: 700; color: @CREAM; }
.app-desc { color: @TEXT_2; font-size: 0.88em; }
.app-avatar {
  background-color: alpha(@ROSE, 0.14);
  color: @ROSE_SOFT;
  border-radius: 10px;
  font-size: 1.0em;
  font-weight: 700;
  min-width: 40px;
  min-height: 40px;
}

/* ---- avisos --------------------------------------------------------- */
.notice {
  background-color: alpha(@ROSE, 0.07);
  border: 1px solid alpha(@ROSE, 0.18);
  border-radius: 11px;
  padding: 11px 13px;
}
.notice-text { color: @TEXT_2; }
.notice-icon { color: @ROSE_SOFT; }

/* ---- blocos de saída de diagnóstico -------------------------------- */
textview.diag, textview.diag text {
  background-color: @WELCOME_DIAG;
  color: #e8eaee;
  font-family: "JetBrains Mono", "Fira Code", monospace;
  font-size: 0.86em;
}
.diag-frame {
  background-color: @WELCOME_DIAG;
  border-radius: 10px;
  border: 1px solid alpha(@ROSE, 0.16);
  padding: 2px;
}

/* ---- tabela de atalhos --------------------------------------------- */
.shortcut-row { padding: 5px 2px; }
.kbd {
  background-color: alpha(@TEXT, 0.06);
  border: 1px solid alpha(@TEXT, 0.12);
  border-radius: 6px;
  padding: 2px 8px;
  font-family: "JetBrains Mono", "Fira Code", monospace;
  font-size: 0.84em;
  color: @ROSE_SOFT;
}
.shortcut-desc { color: @TEXT; }

/* ---- Sobre ---------------------------------------------------------- */
.about-tag { color: @TEXT_2; }
.about-version { color: @TEXT_2; font-family: "JetBrains Mono", "Fira Code", monospace; font-size: 0.86em; }
.license-text { color: @TEXT_2; font-size: 0.84em; }

selection {
  background-color: alpha(@ROSE, 0.35);
  color: @TEXT;
}

progressbar > trough {
  background-color: @BG_FIELD;
  border-radius: 999px;
  min-height: 6px;
}
progressbar > trough > progress {
  background-color: @ACCENT;
  border-radius: 999px;
}
"#;

pub fn install() {
    let Some(display) = gdk::Display::default() else {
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

    // A paleta é escura por desenho (tokens .theme-dark): força o esquema
    // escuro para que os widgets do libadwaita não misturem branco do tema
    // do sistema.
    adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
}
