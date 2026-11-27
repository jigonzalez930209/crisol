//! Localization parity: dictionaries, placeholders, plurals, and RTL (SWAP-02).
#![cfg(feature = "legacy-locale")]

// spec: SWAP-02
use crisol::core::locale as core;
use crisol::legacy::locale as old;

#[test]
fn built_in_dictionaries_match() {
    for locale in ["en", "es", "ar", "fr"] {
        let old = old::Localizer::builtin(locale);
        let core = core::Localizer::builtin(locale);
        assert_eq!(old.is_rtl(), core.is_rtl(), "{locale}");
        for key in [
            "app.title",
            "app.save",
            "app.cancel",
            "app.close",
            "devtools.performance",
            "missing.key",
        ] {
            assert_eq!(old.text(key), core.text(key), "{locale} {key}");
        }
        for (key, count) in [("items", 0), ("items", 1), ("items", 2), ("files", 1), ("files", 5)] {
            assert_eq!(
                old.plural(key, count),
                core.plural(key, count),
                "{locale} {key} {count}"
            );
        }
        assert_eq!(
            old.translate("app.save", &[("name", "x")]),
            core.translate("app.save", &[("name", "x")])
        );
    }
}

#[test]
fn runtime_state_switches_identically() {
    let mut old = old::LocalizationState::new("en");
    let mut core = core::LocalizationState::new("en");
    for locale in ["es", "en", "ar"] {
        old.set_locale(locale);
        core.set_locale(locale);
        assert_eq!(old.locale(), core.locale());
        assert_eq!(old.t("app.save"), core.t("app.save"));
        assert_eq!(old.is_rtl(), core.is_rtl());
    }
}
