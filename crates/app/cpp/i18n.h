#pragma once

#include <QtCore/QString>

#include <cstdint>

#include "rust/cxx.h"

// Translation packs (`crate::i18n`). GUI thread, after the QGuiApplication exists and before the
// engine loads any QML.

// Installs a Qt pack from bytes that live as long as the app: QTranslator keeps a pointer to them
// and does not copy them. The packs built into the binary only.
bool hyperbox_app_install_translation(rust::Slice<const std::uint8_t> data);

// Installs the Qt pack in `path`. False when the file is no pack.
bool hyperbox_app_install_translation_file(const QString &path);

// The system's languages, best first (`QLocale::system().uiLanguages()`).
rust::Vec<rust::String> hyperbox_app_ui_languages();

// The `language` key of the `[general]` group in the INI settings file, or an empty string.
rust::String hyperbox_app_language_setting(const QString &settingsFile);

// Makes `tag` the default QLocale, so `Qt.locale()` formats dates and numbers in that language.
void hyperbox_app_set_default_locale(const QString &tag);
