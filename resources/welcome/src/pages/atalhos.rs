// Página Atalhos: tabela curada do Cinnamon com busca por função. Os
// aceleradores refletem o padrão do Cinnamon 6.x do trixie; o botão abre o
// editor de teclado para o usuário conferir e alterar o que quiser.
use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;

use super::{action_row, group, page_body, page_header, scrollable, Ctx};

const GROUPS: &[(&str, &[(&str, &str)])] = &[
    (
        "Janelas",
        &[
            ("<Alt>Tab", "Alternar entre janelas abertas"),
            ("<Shift><Alt>Tab", "Alternar na direção inversa"),
            ("<Alt>F4", "Fechar a janela ativa"),
            ("<Alt>F10", "Maximizar ou restaurar"),
            ("<Alt>F5", "Desmaximizar"),
            ("<Super>Left", "Mover para o lado esquerdo da tela"),
            ("<Super>Right", "Mover para o lado direito da tela"),
            ("<Super>Up", "Maximizar em tela inteira"),
            ("<Super>Down", "Restaurar a janela"),
            ("<Super>d", "Mostrar a área de trabalho"),
        ],
    ),
    (
        "Sessão e sistema",
        &[
            ("<Super>e", "Abrir a pasta pessoal"),
            ("<Control><Alt>t", "Abrir o terminal"),
            ("<Control><Alt>Delete", "Encerrar a sessão"),
            ("<Control><Alt>Escape", "Reiniciar o Cinnamon"),
            ("<Control><Alt>l", "Bloquear a tela"),
            ("<Super>l", "Looking Glass (diagnóstico do Cinnamon)"),
            ("<Control><Alt>F1", "Voltar à primeira área de trabalho"),
        ],
    ),
    (
        "Áreas de trabalho",
        &[
            ("<Control><Alt>Left", "Área de trabalho à esquerda"),
            ("<Control><Alt>Right", "Área de trabalho à direita"),
            ("<Control><Alt>Up", "Área de trabalho acima"),
            ("<Control><Alt>Down", "Área de trabalho abaixo"),
            ("<Control><Shift><Alt>Left", "Mover a janela para a esquerda"),
            ("<Control><Shift><Alt>Right", "Mover a janela para a direita"),
        ],
    ),
    (
        "Captura e mídia",
        &[
            ("Print", "Capturar a tela inteira"),
            ("<Shift>Print", "Capturar uma área da tela"),
            ("<Control><Shift>Print", "Capturar uma área e copiar"),
            ("<Control><Alt>i", "Capturar uma área (alternativo)"),
            ("XF86AudioPlay", "Reproduzir / pausar"),
            ("XF86AudioMute", "Silenciar o áudio"),
        ],
    ),
    (
        "Neste app",
        &[
            ("<Alt>1", "Início"),
            ("<Alt>2", "Drivers"),
            ("<Alt>3", "Aplicativos"),
            ("<Alt>4", "Atalhos"),
            ("<Alt>5", "Sobre"),
            ("<Control>q", "Fechar a janela"),
        ],
    ),
];

/// Converte o acelerador GTK em texto legível, sem glifos e sem inventar
/// teclas que o Cinnamon não usa.
pub fn pretty_accel(accel: &str) -> String {
    fn normalize(token: &str) -> String {
        match token {
            "Control" | "Primary" | "Ctrl" => "Ctrl".to_string(),
            "Shift" => "Shift".to_string(),
            "Alt" => "Alt".to_string(),
            "Super" | "Meta" | "Hyper" => "Super".to_string(),
            other => other.to_string(),
        }
    }

    let mut parts: Vec<String> = Vec::new();
    let mut rest = accel.trim();
    while let Some(start) = rest.find('<') {
        if start > 0 {
            let literal = rest[..start].trim();
            if !literal.is_empty() {
                parts.push(literal.to_string());
            }
        }
        let after = &rest[start + 1..];
        let Some(end) = after.find('>') else {
            parts.push(rest[start..].to_string());
            rest = "";
            break;
        };
        parts.push(normalize(&after[..end]));
        rest = &after[end + 1..];
    }
    if !rest.trim().is_empty() {
        parts.push(rest.trim().to_string());
    }
    parts.join(" + ")
}

pub fn matches_shortcut(key: &str, description: &str, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return true;
    }
    description.to_lowercase().contains(&query)
        || key.to_lowercase().contains(&query)
        || pretty_accel(key).to_lowercase().contains(&query)
}

pub fn build(ctx: &Ctx) -> gtk::Widget {
    let body = page_body();
    body.append(&page_header(
        "TECLADO",
        "Atalhos",
        "Os atalhos do Cinnamon que mais economizam tempo. Todos podem ser \
         alterados em Configurações → Teclado → Atalhos.",
    ));

    let editor = group("Editor do Cinnamon", "");
    let open_row = action_row(
        "Personalizar atalhos",
        "Abre o editor de teclado do Cinnamon já na seção de atalhos.",
    );
    let button = gtk::Button::with_label("Abrir configurações");
    button.add_css_class("suggested-action");
    button.set_valign(gtk::Align::Center);
    {
        let ctx = ctx.clone();
        button.connect_clicked(move |_| {
            match crate::system::launch_program(&["cinnamon-settings", "keyboard"]) {
                Ok(()) => ctx.toast("Abrindo as configurações de teclado."),
                Err(error) => ctx.toast(&format!("Não foi possível abrir: {error}")),
            }
        });
    }
    open_row.add_suffix(&button);
    editor.add(&open_row);
    body.append(&editor);

    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some("Buscar atalho por função ou tecla…"));
    search.set_size_request(340, -1);
    search.set_halign(gtk::Align::Start);
    search.set_margin_top(2);
    body.append(&search);

    let container = gtk::Box::new(gtk::Orientation::Vertical, 14);
    body.append(&container);

    let empty = gtk::Label::new(Some("Nenhum atalho corresponde à busca."));
    empty.add_css_class("dim");
    empty.set_xalign(0.0);
    empty.set_visible(false);
    body.append(&empty);

    let state: Rc<RefCell<Vec<(adw::PreferencesGroup, Vec<(adw::ActionRow, String)>)>>> =
        Rc::new(RefCell::new(Vec::new()));

    for (section, rows) in GROUPS {
        let group_ = group(section, "");
        let mut built_rows = Vec::new();
        for (key, description) in rows.iter() {
            let row = action_row(description, "");
            row.add_css_class("shortcut-row");
            row.set_activatable(false);

            let chip = gtk::Label::new(Some(&pretty_accel(key)));
            chip.add_css_class("kbd");
            chip.set_valign(gtk::Align::Center);
            chip.set_tooltip_text(Some(*key));
            row.add_suffix(&chip);

            group_.add(&row);
            built_rows.push((row, key.to_string()));
        }
        container.append(&group_);
        state.borrow_mut().push((group_, built_rows));
    }

    {
        let state = state.clone();
        let empty = empty.clone();
        search.connect_search_changed(move |entry| {
            let query = entry.text();
            let mut visible = 0usize;
            let state = state.borrow();
            for (group_, rows) in state.iter() {
                let mut shown = 0usize;
                for (row, key) in rows {
                    let keep = matches_shortcut(key.as_str(), row.title().as_str(), query.as_str());
                    row.set_visible(keep);
                    if keep {
                        shown += 1;
                        visible += 1;
                    }
                }
                group_.set_visible(shown > 0);
            }
            empty.set_visible(visible == 0);
        });
    }

    let note = action_row(
        "Atalhos que dependem do teclado",
        "Em teclados ABNT2 (o padrão da Roseus), Print e as teclas de mídia podem \
         exigir Fn. O editor do Cinnamon mostra o que está realmente valendo nesta \
         máquina.",
    );
    note.add_css_class("dim");
    body.append(&note);

    scrollable(&body).upcast()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pretty_accel_removes_gtk_angle_brackets() {
        assert_eq!(pretty_accel("<Control><Alt>t"), "Ctrl + Alt + t");
        assert_eq!(pretty_accel("<Shift><Alt>Tab"), "Shift + Alt + Tab");
        assert_eq!(pretty_accel("<Super>Left"), "Super + Left");
        assert_eq!(pretty_accel("Print"), "Print");
        assert_eq!(pretty_accel("XF86AudioPlay"), "XF86AudioPlay");
        assert_eq!(pretty_accel(""), "");
    }

    #[test]
    fn search_matches_description_tecla_and_raw_accel() {
        assert!(matches_shortcut("<Control><Alt>t", "Abrir o terminal", ""));
        assert!(matches_shortcut(
            "<Control><Alt>t",
            "Abrir o terminal",
            "terminal"
        ));
        assert!(matches_shortcut(
            "<Control><Alt>t",
            "Abrir o terminal",
            "CTRL"
        ));
        assert!(matches_shortcut("<Super>d", "Mostrar a área de trabalho", "super"));
        assert!(!matches_shortcut("<Super>d", "Mostrar a área de trabalho", "impressora"));
    }

    #[test]
    fn groups_have_the_expected_keys_without_duplicates() {
        let mut keys = Vec::new();
        for (_, rows) in GROUPS {
            for (key, _) in rows.iter() {
                keys.push(*key);
            }
        }
        assert!(keys.contains(&"<Control>q"));
        assert!(keys.contains(&"<Alt>5"));
        assert_eq!(keys.len(), 35);
        let unique: std::collections::HashSet<_> = keys.iter().collect();
        assert_eq!(unique.len(), keys.len());
    }
}