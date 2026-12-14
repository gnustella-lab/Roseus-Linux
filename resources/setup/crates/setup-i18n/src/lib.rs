//! Internacionalização mínima do instalador Roseus.
//!
//! Crate Rust puro, sem dependências e sem arquivos de tradução em runtime.
//! O catálogo estático cobre `pt_BR` (padrão da live) e `en_US`.

mod catalog;

use catalog::{EN_US_STRINGS, KEYS, PT_BR_STRINGS};

/// Retorna `true` quando o locale informado é português.
///
/// Aceita variações como `pt`, `pt_BR`, `pt-BR`, `pt_BR.UTF-8` e
/// `pt_BR@latin`, sem diferenciar maiúsculas de minúsculas.
pub fn is_pt(locale: &str) -> bool {
    let base = locale.trim().split(|c| c == '.' || c == '@').next().unwrap_or("");
    let language = base.split(|c| c == '_' || c == '-').next().unwrap_or("");
    language.eq_ignore_ascii_case("pt")
}

/// Resolve o locale preferido para um dos locales suportados.
///
/// Locales em português (ou vazio) viram `pt_BR`; qualquer outro valor vira
/// `en_US`.
pub fn resolve_locale(preferred: &str) -> &'static str {
    if preferred.trim().is_empty() || is_pt(preferred) {
        catalog::PT_BR
    } else {
        catalog::EN_US
    }
}

/// Traduz uma chave compartilhada para `pt_BR` ou `en_US`.
///
/// Locales em português usam a tabela `pt_BR`; os demais usam `en_US`.
/// Chave desconhecida retorna `"?"`. Chaves conhecidas sempre têm tradução
/// nas duas tabelas (coberto pelos testes).
pub fn tr(locale: &str, key: &str) -> &'static str {
    // Locale vazio usa o padrao da live (pt_BR), igual a resolve_locale().
    let resolved = resolve_locale(locale);
    let table = if resolved == catalog::PT_BR {
        PT_BR_STRINGS
    } else {
        EN_US_STRINGS
    };

    if let Some(value) = lookup(table, key) {
        return value;
    }
    if let Some(value) = lookup(EN_US_STRINGS, key) {
        return value;
    }
    if let Some(known) = KEYS.iter().find(|candidate| **candidate == key) {
        return *known;
    }
    "?"
}

/// Lista as chaves compartilhadas em ordem alfabética.
pub fn keys() -> &'static [&'static str] {
    KEYS
}

fn lookup(table: &'static [(&'static str, &'static str)], key: &str) -> Option<&'static str> {
    table
        .iter()
        .find_map(|(candidate, value)| (*candidate == key).then_some(*value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const REQUIRED_KEYS: &[&str] = &[
        "app.title",
        "nav.back",
        "nav.continue",
        "nav.install",
        "nav.cancel",
        "common.loading",
        "common.error",
        "common.retry",
        "common.copy_log",
        "common.restart",
    ];

    const REQUIRED_PREFIXES: &[&str] = &[
        "welcome.",
        "disk.",
        "account.",
        "summary.",
        "progress.",
        "finish.",
    ];

    #[test]
    fn is_pt_accepts_portuguese_variants() {
        for locale in [
            "pt",
            "pt_BR",
            "pt_BR.UTF-8",
            "pt-BR",
            "pt_PT",
            "PT_br",
            " pt_BR ",
        ] {
            assert!(is_pt(locale), "deveria ser português: {locale:?}");
        }

        for locale in ["", "en", "en_US", "en_US.UTF-8", "es_ES", "fr", "C", "option"] {
            assert!(!is_pt(locale), "não deveria ser português: {locale:?}");
        }
    }

    #[test]
    fn resolve_locale_maps_supported_locales() {
        assert_eq!(resolve_locale(""), "pt_BR");
        assert_eq!(resolve_locale("pt_BR"), "pt_BR");
        assert_eq!(resolve_locale("pt_PT.UTF-8"), "pt_BR");
        assert_eq!(resolve_locale("en_US"), "en_US");
        assert_eq!(resolve_locale("en_GB.UTF-8"), "en_US");
        assert_eq!(resolve_locale("es_ES"), "en_US");
    }

    #[test]
    fn tr_translates_shared_strings() {
        assert_eq!(tr("pt_BR", "app.title"), "Instalador Roseus Linux");
        assert_eq!(tr("en_US", "app.title"), "Roseus Linux Installer");
        assert_eq!(tr("pt", "nav.back"), "Voltar");
        assert_eq!(tr("pt_BR.UTF-8", "nav.back"), "Voltar");
        assert_eq!(tr("en_GB", "nav.back"), "Back");
        assert_eq!(tr("pt_BR", "common.copy_log"), "Copiar log");
        assert_eq!(tr("en_US", "common.copy_log"), "Copy log");
    }

    #[test]
    fn tr_handles_default_and_unknown_input() {
        assert_eq!(tr("", "nav.continue"), "Continuar");
        assert_eq!(tr("pt_BR", "unknown.key"), "?");
        assert_eq!(tr("en_US", "unknown.key"), "?");
        assert_eq!(tr("pt_BR", ""), "?");
    }

    #[test]
    fn keys_are_sorted_and_unique() {
        let mut previous: Option<&str> = None;
        for key in keys() {
            if let Some(prev) = previous {
                assert!(
                    prev < *key,
                    "chaves fora de ordem ou duplicadas: {prev:?} / {key:?}"
                );
            }
            previous = Some(key);
        }
    }

    #[test]
    fn required_keys_and_prefixes_are_present() {
        let key_set: BTreeSet<&str> = keys().iter().copied().collect();
        for key in REQUIRED_KEYS {
            assert!(key_set.contains(key), "chave obrigatória ausente: {key}");
        }
        for prefix in REQUIRED_PREFIXES {
            assert!(
                key_set.iter().any(|key| key.starts_with(prefix)),
                "prefixo sem chaves: {prefix}"
            );
        }
    }

    #[test]
    fn catalogs_match_keys_and_order() {
        assert_eq!(PT_BR_STRINGS.len(), keys().len(), "tamanho divergente em pt_BR");
        assert_eq!(EN_US_STRINGS.len(), keys().len(), "tamanho divergente em en_US");

        for (locale, table) in [("pt_BR", PT_BR_STRINGS), ("en_US", EN_US_STRINGS)] {
            for (index, &(key, value)) in table.iter().enumerate() {
                assert_eq!(keys()[index], key, "{locale}: chave fora de ordem em {key}");
                assert!(!value.trim().is_empty(), "{locale}: tradução vazia para {key}");
                assert!(
                    !value.contains('#'),
                    "{locale}: texto com hex proibido em {key}: {value}"
                );
                assert!(
                    !value.contains('!'),
                    "{locale}: exclamação proibida em {key}: {value}"
                );
            }
        }
    }

    #[test]
    fn every_key_translates_in_both_locales() {
        for key in keys() {
            assert_ne!(tr("pt_BR", key), "?", "pt_BR sem tradução para {key}");
            assert_ne!(tr("en_US", key), "?", "en_US sem tradução para {key}");
            assert_ne!(tr("pt", key), "?", "pt sem tradução para {key}");
        }
    }
}
