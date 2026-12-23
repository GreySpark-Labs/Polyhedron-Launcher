// SPDX-License-Identifier: GPL-3.0-only
/*
 *  Polyhedron Launcher
 *
 *  This program is free software: you can redistribute it and/or modify
 *  it under the terms of the GNU General Public License as published by
 *  the Free Software Foundation, version 3.
 */

#include "polyhedron/Pages.h"

#include <QAbstractButton>
#include <QAbstractProxyModel>
#include <QAction>
#include <QComboBox>
#include <QCryptographicHash>
#include <QDir>
#include <QFileSystemModel>
#include <QImageReader>
#include <QItemSelectionModel>
#include <QJsonDocument>
#include <QLabel>
#include <QLineEdit>
#include <QLocale>
#include <QRegularExpression>
#include <QTextBrowser>
#include <QThreadPool>
#include <algorithm>

#include "Application.h"
#include "FileSystem.h"
#include "InstanceList.h"
#include "InstancePageProvider.h"
#include "MMCTime.h"
#include "java/JavaInstall.h"
#include "launch/LogModel.h"
#include "minecraft/Component.h"
#include "minecraft/MinecraftInstance.h"
#include "minecraft/PackProfile.h"
#include "minecraft/WorldList.h"
#include "minecraft/auth/AccountList.h"
#include "minecraft/mod/DataPack.h"
#include "minecraft/mod/Mod.h"
#include "minecraft/mod/ResourceFolderModel.h"
#include "minecraft/mod/TexturePack.h"
#include "polyhedron/Bridge.h"
#include "polyhedron/Settings.h"
#include "settings/SettingsObject.h"
#include "ui/MainWindow.h"
#include "ui/pages/global/AccountListPage.h"
#include "ui/pages/global/JavaPage.h"

namespace {
/// More than anyone reads, and few enough to send.
constexpr int s_maxLogLines = 20000;

QString shortDate(const QDateTime& date)
{
    return date.isValid() && date.toSecsSinceEpoch() > 0 ? QLocale().toString(date, QLocale::ShortFormat).remove(',') : QString();
}

/// Removes the codes that Minecraft colors text with.
QString plain(QString text)
{
    static const QRegularExpression s_codes("§.");
    return text.remove(s_codes).simplified();
}

QModelIndex sourceOf(QModelIndex index)
{
    while (auto* proxy = qobject_cast<const QAbstractProxyModel*>(index.model())) {
        index = proxy->mapToSource(index);
    }
    return index;
}

QString titleOf(QString title)
{
    return title.replace("&&", QChar(0)).remove('&').replace(QChar(0), '&');
}

QImage imageOf(const QVariant& decoration, int side)
{
    if (decoration.canConvert<QIcon>() && decoration.typeId() == QMetaType::QIcon) {
        return decoration.value<QIcon>().pixmap(QSize(side, side), 1.0).toImage();
    }
    return decoration.value<QPixmap>().toImage();
}
}  // namespace

PolyhedronPages::PolyhedronPages(PolyhedronBridge* bridge) : QObject(bridge), m_bridge(bridge)
{
    // Lists change in many small steps while Prism reads files.
    m_timer.setSingleShot(true);
    m_timer.setInterval(80);
    connect(&m_timer, &QTimer::timeout, this, &PolyhedronPages::sendPending);
    m_logTimer.setSingleShot(true);
    m_logTimer.setInterval(60);
    connect(&m_logTimer, &QTimer::timeout, this, &PolyhedronPages::sendLog);
}

PolyhedronPages::~PolyhedronPages() = default;

bool PolyhedronPages::receive(const QString& command, const QJsonObject& message)
{
    auto id = message["page"].toString();
    if (command == "open-instance") {
        openInstance(message["id"].toString());
    } else if (command == "close-instance") {
        closeInstance();
    } else if (command == "open-page") {
        open(id);
    } else if (command == "close-global-pages") {
        if (m_depth == 0) {
            closePages(m_globalHost, m_globalPages);
        }
    } else if (command == "select-rows") {
        if (auto* page = find(id)) {
            select(id, *page, message["rows"].toVariant().toStringList());
            schedule(id);
        }
    } else if (command == "act") {
        act(id, message["action"].toString(), message);
    } else if (command == "rename-row") {
        if (auto* page = find(id)) {
            renameRow(id, *page, message["row"].toString(), message["name"].toString());
        }
    } else if (command == "edit-server") {
        editServer(message["row"].toString(), message["field"].toString(), message["value"]);
    } else if (command == "notes") {
        if (m_instance) {
            m_instance->setNotes(message["text"].toString());
        }
    } else if (command == "rename-instance") {
        // With a new folder, it becomes another instance, and the pages of this one go away meanwhile.
        m_bridge->select(m_instanceId);
        m_bridge->window()->renameSelectedInstance(message["name"].toString());
    } else if (command == "choose-log") {
        chooseLog(message["source"].toString());
    } else if (command == "press-log") {
        pressLogButton(message["button"].toString());
    } else if (command == "choose-pack-version") {
        if (auto* page = find("managed_pack")) {
            if (auto* versions = page->widget->findChild<QComboBox*>("versionsComboBox")) {
                versions->setCurrentIndex(message["index"].toInt());
            }
            schedule("managed_pack");
        }
    } else if (command == "pack-address") {
        if (auto* page = find("managed_pack")) {
            if (auto* address = page->widget->findChild<QLineEdit*>("urlLine")) {
                address->setText(message["address"].toString());
            }
        }
    } else {
        return false;
    }
    return true;
}

// The instance.

void PolyhedronPages::send(QJsonObject message)
{
    // The interface can show several instances at once.
    if (!m_instanceId.isEmpty()) {
        message["instance"] = m_instanceId;
    }
    m_bridge->send(message);
}

void PolyhedronPages::openInstance(const QString& id)
{
    auto* instance = APPLICATION->instances()->getInstanceById(id);
    if (instance && instance == m_instance) {
        m_closesLater = false;
        m_lastInstance.clear();
        sendInstance();
        return;
    }
    if (m_instance || m_depth > 0) {
        return;
    }
    if (!instance) {
        send({ { "event", "instance-closed" }, { "id", id } });
        m_bridge->forget(this);
        return;
    }
    m_instance = instance;
    m_instanceId = id;

    InstancePageProvider provider(instance);
    QList<BasePage*> pages;
    for (auto* page : provider.getPages()) {
        // The interface has pages of its own for these. When closed, Prism's would bring old values back.
        if (page->id() == "settings" || page->id() == "notes") {
            delete page;
        } else {
            pages.append(page);
        }
    }
    addPages(m_host, m_pages, pages);

    auto refresh = [this] { schedule({}); };
    connect(instance, &BaseInstance::propertiesChanged, m_host, refresh);
    connect(instance, &BaseInstance::runningStatusChanged, m_host, [this] { scheduleAll(); });
    connect(instance->settings(), &SettingsObject::SettingChanged, m_host, refresh);
    connect(instance->settings(), &SettingsObject::settingReset, m_host, refresh);
    connect(APPLICATION->settings(), &SettingsObject::SettingChanged, m_host, refresh);
    connect(APPLICATION->accounts(), &AccountList::listChanged, m_host, refresh);
    if (auto* minecraft = dynamic_cast<MinecraftInstance*>(instance)) {
        connect(minecraft->getPackProfile(), &PackProfile::minecraftChanged, m_host, refresh);
        connect(minecraft->getPackProfile(), &QAbstractItemModel::dataChanged, m_host, refresh);
        connect(minecraft->getPackProfile(), &QAbstractItemModel::modelReset, m_host, refresh);
    }
    connect(instance, &BaseInstance::statusChanged, m_host, [this](BaseInstance::Status, BaseInstance::Status status) {
        if (status == BaseInstance::Status::Gone) {
            auto id = m_instanceId;
            // The instance is deleted right after this, even if an action of a page hasn't returned.
            for (auto& [pageId, page] : m_pages) {
                if (page.isOpen) {
                    page.page->closed();
                    page.isOpen = false;
                }
            }
            // A new name can come with a new folder, and that makes it another instance, which is added after this.
            auto name = m_instance->name();
            QSet<QString> others;
            auto* list = APPLICATION->instances();
            for (int i = 0; i < list->count(); i++) {
                others.insert(list->at(i)->id());
            }
            closeInstance();
            QTimer::singleShot(100, m_bridge, [bridge = m_bridge, list, id, name, others] {
                QString newId;
                for (int i = 0; i < list->count(); i++) {
                    if (list->at(i)->name() == name && !others.contains(list->at(i)->id())) {
                        newId = list->at(i)->id();
                    }
                }
                bridge->send({ { "event", "instance-closed" }, { "id", id }, { "new_id", newId } });
            });
        }
    });
    sendInstance();
}

void PolyhedronPages::release()
{
    m_depth--;
    if (m_closesLater) {
        closeInstance();
    }
}

void PolyhedronPages::closeInstance()
{
    if (m_depth > 0) {
        m_closesLater = true;
        return;
    }
    m_closesLater = false;
    for (auto& connection : m_logConnections) {
        disconnect(connection);
    }
    m_logConnections.clear();
    m_log.clear();
    closePages(m_host, m_pages);
    m_instance.clear();
    m_instanceId.clear();
    m_lastInstance.clear();
    m_pictures.clear();
    m_bridge->forget(this);
}

void PolyhedronPages::addPages(QWidget*& host, std::map<QString, Page>& pages, const QList<BasePage*>& created)
{
    // Dialogs open over the window that their page is in, so the pages have to be in one, but it is never shown.
    host = new QWidget(m_bridge->window());
    host->hide();
    for (auto* page : created) {
        auto* widget = dynamic_cast<QWidget*>(page);
        widget->setParent(host);
        page->updateExtraInfo = [](const QString&, const QString&) {};
        page->setParentContainer(this);
        pages[page->id()] = { .page = page, .widget = widget };
    }
}

void PolyhedronPages::closePages(QWidget*& host, std::map<QString, Page>& pages)
{
    for (auto& [id, page] : pages) {
        if (page.isOpen) {
            page.page->closed();
        }
        m_pending.remove(id);
    }
    pages.clear();
    delete host;
    host = nullptr;
}

void PolyhedronPages::sendInstance()
{
    if (!m_instance || m_instance->currentStatus() == BaseInstance::Status::Gone) {
        return;
    }
    QJsonArray pages;
    for (auto& [id, page] : m_pages) {
        if (page.page->shouldDisplay()) {
            pages.append(id);
        }
    }
    QJsonArray accounts;
    auto* list = APPLICATION->accounts();
    for (int i = 0; i < list->count(); i++) {
        accounts.append(QJsonObject{ { "id", list->at(i)->profileId() }, { "name", list->at(i)->profileName() } });
    }
    QJsonArray loaders;
    QString version;
    bool isQuickPlayPossible = false;
    if (auto* minecraft = dynamic_cast<MinecraftInstance*>(m_instance.data())) {
        auto* profile = minecraft->getPackProfile();
        version = profile->getComponentVersion("net.minecraft");
        for (int i = 0; i < profile->rowCount(); i++) {
            auto component = profile->getComponent(static_cast<size_t>(i));
            if (component->isKnownModloader()) {
                loaders.append(QString("%1 %2").arg(component->getName(), component->getVersion()));
            }
        }
        isQuickPlayPossible = profile->getProfile() && minecraft->traits().contains("feature:is_quick_play_singleplayer");
    }
    auto* settings = APPLICATION->settings();
    const bool withoutDays = settings->get("ShowGameTimeWithoutDays").toBool();
    auto duration = [withoutDays](int64_t seconds) { return seconds > 0 ? Time::prettifyDuration(seconds, withoutDays) : QString(); };

    QJsonObject state{ { "event", "instance" },
                       { "id", m_instance->id() },
                       { "name", m_instance->name() },
                       { "icon", m_bridge->describeIcon(m_instance->iconKey(), 160) },
                       { "folder", m_instance->instanceRoot() },
                       { "notes", m_instance->notes() },
                       { "version", version },
                       { "loaders", loaders },
                       { "running", m_instance->isRunning() },
                       { "crashed", m_instance->hasCrashed() },
                       { "last_played", shortDate(QDateTime::fromMSecsSinceEpoch(m_instance->lastLaunch())) },
                       { "last_duration", duration(m_instance->lastTimePlayed()) },
                       { "total_duration", duration(m_instance->totalTimePlayed()) },
                       { "quick_play", isQuickPlayPossible },
                       { "pages", pages },
                       { "accounts", accounts },
                       { "values", PolyhedronSettings::describe(m_instance) } };
    auto serialized = QJsonDocument(state).toJson(QJsonDocument::Compact);
    if (serialized != m_lastInstance) {
        m_lastInstance = serialized;
        send(state);
    }
}

// Pages.

PolyhedronPages::Page* PolyhedronPages::find(const QString& id)
{
    for (auto* pages : { &m_pages, &m_globalPages }) {
        if (auto page = pages->find(id); page != pages->end()) {
            return &page->second;
        }
    }
    return nullptr;
}

BasePage* PolyhedronPages::getPage(QString id)
{
    auto* page = find(id);
    return page ? page->page : nullptr;
}

void PolyhedronPages::refreshContainer()
{
    // Another page may have become possible, such as the one for data packs.
    scheduleAll();
}

void PolyhedronPages::open(const QString& id)
{
    if (!m_globalHost && (id == "accounts" || id == "java-settings")) {
        addPages(m_globalHost, m_globalPages, { new AccountListPage(), new JavaPage() });
    }
    auto* page = find(id);
    if (!page) {
        return;
    }
    page->lastState.clear();
    if (!page->isOpen) {
        page->isOpen = true;
        // The interface can have asked while it is still being built, and opening may show errors.
        m_depth++;
        page->page->opened();
        for (auto* action : page->widget->findChildren<QAction*>(QRegularExpression("^action"))) {
            connect(action, &QAction::changed, page->widget, [this, id] { schedule(id); });
        }
        if (id == "java-settings") {
            page->widget->findChild<QAbstractButton*>("refreshJavaButton")->click();
        } else if (id == "managed_pack") {
            auto* versions = page->widget->findChild<QComboBox*>("versionsComboBox");
            connect(versions->model(), &QAbstractItemModel::rowsInserted, page->widget, [this, id] { schedule(id); });
            connect(page->widget->findChild<QTextBrowser*>("changelogTextBrowser"), &QTextBrowser::textChanged, page->widget,
                    [this, id] { schedule(id); });
        }
        m_depth--;
        if (m_closesLater) {
            closeInstance();
            return;
        }
    }
    schedule(id);
}

void PolyhedronPages::schedule(const QString& id)
{
    m_pending.insert(id);
    if (!m_timer.isActive()) {
        m_timer.start();
    }
}

void PolyhedronPages::scheduleAll()
{
    schedule({});
    for (auto* pages : { &m_pages, &m_globalPages }) {
        for (auto& [id, page] : *pages) {
            if (page.isOpen) {
                schedule(id);
            }
        }
    }
}

void PolyhedronPages::sendPending()
{
    auto pending = std::exchange(m_pending, {});
    for (const auto& id : pending) {
        if (id.isEmpty()) {
            sendInstance();
        } else if (id == "managed_pack") {
            sendPack();
        } else if (id == "console" || id == "logs") {
            // These are described by sendLog.
            continue;
        } else if (auto* page = find(id); page && page->isOpen) {
            sendPage(id, *page);
        }
    }
}

void PolyhedronPages::bindView(const QString& id, Page& page)
{
    auto views = page.widget->findChildren<QAbstractItemView*>(
        QRegularExpression("^(treeView|packageView|worldTreeView|serversView|listView)$"));
    if (id == "java-settings") {
        auto* versions = page.widget->findChild<QWidget*>("managedJavaList");
        views = versions->findChildren<QAbstractItemView*>("listView");
    }
    auto* view = views.isEmpty() ? nullptr : views.first();
    if (view == page.view) {
        return;
    }
    const bool isReplaced = !page.view.isNull() || !page.lastState.isEmpty();
    page.view = view;
    if (!view) {
        return;
    }
    if (isReplaced && id == "datapacks") {
        page.page->opened();
        for (auto* action : page.widget->findChildren<QAction*>(QRegularExpression("^action"))) {
            connect(action, &QAction::changed, page.widget, [this, id] { schedule(id); });
        }
    }
    auto refresh = [this, id] { schedule(id); };
    auto* model = view->model();
    connect(model, &QAbstractItemModel::dataChanged, view, refresh);
    connect(model, &QAbstractItemModel::modelReset, view, refresh);
    connect(model, &QAbstractItemModel::layoutChanged, view, refresh);
    connect(model, &QAbstractItemModel::rowsInserted, view, refresh);
    connect(model, &QAbstractItemModel::rowsRemoved, view, refresh);
    connect(model, &QAbstractItemModel::rowsMoved, view, refresh);
}

void PolyhedronPages::sendPage(const QString& id, Page& page)
{
    bindView(id, page);
    QJsonArray rows;
    if (page.view) {
        auto* model = page.view->model();
        auto root = page.view->rootIndex();
        // Until a folder was read, the list would show the whole disk.
        const bool isReady = id != "screenshots" || root.isValid();
        QStringList keys;
        for (int row = 0; isReady && row < model->rowCount(root); row++) {
            auto index = model->index(row, 0, root);
            auto description = describeRow(id, index);
            if (!description.isEmpty()) {
                keys.append(description["key"].toString());
                rows.append(description);
            }
        }
        // Lists forget what is selected when they are read again.
        QStringList selection;
        for (const auto& key : std::as_const(page.selection)) {
            // A file gets another name when it is disabled.
            const QString suffix = ".disabled";
            auto other = key.endsWith(suffix) ? key.chopped(suffix.size()) : key + suffix;
            if (keys.contains(key)) {
                selection.append(key);
            } else if (keys.contains(other)) {
                selection.append(other);
            }
        }
        const auto selected = page.view->selectionModel()->selectedRows();
        QSet<QString> actual;
        for (const auto& index : selected) {
            actual.insert(keyOf(id, index));
        }
        if (actual != QSet<QString>(selection.begin(), selection.end())) {
            select(id, page, selection);
        } else {
            page.selection = selection;
        }
    }

    QJsonObject actions;
    for (auto* action : page.widget->findChildren<QAction*>(QRegularExpression("^action"))) {
        if (action->isVisible()) {
            actions[action->objectName()] = QJsonObject{ { "title", titleOf(action->text()) }, { "enabled", action->isEnabled() } };
        }
    }
    QJsonObject state{ { "event", "page" },
                       { "page", id },
                       { "title", page.page->displayName() },
                       { "rows", rows },
                       { "selection", QJsonArray::fromStringList(page.selection) },
                       { "actions", actions } };
    auto serialized = QJsonDocument(state).toJson(QJsonDocument::Compact);
    if (serialized != page.lastState) {
        page.lastState = serialized;
        send(state);
    }
}

QString PolyhedronPages::keyOf(const QString& id, const QModelIndex& index) const
{
    auto source = sourceOf(index);
    if (auto* folder = qobject_cast<const ResourceFolderModel*>(source.model())) {
        return folder->at(source.row()).internal_id();
    }
    if (auto* profile = qobject_cast<const PackProfile*>(source.model())) {
        return const_cast<PackProfile*>(profile)->getComponent(static_cast<size_t>(source.row()))->getID();
    }
    if (id == "worlds") {
        return source.data(WorldList::FolderRole).toString();
    }
    if (id == "screenshots") {
        return source.data(QFileSystemModel::FileNameRole).toString();
    }
    if (id == "accounts") {
        return source.data(AccountList::PointerRole).value<MinecraftAccountPtr>()->internalId();
    }
    // Servers can be the same twice, and Java versions can't move.
    return QString::number(source.row());
}

QJsonObject PolyhedronPages::describeRow(const QString& id, const QModelIndex& index)
{
    auto source = sourceOf(index);
    if (!source.isValid()) {
        return {};
    }
    QJsonObject row{ { "key", keyOf(id, index) } };

    if (auto* folder = qobject_cast<const ResourceFolderModel*>(source.model())) {
        const Resource& resource = folder->at(source.row());
        const auto& file = resource.fileinfo();
        row["name"] = plain(resource.name());
        row["enabled"] = resource.enabled();
        row["file"] = file.fileName();
        row["size"] = resource.sizeStr();
        row["date"] = shortDate(resource.dateTimeChanged());
        row["provider"] = resource.metadata() ? resource.provider() : QString();
        row["problems"] = resource.issues().join('\n');
        if (auto* mod = dynamic_cast<const Mod*>(&resource)) {
            row["version"] = mod->version();
            row["description"] = plain(mod->description());
            row["authors"] = mod->authors().join(", ");
            row["icon"] = cachedPicture(file, [mod] { return mod->icon({ 64, 64 }, Qt::KeepAspectRatio).toImage(); });
        } else if (auto* pack = dynamic_cast<const DataPack*>(&resource)) {
            row["description"] = plain(pack->description());
            row["icon"] = cachedPicture(file, [pack] { return pack->image({ 64, 64 }, Qt::KeepAspectRatio).toImage(); });
        } else if (auto* texture = dynamic_cast<const TexturePack*>(&resource)) {
            row["description"] = plain(texture->description());
            row["icon"] = cachedPicture(file, [texture] { return texture->image({ 64, 64 }, Qt::KeepAspectRatio).toImage(); });
        }
        return row;
    }

    if (auto* profile = qobject_cast<const PackProfile*>(source.model())) {
        auto component = const_cast<PackProfile*>(profile)->getComponent(static_cast<size_t>(source.row()));
        QStringList problems;
        for (const auto& problem : component->getProblems()) {
            problems.append(problem.m_description);
        }
        row["name"] = component->getName();
        row["version"] = component->getVersion();
        row["problems"] = problems.join('\n');
        row["custom"] = component->isCustom();
        if (component->canBeDisabled()) {
            row["enabled"] = component->isEnabled();
        }
        return row;
    }

    if (auto* worlds = qobject_cast<const WorldList*>(source.model())) {
        const auto& world = const_cast<WorldList*>(worlds)->allWorlds().at(source.row());
        row["name"] = plain(world.name());
        row["file"] = world.folderName();
        row["version"] = world.gameType().toTranslatedString();
        row["date"] = shortDate(world.lastPlayed());
        row["size"] = QLocale().formattedDataSize(world.bytes());
        row["icon"] = world.iconFile();
        return row;
    }

    if (id == "servers") {
        row["name"] = index.siblingAtColumn(0).data().toString();
        row["address"] = index.siblingAtColumn(1).data().toString();
        row["players"] = index.siblingAtColumn(2).data().toString();
        row["icon"] = m_bridge->saveImage(imageOf(index.siblingAtColumn(0).data(Qt::DecorationRole), 64));
        return row;
    }

    if (id == "screenshots") {
        QFileInfo file(source.data(QFileSystemModel::FilePathRole).toString());
        if (!file.isFile()) {
            return {};
        }
        row["name"] = file.completeBaseName();
        row["file"] = file.filePath();
        row["date"] = shortDate(file.lastModified());
        row["icon"] = thumbnail(file);
        return row;
    }

    if (id == "accounts") {
        auto account = source.data(AccountList::PointerRole).value<MinecraftAccountPtr>();
        row["name"] = account->profileName().isEmpty() ? account->displayName() : account->profileName();
        row["version"] = account->accountType() == AccountType::Offline ? tr("Offline") : tr("Microsoft");
        row["description"] = source.siblingAtColumn(AccountList::StatusColumn).data().toString();
        row["checked"] = source.siblingAtColumn(0).data(Qt::CheckStateRole).toInt() == Qt::Checked;
        auto face = account->getFace(64, 64);
        row["icon"] = m_bridge->saveImage(face.toImage());
        return row;
    }

    if (id == "java-settings") {
        auto java = std::dynamic_pointer_cast<JavaInstall>(source.data(BaseVersionList::VersionPointerRole).value<BaseVersion::Ptr>());
        if (!java) {
            return {};
        }
        row["name"] = tr("Java %1").arg(java->id.toString());
        row["version"] = java->arch;
        row["file"] = java->path;
        return row;
    }
    return {};
}

template <typename Draw>
QString PolyhedronPages::cachedPicture(const QFileInfo& file, const Draw& draw)
{
    // Mods are read in the background. Until then they have no icon, but may get one.
    auto key = QString("%1:%2").arg(file.filePath()).arg(file.lastModified().toMSecsSinceEpoch());
    auto& path = m_pictures[key];
    if (path.isEmpty()) {
        path = m_bridge->saveImage(draw());
    }
    return path;
}

QString PolyhedronPages::thumbnail(const QFileInfo& file)
{
    auto name = QString("%1:%2").arg(file.filePath()).arg(file.lastModified().toMSecsSinceEpoch());
    auto hash = QString::fromLatin1(QCryptographicHash::hash(name.toUtf8(), QCryptographicHash::Sha1).toHex());
    auto path = FS::PathCombine(m_bridge->pictureFolder(), "thumbnail-" + hash + ".jpg");
    if (QFile::exists(path)) {
        return path;
    }
    if (!m_thumbnails.contains(path)) {
        m_thumbnails.insert(path);
        auto source = file.filePath();
        QPointer<PolyhedronPages> self(this);
        QThreadPool::globalInstance()->start([self, source, path] {
            QImageReader reader(source);
            auto size = reader.size();
            if (!size.isValid()) {
                return;
            }
            auto image = reader.read().scaled(size.scaled(480, 480, Qt::KeepAspectRatio), Qt::IgnoreAspectRatio, Qt::SmoothTransformation);
            // The interface must not find a file that is only half written.
            FS::ensureFolderPathExists(QFileInfo(path).path());
            if (image.isNull() || !image.save(path + ".part", "JPG", 88) || !QFile::rename(path + ".part", path)) {
                return;
            }
            QMetaObject::invokeMethod(
                qApp,
                [self] {
                    if (self) {
                        self->schedule("screenshots");
                    }
                },
                Qt::QueuedConnection);
        });
    }
    return {};
}

QModelIndex PolyhedronPages::findRow(const QString& id, const Page& page, const QString& key) const
{
    if (!page.view) {
        return {};
    }
    auto* model = page.view->model();
    auto root = page.view->rootIndex();
    for (int row = 0; row < model->rowCount(root); row++) {
        auto index = model->index(row, 0, root);
        if (keyOf(id, index) == key) {
            return index;
        }
    }
    return {};
}

void PolyhedronPages::select(const QString& id, Page& page, const QStringList& keys)
{
    bindView(id, page);
    page.selection = keys;
    if (!page.view) {
        return;
    }
    auto* selection = page.view->selectionModel();
    QItemSelection rows;
    QModelIndex current;
    for (const auto& key : keys) {
        auto index = findRow(id, page, key);
        if (index.isValid()) {
            rows.select(index, index.siblingAtColumn(page.view->model()->columnCount(page.view->rootIndex()) - 1));
            current = index;
        }
    }
    // Some of Prism's actions are about the selected rows, and others about the current one.
    selection->setCurrentIndex(current, QItemSelectionModel::NoUpdate);
    selection->select(rows, QItemSelectionModel::ClearAndSelect);
}

void PolyhedronPages::act(const QString& id, const QString& name, const QJsonObject& message)
{
    auto* page = find(id);
    if (!page || !page->isOpen) {
        return;
    }
    // An action can be about other rows than the selected ones, such as the switch of a mod.
    auto before = page->selection;
    if (message.contains("rows")) {
        select(id, *page, message["rows"].toVariant().toStringList());
    }
    QPointer<QWidget> widget(page->widget);
    hold();
    if (id == "screenshots" && name == "open") {
        if (auto index = findRow(id, *page, page->selection.value(0)); index.isValid()) {
            QMetaObject::invokeMethod(page->widget, "onItemActivated", Q_ARG(QModelIndex, index));
        }
    } else if (id == "version" && name == "toggle") {
        auto index = sourceOf(findRow(id, *page, page->selection.value(0)));
        if (auto* profile = qobject_cast<const PackProfile*>(index.model())) {
            auto component = const_cast<PackProfile*>(profile)->getComponent(static_cast<size_t>(index.row()));
            component->setEnabled(!component->isEnabled());
        }
    } else if (auto* action = page->widget->findChild<QAction*>(name)) {
        action->trigger();
    } else if (auto* button = page->widget->findChild<QAbstractButton*>(name)) {
        button->click();
    }
    release();
    page = widget ? find(id) : nullptr;
    if (page) {
        // Moving a row or adding one selects it.
        if (message.contains("rows") && !message["keep"].toBool()) {
            select(id, *page, before);
        } else if (page->view && (id == "servers" || id == "version")) {
            page->selection.clear();
            for (const auto& index : page->view->selectionModel()->selectedRows()) {
                page->selection.append(keyOf(id, index));
            }
        }
        page->lastState.clear();
        schedule(id);
    }
}

void PolyhedronPages::renameRow(const QString& id, Page& page, const QString& key, const QString& name)
{
    auto index = findRow(id, page, key);
    auto cleaned = FS::RemoveInvalidFilenameChars(name.trimmed(), '-');
    if (id == "screenshots" && index.isValid() && !cleaned.isEmpty()) {
        page.view->model()->setData(index, cleaned);
        schedule(id);
    }
}

void PolyhedronPages::editServer(const QString& key, const QString& field, const QJsonValue& value)
{
    auto* page = find("servers");
    if (!page) {
        return;
    }
    select("servers", *page, { key });
    if (field == "name") {
        QMetaObject::invokeMethod(page->widget, "nameEdited", Q_ARG(QString, value.toString()));
    } else if (field == "address") {
        QMetaObject::invokeMethod(page->widget, "addressEdited", Q_ARG(QString, value.toString()));
        page->widget->findChild<QAction*>("actionRefresh")->trigger();
    }
    schedule("servers");
}

// The modpack.

void PolyhedronPages::sendPack()
{
    auto* page = find("managed_pack");
    if (!page || !page->isOpen || !m_instance) {
        return;
    }
    auto* versions = page->widget->findChild<QComboBox*>("versionsComboBox");
    auto* update = page->widget->findChild<QAbstractButton*>("updateButton");
    auto* reload = page->widget->findChild<QAbstractButton*>("reloadButton");
    auto* changelog = page->widget->findChild<QTextBrowser*>("changelogTextBrowser");
    if (!versions || !update || !reload || !changelog) {
        return;
    }
    QJsonArray names;
    for (int i = 0; i < versions->count(); i++) {
        names.append(versions->itemText(i));
    }
    QJsonObject state{ { "event", "pack" },
                       { "platform", page->page->displayName() },
                       { "name", m_instance->getManagedPackName() },
                       { "version", m_instance->getManagedPackVersionName() },
                       { "is_local", m_instance->getManagedPackID().isEmpty() },
                       { "address", m_instance->settings()->get("ManagedPackURL").toString() },
                       { "versions", names },
                       { "selected", versions->currentIndex() },
                       { "update_title", titleOf(update->text()) },
                       { "can_update", update->isEnabled() },
                       { "can_reload", !reload->isHidden() },
                       { "changelog", changelog->toPlainText().trimmed().left(40000) } };
    auto serialized = QJsonDocument(state).toJson(QJsonDocument::Compact);
    if (serialized != page->lastState) {
        page->lastState = serialized;
        send(state);
    }
}

// Logs.

void PolyhedronPages::chooseLog(const QString& source)
{
    for (auto& connection : m_logConnections) {
        disconnect(connection);
    }
    m_logConnections.clear();
    m_log.clear();
    m_logSource = source;
    m_resetsLog = true;

    open("console");
    open("logs");
    auto* page = find(source.isEmpty() ? "console" : "logs");
    if (!page) {
        return;
    }
    if (!source.isEmpty()) {
        auto* files = page->widget->findChild<QComboBox*>("selectLogBox");
        auto index = files->findText(source);
        if (index == files->currentIndex()) {
            page->widget->findChild<QAbstractButton*>("btnReload")->click();
        }
        files->setCurrentIndex(index);
    }
    m_log = page->widget->findChild<QAbstractProxyModel*>();
    if (!m_log) {
        return;
    }
    auto schedule = [this] {
        if (!m_logTimer.isActive()) {
            m_logTimer.start();
        }
    };
    auto reset = [this, schedule] {
        m_resetsLog = true;
        schedule();
    };
    m_logConnections = {
        connect(m_log, &QAbstractItemModel::rowsInserted, this, schedule),
        connect(m_log, &QAbstractItemModel::rowsRemoved, this,
                [this](const QModelIndex&, int first, int last) { m_sentLines = std::max(0, m_sentLines - (last - first + 1)); }),
        connect(m_log, &QAbstractItemModel::modelReset, this, reset),
        connect(m_log, &QAbstractProxyModel::sourceModelChanged, this, reset),
    };
    sendLog();
}

void PolyhedronPages::sendLog()
{
    auto* logs = find("logs");
    if (!m_log || !logs) {
        return;
    }
    const int count = m_log->rowCount();
    if (m_resetsLog) {
        m_sentLines = 0;
    }
    QJsonArray lines;
    for (int row = std::max(m_sentLines, count - s_maxLogLines); row < count; row++) {
        auto index = m_log->index(row, 0);
        lines.append(QJsonArray{ index.data(LogModel::LevelRole).toInt(), index.data().toString() });
    }
    m_sentLines = count;
    QJsonArray sources;
    auto* files = logs->widget->findChild<QComboBox*>("selectLogBox");
    for (int i = 0; i < files->count(); i++) {
        sources.append(files->itemText(i));
    }
    send({ { "event", "log" },
                     { "source", m_logSource },
                     { "sources", sources },
                     { "reset", std::exchange(m_resetsLog, false) },
                     { "is_cut", count > s_maxLogLines },
                     { "lines", lines } });
}

void PolyhedronPages::pressLogButton(const QString& name)
{
    auto id = m_logSource.isEmpty() ? "console" : "logs";
    act(id, name, {});
    if (name == "btnDelete" || name == "btnClean") {
        auto* page = find("logs");
        auto* files = page ? page->widget->findChild<QComboBox*>("selectLogBox") : nullptr;
        // The page looks for files on its own, but only a little later.
        if (files) {
            QTimer::singleShot(200, page->widget, [this, files] { chooseLog(files->findText(m_logSource) < 0 ? QString() : m_logSource); });
        }
    }
}
