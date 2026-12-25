#include "i18n.h"

#include <QtCore/QCoreApplication>
#include <QtCore/QLocale>
#include <QtCore/QSettings>
#include <QtCore/QTranslator>

#include <limits>
#include <memory>

namespace {

// The app owns each translator, so it lives until the app ends.
bool install(std::unique_ptr<QTranslator> translator)
{
    auto *app = QCoreApplication::instance();
    if (!app || !QCoreApplication::installTranslator(translator.get()))
        return false;
    translator.release()->setParent(app);
    return true;
}

}

bool hyperbox_app_install_translation(rust::Slice<const std::uint8_t> data)
{
    if (data.size() > std::size_t(std::numeric_limits<int>::max()))
        return false;
    auto translator = std::make_unique<QTranslator>();
    if (!translator->load(data.data(), int(data.size())))
        return false;
    return install(std::move(translator));
}

bool hyperbox_app_install_translation_file(const QString &path)
{
    auto translator = std::make_unique<QTranslator>();
    if (!translator->load(path))
        return false;
    return install(std::move(translator));
}

rust::Vec<rust::String> hyperbox_app_ui_languages()
{
    rust::Vec<rust::String> languages;
    for (const QString &language : QLocale::system().uiLanguages())
        languages.push_back(rust::String(language.toStdString()));
    return languages;
}

rust::String hyperbox_app_language_setting(const QString &settingsFile)
{
    const QSettings settings(settingsFile, QSettings::IniFormat);
    return rust::String(settings.value(QStringLiteral("general/language")).toString().toStdString());
}

void hyperbox_app_set_default_locale(const QString &tag)
{
    QLocale::setDefault(QLocale(tag));
}
