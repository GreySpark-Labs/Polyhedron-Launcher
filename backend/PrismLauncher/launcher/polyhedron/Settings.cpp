// SPDX-License-Identifier: GPL-3.0-only
/*
 *  Polyhedron Launcher
 *
 *  This program is free software: you can redistribute it and/or modify
 *  it under the terms of the GNU General Public License as published by
 *  the Free Software Foundation, version 3.
 */

#include "polyhedron/Settings.h"

#include <QAbstractButton>
#include <QFileInfo>
#include <QFontDatabase>
#include <QJsonDocument>
#include <QLineEdit>
#include <QStandardPaths>
#include <QUrl>

#include "Application.h"
#include "BaseInstance.h"
#include "BuildConfig.h"
#include "HardwareInfo.h"
#include "InstanceList.h"
#include "net/PasteUpload.h"
#include "polyhedron/Bridge.h"
#include "settings/Setting.h"
#include "settings/SettingsObject.h"
#include "translations/TranslationsModel.h"
#include "ui/MainWindow.h"
#include "ui/pages/global/ExternalToolsPage.h"
#include "ui/pages/global/LauncherPage.h"
#include "ui/themes/CatPack.h"
#include "ui/themes/ITheme.h"
#include "ui/themes/IconTheme.h"
#include "ui/themes/ThemeManager.h"
#include "ui/widgets/JavaSettingsWidget.h"
#include "updater/ExternalUpdater.h"

namespace {
/// Settings that instances can have their own values for.
const QStringList s_sharedKeys = {
    "LaunchMaximized",   "MinecraftWinWidth",      "MinecraftWinHeight", "CloseAfterLaunch", "QuitAfterGameStop", "ShowGameTime",
    "RecordGameTime",    "ShowConsole",            "AutoCloseConsole",   "ShowConsoleOnError", "PreLaunchCommand", "WrapperCommand",
    "PostExitCommand",   "Env",                    "OnlineFixes",        "UseNativeGLFW",    "CustomGLFWPath",    "UseNativeOpenAL",
    "CustomOpenALPath",  "EnableFeralGamemode",    "EnableMangoHud",     "UseDiscreteGpu",   "UseZink",           "JavaPath",
    "MinMemAlloc",       "MaxMemAlloc",            "PermGen",            "LowMemWarning",    "JvmArgs",           "IgnoreJavaCompatibility",
};

const QStringList s_globalKeys = {
    "NumberOfConcurrentTasks", "NumberOfConcurrentDownloads", "NumberOfManualRetries", "RequestTimeout", "ConsoleMaxLines",
    "ConsoleOverflowStop", "InstanceDir", "CentralModsDir", "IconsDir", "DownloadsDir", "SkinsDir", "JavaDir",
    "DownloadsDirWatchRecursive", "MoveModsFromDownloadsDir", "InstSortMode", "InstRenamingMode", "ModMetadataDisabled",
    "ModDependenciesDisabled", "ShowModIncompat", "SkipModpackUpdatePrompt", "IconTheme", "ApplicationTheme", "BackgroundCat",
    "CatOpacity", "ConsoleFont", "ConsoleFontSize", "TheCat", "Language", "UseSystemLocale", "ShowGlobalGameTime",
    "ShowGameTimeWithoutDays", "IgnoreJavaWizard", "AutomaticJavaSwitch", "AutomaticJavaDownload", "PastebinType",
    "PastebinCustomAPIBase", "FallbackMRBlockedMods", "MSAClientIDOverride", "MetaURLOverride", "ResourceURLOverride",
    "LegacyFMLLibsURLOverride", "FlameKeyOverride", "ModrinthToken", "UserAgentOverride", "TechnicClientID", "ProxyType", "ProxyAddr",
    "ProxyPort", "ProxyUser", "ProxyPass", "JProfilerPath", "JVisualVMPath", "MCEditPath", "JsonEditor",
};

const QStringList s_instanceKeys = {
    "OverrideWindow", "OverrideMiscellaneous", "OverrideConsole", "OverrideCommands", "OverrideEnv", "OverrideNativeWorkarounds",
    "OverridePerformance", "OverrideGameTime", "OverrideLegacySettings", "OverrideJavaLocation", "OverrideMemory", "OverrideJavaArgs",
    "JoinServerOnLaunch", "JoinServerOnLaunchAddress", "JoinWorldOnLaunch", "UseAccountForInstance", "InstanceAccountId",
    "GlobalDataPacksEnabled", "GlobalDataPacksPath", "OverrideModDownloadLoaders", "ModDownloadLoaders",
};

/// These aren't settings, but stored by what checks for updates.
const QString s_updateCheck = "CheckForUpdates";
const QString s_updateInterval = "UpdateIntervalHours";

/// The text fields of Prism's pages, and the settings they are for.
const QHash<QString, QString> s_fields = {
    { "instDirTextBox", "InstanceDir" },       { "modsDirTextBox", "CentralModsDir" },    { "iconsDirTextBox", "IconsDir" },
    { "downloadsDirTextBox", "DownloadsDir" }, { "skinsDirTextBox", "SkinsDir" },         { "javaDirTextBox", "JavaDir" },
    { "javaPathTextBox", "JavaPath" },         { "jprofilerPathEdit", "JProfilerPath" }, { "jvisualvmPathEdit", "JVisualVMPath" },
    { "mceditPathEdit", "MCEditPath" },        { "jsonEditorTextBox", "JsonEditor" },
};

QJsonObject choice(const QString& id, const QString& name)
{
    return { { "id", id }, { "name", name } };
}

/// The same as in APIPage::applySettings.
QString cleanUrl(const QString& text)
{
    QUrl url(text.trimmed());
    if (url.isEmpty()) {
        return {};
    }
    if (!url.path().endsWith('/')) {
        url.setPath(url.path() + '/');
    }
    const bool isLocal = url.host() == "localhost" || url.host() == "127.0.0.1" || url.host() == "::1";
    if (url.scheme() == "http" && !isLocal) {
        url.setScheme("https");
    }
    return url.toString();
}
}  // namespace

PolyhedronSettings::PolyhedronSettings(PolyhedronBridge* bridge) : QObject(bridge), m_bridge(bridge)
{
    m_timer.setSingleShot(true);
    m_timer.setInterval(20);
    connect(&m_timer, &QTimer::timeout, this, &PolyhedronSettings::sendState);
    auto schedule = [this] {
        if (m_isWatching) {
            m_timer.start();
        }
    };
    connect(APPLICATION->settings(), &SettingsObject::SettingChanged, this, schedule);
    connect(APPLICATION->settings(), &SettingsObject::settingReset, this, schedule);
}

bool PolyhedronSettings::receive(const QString& command, const QJsonObject& message)
{
    // An empty id means Prism's own settings. If the instance is gone, so are its settings.
    auto id = message["id"].toString();
    auto* instance = id.isEmpty() ? nullptr : APPLICATION->instances()->getInstanceById(id);
    const bool isGone = !id.isEmpty() && !instance;

    if (command == "watch-settings") {
        watch(message["on"].toBool());
    } else if (command == "set") {
        if (!isGone) {
            write(instance, message["key"].toString(), message["value"]);
        }
    } else if (command == "reset") {
        if (!isGone) {
            for (auto key : message["keys"].toArray()) {
                settingsOf(instance)->reset(key.toString());
            }
        }
    } else if (command == "override") {
        if (instance) {
            setOverride(instance, message["gates"].toArray(), message["keys"].toArray(), message["on"].toBool());
        }
    } else if (command == "press") {
        if (!isGone) {
            press(instance, message["page"].toString(), message["button"].toString());
        }
    } else {
        return false;
    }
    return true;
}

void PolyhedronSettings::watch(bool isWatching)
{
    m_isWatching = isWatching;
    m_lastState.clear();
    if (isWatching) {
        APPLICATION->themeManager()->refresh();
        m_choices = describeChoices();
        sendState();
    } else {
        m_timer.stop();
        delete m_page;
    }
}

SettingsObject* PolyhedronSettings::settingsOf(BaseInstance* instance)
{
    return instance ? instance->settings() : APPLICATION->settings();
}

QJsonValue PolyhedronSettings::read(SettingsObject* settings, const QString& key)
{
    auto value = settings->get(key);
    // Files only store text. The default value says what it stands for.
    auto global = APPLICATION->settings()->getSetting(key);
    auto type = global ? global->defValue().typeId() : settings->getSetting(key) ? settings->getSetting(key)->defValue().typeId() : 0;
    switch (type) {
        case QMetaType::Bool:
            return value.toBool();
        case QMetaType::Int:
        case QMetaType::UInt:
        case QMetaType::LongLong:
        case QMetaType::Double:
            return value.toLongLong();
        default:
            return value.toString();
    }
}

QJsonObject PolyhedronSettings::describe(BaseInstance* instance)
{
    QJsonObject values;
    for (const auto& key : s_sharedKeys + s_instanceKeys) {
        if (instance->settings()->contains(key)) {
            values[key] = read(instance->settings(), key);
        }
    }
    return values;
}

void PolyhedronSettings::sendState()
{
    QJsonObject values;
    for (const auto& key : s_sharedKeys + s_globalKeys) {
        if (APPLICATION->settings()->contains(key)) {
            values[key] = read(APPLICATION->settings(), key);
        }
    }
    if (auto updater = APPLICATION->updater()) {
        values[s_updateCheck] = updater->getAutomaticallyChecksForUpdates();
        values[s_updateInterval] = static_cast<qint64>(updater->getUpdateCheckInterval() / 3600);
    }
    QJsonObject state{ { "event", "settings" }, { "values", values }, { "choices", m_choices } };
    auto serialized = QJsonDocument(state).toJson(QJsonDocument::Compact);
    if (serialized != m_lastState) {
        m_lastState = serialized;
        m_bridge->send(state);
    }
}

QJsonObject PolyhedronSettings::describeChoices() const
{
    auto* themes = APPLICATION->themeManager();
    QJsonArray iconThemes, dialogThemes, cats, languages, fonts, pasteServices;
    for (auto* theme : themes->getValidIconThemes()) {
        iconThemes.append(choice(theme->id(), theme->name()));
    }
    for (auto* theme : themes->getValidApplicationThemes()) {
        dialogThemes.append(choice(theme->id(), theme->name()));
    }
    for (auto* cat : themes->getValidCatPacks()) {
        cats.append(choice(cat->id(), cat->name()));
    }
    auto* translations = APPLICATION->translations();
    for (int row = 0; row < translations->rowCount(); row++) {
        auto name = translations->index(row, 0).data().toString();
        auto share = translations->index(row, 1).data().toString().trimmed();
        languages.append(choice(translations->index(row, 0).data(Qt::UserRole).toString(), QString("%1 (%2)").arg(name, share)));
    }
    for (const auto& family : QFontDatabase::families()) {
        if (QFontDatabase::isFixedPitch(family) && !QFontDatabase::isPrivateFamily(family)) {
            fonts.append(choice(family, family));
        }
    }
    // In the same order as in APIPage.
    for (int type : { PasteUpload::Mclogs, PasteUpload::NullPointer, PasteUpload::PasteGG, PasteUpload::Hastebin }) {
        const auto& service = PasteUpload::PasteTypes.at(type);
        auto entry = choice(QString::number(type), service.name);
        entry["address"] = service.defaultBase;
        pasteServices.append(entry);
    }
    auto capabilities = APPLICATION->capabilities();
    return {
        { "icon_themes", iconThemes },
        { "dialog_themes", dialogThemes },
        { "cats", cats },
        { "languages", languages },
        { "fonts", fonts },
        { "paste_services", pasteServices },
        { "memory", static_cast<qint64>(HardwareInfo::totalRamMiB()) },
        { "meta_url", BuildConfig.META_URL },
        { "resource_url", BuildConfig.DEFAULT_RESOURCE_BASE },
        { "libraries_url", BuildConfig.LEGACY_FMLLIBS_BASE_URL },
        { "user_agent", BuildConfig.USER_AGENT },
        { "glfw", BuildConfig.GLFW_LIBRARY_NAME },
        { "openal", BuildConfig.OPENAL_LIBRARY_NAME },
        { "downloads_java", BuildConfig.JAVA_DOWNLOADER_ENABLED },
        { "game_mode", capabilities.testFlag(Application::SupportsGameMode) },
        { "mango_hud", capabilities.testFlag(Application::SupportsMangoHud) },
        { "version", BuildConfig.printableVersionString() },
    };
}

void PolyhedronSettings::write(BaseInstance* instance, const QString& key, const QJsonValue& value)
{
    auto* settings = settingsOf(instance);
    if (!instance && APPLICATION->updater() && (key == s_updateCheck || key == s_updateInterval)) {
        if (key == s_updateCheck) {
            APPLICATION->updater()->setAutomaticallyChecksForUpdates(value.toBool());
        } else {
            APPLICATION->updater()->setUpdateCheckInterval(value.toInt() * 3600);
        }
        m_timer.start();
        return;
    }
    if (!(s_sharedKeys + (instance ? s_instanceKeys : s_globalKeys)).contains(key)) {
        qWarning() << "The interface wants to change a setting that isn't one:" << key;
        return;
    }
    if (!instance && key == "Language") {
        APPLICATION->translations()->selectLanguage(value.toString());
        APPLICATION->translations()->updateLanguage(value.toString());
        settings->set(key, value.toString());
        return;
    }
    if (!instance && key == "UseSystemLocale") {
        APPLICATION->translations()->setUseSystemLocale(value.toBool());
        return;
    }

    auto variant = value.toVariant();
    if (value.isDouble()) {
        // JSON has no whole numbers, but the files should.
        variant = static_cast<int>(value.toDouble());
    } else if (key == "MetaURLOverride" || key == "ResourceURLOverride" || key == "LegacyFMLLibsURLOverride") {
        variant = cleanUrl(value.toString());
    } else if (key == "JsonEditor") {
        QFileInfo editor(value.toString());
        if (!editor.filePath().isEmpty() && !(editor.exists() && editor.isExecutable())) {
            auto found = QStandardPaths::findExecutable(editor.filePath());
            variant = found.isEmpty() ? value.toString() : found;
        }
    } else if (key == "JvmArgs") {
        variant = value.toString().replace('\n', ' ');
    } else if (key == "JavaPath" && instance && settings->get(key).toString() != value.toString()) {
        settings->set("AutomaticJava", false);
    }
    settings->set(key, variant);
    if (instance) {
        return;
    }

    if (key == "IconTheme" || key == "ApplicationTheme") {
        APPLICATION->themeManager()->applyCurrentlySelectedTheme();
    } else if (key == "BackgroundCat") {
        emit APPLICATION->currentCatChanged(0);
    } else if (key.startsWith("Proxy")) {
        APPLICATION->updateProxySettings(settings->get("ProxyType").toString(), settings->get("ProxyAddr").toString(),
                                         settings->get("ProxyPort").value<uint16_t>(), settings->get("ProxyUser").toString(),
                                         settings->get("ProxyPass").toString());
    }
    // What Prism says after its own settings were changed.
    emit APPLICATION->globalSettingsApplied();
}

void PolyhedronSettings::setOverride(BaseInstance* instance, const QJsonArray& gates, const QJsonArray& keys, bool isOverriding)
{
    auto* settings = instance->settings();
    SettingsObject::Lock lock(settings);
    // An instance starts with the values it had so far, as in Prism.
    QHash<QString, QVariant> values;
    for (auto key : keys) {
        values[key.toString()] = settings->get(key.toString());
    }
    for (auto gate : gates) {
        settings->set(gate.toString(), isOverriding);
    }
    for (auto key : keys) {
        if (isOverriding) {
            settings->set(key.toString(), values[key.toString()]);
        } else {
            settings->reset(key.toString());
        }
    }
}

void PolyhedronSettings::press(BaseInstance* instance, const QString& page, const QString& button)
{
    // The page is made anew, so that it knows the current values. It stays until the next one, because testing Java takes a while.
    delete m_page;
    auto* parent = m_bridge->window();
    if (page == "launcher") {
        m_page = new LauncherPage(parent);
    } else if (page == "java") {
        m_page = new JavaSettingsWidget(instance, parent);
    } else if (page == "tools") {
        m_page = new ExternalToolsPage(parent);
    } else {
        return;
    }
    m_page->hide();
    auto* target = m_page->findChild<QAbstractButton*>(button);
    if (!target) {
        qWarning() << "There is no such button in Prism's settings:" << button;
        return;
    }
    QHash<QString, QString> before;
    for (auto* field : m_page->findChildren<QLineEdit*>()) {
        before[field->objectName()] = field->text();
    }
    QPointer<BaseInstance> pointer(instance);
    // Dialogs only return once they are closed.
    target->click();
    if (!m_page || (instance && !pointer)) {
        return;
    }
    for (auto* field : m_page->findChildren<QLineEdit*>()) {
        auto key = s_fields.value(field->objectName());
        if (!key.isEmpty() && field->text() != before[field->objectName()]) {
            write(instance, key, field->text());
        }
    }
}
