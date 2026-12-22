// Paleta Roseus aplicada por CSS provider (não widget por widget).
//
// Bloco de tokens canônico: mantenha idêntico em resources/disk, monitor,
// welcome e calculator (src/theme.rs). São pacotes Cargo independentes, então
// o CSS é replicado em vez de importado; só as regras específicas de cada app
// mudam no fim do arquivo.
//
// Cores do wallpaper Roseus Seda: o rosa #e978a0, ameixa e superfícies
// escuras. O libadwaita aceita os named colors do GTK4: definir @define-color
// antes das regras faz @accent_bg_color, @window_bg_color etc. apontarem para
// a paleta da distro em qualquer widget, inclusive nos que vêm de bibliotecas.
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

/* Inter em toda a interface, como no pack; JetBrains Mono nas saídas. */
window {
  font-family: "Inter", "Cantarell", sans-serif;
}

/* ---- janela --------------------------------------------------------- */
window.calculator-window {
  background-color: @BG_WINDOW;
}

headerbar.calc-header {
  min-height: 44px;
  padding: 0 6px;
  background-color: @BG_CHROME;
  border-bottom-width: 1px;
  border-bottom-style: solid;
  border-bottom-color: alpha(@TEXT, 0.06);
}

.calc-header button {
  color: @TEXT_2;
  background-image: none;
}
.calc-header button:hover {
  color: @TEXT;
}
.calc-header button:checked {
  background-color: alpha(@ROSE, 0.18);
  color: @ROSE_SOFT;
}

button.fx-toggle {
  font-family: "JetBrains Mono", "Fira Code", monospace;
  font-size: 0.82em;
  font-weight: 800;
  min-width: 26px;
  padding: 1px 7px;
}

/* ---- marca ---------------------------------------------------------- */
/* O wordmark é apenas o "r" rosa, sem ponto. */
.calc-brand { margin-left: 4px; }
.wordmark-r {
  color: @ROSE;
  font-size: 1.72em;
  font-weight: 800;
}
.brand-name {
  color: @TEXT;
  font-size: 0.90em;
  font-weight: 700;
}
.brand-sub {
  color: @TEXT_3;
  font-size: 0.70em;
}

/* ---- visor ---------------------------------------------------------- */
.calc-display {
  background-image: linear-gradient(155deg, #202126 0%, #17181b 100%);
  border: 1px solid alpha(@ROSE, 0.20);
  border-radius: 14px;
  padding: 9px 16px 11px 16px;
}

.calc-caption {
  color: @TEXT_3;
  font-size: 0.66em;
  font-weight: 700;
}

button.mode-badge {
  background-image: none;
  background-color: alpha(@TEXT, 0.05);
  border: 1px solid alpha(@TEXT, 0.10);
  border-radius: 999px;
  color: @TEXT_2;
  font-family: "JetBrains Mono", "Fira Code", monospace;
  font-size: 0.66em;
  font-weight: 700;
  padding: 1px 8px;
  min-height: 17px;
}
button.mode-badge:checked {
  background-color: alpha(@ROSE, 0.18);
  border-color: alpha(@ROSE, 0.48);
  color: @ROSE_SOFT;
}

.mem-badge {
  background-color: alpha(@ROSE, 0.16);
  border-radius: 999px;
  color: @ROSE_SOFT;
  font-family: "JetBrains Mono", "Fira Code", monospace;
  font-size: 0.66em;
  font-weight: 800;
  padding: 1px 7px;
}

.calc-entry {
  color: @TEXT;
  font-family: "JetBrains Mono", "Fira Code", monospace;
  font-size: 2.02em;
  font-weight: 600;
  min-height: 42px;
}

.calc-preview {
  color: @ROSE_SOFT;
  font-family: "JetBrains Mono", "Fira Code", monospace;
  font-size: 0.88em;
  min-height: 17px;
}
.calc-preview.dim { color: @TEXT_3; }
.calc-preview.calc-done { color: @TEXT_2; }
.calc-preview.calc-error { color: @CORAL; }
.dim { color: @TEXT_3; }

/* ---- teclado -------------------------------------------------------- */
button.calc-key {
  background-image: none;
  background-color: #2e3036;
  border: 1px solid alpha(@TEXT, 0.055);
  border-radius: 10px;
  color: @TEXT;
  font-size: 1.04em;
  font-weight: 600;
  padding: 0 4px;
  min-height: 34px;
  transition: background-color 90ms ease;
}
button.calc-key:hover {
  background-color: #393c43;
}
button.calc-key:active {
  background-color: #44474f;
}

button.calc-key.calc-fn {
  background-color: alpha(@ROSE, 0.075);
  color: @ROSE_SOFT;
  font-size: 0.86em;
  font-weight: 600;
}
button.calc-key.calc-fn:hover {
  background-color: alpha(@ROSE, 0.16);
}

button.calc-key.calc-op {
  background-color: #373941;
  color: @ROSE_SOFT;
  font-size: 1.14em;
  font-weight: 500;
}
button.calc-key.calc-op:hover {
  background-color: #42454e;
}

button.calc-key.calc-clear {
  color: @CORAL;
}

button.calc-key.calc-comma {
  font-size: 1.32em;
  font-weight: 700;
}

button.calc-key.calc-eq {
  background-color: @ROSE;
  border-color: alpha(@ROSE_SOFT, 0.55);
  color: @INK;
  font-size: 1.22em;
  font-weight: 800;
}
button.calc-key.calc-eq:hover {
  background-color: @ROSE_STRONG;
  color: @INK;
}

/* ---- memória -------------------------------------------------------- */
button.calc-mem {
  background-image: none;
  background-color: transparent;
  border-width: 0;
  border-radius: 7px;
  color: @TEXT_3;
  font-family: "JetBrains Mono", "Fira Code", monospace;
  font-size: 0.70em;
  font-weight: 700;
  min-height: 21px;
  padding: 1px 2px;
}
button.calc-mem:hover {
  background-color: alpha(@ROSE, 0.12);
  color: @ROSE_SOFT;
}

/* ---- histórico ------------------------------------------------------ */
.history-panel {
  background-color: #1e1f23;
  border-right-width: 1px;
  border-right-style: solid;
  border-right-color: alpha(@TEXT, 0.07);
}

.history-title {
  color: @TEXT;
  font-size: 0.90em;
  font-weight: 700;
}

button.history-clear {
  color: @TEXT_3;
  min-width: 26px;
  min-height: 26px;
  padding: 2px;
}
button.history-clear:hover {
  color: @CORAL;
}

separator.history-sep {
  background-color: alpha(@TEXT, 0.06);
  min-height: 1px;
}

list.history-list {
  background: transparent;
  padding: 3px 7px;
}
list.history-list > row {
  border-radius: 9px;
  margin: 1px 0;
  padding: 1px;
  transition: background-color 90ms ease;
}
list.history-list > row:hover {
  background-color: alpha(@ROSE, 0.09);
}
list.history-list > row:selected {
  background-color: alpha(@ROSE, 0.15);
}

.history-expr {
  color: @TEXT_2;
  font-family: "JetBrains Mono", "Fira Code", monospace;
  font-size: 0.74em;
}
.history-result {
  color: @ROSE_SOFT;
  font-family: "JetBrains Mono", "Fira Code", monospace;
  font-size: 0.88em;
  font-weight: 600;
}

.history-empty-icon { color: @TEXT_3; opacity: 0.75; }
.history-empty-title {
  color: @TEXT_2;
  font-weight: 600;
}
.history-empty-sub {
  color: @TEXT_3;
  font-size: 0.80em;
}
.history-hint {
  color: @TEXT_4;
  font-size: 0.70em;
}
"#;

// Aparência clara: só os tokens mudam, com os valores --theme-light do pack.
// Um @define-color repetido vale pela última definição, então este bloco entra
// depois do CSS. ROSE_SOFT e CREAM são cor de texto: no claro, escurecem.
const CLARO: &str = r#"
@define-color ROSE_SOFT   #a83e63;
@define-color ROSE_LIGHT  #a83e63;
@define-color CREAM       #1d1d1f;
@define-color BG_WINDOW   #f2f3f5;
@define-color BG_CHROME   #eceef2;
@define-color BG_CONTENT  #ffffff;
@define-color BG_SIDEBAR  #eceef2;
@define-color BG_CARD     #ffffff;
@define-color BG_FIELD    #e9eaee;
@define-color BG_ELEVATED #ffffff;
@define-color BG_HOVER    #e5e7eb;
@define-color BG_SELECTED #dadce0;
@define-color TEXT    #1d1d1f;
@define-color TEXT_2  #5f6067;
@define-color TEXT_3  #6e6e73;
@define-color TEXT_4  #8a8a91;
@define-color GREEN   #1f7a3d;
@define-color AMBER   #8a5a00;
@define-color CORAL   #c0333b;
@define-color RED     #c0333b;
@define-color headerbar_shade_color rgba(0, 0, 0, 0.09);
@define-color sidebar_shade_color   rgba(0, 0, 0, 0.09);
@define-color card_shade_color      rgba(0, 0, 0, 0.09);
@define-color shade_color           rgba(0, 0, 0, 0.09);
@define-color scrollbar_outline_color rgba(255, 255, 255, 0.6);
.calc-display { background-image: linear-gradient(155deg, #ffffff 0%, #f7f3f5 100%); }
button.calc-key { background-color: #ffffff; }
button.calc-key:hover { background-color: #e9eaee; }
button.calc-key:active { background-color: #dadce0; }
button.calc-key.calc-op { background-color: #e5e7eb; }
button.calc-key.calc-op:hover { background-color: #dadce0; }
.history-panel { background-color: #eceef2; }
"#;

fn carregar(provider: &gtk::CssProvider, escuro: bool) {
    let css = if escuro { CSS.to_string() } else { format!("{CSS}{CLARO}") };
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
    let estilo = adw::StyleManager::default();
    let provider = gtk::CssProvider::new();
    carregar(&provider, estilo.is_dark());
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_USER,
    );
    // Segue Configurações > Temas sem reabrir o aplicativo.
    estilo.connect_dark_notify(move |estilo| carregar(&provider, estilo.is_dark()));
}
