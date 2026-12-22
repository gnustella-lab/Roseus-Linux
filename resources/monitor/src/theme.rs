// Paleta Roseus aplicada por CSS provider.
//
// Bloco de tokens canônico: mantenha idêntico em resources/disk, monitor e
// welcome (src/theme.rs). São três pacotes Cargo independentes, então o CSS
// é replicado em vez de importado; só as regras específicas de cada app
// mudam no fim do arquivo.
//
// Identidade da Roseus 0.4.0: grafite #24262a, rosa #e978a0 e tinta #0e0e10.
// Mapear os named colors do libadwaita faz botões, listas, cartões e diálogos
// saírem da mesma paleta sem tocar widget por widget. Inter na interface e
// JetBrains Mono nos números.
use gtk::gdk;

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

/* ---- específico do monitor ------------------------------------------ */
@define-color MON_CARD       #2a2c31;
@define-color MON_CARD_EDGE  alpha(@TEXT, 0.07);
@define-color MON_TRACK      #202226;

window {
  font-family: "Inter", "Cantarell", sans-serif;
}

/* ---- marca ----------------------------------------------------------- */
.wordmark {
  font-weight: 800;
  font-size: 1.12em;
  color: @TEXT;
}

.chip {
  padding: 2px 10px;
  border-radius: 999px;
  font-size: 0.76em;
  font-weight: 700;
  background-color: alpha(@ROSE, 0.16);
  color: @ROSE_LIGHT;
}
.chip-paused {
  background-color: alpha(@AMBER, 0.16);
  color: @AMBER;
}
.chip-erro {
  background-color: alpha(@CORAL, 0.18);
  color: @CORAL;
}

/* ---- cartões --------------------------------------------------------- */
.card {
  background-color: @MON_CARD;
  border: 1px solid @MON_CARD_EDGE;
  border-radius: 14px;
  padding: 14px 16px;
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.18);
}

.section-label {
  color: @TEXT_2;
  font-size: 0.86em;
  font-weight: 600;
}
.metric-value {
  font-family: "JetBrains Mono", "Fira Code", monospace;
  font-size: 1.5em;
  font-weight: 600;
  color: @TEXT;
}
.metric-value-small {
  font-family: "JetBrains Mono", "Fira Code", monospace;
  font-size: 1.05em;
  font-weight: 600;
  color: @TEXT;
}
.metric-caption {
  color: @TEXT_3;
  font-size: 0.79em;
}
.mono {
  font-family: "JetBrains Mono", "Fira Code", monospace;
}
.titulo-lista {
  font-size: 1.3em;
  font-weight: 700;
  color: @TEXT;
}
.vazio {
  color: @TEXT_3;
  font-size: 0.9em;
}

/* ---- separadores ----------------------------------------------------- */
.divisor-v {
  background-color: alpha(@TEXT, 0.06);
  min-width: 1px;
}
.divisor-h {
  background-color: alpha(@TEXT, 0.06);
  min-height: 1px;
}

/* ---- barras ---------------------------------------------------------- */
progressbar > trough {
  background-color: @MON_TRACK;
  border-radius: 999px;
  min-height: 5px;
}
progressbar > trough > progress {
  background-color: @ACCENT;
  border-radius: 999px;
}
progressbar.carga-alta > trough > progress {
  background-color: @AMBER;
}
progressbar.carga-critica > trough > progress {
  background-color: @CORAL;
}

/* ---- núcleos --------------------------------------------------------- */
.core-label {
  color: @TEXT_2;
  font-size: 0.76em;
}
.core-value {
  font-family: "JetBrains Mono", "Fira Code", monospace;
  font-size: 0.76em;
  color: @TEXT_2;
}

/* ---- processos ------------------------------------------------------- */
listbox.procs {
  background-color: transparent;
}
listbox.procs > row {
  background-color: transparent;
  border-radius: 9px;
}
listbox.procs > row:hover {
  background-color: alpha(@TEXT, 0.05);
}
.proc-name {
  font-size: 0.92em;
  font-weight: 600;
  color: @TEXT;
}
.proc-detail {
  font-family: "JetBrains Mono", "Fira Code", monospace;
  font-size: 0.75em;
  color: @TEXT_3;
}
.proc-cpu {
  font-family: "JetBrains Mono", "Fira Code", monospace;
  font-size: 0.82em;
  font-weight: 600;
  color: @ROSE_SOFT;
}
button.kill-button {
  min-width: 28px;
  min-height: 28px;
  padding: 0;
  border-radius: 8px;
  background-color: transparent;
  color: @TEXT_3;
}
button.kill-button:hover {
  background-color: alpha(@CORAL, 0.18);
  color: @CORAL;
}

/* ---- pausa ----------------------------------------------------------- */
.pause-toggle {
  padding: 4px 10px;
  border-radius: 9px;
}
.pause-toggle:checked {
  background-color: alpha(@AMBER, 0.18);
  color: @AMBER;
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
@define-color MON_CARD    #ffffff;
@define-color MON_TRACK   #e5e7eb;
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
