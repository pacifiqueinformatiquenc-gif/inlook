//! Translation packs. The QML says every word with `qsTr("…")` in English; a pack (a Qt `.qm`
//! file) replaces only the words it translates, and every other word stays English.
//!
//! A language has up to four layers, installed in this order, so the later one wins (Qt asks the
//! translator installed last first): the base language in the app, the person's own pack for it in
//! `<home>/translations/`, then the same two for the region (`es`, then `es_419`). A regional
//! pack then holds only the words that differ from its base language.
//!
//! The language is chosen once, before the engine loads any QML: `HYPERBOX_LANG`, else the
//! `language` key in the settings file's `[general]` group, else the system's languages (the app
//! only; a capture or a QML test stays English, so their checks of English words hold). A change
//! applies at the next start: `retranslate()` would run every translation binding again at once,
//! and it cannot reach words that a JavaScript function already made.

use std::path::{Path, PathBuf};

use cxx_qt_lib::QString;

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("i18n.h");
        /// Installs a pack from bytes that live as long as the app: Qt does not copy them, so
        /// only the packs built into the binary go here.
        fn hyperbox_app_install_translation(data: &[u8]) -> bool;
        /// Installs the pack in `path`, when it is a pack.
        fn hyperbox_app_install_translation_file(path: &QString) -> bool;
        /// The system's languages, best first, as BCP 47 tags (`es-ES`, `es`, `en-US`).
        fn hyperbox_app_ui_languages() -> Vec<String>;
        /// The `language` key of the settings file's `[general]` group, or an empty string.
        fn hyperbox_app_language_setting(settings_file: &QString) -> String;
        /// Makes `tag` the default locale, so `Qt.locale()` dates and numbers follow the pack.
        fn hyperbox_app_set_default_locale(tag: &QString);
    }
}

mod packs {
    // `(name, bytes)` for each `crates/app/i18n/hyperbox_<name>.ts`, made by build.rs with
    // `lrelease`. Empty when the build had no `lrelease`: the app is then English only.
    include!(concat!(env!("OUT_DIR"), "/translations.rs"));
}

/// Where the language choice may come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// The app: `HYPERBOX_LANG`, the setting, then the system's languages.
    App,
    /// A capture or a test: `HYPERBOX_LANG` only.
    Explicit,
}

/// Installs the packs of the chosen language. Call after the QGuiApplication exists and before
/// the engine loads.
pub fn install(choice: Choice) {
    let home = hyperbox_core::profile::home().join("translations");
    let explicit = std::env::var("HYPERBOX_LANG")
        .ok()
        .filter(|tag| !tag.trim().is_empty())
        .or_else(|| {
            (choice == Choice::App)
                .then(|| {
                    let file = hyperbox_core::profile::settings_file();
                    ffi::hyperbox_app_language_setting(&qstring(&file))
                })
                .filter(|tag| !tag.trim().is_empty())
        });
    let wanted = match &explicit {
        Some(tag) => vec![tag.clone()],
        None if choice == Choice::App => ffi::hyperbox_app_ui_languages(),
        None => Vec::new(),
    };
    let Some(language) = pick(&wanted, |name| has_pack(name, &home)) else {
        return;
    };
    let mut installed = 0;
    for layer in layers(&language) {
        if let Some((_, bytes)) = packs::PACKS.iter().find(|(name, _)| *name == layer) {
            installed += usize::from(ffi::hyperbox_app_install_translation(bytes));
        }
        let own = own_pack(&home, &layer);
        if own.is_file() {
            if ffi::hyperbox_app_install_translation_file(&qstring(&own)) {
                installed += 1;
            } else {
                log::warn!("the translation pack {layer} in the profile is not a Qt pack");
            }
        }
    }
    if explicit.is_some() {
        ffi::hyperbox_app_set_default_locale(&QString::from(language.as_str()));
    }
    log::info!("language {language}: {installed} translation packs");
}

/// The first wanted language that has a pack for its base language, as a pack name (`es_419`).
/// English is the source language: it needs no pack, and it ends the search.
fn pick(wanted: &[String], has_pack: impl Fn(&str) -> bool) -> Option<String> {
    for tag in wanted {
        let layers = layers(tag);
        let Some(base) = layers.first() else {
            continue;
        };
        if base == "en" {
            return None;
        }
        if layers.iter().any(|layer| has_pack(layer)) {
            return layers.last().cloned();
        }
    }
    None
}

/// The pack names of a language tag, base first: `es-419` → `es`, `es_419`. The script and
/// variant parts go (`zh-Hant-TW` → `zh`, `zh_TW`); an encoding (`es_ES.UTF-8`) too.
fn layers(tag: &str) -> Vec<String> {
    let tag = tag.split(['.', '@']).next().unwrap_or_default();
    let mut parts = tag
        .split(['-', '_'])
        .filter(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric()));
    let Some(language) = parts.next().map(str::to_ascii_lowercase) else {
        return Vec::new();
    };
    if !(2..=3).contains(&language.len()) || !language.bytes().all(|b| b.is_ascii_alphabetic()) {
        return Vec::new();
    }
    let region = parts.find(|part| {
        (part.len() == 2 && part.bytes().all(|b| b.is_ascii_alphabetic()))
            || (part.len() == 3 && part.bytes().all(|b| b.is_ascii_digit()))
    });
    let mut layers = vec![language.clone()];
    if let Some(region) = region {
        layers.push(format!("{language}_{}", region.to_ascii_uppercase()));
    }
    layers
}

fn has_pack(name: &str, home: &Path) -> bool {
    packs::PACKS.iter().any(|(pack, _)| *pack == name) || own_pack(home, name).is_file()
}

fn own_pack(home: &Path, name: &str) -> PathBuf {
    home.join(format!("hyperbox_{name}.qm"))
}

fn qstring(path: &Path) -> QString {
    QString::from(path.to_string_lossy().as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(tags: &[&str]) -> Vec<String> {
        tags.iter().map(|t| (*t).to_owned()).collect()
    }

    #[test]
    fn a_tag_gives_its_base_then_its_region() {
        assert_eq!(layers("es"), ["es"]);
        assert_eq!(layers("es-419"), ["es", "es_419"]);
        assert_eq!(layers("es_es.UTF-8"), ["es", "es_ES"]);
        assert_eq!(layers("zh-Hant-TW"), ["zh", "zh_TW"]);
        assert_eq!(layers("sr_RS@latin"), ["sr", "sr_RS"]);
        assert_eq!(layers("PT-br"), ["pt", "pt_BR"]);
    }

    #[test]
    fn a_tag_that_names_no_language_gives_nothing() {
        for tag in ["", "C", "-", "../../etc", "e", "español", "es/../x", "1234"] {
            assert!(layers(tag).is_empty(), "{tag:?}");
        }
        // A path part never reaches a file name: only letters and digits pass.
        assert_eq!(layers("es-../x"), ["es"]);
    }

    #[test]
    fn the_first_language_with_a_pack_wins() {
        let has = |name: &str| matches!(name, "es" | "fr");
        assert_eq!(
            pick(&tags(&["de-DE", "es-MX", "fr"]), has),
            Some("es_MX".into())
        );
        assert_eq!(pick(&tags(&["fr-CA"]), has), Some("fr_CA".into()));
        assert_eq!(pick(&tags(&["de", "it"]), has), None);
        assert_eq!(pick(&tags(&["C", "es"]), has), Some("es".into()));
    }

    #[test]
    fn english_before_a_pack_keeps_english() {
        let has = |name: &str| name == "es";
        assert_eq!(pick(&tags(&["en-US", "es"]), has), None);
        assert_eq!(pick(&tags(&["es", "en-US"]), has), Some("es".into()));
    }

    #[test]
    fn a_regional_pack_alone_is_enough() {
        let has = |name: &str| name == "es_419";
        assert_eq!(pick(&tags(&["es-419"]), has), Some("es_419".into()));
        assert_eq!(pick(&tags(&["es-ES"]), has), None);
    }
}
