// Tema do instalador Roseus (roseus-setup).
//
// Tokens canônicos: snapshot do Roseus Design Pack em
// resources/setup/design/tokens.json (e espelho tokens.css).
// O bloco entre os marcadores abaixo é gerado por
// scripts/gen-setup-tokens.py; edite à mão apenas BASE_CSS e install().
//
// Inter na interface, JetBrains Mono em dados técnicos. Paleta escura e clara
// do pack; o tema acompanha o StyleManager do libadwaita.
use gtk::gdk;
use libadwaita as adw;

// >>> gen-setup-tokens:begin >>>
// Gerado por scripts/gen-setup-tokens.py a partir de
// resources/setup/design/tokens.json — não edite à mão.

/// Tokens do Roseus Design Pack espelhados em Rust.
///
/// Cores em hex/rgba prontas para uso em widgets não-CSS; o CSS usa
/// as @define-color geradas logo abaixo.
pub mod tokens {
    pub const FONT_UI: &str = "Inter";
    pub const FONT_MONO: &str = "JetBrains Mono";

    // marca
    pub const ROSE: &str = "#e978a0";
    pub const ROSE_STRONG: &str = "#a83e63";
    pub const ROSE_SOFT: &str = "#f2a0ba";
    pub const INK: &str = "#0e0e10";
    pub const PAPER: &str = "#f7f3ed";
    pub const CREAM: &str = "#fbf8f2";

    // acentos
    pub const BLUE: &str = "#0a84ff";
    pub const BLUE_SOFT: &str = "#5aa9ff";
    pub const VIOLET: &str = "#7c5cff";
    pub const VIOLET_SOFT: &str = "#9b84ff";
    pub const TEAL: &str = "#12b5a5";
    pub const GREEN: &str = "#34c759";
    pub const AMBER: &str = "#ffb224";
    pub const CORAL: &str = "#ff5a5f";
    pub const PINK: &str = "#f06a9b";
    pub const RED: &str = "#ff453a";
    pub const MINT: &str = "#63e6be";
    pub const ERROR_FG: &str = "#fa827b";
    pub const WARNING_FG: &str = "#fbc663";
    pub const SUCCESS_FG: &str = "#6dd488";

    // semânticos escuros
    pub const DARK_BG_WINDOW: &str = "#24262a";
    pub const DARK_BG_CHROME: &str = "#232428";
    pub const DARK_BG_CONTENT: &str = "#212327";
    pub const DARK_BG_SIDEBAR: &str = "#1f2125";
    pub const DARK_BG_CARD: &str = "#34363b";
    pub const DARK_BG_FIELD: &str = "#303238";
    pub const DARK_BG_ELEVATED: &str = "#383a40";
    pub const DARK_BG_HOVER: &str = "#2c2e33";
    pub const DARK_BG_SELECTED: &str = "#3b3e45";
    pub const DARK_BG_INVERSE: &str = "#f2f3f5";
    pub const DARK_TEXT: &str = "#f2f3f5";
    pub const DARK_TEXT_2: &str = "#9a9ca3";
    pub const DARK_TEXT_3: &str = "#70727a";
    pub const DARK_TEXT_4: &str = "#55575e";
    pub const DARK_TEXT_INVERSE: &str = "#1d1d1f";
    pub const DARK_SEPARATOR: &str = "rgba(255, 255, 255, 0.075)";
    pub const DARK_BORDER: &str = "rgba(255, 255, 255, 0.09)";
    pub const DARK_BORDER_STRONG: &str = "rgba(255, 255, 255, 0.16)";
    pub const DARK_HIGHLIGHT: &str = "rgba(255, 255, 255, 0.1)";
    pub const DARK_OVERLAY: &str = "rgba(0, 0, 0, 0.45)";
    pub const DARK_GLASS: &str = "rgba(30, 32, 36, 0.74)";
    pub const DARK_GLASS_STRONG: &str = "rgba(34, 36, 41, 0.9)";
    pub const DARK_FLOAT_BG: &str = "rgba(38, 40, 45, 0.9)";
    pub const DARK_TOOLTIP_BG: &str = "#f2f3f5";
    pub const DARK_TOOLTIP_TEXT: &str = "#1d1d1f";
    pub const DARK_ICON_MUTED: &str = "rgba(235, 235, 245, 0.6)";

    // semânticos claros
    pub const LIGHT_BG_WINDOW: &str = "#f2f3f5";
    pub const LIGHT_BG_CHROME: &str = "#eceef2";
    pub const LIGHT_BG_CONTENT: &str = "#ffffff";
    pub const LIGHT_BG_SIDEBAR: &str = "#eceef2";
    pub const LIGHT_BG_CARD: &str = "#ffffff";
    pub const LIGHT_BG_FIELD: &str = "#e9eaee";
    pub const LIGHT_BG_ELEVATED: &str = "#ffffff";
    pub const LIGHT_BG_HOVER: &str = "#e5e7eb";
    pub const LIGHT_BG_SELECTED: &str = "#dadce0";
    pub const LIGHT_BG_INVERSE: &str = "#1d1d1f";
    pub const LIGHT_TEXT: &str = "#1d1d1f";
    pub const LIGHT_TEXT_2: &str = "#6e6e73";
    pub const LIGHT_TEXT_3: &str = "#9a9aa1";
    pub const LIGHT_TEXT_4: &str = "#b9b9bf";
    pub const LIGHT_TEXT_INVERSE: &str = "#f5f5f7";
    pub const LIGHT_SEPARATOR: &str = "rgba(0, 0, 0, 0.075)";
    pub const LIGHT_BORDER: &str = "rgba(0, 0, 0, 0.09)";
    pub const LIGHT_BORDER_STRONG: &str = "rgba(0, 0, 0, 0.16)";
    pub const LIGHT_HIGHLIGHT: &str = "rgba(255, 255, 255, 0.78)";
    pub const LIGHT_OVERLAY: &str = "rgba(0, 0, 0, 0.28)";
    pub const LIGHT_GLASS: &str = "rgba(247, 248, 250, 0.78)";
    pub const LIGHT_GLASS_STRONG: &str = "rgba(252, 252, 254, 0.92)";
    pub const LIGHT_FLOAT_BG: &str = "rgba(250, 250, 252, 0.9)";
    pub const LIGHT_TOOLTIP_BG: &str = "#1d1d1f";
    pub const LIGHT_TOOLTIP_TEXT: &str = "#ffffff";
    pub const LIGHT_ICON_MUTED: &str = "rgba(60, 60, 67, 0.6)";

    // raios (px)
    pub const RADIUS_XS: u32 = 4;
    pub const RADIUS_SM: u32 = 6;
    pub const RADIUS_MD: u32 = 8;
    pub const RADIUS_LG: u32 = 10;
    pub const RADIUS_XL: u32 = 12;
    pub const RADIUS_2XL: u32 = 14;
    pub const RADIUS_WINDOW: u32 = 16;
    pub const RADIUS_DOCK: u32 = 18;
    pub const RADIUS_PILL: u32 = 999;

    // espaçamento (px)
    pub const SPACE_2: u32 = 2;
    pub const SPACE_4: u32 = 4;
    pub const SPACE_6: u32 = 6;
    pub const SPACE_8: u32 = 8;
    pub const SPACE_10: u32 = 10;
    pub const SPACE_12: u32 = 12;
    pub const SPACE_14: u32 = 14;
    pub const SPACE_16: u32 = 16;
    pub const SPACE_20: u32 = 20;
    pub const SPACE_24: u32 = 24;
    pub const SPACE_28: u32 = 28;
    pub const SPACE_32: u32 = 32;
    pub const SPACE_40: u32 = 40;
    pub const SPACE_48: u32 = 48;

    // movimento
    pub const MOTION_FAST_MS: u32 = 120;
    pub const MOTION_BASE_MS: u32 = 180;
    pub const MOTION_SLOW_MS: u32 = 320;
}

/// @define-color e named colors do libadwaita para o tema escuro.
pub const DARK_TOKENS_CSS: &str = r#"
/* tokens do Roseus Design Pack — tema dark */
@define-color ROSE #e978a0;
@define-color ROSE_STRONG #a83e63;
@define-color ROSE_SOFT #f2a0ba;
@define-color INK #0e0e10;
@define-color PAPER #f7f3ed;
@define-color CREAM #fbf8f2;
@define-color BLUE #0a84ff;
@define-color BLUE_SOFT #5aa9ff;
@define-color VIOLET #7c5cff;
@define-color VIOLET_SOFT #9b84ff;
@define-color TEAL #12b5a5;
@define-color GREEN #34c759;
@define-color AMBER #ffb224;
@define-color CORAL #ff5a5f;
@define-color PINK #f06a9b;
@define-color RED #ff453a;
@define-color MINT #63e6be;
@define-color ERROR_FG #fa827b;
@define-color WARNING_FG #fbc663;
@define-color SUCCESS_FG #6dd488;
@define-color BG_WINDOW #24262a;
@define-color BG_CHROME #232428;
@define-color BG_CONTENT #212327;
@define-color BG_SIDEBAR #1f2125;
@define-color BG_CARD #34363b;
@define-color BG_FIELD #303238;
@define-color BG_ELEVATED #383a40;
@define-color BG_HOVER #2c2e33;
@define-color BG_SELECTED #3b3e45;
@define-color BG_INVERSE #f2f3f5;
@define-color TEXT #f2f3f5;
@define-color TEXT_2 #9a9ca3;
@define-color TEXT_3 #70727a;
@define-color TEXT_4 #55575e;
@define-color TEXT_INVERSE #1d1d1f;
@define-color SEPARATOR rgba(255, 255, 255, 0.075);
@define-color BORDER rgba(255, 255, 255, 0.09);
@define-color BORDER_STRONG rgba(255, 255, 255, 0.16);
@define-color HIGHLIGHT rgba(255, 255, 255, 0.1);
@define-color OVERLAY rgba(0, 0, 0, 0.45);
@define-color GLASS rgba(30, 32, 36, 0.74);
@define-color GLASS_STRONG rgba(34, 36, 41, 0.9);
@define-color FLOAT_BG rgba(38, 40, 45, 0.9);
@define-color TOOLTIP_BG #f2f3f5;
@define-color TOOLTIP_TEXT #1d1d1f;
@define-color ICON_MUTED rgba(235, 235, 245, 0.6);

/* Acessibilidade: aliases de contraste AA derivados dos tokens do pack. */
@define-color FOCUS_RING #f2a0ba;
@define-color ROSE_TEXT #f2a0ba;
@define-color PROGRESS_FILL #e978a0;

@define-color ACCENT @ROSE;
@define-color ACCENT_SOFT @ROSE_SOFT;

/* mapeamento dos named colors do libadwaita */
@define-color window_bg_color @BG_WINDOW;
@define-color window_fg_color @TEXT;
@define-color view_bg_color @BG_CONTENT;
@define-color view_fg_color @TEXT;
@define-color headerbar_bg_color @BG_CHROME;
@define-color headerbar_fg_color @TEXT;
@define-color headerbar_border_color @BORDER;
@define-color headerbar_backdrop_color @BG_WINDOW;
@define-color headerbar_shade_color @OVERLAY;
@define-color sidebar_bg_color @BG_SIDEBAR;
@define-color sidebar_fg_color @TEXT;
@define-color sidebar_backdrop_color @BG_WINDOW;
@define-color sidebar_shade_color @OVERLAY;
@define-color secondary_sidebar_bg_color @BG_WINDOW;
@define-color secondary_sidebar_fg_color @TEXT;
@define-color card_bg_color @BG_CARD;
@define-color card_fg_color @TEXT;
@define-color card_shade_color @OVERLAY;
@define-color dialog_bg_color @BG_CONTENT;
@define-color dialog_fg_color @TEXT;
@define-color popover_bg_color @BG_ELEVATED;
@define-color popover_fg_color @TEXT;
@define-color accent_bg_color @ROSE;
@define-color accent_fg_color @INK;
@define-color accent_color @ROSE_SOFT;
@define-color destructive_bg_color @RED;
@define-color destructive_fg_color @INK;
@define-color destructive_color @CORAL;
@define-color success_bg_color @GREEN;
@define-color success_fg_color @INK;
@define-color success_color @GREEN;
@define-color warning_bg_color @AMBER;
@define-color warning_fg_color @INK;
@define-color warning_color @AMBER;
@define-color error_bg_color @RED;
@define-color error_fg_color @INK;
@define-color error_color @CORAL;
@define-color borders @BORDER;
@define-color shade_color @OVERLAY;
@define-color scrollbar_outline_color @OVERLAY;
"#;

/// @define-color e named colors do libadwaita para o tema claro.
pub const LIGHT_TOKENS_CSS: &str = r#"
/* tokens do Roseus Design Pack — tema light */
@define-color ROSE #e978a0;
@define-color ROSE_STRONG #a83e63;
@define-color ROSE_SOFT #f2a0ba;
@define-color INK #0e0e10;
@define-color PAPER #f7f3ed;
@define-color CREAM #fbf8f2;
@define-color BLUE #0a84ff;
@define-color BLUE_SOFT #5aa9ff;
@define-color VIOLET #7c5cff;
@define-color VIOLET_SOFT #9b84ff;
@define-color TEAL #12b5a5;
@define-color GREEN #34c759;
@define-color AMBER #ffb224;
@define-color CORAL #ff5a5f;
@define-color PINK #f06a9b;
@define-color RED #ff453a;
@define-color MINT #63e6be;
@define-color ERROR_FG #fa827b;
@define-color WARNING_FG #fbc663;
@define-color SUCCESS_FG #6dd488;
@define-color BG_WINDOW #f2f3f5;
@define-color BG_CHROME #eceef2;
@define-color BG_CONTENT #ffffff;
@define-color BG_SIDEBAR #eceef2;
@define-color BG_CARD #ffffff;
@define-color BG_FIELD #e9eaee;
@define-color BG_ELEVATED #ffffff;
@define-color BG_HOVER #e5e7eb;
@define-color BG_SELECTED #dadce0;
@define-color BG_INVERSE #1d1d1f;
@define-color TEXT #1d1d1f;
@define-color TEXT_2 #6e6e73;
@define-color TEXT_3 #9a9aa1;
@define-color TEXT_4 #b9b9bf;
@define-color TEXT_INVERSE #f5f5f7;
@define-color SEPARATOR rgba(0, 0, 0, 0.075);
@define-color BORDER rgba(0, 0, 0, 0.09);
@define-color BORDER_STRONG rgba(0, 0, 0, 0.16);
@define-color HIGHLIGHT rgba(255, 255, 255, 0.78);
@define-color OVERLAY rgba(0, 0, 0, 0.28);
@define-color GLASS rgba(247, 248, 250, 0.78);
@define-color GLASS_STRONG rgba(252, 252, 254, 0.92);
@define-color FLOAT_BG rgba(250, 250, 252, 0.9);
@define-color TOOLTIP_BG #1d1d1f;
@define-color TOOLTIP_TEXT #ffffff;
@define-color ICON_MUTED rgba(60, 60, 67, 0.6);

/* Acessibilidade: aliases de contraste AA derivados dos tokens do pack. */
@define-color ERROR_FG #a12833;
@define-color WARNING_FG #7a4a00;
@define-color SUCCESS_FG #1b6a35;
@define-color FOCUS_RING #a83e63;
@define-color ROSE_TEXT #a83e63;
@define-color PROGRESS_FILL #a83e63;

@define-color ACCENT @ROSE;
@define-color ACCENT_SOFT @ROSE_SOFT;

/* mapeamento dos named colors do libadwaita */
@define-color window_bg_color @BG_WINDOW;
@define-color window_fg_color @TEXT;
@define-color view_bg_color @BG_CONTENT;
@define-color view_fg_color @TEXT;
@define-color headerbar_bg_color @BG_CHROME;
@define-color headerbar_fg_color @TEXT;
@define-color headerbar_border_color @BORDER;
@define-color headerbar_backdrop_color @BG_WINDOW;
@define-color headerbar_shade_color @OVERLAY;
@define-color sidebar_bg_color @BG_SIDEBAR;
@define-color sidebar_fg_color @TEXT;
@define-color sidebar_backdrop_color @BG_WINDOW;
@define-color sidebar_shade_color @OVERLAY;
@define-color secondary_sidebar_bg_color @BG_WINDOW;
@define-color secondary_sidebar_fg_color @TEXT;
@define-color card_bg_color @BG_CARD;
@define-color card_fg_color @TEXT;
@define-color card_shade_color @OVERLAY;
@define-color dialog_bg_color @BG_CONTENT;
@define-color dialog_fg_color @TEXT;
@define-color popover_bg_color @BG_ELEVATED;
@define-color popover_fg_color @TEXT;
@define-color accent_bg_color @ROSE;
@define-color accent_fg_color @INK;
@define-color accent_color @ROSE_STRONG;
@define-color destructive_bg_color @RED;
@define-color destructive_fg_color @INK;
@define-color destructive_color @CORAL;
@define-color success_bg_color @GREEN;
@define-color success_fg_color @INK;
@define-color success_color @GREEN;
@define-color warning_bg_color @AMBER;
@define-color warning_fg_color @INK;
@define-color warning_color @AMBER;
@define-color error_bg_color @RED;
@define-color error_fg_color @INK;
@define-color error_color @CORAL;
@define-color borders @BORDER;
@define-color shade_color @OVERLAY;
@define-color scrollbar_outline_color @OVERLAY;
"#;

// <<< gen-setup-tokens:end <<<

const BASE_CSS: &str = r#"
/* ---- base ---------------------------------------------------------- */
window, .background {
  font-family: "Inter", "Cantarell", sans-serif;
  background-color: @BG_WINDOW;
  color: @TEXT;
}

headerbar {
  background-color: @BG_CHROME;
  border-bottom: 1px solid @SEPARATOR;
  box-shadow: none;
}

selection {
  background-color: alpha(@ROSE, 0.35);
  color: @TEXT;
}

/* ---- tipografia ---------------------------------------------------- */
.setup-title {
  font-size: 1.85em;
  font-weight: 700;
  color: @TEXT;
}
.setup-subtitle {
  font-size: 1em;
  color: @TEXT_2;
}
.setup-section {
  font-size: 0.95em;
  font-weight: 700;
  color: @TEXT;
}
.setup-muted { color: @TEXT_2; }
.setup-danger-text { color: @ERROR_FG; }
.setup-success-text { color: @SUCCESS_FG; }
.setup-warning-text { color: @WARNING_FG; }
.setup-mono {
  font-family: "JetBrains Mono", "Fira Code", monospace;
  font-size: 0.88em;
}

/* ---- superfícies --------------------------------------------------- */
.setup-card {
  background-color: @BG_CARD;
  border: 1px solid @BORDER;
  border-radius: 12px;
  padding: 16px;
  box-shadow: 0 8px 24px alpha(@INK, 0.22);
}
.setup-hero {
  background-image: linear-gradient(135deg, alpha(@ROSE, 0.10) 0%, @BG_CARD 55%, @BG_WINDOW 100%);
  border: 1px solid alpha(@ROSE, 0.22);
  border-radius: 16px;
  padding: 24px;
}
.setup-hero .setup-title { font-size: 1.7em; }

/* ---- trilha de etapas ---------------------------------------------- */
.setup-step-rail {
  background-color: @BG_SIDEBAR;
  border-right: 1px solid @SEPARATOR;
  padding: 16px 12px;
}
.setup-step-rail row {
  border-radius: 8px;
  padding: 8px 10px;
  color: @TEXT_2;
}
.setup-step-active {
  background-color: alpha(@ROSE, 0.14);
  box-shadow: inset 3px 0 @ROSE;
  border-radius: 8px;
  color: @TEXT;
  font-weight: 600;
  padding: 8px 10px;
}
.setup-step-done {
  color: @SUCCESS_FG;
  font-weight: 500;
}

/* ---- progresso e log ----------------------------------------------- */
.setup-progress > trough {
  background-color: @BG_FIELD;
  border-radius: 999px;
  min-height: 6px;
}
.setup-progress > trough > progress {
  background-color: @PROGRESS_FILL;
  border-radius: 999px;
}
progressbar > trough {
  background-color: @BG_FIELD;
  border-radius: 999px;
  min-height: 6px;
}
progressbar > trough > progress {
  background-color: @PROGRESS_FILL;
  border-radius: 999px;
}
.setup-log, .setup-log text {
  background-color: @BG_CONTENT;
  color: @TEXT_2;
  font-family: "JetBrains Mono", "Fira Code", monospace;
  font-size: 0.86em;
}
.setup-log {
  border: 1px solid @SEPARATOR;
  border-radius: 10px;
  padding: 8px;
}

/* ---- botões -------------------------------------------------------- */
button.setup-primary {
  background-image: none;
  background-color: @ROSE;
  border: 1px solid alpha(@ROSE_SOFT, 0.55);
  border-radius: 8px;
  color: @INK;
  font-weight: 600;
  padding: 8px 16px;
}
button.setup-primary:hover {
  background-color: @ROSE_SOFT;
  color: @INK;
}
button.setup-primary:active {
  background-color: @ROSE_STRONG;
  color: @CREAM;
}
button.setup-primary:disabled {
  opacity: 0.45;
}

button.setup-secondary {
  background-image: none;
  background-color: alpha(@TEXT, 0.04);
  border: 1px solid @BORDER_STRONG;
  border-radius: 8px;
  color: @TEXT;
  font-weight: 500;
  padding: 8px 16px;
}
button.setup-secondary:hover {
  background-color: @BG_HOVER;
  border-color: alpha(@ROSE, 0.45);
}
button.setup-secondary:active {
  background-color: @BG_SELECTED;
}
button.setup-secondary:disabled {
  opacity: 0.45;
}

button.setup-destructive {
  background-image: none;
  background-color: @RED;
  border: 1px solid alpha(@CORAL, 0.6);
  border-radius: 8px;
  color: @INK;
  font-weight: 600;
  padding: 8px 16px;
}
button.setup-destructive:hover {
  background-color: @CORAL;
  color: @INK;
}
button.setup-destructive:active {
  background-color: @CORAL;
  color: @INK;
}
button.setup-destructive:disabled {
  opacity: 0.45;
}

/* ---- validação de campos ------------------------------------------- */
.setup-field-error {
  color: @ERROR_FG;
  font-size: 0.85em;
}
entry.setup-field-error {
  border-color: @ERROR_FG;
  border-radius: 8px;
  color: @TEXT;
}
"#;

fn load_css(provider: &gtk::CssProvider, dark: bool) {
    let tokens = if dark { DARK_TOKENS_CSS } else { LIGHT_TOKENS_CSS };
    let css = format!("{}\n{}", tokens, BASE_CSS);
    // load_from_data está deprecado a partir do GTK 4.12 em favor de
    // load_from_string, mas o piso do pacote é libgtk-4-1 >= 4.10 (trixie):
    // o build usa a feature v4_10 e a chamada antiga funciona nos dois.
    #[allow(deprecated)]
    provider.load_from_data(&css);
}

pub fn install() {
    let Some(display) = gdk::Display::default() else {
        return;
    };
    let style_manager = adw::StyleManager::default();
    let provider = gtk::CssProvider::new();
    load_css(&provider, style_manager.is_dark());
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_USER,
    );

    // Acompanha mudanças de aparência (claro/escuro) sem reinstalar o provider.
    let provider_for_dark = provider.clone();
    style_manager.connect_dark_notify(move |manager| {
        load_css(&provider_for_dark, manager.is_dark());
    });
}
