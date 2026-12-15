//! Página Idioma, região e teclado (T4-03).
//!
//! Atualiza o locale da interface e do sistema, o fuso horário e o teclado no
//! estado compartilhado. A troca de idioma reconstrói a própria página para
//! refletir os textos novos sem reiniciar o instalador.

use gtk::prelude::*;
use setup_ui_kit::widgets::{titled_card, Page, TextField};

use crate::app::AppContext;
use crate::state::PageId;

const LOCALE_PT: &str = "pt_BR";
const TARGET_LOCALE_PT: &str = "pt_BR.UTF-8";
const LOCALE_EN: &str = "en_US";
const TARGET_LOCALE_EN: &str = "en_US.UTF-8";

fn valid_timezone(value: &str) -> bool {
    if value.is_empty()
        || value.starts_with('/')
        || value.ends_with('/')
        || value.contains("..")
    {
        return false;
    }
    if value.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    if value == "UTC" || value == "GMT" {
        return true;
    }
    let segments: Vec<&str> = value.split('/').collect();
    if segments.len() < 2 {
        return false;
    }
    segments.iter().all(|segment| {
        !segment.is_empty()
            && *segment != "."
            && *segment != ".."
            && segment
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '+'))
    })
}

fn timezone_error(pt: bool, value: &str) -> Option<&'static str> {
    if valid_timezone(value) {
        return None;
    }
    if value.is_empty() {
        Some(if pt {
            "Informe um fuso horário."
        } else {
            "Enter a time zone."
        })
    } else {
        Some(if pt {
            "Use um fuso válido, como America/Sao_Paulo ou UTC."
        } else {
            "Use a valid time zone, such as America/Sao_Paulo or UTC."
        })
    }
}

fn valid_layout(value: &str) -> bool {
    !value.trim().is_empty() && !value.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn layout_error(pt: bool, value: &str) -> Option<&'static str> {
    if valid_layout(value) {
        return None;
    }
    if value.trim().is_empty() {
        Some(if pt {
            "Informe um layout de teclado."
        } else {
            "Enter a keyboard layout."
        })
    } else {
        Some(if pt {
            "O layout não pode conter espaços."
        } else {
            "The layout cannot contain spaces."
        })
    }
}

fn variant_error(pt: bool, value: &str) -> Option<&'static str> {
    if value.chars().any(|c| c.is_whitespace() || c.is_control()) {
        Some(if pt {
            "A variante não pode conter espaços."
        } else {
            "The variant cannot contain spaces."
        })
    } else {
        None
    }
}

pub fn build(ctx: &AppContext) -> gtk::Widget {
    let pt = ctx.is_pt();
    let state = ctx.state();

    let title = if pt {
        "Idioma e região"
    } else {
        "Language and region"
    };
    let subtitle = if pt {
        "Escolha o idioma da interface e as configurações regionais do sistema instalado."
    } else {
        "Choose the interface language and regional settings for the installed system."
    };

    let page = Page::new(title, subtitle);
    page.set_back_label(&ctx.tr("nav.back"));
    page.set_next_label(&ctx.tr("nav.continue"));

    // Idioma da interface e do sistema.
    let language_card_title = if pt { "Idioma" } else { "Language" };
    let language_card_hint = if pt {
        "Muda os textos do instalador e o idioma padrão do sistema."
    } else {
        "Changes the installer text and the default system language."
    };

    let language_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    language_box.set_hexpand(true);

    let language_label = gtk::Label::new(Some(language_card_title));
    language_label.add_css_class("setup-field-label");
    language_label.set_xalign(0.0);

    let languages = gtk::DropDown::from_strings(&["Português (Brasil)", "English (US)"]);
    languages.set_hexpand(true);
    languages.set_valign(gtk::Align::Center);
    let selected_index: u32 = if ctx.is_pt() { 0 } else { 1 };
    languages.set_selected(selected_index);
    language_label.set_mnemonic_widget(Some(&languages));

    languages.connect_selected_notify({
        let ctx_lang = ctx.clone();
        move |dropdown| {
            let (locale, target_locale) = match dropdown.selected() {
                0 => (LOCALE_PT, TARGET_LOCALE_PT),
                _ => (LOCALE_EN, TARGET_LOCALE_EN),
            };
            let current = ctx_lang.state();
            if current.locale.as_str() == locale
                && current.target_locale.as_str() == target_locale
            {
                return;
            }
            ctx_lang.update(|state| {
                state.locale = locale.to_string();
                state.target_locale = target_locale.to_string();
            });
            ctx_lang.navigate(PageId::Locale);
        }
    });

    let locale_value = gtk::Label::new(Some(&format!(
        "{}: {}",
        if pt { "Locale do sistema" } else { "System locale" },
        if state.target_locale.trim().is_empty() {
            if pt { LOCALE_PT } else { LOCALE_EN }
        } else {
            state.target_locale.as_str()
        }
    )));
    locale_value.add_css_class("setup-card-subtitle");
    locale_value.set_xalign(0.0);
    locale_value.set_hexpand(true);
    locale_value.set_wrap(true);

    language_box.append(&language_label);
    language_box.append(&languages);
    language_box.append(&locale_value);
    page.content()
        .append(&titled_card(language_card_title, Some(language_card_hint), &language_box));

    // Região e fuso horário.
    let region_card_title = if pt {
        "Configuração regional"
    } else {
        "Locale"
    };
    let region_card_hint = if pt {
        "Define formato de datas, números e moeda. O fuso horário é usado para o relógio e agendamentos."
    } else {
        "Sets date, number and currency formats. The time zone is used for the clock and scheduled tasks."
    };

    let timezone = TextField::new(
        if pt { "Fuso horário" } else { "Time zone" },
        "America/Sao_Paulo",
    );
    timezone.set_text(&state.timezone);
    timezone.set_error(timezone_error(pt, &timezone.text()));
    timezone.connect_changed({
        let ctx_tz = ctx.clone();
        let timezone_c = timezone.clone();
        move |text| {
            ctx_tz.update(|state| {
                state.timezone = text.to_string();
            });
            timezone_c.set_error(timezone_error(pt, text));
        }
    });
    page.content().append(&titled_card(
        region_card_title,
        Some(region_card_hint),
        &timezone.widget(),
    ));

    // Teclado: layout, variante e campo de teste.
    let keyboard_card_title = if pt { "Teclado" } else { "Keyboard" };

    let layout = TextField::new(
        if pt {
            "Layout do teclado"
        } else {
            "Keyboard layout"
        },
        "br",
    );
    layout.set_text(&state.keyboard_layout);
    layout.set_error(layout_error(pt, &layout.text()));
    layout.connect_changed({
        let ctx_layout = ctx.clone();
        let layout_c = layout.clone();
        move |text| {
            ctx_layout.update(|state| {
                state.keyboard_layout = text.to_string();
            });
            layout_c.set_error(layout_error(pt, text));
        }
    });

    let variant = TextField::new(
        if pt {
            "Variante do teclado"
        } else {
            "Keyboard variant"
        },
        "abnt2",
    );
    variant.set_text(&state.keyboard_variant);
    variant.set_error(variant_error(pt, &variant.text()));
    variant.connect_changed({
        let ctx_variant = ctx.clone();
        let variant_c = variant.clone();
        move |text| {
            ctx_variant.update(|state| {
                state.keyboard_variant = text.to_string();
            });
            variant_c.set_error(variant_error(pt, text));
        }
    });

    let test_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
    test_box.add_css_class("setup-field");
    test_box.set_hexpand(true);

    let test_label = gtk::Label::new(Some(if pt {
        "Testar teclado"
    } else {
        "Test keyboard"
    }));
    test_label.add_css_class("setup-field-label");
    test_label.set_xalign(0.0);

    let test_entry = gtk::Entry::new();
    test_entry.add_css_class("setup-entry");
    test_entry.set_hexpand(true);
    test_entry.set_placeholder_text(Some(if pt {
        "Digite aqui para testar o teclado"
    } else {
        "Type here to test the keyboard"
    }));
    test_label.set_mnemonic_widget(Some(&test_entry));

    let test_hint = gtk::Label::new(Some(if pt {
        "Se os caracteres não corresponderem às teclas, ajuste o layout ou a variante."
    } else {
        "If characters do not match the keys, adjust the layout or variant."
    }));
    test_hint.add_css_class("setup-card-subtitle");
    test_hint.set_xalign(0.0);
    test_hint.set_hexpand(true);
    test_hint.set_wrap(true);

    test_box.append(&test_label);
    test_box.append(&test_entry);
    test_box.append(&test_hint);

    let keyboard_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
    keyboard_box.set_hexpand(true);
    keyboard_box.append(&layout.widget());
    keyboard_box.append(&variant.widget());
    keyboard_box.append(&test_box);
    page.content()
        .append(&titled_card(keyboard_card_title, None, &keyboard_box));

    // Navegação.
    let back = page.back_button();
    back.connect_clicked({
        let ctx_back = ctx.clone();
        move |_| {
            ctx_back.navigate(PageId::Welcome);
        }
    });

    let next = page.next_button();
    next.connect_clicked({
        let ctx_next = ctx.clone();
        let timezone_next = timezone.clone();
        let layout_next = layout.clone();
        let variant_next = variant.clone();
        move |_| {
            let timezone_value = timezone_next.text();
            let layout_value = layout_next.text();
            let variant_value = variant_next.text();

            let tz_error = timezone_error(pt, &timezone_value);
            let layout_err = layout_error(pt, &layout_value);
            let variant_err = variant_error(pt, &variant_value);

            timezone_next.set_error(tz_error);
            layout_next.set_error(layout_err);
            variant_next.set_error(variant_err);

            if tz_error.is_some() {
                timezone_next.entry().grab_focus();
                return;
            }
            if layout_err.is_some() {
                layout_next.entry().grab_focus();
                return;
            }
            if variant_err.is_some() {
                variant_next.entry().grab_focus();
                return;
            }

            ctx_next.update(|state| {
                state.timezone = timezone_value;
                state.keyboard_layout = layout_value;
                state.keyboard_variant = variant_value;
            });
            ctx_next.navigate(PageId::Disk);
        }
    });

    page.widget().upcast()
}
