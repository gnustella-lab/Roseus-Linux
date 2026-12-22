// Paleta Roseus aplicada por CSS provider.
//
// Bloco de tokens canônico: mantenha idêntico em resources/disk, monitor e
// welcome (src/theme.rs). São três pacotes Cargo independentes, então o CSS
// é replicado em vez de importado; só as regras específicas de cada app
// mudam no fim do arquivo.
//
// Cores do wallpaper Roseus Seda: o rosa #e978a0, ameixa e superfícies
// escuras. Mapear os named colors do libadwaita faz botões, listas, cartões e
// diálogos saírem da mesma paleta sem tocar widget por widget.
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

/* Inter em toda a interface, como no pack; JetBrains Mono nas saídas. */
window {
  font-family: "Inter", "Cantarell", sans-serif;
}
label.numeric {
  font-family: "JetBrains Mono", "Fira Code", monospace;
  font-size: 0.86em;
  color: @TEXT_2;
}
.brand-tagline { color: @TEXT_3; font-size: 0.84em; }

/* Barra de progresso fina, no rosa da marca. */
progressbar > trough {
  background-color: @BG_FIELD;
  border-radius: 999px;
  min-height: 6px;
}
progressbar > trough > progress {
  background-color: @ACCENT;
  border-radius: 999px;
}

/* Disco: linhas da lista de discos e do resultado da varredura. */
.disk-line {
  color: @TEXT_2;
  padding: 2px 0;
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
