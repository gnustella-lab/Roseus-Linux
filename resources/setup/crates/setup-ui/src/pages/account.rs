//! Página de conta e computador (T4-06).
//!
//! Coleta nome completo, usuário, hostname, senha com confirmação e política
//! de root. Os campos atualizam o AppState a cada alteração e o botão
//! Continuar só habilita quando todo o formulário é válido.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;
use setup_plan::RootPolicy;
use setup_ui_kit::widgets::{titled_card, Callout, Page, PasswordField, TextField};

use crate::app::AppContext;
use crate::state::PageId;

fn text(pt: bool, pt_text: &'static str, en_text: &'static str) -> &'static str {
    if pt {
        pt_text
    } else {
        en_text
    }
}

fn hint_label(label: &str) -> gtk::Label {
    let widget = gtk::Label::new(Some(label));
    widget.add_css_class("setup-muted");
    widget.set_xalign(0.0);
    widget.set_hexpand(true);
    widget.set_wrap(true);
    widget
}

fn valid_username_text(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() > 32 {
        return false;
    }
    let first = bytes[0];
    if !(first.is_ascii_lowercase() || first == b'_') {
        return false;
    }
    bytes[1..].iter().all(|&byte| {
        byte.is_ascii_lowercase()
            || byte.is_ascii_digit()
            || byte == b'_'
            || byte == b'-'
    })
}

fn valid_hostname_text(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() > 63 {
        return false;
    }
    if !bytes[0].is_ascii_lowercase() && !bytes[0].is_ascii_digit() {
        return false;
    }
    if !bytes[bytes.len() - 1].is_ascii_lowercase() && !bytes[bytes.len() - 1].is_ascii_digit() {
        return false;
    }
    bytes
        .iter()
        .all(|&byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn suggest_username(full_name: &str) -> String {
    let first = full_name.split_whitespace().next().unwrap_or("");
    let mut filtered = String::new();
    for ch in first.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_lowercase() || lower.is_ascii_digit() || lower == '_' || lower == '-' {
            filtered.push(lower);
        }
        if filtered.len() >= 32 {
            break;
        }
    }
    let Some(start) = filtered.find(|ch: char| ch.is_ascii_lowercase()) else {
        return String::new();
    };
    let mut result = filtered[start..].to_string();
    result.truncate(32);
    result
}

fn validate_full_name(value: &str, pt: bool) -> Option<&'static str> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        Some(text(pt, "Informe o nome completo.", "Enter the full name."))
    } else if trimmed.chars().count() > 128 {
        Some(text(
            pt,
            "Use no máximo 128 caracteres.",
            "Use at most 128 characters.",
        ))
    } else {
        None
    }
}

fn validate_username(value: &str, pt: bool) -> Option<&'static str> {
    if value.is_empty() {
        Some(text(pt, "Informe o nome de usuário.", "Enter a username."))
    } else if value == "root" {
        Some(text(
            pt,
            "\"root\" não é um nome de usuário permitido. Escolha outro.",
            "\"root\" is not an allowed username. Choose another.",
        ))
    } else if !valid_username_text(value) {
        Some(text(
            pt,
            "Use letras minúsculas, números, hífen ou sublinhado, começando por letra ou sublinhado.",
            "Use lowercase letters, numbers, hyphen or underscore, starting with a letter or underscore.",
        ))
    } else {
        None
    }
}

fn validate_hostname(value: &str, pt: bool) -> Option<&'static str> {
    if value.is_empty() {
        Some(text(
            pt,
            "Informe o nome do computador.",
            "Enter the computer name.",
        ))
    } else if value == "localhost" {
        Some(text(
            pt,
            "\"localhost\" não é um nome de computador permitido. Escolha outro.",
            "\"localhost\" is not an allowed computer name. Choose another.",
        ))
    } else if !valid_hostname_text(value) {
        Some(text(
            pt,
            "Use letras minúsculas, números e hífens, sem espaços, sem começar ou terminar com hífen.",
            "Use lowercase letters, numbers and hyphens, without spaces, and do not start or end with a hyphen.",
        ))
    } else {
        None
    }
}

fn validate_password(value: &str, pt: bool) -> Option<&'static str> {
    let len = value.chars().count();
    if value.is_empty() {
        Some(text(pt, "Informe uma senha.", "Enter a password."))
    } else if len < 8 {
        Some(text(
            pt,
            "A senha precisa de pelo menos 8 caracteres.",
            "The password needs at least 8 characters.",
        ))
    } else if value.chars().any(char::is_control) {
        Some(text(
            pt,
            "A senha não pode conter caracteres de controle.",
            "The password cannot contain control characters.",
        ))
    } else if len > 64 {
        Some(text(
            pt,
            "A senha pode ter no máximo 64 caracteres.",
            "The password can have at most 64 characters.",
        ))
    } else {
        None
    }
}

fn validate_confirmation(password: &str, confirmation: &str, pt: bool) -> Option<&'static str> {
    if confirmation.is_empty() {
        Some(text(pt, "Confirme a senha.", "Confirm the password."))
    } else if confirmation != password {
        Some(text(
            pt,
            "As senhas não coincidem.",
            "The passwords do not match.",
        ))
    } else {
        None
    }
}

fn password_class_count(value: &str) -> u8 {
    let mut lower = false;
    let mut upper = false;
    let mut digit = false;
    let mut symbol = false;
    for ch in value.chars() {
        if ch.is_lowercase() {
            lower = true;
        } else if ch.is_uppercase() {
            upper = true;
        } else if ch.is_numeric() {
            digit = true;
        } else if !ch.is_whitespace() {
            symbol = true;
        }
    }
    u8::from(lower) + u8::from(upper) + u8::from(digit) + u8::from(symbol)
}

fn password_strength(value: &str) -> u8 {
    let len = value.chars().count();
    let classes = password_class_count(value);
    if len < 8 || classes <= 1 {
        0
    } else if len >= 12 && classes >= 3 {
        2
    } else if classes >= 2 {
        1
    } else {
        0
    }
}

#[derive(Clone)]
struct Fields {
    full_name: TextField,
    username: TextField,
    hostname: TextField,
    password: PasswordField,
    confirm: PasswordField,
    strength_row: gtk::Box,
    strength_value: gtk::Label,
    error_callout: Callout,
    next: gtk::Button,
}

fn validate_fields(pt: bool, fields: &Fields, show_errors: bool) -> bool {
    let full_name = fields.full_name.text();
    let username = fields.username.text();
    let hostname = fields.hostname.text();
    let password = fields.password.text();
    let confirmation = fields.confirm.text();

    let full_name_error = validate_full_name(&full_name, pt);
    let username_error = validate_username(&username, pt);
    let hostname_error = validate_hostname(&hostname, pt);
    let password_error = validate_password(&password, pt);
    let confirm_error = validate_confirmation(&password, &confirmation, pt);

    if show_errors {
        fields.full_name.set_error(full_name_error);
        fields.username.set_error(username_error);
        fields.hostname.set_error(hostname_error);
        fields.password.set_error(password_error);
        fields.confirm.set_error(confirm_error);
    } else {
        fields.full_name.set_error(if full_name.trim().is_empty() {
            None
        } else {
            full_name_error
        });
        fields.username.set_error(if username.is_empty() {
            None
        } else {
            username_error
        });
        fields.hostname.set_error(if hostname.is_empty() {
            None
        } else {
            hostname_error
        });
        fields.password.set_error(if password.is_empty() {
            None
        } else {
            password_error
        });
        fields.confirm.set_error(if confirmation.is_empty() {
            None
        } else {
            confirm_error
        });
    }

    fields.strength_row.set_visible(!password.is_empty());
    for class in [
        "setup-danger-text",
        "setup-warning-text",
        "setup-success-text",
    ] {
        fields.strength_value.remove_css_class(class);
    }
    if password.is_empty() {
        fields.strength_value.set_text("");
    } else {
        let (label, class) = match password_strength(&password) {
            2 => (
                text(pt, "Forte", "Strong"),
                "setup-success-text",
            ),
            1 => (
                text(pt, "Média", "Fair"),
                "setup-warning-text",
            ),
            _ => (
                text(pt, "Fraca", "Weak"),
                "setup-danger-text",
            ),
        };
        fields.strength_value.set_text(label);
        fields.strength_value.add_css_class(class);
    }

    let valid = full_name_error.is_none()
        && username_error.is_none()
        && hostname_error.is_none()
        && password_error.is_none()
        && confirm_error.is_none();
    fields.next.set_sensitive(valid);
    if valid {
        fields.error_callout.set_visible(false);
    }
    valid
}

fn is_auto_value(current: &str, last_auto: &Rc<RefCell<String>>) -> bool {
    let previous = last_auto.borrow();
    current.trim().is_empty() || *previous == current
}

fn set_auto_value(last_auto: &Rc<RefCell<String>>, value: &str) {
    *last_auto.borrow_mut() = value.to_string();
}

fn root_description(pt: bool, locked: bool) -> &'static str {
    if locked {
        text(
            pt,
            "Você administrará o sistema com sudo a partir da sua conta.",
            "You will administer the system with sudo from your account.",
        )
    } else {
        text(
            pt,
            "A conta root terá a mesma senha definida acima.",
            "The root account will have the same password set above.",
        )
    }
}

pub fn build(ctx: &AppContext) -> gtk::Widget {
    let pt = ctx.is_pt();
    let state = ctx.state();

    let title = text(pt, "Conta e computador", "Account and computer");
    let subtitle = text(
        pt,
        "Crie o usuário principal e dê um nome ao computador.",
        "Create the main user and give the computer a name.",
    );
    let page = Page::new(title, subtitle);
    page.set_back_label(&ctx.tr("nav.back"));
    page.set_next_label(&ctx.tr("nav.continue"));

    let error_callout = Callout::danger(
        text(pt, "Revise os campos", "Review the fields"),
        text(
            pt,
            "Corrija os campos indicados antes de continuar.",
            "Fix the highlighted fields before continuing.",
        ),
    );
    error_callout.set_visible(false);
    page.content().append(&error_callout.widget());

    let full_name = TextField::new(
        text(pt, "Nome completo", "Full name"),
        "Maria Silva",
    );
    full_name.set_text(&state.full_name);

    let username = TextField::new(
        text(pt, "Nome de usuário", "Username"),
        "maria",
    );
    username.set_text(&state.username);

    let hostname = TextField::new(
        text(pt, "Nome do computador", "Computer name"),
        "maria-roseus",
    );
    hostname.set_text(&state.hostname);

    let username_hint = text(
        pt,
        "Letras minúsculas, números, hífen e sublinhado. Deve começar por letra ou sublinhado.",
        "Lowercase letters, numbers, hyphen and underscore. Must start with a letter or underscore.",
    );
    let hostname_hint = text(
        pt,
        "Letras minúsculas, números e hífens. Não use \"localhost\".",
        "Lowercase letters, numbers and hyphens. Do not use \"localhost\".",
    );

    let account_body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    account_body.append(&full_name.widget());
    account_body.append(&hint_label(text(
        pt,
        "Exibido na tela de login.",
        "Shown on the login screen.",
    )));
    account_body.append(&username.widget());
    account_body.append(&hint_label(username_hint));
    account_body.append(&hostname.widget());
    account_body.append(&hint_label(hostname_hint));

    let account_card = titled_card(
        text(pt, "Usuário e computador", "User and computer"),
        None,
        &account_body,
    );
    page.content().append(&account_card);

    let password = PasswordField::new(
        text(pt, "Senha", "Password"),
        text(pt, "Mínimo de 8 caracteres", "At least 8 characters"),
    );
    password.set_toggle_labels(
        text(pt, "Mostrar", "Show"),
        text(pt, "Ocultar", "Hide"),
    );
    password.set_text(&state.password);

    let confirm = PasswordField::new(
        text(pt, "Confirmar senha", "Confirm password"),
        text(
            pt,
            "Digite a senha novamente",
            "Enter the password again",
        ),
    );
    confirm.set_toggle_labels(
        text(pt, "Mostrar", "Show"),
        text(pt, "Ocultar", "Hide"),
    );
    confirm.set_text(&state.confirm_password);

    let strength_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let strength_prefix = gtk::Label::new(Some(text(
        pt,
        "Força da senha:",
        "Password strength:",
    )));
    strength_prefix.add_css_class("setup-muted");
    strength_prefix.set_xalign(0.0);
    let strength_value = gtk::Label::new(Some(""));
    strength_value.add_css_class("setup-section");
    strength_value.set_xalign(0.0);
    strength_row.append(&strength_prefix);
    strength_row.append(&strength_value);
    strength_row.set_visible(!state.password.is_empty());

    let password_body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    password_body.append(&password.widget());
    password_body.append(&hint_label(text(
        pt,
        "Pelo menos 8 caracteres, usando três destes tipos: maiúsculas, minúsculas, números e símbolos.",
        "At least 8 characters, using three of these: uppercase, lowercase, numbers and symbols.",
    )));
    password_body.append(&strength_row);
    password_body.append(&confirm.widget());

    if state.encrypt {
        let encrypt_note = Callout::info(
            text(pt, "Criptografia do disco", "Disk encryption"),
            text(
                pt,
                "Esta senha também será usada para desbloquear a criptografia do disco.",
                "This password will also be used to unlock disk encryption.",
            ),
        );
        password_body.append(&encrypt_note.widget());
    }

    let password_warning = Callout::warn(
        text(pt, "Senha", "Password"),
        text(
            pt,
            "A senha será gravada no sistema instalado. Não há recuperação de senha.",
            "The password will be set on the installed system. There is no password recovery.",
        ),
    );
    password_body.append(&password_warning.widget());

    let password_card = titled_card(
        text(pt, "Senha da conta", "Account password"),
        None,
        &password_body,
    );
    page.content().append(&password_card);

    let locked = state.root_policy == RootPolicy::Locked;
    let root_check = gtk::CheckButton::with_label(text(
        pt,
        "Bloquear a senha do root (usar sudo)",
        "Lock the root password (use sudo)",
    ));
    root_check.set_active(locked);
    root_check.set_halign(gtk::Align::Start);

    let root_body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    root_body.append(&root_check);
    let root_desc = gtk::Label::new(Some(root_description(pt, locked)));
    root_desc.add_css_class("setup-muted");
    root_desc.set_xalign(0.0);
    root_desc.set_hexpand(true);
    root_desc.set_wrap(true);
    root_body.append(&root_desc);

    let root_card = titled_card(
        text(pt, "Senha de root", "Root password"),
        None,
        &root_body,
    );
    page.content().append(&root_card);

    let next = page.next_button();
    let fields = Fields {
        full_name: full_name.clone(),
        username: username.clone(),
        hostname: hostname.clone(),
        password: password.clone(),
        confirm: confirm.clone(),
        strength_row: strength_row.clone(),
        strength_value: strength_value.clone(),
        error_callout: error_callout.clone(),
        next: next.clone(),
    };

    let last_username = Rc::new(RefCell::new(String::new()));
    let last_hostname = Rc::new(RefCell::new(String::new()));

    full_name.connect_changed({
        let ctx = ctx.clone();
        let fields = fields.clone();
        let last_username = last_username.clone();
        let last_hostname = last_hostname.clone();
        move |value| {
            let current = ctx.state();
            let username_now = current.username.clone();
            let hostname_now = current.hostname.clone();

            let auto_username = is_auto_value(&username_now, &last_username);
            let suggested_username = if auto_username {
                suggest_username(value)
            } else {
                String::new()
            };
            let change_username =
                auto_username && !suggested_username.is_empty() && suggested_username != username_now;
            let effective_username = if change_username {
                suggested_username.clone()
            } else {
                username_now
            };

            let auto_hostname = is_auto_value(&hostname_now, &last_hostname);
            let suggested_hostname = if auto_hostname && valid_username_text(&effective_username) {
                format!("{effective_username}-roseus")
            } else {
                hostname_now.clone()
            };
            let change_hostname =
                auto_hostname && valid_hostname_text(&suggested_hostname) && suggested_hostname != hostname_now;

            ctx.update(|state| {
                state.full_name = value.to_string();
                if change_username {
                    state.username = suggested_username.clone();
                }
                if change_hostname {
                    state.hostname = suggested_hostname.clone();
                }
            });

            if change_username {
                set_auto_value(&last_username, &suggested_username);
                fields.username.set_text(&suggested_username);
            }
            if change_hostname {
                set_auto_value(&last_hostname, &suggested_hostname);
                fields.hostname.set_text(&suggested_hostname);
            }
            validate_fields(pt, &fields, true);
        }
    });

    username.connect_changed({
        let ctx = ctx.clone();
        let fields = fields.clone();
        let last_hostname = last_hostname.clone();
        move |value| {
            let current = ctx.state();
            let hostname_now = current.hostname.clone();
            let auto_hostname = is_auto_value(&hostname_now, &last_hostname);
            let new_hostname = if auto_hostname && valid_username_text(value) {
                let suggestion = format!("{value}-roseus");
                if valid_hostname_text(&suggestion) && suggestion != hostname_now {
                    Some(suggestion)
                } else {
                    None
                }
            } else {
                None
            };

            ctx.update(|state| {
                state.username = value.to_string();
                if let Some(hostname) = &new_hostname {
                    state.hostname = hostname.clone();
                }
            });

            if let Some(hostname) = new_hostname {
                set_auto_value(&last_hostname, &hostname);
                fields.hostname.set_text(&hostname);
            }
            validate_fields(pt, &fields, true);
        }
    });

    hostname.connect_changed({
        let ctx = ctx.clone();
        let fields = fields.clone();
        move |value| {
            ctx.update(|state| {
                state.hostname = value.to_string();
            });
            validate_fields(pt, &fields, true);
        }
    });

    password.connect_changed({
        let ctx = ctx.clone();
        let fields = fields.clone();
        move |value| {
            ctx.update(|state| {
                state.password = value.to_string();
            });
            validate_fields(pt, &fields, true);
        }
    });

    confirm.connect_changed({
        let ctx = ctx.clone();
        let fields = fields.clone();
        move |value| {
            ctx.update(|state| {
                state.confirm_password = value.to_string();
            });
            validate_fields(pt, &fields, true);
        }
    });

    root_check.connect_toggled({
        let ctx = ctx.clone();
        let root_desc = root_desc.clone();
        move |check| {
            let locked = check.is_active();
            ctx.update(|state| {
                state.root_policy = if locked {
                    RootPolicy::Locked
                } else {
                    RootPolicy::SameAsUser
                };
            });
            root_desc.set_text(root_description(pt, locked));
        }
    });

    let back = page.back_button();
    back.connect_clicked({
        let ctx = ctx.clone();
        move |_| {
            ctx.navigate(PageId::Disk);
        }
    });

    next.connect_clicked({
        let ctx = ctx.clone();
        let fields = fields.clone();
        move |_| {
            if validate_fields(pt, &fields, true) {
                ctx.navigate(PageId::Summary);
            } else {
                fields.error_callout.set_visible(true);
            }
        }
    });

    validate_fields(pt, &fields, false);

    page.widget().upcast()
}
