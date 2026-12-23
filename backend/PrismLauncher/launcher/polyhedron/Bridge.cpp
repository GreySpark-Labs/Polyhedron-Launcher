// SPDX-License-Identifier: GPL-3.0-only
/*
 *  Polyhedron Launcher
 *
 *  This program is free software: you can redistribute it and/or modify
 *  it under the terms of the GNU General Public License as published by
 *  the Free Software Foundation, version 3.
 */

#include "polyhedron/Bridge.h"
#include "polyhedron/Dialogs.h"
#include "polyhedron/Pages.h"
#include "polyhedron/Sheets.h"
#include "ui/pages/instance/OtherLogsPage.h"
#include "polyhedron/Settings.h"
#ifdef Q_OS_MACOS
#include "polyhedron/Activation.h"
#endif

#include <QAction>
#include <QBuffer>
#include <QCryptographicHash>
#include <QDir>
#include <QEvent>
#include <QFile>
#include <QItemSelectionModel>
#include <QJsonDocument>
#include <QLocale>
#include <QMenu>
#include <QOffscreenSurface>
#include <QOpenGLContext>
#include <QOpenGLFramebufferObject>
#include <QOpenGLFunctions>
#include <QOpenGLShaderProgram>
#include <QPainter>
#include <QUrl>
#include <QVector2D>
#include <QVBoxLayout>
#include <QWindow>
#include <algorithm>
#include <cmath>
#include <csignal>
#include <iostream>
#include <string>
#include <thread>

#include "Application.h"
#include "FileSystem.h"
#include "InstanceList.h"
#include "MMCTime.h"
#include "icons/IconList.h"
#include "minecraft/MinecraftInstance.h"
#include "minecraft/PackProfile.h"
#include "minecraft/WorldList.h"
#include "minecraft/launch/MinecraftTarget.h"
#include "minecraft/auth/AccountList.h"
#include "settings/SettingsObject.h"
#include "ui/MainWindow.h"
#include "ui/dialogs/skins/draw/Scene.h"
#include "ui/instanceview/InstanceView.h"
#include "ui/themes/ThemeManager.h"

namespace {
QString duration(int64_t seconds)
{
    return Time::prettifyDuration(seconds, APPLICATION->settings()->get("ShowGameTimeWithoutDays").toBool());
}

/// Cuts the lower half of an image to the shape of an upright hexagon that is as wide and touches the bottom.
QImage cutToHexagon(QImage image, float radius)
{
    image = image.convertToFormat(QImage::Format_ARGB32_Premultiplied);
    const float secant = 2 / std::sqrt(3.F);
    const float apothem = image.width() / 2.F;
    const float middle = image.height() - (apothem * secant - radius * (secant - 1));
    const float inner = apothem - radius;
    for (int y = std::max(0, static_cast<int>(middle)); y < image.height(); y++) {
        auto* line = reinterpret_cast<QRgb*>(image.scanLine(y));
        for (int x = 0; x < image.width(); x++) {
            // The same distance function as in HavasuUI's glass shader.
            const QVector2D side(-0.8660254F, 0.5F);
            QVector2D q(std::abs(y + 0.5F - middle), std::abs(x + 0.5F - apothem));
            q -= 2 * std::min(QVector2D::dotProduct(side, q), 0.F) * side;
            const float reach = inner * 0.5773503F;
            q -= QVector2D(std::clamp(q.x(), -reach, reach), inner);
            const float distance = q.y() > 0 ? q.length() : 0;
            if (distance > radius) {
                line[x] = 0;
            }
        }
    }
    return image;
}
}  // namespace

bool PolyhedronBridge::isRequested()
{
    return qEnvironmentVariableIsSet("POLYHEDRON_BRIDGE");
}

PolyhedronBridge::PolyhedronBridge(QObject* parent)
    : QObject(parent), m_pages(new PolyhedronPages(this)), m_dialogs(new PolyhedronDialogs(this))
{
    qApp->installEventFilter(this);

    // Many signals arrive at once. One message describes what they add up to.
    m_stateTimer.setSingleShot(true);
    m_stateTimer.setInterval(30);
    connect(&m_stateTimer, &QTimer::timeout, this, &PolyhedronBridge::sendState);

#ifndef Q_OS_WIN
    // If the interface crashes, writing to it must not take running games down.
    std::signal(SIGPIPE, SIG_IGN);
#endif

    // Reading blocks, and nothing portable can interrupt it, so this thread lives as long as the process.
    std::thread([this] {
        std::string line;
        while (std::getline(std::cin, line)) {
            QMetaObject::invokeMethod(this, [this, message = QByteArray::fromStdString(line)] { receive(message); }, Qt::QueuedConnection);
        }
        QMetaObject::invokeMethod(this, [this] { interfaceIsGone(); }, Qt::QueuedConnection);
    }).detach();
}

MainWindow* PolyhedronBridge::window() const
{
    return m_window;
}

void PolyhedronBridge::present(MainWindow* window)
{
    if (!m_settings) {
        m_settings = new PolyhedronSettings(this);
    }
    if (m_window != window) {
        m_window = window;
        // It is never shown on purpose, but systems may show it behind the dialogs that belong to it.
        window->setWindowOpacity(0);
        conceal();
        m_view = window->findChild<InstanceView*>();
        m_lastState.clear();

        auto schedule = [this] { scheduleState(); };
        auto* model = m_view->model();
        connect(model, &QAbstractItemModel::dataChanged, this, schedule);
        connect(model, &QAbstractItemModel::modelReset, this, schedule);
        connect(model, &QAbstractItemModel::layoutChanged, this, schedule);
        connect(model, &QAbstractItemModel::rowsInserted, this, schedule);
        connect(model, &QAbstractItemModel::rowsRemoved, this, schedule);
        connect(m_view->selectionModel(), &QItemSelectionModel::currentChanged, this, schedule);
        // Actions change along with whatever makes them possible, such as an instance that starts or stops.
        for (auto* action : window->findChildren<QAction*>()) {
            connect(action, &QAction::changed, this, schedule);
        }
        connect(APPLICATION->instances(), &InstanceList::groupsChanged, this, schedule, Qt::UniqueConnection);
        connect(APPLICATION->accounts(), &AccountList::listChanged, this, schedule);
        connect(APPLICATION->accounts(), &AccountList::defaultAccountChanged, this, schedule);
        connect(APPLICATION, &Application::currentCatChanged, this, schedule);
        connect(APPLICATION, &Application::globalSettingsApplied, this, schedule);
        connect(APPLICATION->icons(), &IconList::iconUpdated, this, [this] {
            m_savedIcons.clear();
            scheduleState();
        });
    }
    send({ { "event", "present" } });
    scheduleState();
}

bool PolyhedronBridge::eventFilter(QObject* object, QEvent* event)
{
    // Dialogs of Prism are drawn by the interface. This comes right before they are shown for the first time.
    if (event->type() == QEvent::Polish) {
        if (auto* dialog = qobject_cast<QDialog*>(object)) {
            PolyhedronDialogs::conceal(dialog);
        }
    } else if (event->type() == QEvent::ChildAdded) {
        // The system would draw this one, which has to be prevented before that.
        if (auto* box = qobject_cast<QMessageBox*>(object)) {
            box->setOption(QMessageBox::Option::DontUseNativeDialog);
        }
    }
    if (event->type() == QEvent::Show || event->type() == QEvent::Hide) {
        auto* dialog = qobject_cast<QDialog*>(object);
        if (dialog && event->type() == QEvent::Hide && m_dialogs->hidden(dialog)) {
            // Qt forgets this for some of them as they close, and they can be shown again.
            PolyhedronDialogs::conceal(dialog);
            return QObject::eventFilter(object, event);
        }
        if (dialog && dialog->testAttribute(Qt::WA_DontShowOnScreen) && PolyhedronSheet::canDescribe(dialog)) {
            if (event->type() == QEvent::Show) {
                m_dialogs->shown(dialog);
            }
            return QObject::eventFilter(object, event);
        }
    }
    // The interface is another program, so the system has to be told that focus moves between the two.
    if (event->type() == QEvent::Show || event->type() == QEvent::Hide) {
        auto* widget = qobject_cast<QWidget*>(object);
        if (widget && widget != m_window && (widget->windowType() == Qt::Window || widget->windowType() == Qt::Dialog)) {
            if (event->type() == QEvent::Show) {
                conceal();
                send({ { "event", "window-opened" }, { "process", QCoreApplication::applicationPid() } });
            } else {
                // Another window may be about to follow.
                QTimer::singleShot(50, this, &PolyhedronBridge::returnFocus);
            }
        }
    }
    return QObject::eventFilter(object, event);
}

void PolyhedronBridge::conceal()
{
#ifdef Q_OS_MACOS
    if (m_window) {
        concealWindow(m_window->winId());
    }
#endif
}

void PolyhedronBridge::returnFocus()
{
    if (!m_window) {
        return;
    }
    for (auto* widget : QApplication::topLevelWidgets()) {
        if (widget != m_window && PolyhedronDialogs::isOnScreen(widget)) {
            return;
        }
    }
#ifdef Q_OS_MACOS
    removeConcealedWindow(m_window->winId());
#endif
    if (QGuiApplication::applicationState() != Qt::ApplicationActive) {
        return;
    }
#ifdef Q_OS_MACOS
    yieldActivation(qEnvironmentVariableIntValue("POLYHEDRON_BRIDGE"));
#endif
    send({ { "event", "windows-closed" } });
}

void PolyhedronBridge::send(const QJsonObject& message)
{
    auto line = QJsonDocument(message).toJson(QJsonDocument::Compact);
    std::cout.write(line.constData(), line.size());
    std::cout << std::endl;
}

void PolyhedronBridge::interfaceIsGone()
{
    if (APPLICATION->status() != Application::Initialized) {
        // Prism is still starting, and asks something that nobody can answer. It asks again the next time.
        if (!APPLICATION->instances()) {
            std::_Exit(0);
        }
        QCoreApplication::exit(0);
        return;
    }
    // Like closing Prism's main window: this process stays until its games and its other windows are closed.
    if (PolyhedronDialogs::isOnScreen(QApplication::activeModalWidget()) || m_dialogs->abandon()) {
        QTimer::singleShot(500, this, &PolyhedronBridge::interfaceIsGone);
    } else if (m_window) {
        m_window->close();
    }
}

void PolyhedronBridge::receive(const QByteArray& line)
{
    auto message = QJsonDocument::fromJson(line).object();
    auto command = message["command"].toString();
    if (command == "close") {
        interfaceIsGone();
        return;
    }
    // These can also come up before there is a main window.
    if (command == "prompt-answer" || command == "repeat-prompt") {
        m_dialogs->receive(command, message);
        return;
    }
    if (!m_window && APPLICATION->status() != Application::Initialized) {
        return;
    }
    if (!m_window && (command == "present" || command == "trigger" || command == "activate")) {
        // It closed while a game runs. It is needed again.
        APPLICATION->showMainWindow();
    } else if (command == "present") {
        present(m_window);
    }
    if (!m_window || command == "present") {
        return;
    }
    if (command == "bounds") {
        // Dialogs open over the window that they belong to, even though it is hidden.
        QRect bounds(message["x"].toInt(), message["y"].toInt(), message["width"].toInt(), message["height"].toInt());
        m_window->setWindowState(Qt::WindowNoState);
        m_window->setGeometry(bounds);
        // Qt doesn't move the native window while it is hidden, but does look at it to place dialogs.
        if (auto* native = m_window->windowHandle()) {
            native->setGeometry(bounds);
        }
        conceal();
        return;
    }
    // Settings can still change while a dialog is open, because the interface already shows the new values.
    if (m_settings->receive(command, message)) {
        return;
    }
    const auto instance = message["instance"].toString();
    if (command == "open-instance" && !m_instancePages.contains(instance)) {
        m_instancePages[instance] = new PolyhedronPages(this);
    }
    auto* pages = instance.isEmpty() ? m_pages : m_instancePages.value(instance);
    // A window of the interface can open while Prism waits for an answer, such as the one with the log of a game.
    static const QStringList s_harmless{ "open-instance", "close-instance", "open-page", "choose-log", "close-global-pages" };
    if (s_harmless.contains(command)) {
        if (pages) {
            pages->receive(command, message);
        }
        return;
    }
    // Prism's main window is blocked by its dialogs, so the interface that stands in for it is, too.
    if (auto* dialog = QApplication::activeModalWidget(); PolyhedronDialogs::isOnScreen(dialog)) {
        dialog->raise();
        dialog->activateWindow();
        send({ { "event", "window-opened" }, { "process", QCoreApplication::applicationPid() } });
        return;
    }

    if (m_dialogs->receive(command, message) || (pages && pages->receive(command, message))) {
        return;
    }
    if (!instance.isEmpty() && (command == "trigger" || command == "menu-item")) {
        select(instance);
    }

    auto id = message["id"].toString();
    auto group = message["group"].toString();
    if (command == "select") {
        select(id);
    } else if (command == "activate") {
        select(id);
        QMetaObject::invokeMethod(m_window, "instanceActivated", Q_ARG(QModelIndex, m_view->currentIndex()));
    } else if (command == "trigger") {
        trigger(message["action"].toString(), group);
    } else if (command == "collapse") {
        APPLICATION->instances()->on_GroupStateChanged(group, message["collapsed"].toBool());
        scheduleState();
    } else if (command == "move") {
        APPLICATION->instances()->setInstanceGroup(id, group);
    } else if (command == "import") {
        QList<QUrl> urls;
        for (auto path : message["paths"].toArray()) {
            urls.append(QUrl::fromLocalFile(path.toString()));
        }
        m_window->processURLs(urls);
    } else if (command == "menu-item") {
        if (auto action = m_menuActions.value(message["item"].toString())) {
            run(action);
        }
    }
}

void PolyhedronBridge::select(const QString& id)
{
    if (m_window && m_view->currentIndex().data(InstanceList::InstanceIDRole).toString() != id) {
        QMetaObject::invokeMethod(m_window, "instanceSelectRequest", Q_ARG(QString, id));
    }
}

QList<QPointer<PolyhedronPages>> PolyhedronBridge::holdPages() const
{
    QList<QPointer<PolyhedronPages>> held{ m_pages };
    for (auto* pages : m_instancePages) {
        held.append(pages);
    }
    for (const auto& pages : held) {
        pages->hold();
    }
    return held;
}

void PolyhedronBridge::releasePages(const QList<QPointer<PolyhedronPages>>& held)
{
    for (const auto& pages : held) {
        if (pages) {
            pages->release();
        }
    }
}

void PolyhedronBridge::forget(PolyhedronPages* pages)
{
    if (m_instancePages.removeIf([pages](auto entry) { return entry.value() == pages; }) > 0) {
        pages->deleteLater();
    }
}

void PolyhedronBridge::showInstance(const QString& id, const QString& page)
{
    // Prism itself only does this to show the console, because the game started or crashed.
    send({ { "event", "show-instance" }, { "id", id }, { "section", page.isEmpty() ? "console" : page } });
}

void PolyhedronBridge::instanceEnded(const QString& id)
{
    send({ { "event", "instance-ended" }, { "id", id } });
}

void PolyhedronBridge::showSettings(const QString& page)
{
    static const QHash<QString, QString> s_sections{ { "accounts", "accounts" }, { "java-settings", "java" }, { "minecraft-settings", "game" } };
    send({ { "event", "show-settings" }, { "section", s_sections.value(page) } });
}

void PolyhedronBridge::showLauncherLog()
{
    if (m_log) {
        return;
    }
    m_log = new QDialog(m_window);
    m_log->setAttribute(Qt::WA_DeleteOnClose);
    auto* page = new OtherLogsPage("launcher-logs", tr("Launcher Logs"), "Launcher-Logs", nullptr, m_log);
    auto* layout = new QVBoxLayout(m_log);
    layout->addWidget(page);
    connect(m_log, &QDialog::finished, page, [page] { page->closed(); });
    page->opened();
    m_log->show();
}

void PolyhedronBridge::dismiss()
{
    send({ { "event", "dismiss" } });
}

void PolyhedronBridge::run(QAction* action)
{
    auto name = action->objectName();
    if (name == "actionSettings") {
        send({ { "event", "show-settings" }, { "section", "" } });
    } else if (name == "actionManageAccounts") {
        send({ { "event", "show-settings" }, { "section", "accounts" } });
    } else if (name == "actionEditInstance" && action->isEnabled()) {
        send({ { "event", "show-instance" },
               { "id", m_view->currentIndex().data(InstanceList::InstanceIDRole).toString() },
               { "section", "" } });
    } else {
        action->trigger();
    }
}

void PolyhedronBridge::trigger(const QString& name, const QString& group)
{
    if (name == "news") {
        QMetaObject::invokeMethod(m_window, "newsButtonClicked");
    } else if (name == "deleteGroup" || name == "renameGroup") {
        QMetaObject::invokeMethod(m_window, name.toLatin1().constData(), Q_ARG(QString, group));
    } else if (auto* action = m_window->findChild<QAction*>(name)) {
        if (!group.isNull()) {
            // This is how Prism itself says which group a new instance belongs to.
            action->setData(QVariantMap{ { "group", group } });
        }
        run(action);
        if (!group.isNull()) {
            action->setData({});
        }
    }
}

QList<QAction*> PolyhedronBridge::menuActions(const QString& name)
{
    auto action = [this](const char* name) { return m_window->findChild<QAction*>(name); };
    auto menuOf = [&](const char* name) -> QList<QAction*> {
        auto* owner = action(name);
        return owner && owner->menu() ? owner->menu()->actions() : QList<QAction*>();
    };
    if (name == "help")
        return menuOf("actionHelpButton");
    if (name == "folders")
        return menuOf("actionFoldersButton");
    if (name == "accounts")
        return menuOf("actionAccountsButton");
    if (name == "themes")
        return menuOf("actionChangeTheme");
    if (name == "view")
        return { action("actionCAT"), action("actionToggleStatusBar") };
    if (name == "export")
        return menuOf("actionExportInstance");
    if (name == "instance") {
        // The same as MainWindow::showInstanceContextMenu.
        auto actions = m_window->findChild<QMenu*>("fileMenu")->actions();
        actions.removeFirst();
        actions.removeLast();
        actions.removeLast();
        actions.prepend(action("actionChangeInstIcon"));
        actions.prepend(action("actionRenameInstance"));
        return actions;
    }
    if (name == "more") {
        // What the sidebar has no buttons for.
        return { action("actionRenameInstance"), action("actionChangeInstIcon"),  action("actionChangeInstGroup"), nullptr,
                 action("actionExportInstance"), action("actionCreateInstanceShortcut") };
    }
    if (name == "launch") {
        return launchActions(menuOf("actionLaunchInstance"));
    }
    return {};
}

QList<QAction*> PolyhedronBridge::launchActions(const QList<QAction*>& prisms)
{
    // The first one is what the button itself does. The ones that can be checked are profilers, which are only
    // of use to those who have set one up.
    QList<QAction*> modes;
    QList<QAction*> profilers;
    bool hasProfiler = false;
    for (auto* action : prisms.mid(1)) {
        if (action->isCheckable()) {
            if (action->isEnabled()) {
                auto profiler = action->data().toString();
                hasProfiler = hasProfiler || (!profiler.isEmpty() && profiler != "generic");
                profilers.append(action);
            }
        } else if (action->isEnabled() && !action->isSeparator()) {
            modes.append(action);
        }
    }

    QList<QAction*> actions;
    auto* instance = APPLICATION->instances()->getInstanceById(m_view->currentIndex().data(InstanceList::InstanceIDRole).toString());
    // Looking for worlds reads files, and what was played last only changes when a game ends.
    auto key = instance ? QString("%1/%2/%3").arg(instance->id()).arg(instance->isRunning()).arg(instance->totalTimePlayed()) : QString();
    if (!m_launchMenu || key != m_launchMenuKey) {
        delete m_launchMenu;
        m_launchMenu = new QObject(this);
        m_launchMenuKey = key;
        makeLaunchActions(instance);
    }
    if (m_resumeAction) {
        actions.append({ m_resumeAction, nullptr });
    }
    actions.append(modes);
    actions.append(nullptr);
    if (hasProfiler) {
        actions.append(profilers);
        actions.append(nullptr);
    }
    if (m_launchSettingsAction) {
        actions.append(m_launchSettingsAction);
    }
    return actions;
}

void PolyhedronBridge::makeLaunchActions(BaseInstance* instance)
{
    if (auto* minecraft = dynamic_cast<MinecraftInstance*>(instance)) {
        // The world that was played last, if this version of the game can open one as soon as it starts.
        auto* profile = minecraft->getPackProfile();
        if (profile->getProfile() && minecraft->traits().contains("feature:is_quick_play_singleplayer")) {
            auto* worlds = minecraft->worldList();
            worlds->update();
            const auto& all = worlds->allWorlds();
            auto last = std::max_element(all.begin(), all.end(), [](const World& a, const World& b) { return a.lastPlayed() < b.lastPlayed(); });
            if (last != all.end()) {
                auto* resume = new QAction(tr("Continue “%1”").arg(QString(last->name()).replace('&', "&&")), m_launchMenu);
                connect(resume, &QAction::triggered, this, [id = instance->id(), folder = last->folderName()] {
                    if (auto* instance = APPLICATION->instances()->getInstanceById(id)) {
                        APPLICATION->launch(instance, LaunchMode::Normal,
                                            std::make_shared<MinecraftTarget>(MinecraftTarget::parse(folder, true)));
                    }
                });
                m_resumeAction = resume;
            }
        }
    }
    if (instance) {
        auto* settings = new QAction(tr("Launch Settings..."), m_launchMenu);
        connect(settings, &QAction::triggered, this, [this, id = instance->id()] { showInstance(id, "settings"); });
        m_launchSettingsAction = settings;
    }
}

QJsonArray PolyhedronBridge::describeMenu(const QList<QAction*>& actions)
{
    QJsonArray items;
    auto isSeparator = [](const QJsonValue& item) { return !item["title"].isString(); };
    for (auto* action : actions) {
        if (!action || action->isSeparator()) {
            if (!items.isEmpty() && !isSeparator(items.last())) {
                items.append(QJsonObject());
            }
            continue;
        }
        if (!action->isVisible()) {
            continue;
        }
        // An ampersand marks the letter that selects the item. A double one is an actual ampersand.
        auto title = action->text();
        title.replace("&&", QChar(0)).remove('&').replace(QChar(0), '&').replace("...", "…");
        auto id = action->objectName().isEmpty() ? QString("#%1").arg(reinterpret_cast<quintptr>(action), 0, 16) : action->objectName();
        m_menuActions[id] = action;
        QJsonObject item{ { "id", id },
                          { "title", title },
                          { "enabled", action->isEnabled() },
                          { "checked", action->isCheckable() && action->isChecked() } };
        if (id == "actionExportInstance" && action->isEnabled()) {
            item["items"] = describeMenu(menuActions("export"));
        }
        items.append(item);
    }
    if (!items.isEmpty() && isSeparator(items.last())) {
        items.removeLast();
    }
    return items;
}

QJsonObject PolyhedronBridge::describeMenus()
{
    m_menuActions.clear();
    QJsonObject menus;
    for (const char* name : { "help", "folders", "accounts", "themes", "view", "export", "instance", "more", "launch" }) {
        menus[name] = describeMenu(menuActions(name));
    }
    return menus;
}

void PolyhedronBridge::scheduleState()
{
    if (!m_stateTimer.isActive()) {
        m_stateTimer.start();
    }
}

void PolyhedronBridge::sendState()
{
    if (!m_window) {
        return;
    }
    QJsonObject actions;
    for (auto* action : m_window->findChildren<QAction*>(QRegularExpression("^action"))) {
        actions[action->objectName()] = action->isEnabled() && action->isVisible();
    }
    auto* settings = APPLICATION->settings();
    QString cat;
    if (settings->get("TheCat").toBool()) {
        cat = saveImage(QImage(APPLICATION->themeManager()->getCatPack()));
    }
    auto playtime = APPLICATION->instances()->getTotalPlayTime();
    bool showsPlaytime = settings->get("ShowGlobalGameTime").toBool() && playtime > 0;

    QJsonObject state{ { "event", "state" },
                       { "groups", describeGroups() },
                       { "selection", describeSelection() },
                       { "account", describeAccount() },
                       { "actions", actions },
                       { "menus", describeMenus() },
                       { "cat", cat },
                       { "cat_opacity", settings->get("CatOpacity").toInt() / 100.0 },
                       { "total_playtime", showsPlaytime ? tr("Total playtime: %1").arg(duration(playtime)) : QString() } };
    auto serialized = QJsonDocument(state).toJson(QJsonDocument::Compact);
    if (serialized != m_lastState) {
        m_lastState = serialized;
        send(state);
    }
}

QJsonArray PolyhedronBridge::describeGroups()
{
    // The model sorts by group first, in the same order as Prism's view.
    QJsonArray groups;
    QJsonObject group;
    QJsonArray instances;
    auto finishGroup = [&] {
        if (!instances.isEmpty()) {
            group["instances"] = instances;
            groups.append(group);
            instances = {};
        }
    };
    auto* model = m_view->model();
    for (int row = 0; row < model->rowCount(); row++) {
        auto index = model->index(row, 0);
        auto id = index.data(InstanceList::InstanceIDRole).toString();
        auto* instance = APPLICATION->instances()->getInstanceById(id);
        if (!instance) {
            continue;
        }
        auto name = index.data(InstanceList::GroupRole).toString();
        if (instances.isEmpty() || group["name"].toString() != name) {
            finishGroup();
            group = { { "name", name }, { "collapsed", APPLICATION->instances()->isGroupCollapsed(name) } };
        }
        instances.append(QJsonObject{ { "id", id },
                                      { "name", instance->name() },
                                      { "icon", describeIcon(instance->iconKey(), 80) },
                                      { "running", instance->isRunning() },
                                      { "last_launch", instance->lastLaunch() },
                                      { "broken", instance->hasVersionBroken() || instance->hasCrashed() } });
    }
    finishGroup();
    return groups;
}

QJsonObject PolyhedronBridge::describeSelection() const
{
    auto* self = const_cast<PolyhedronBridge*>(this);
    auto* instance = APPLICATION->instances()->getInstanceById(m_view->currentIndex().data(InstanceList::InstanceIDRole).toString());
    if (!instance) {
        return {};
    }
    // The parts of MinecraftInstance::getStatusbarDescription, one per line.
    QStringList details;
    QString version;
    if (auto* minecraft = dynamic_cast<MinecraftInstance*>(instance)) {
        auto* profile = minecraft->getPackProfile();
        version = profile->getComponentVersion("net.minecraft");
        if (version.isEmpty()) {
            profile->reload(Net::Mode::Offline);
            version = profile->getComponentVersion("net.minecraft");
        }
    }
    if (instance->settings()->get("ShowGameTime").toBool()) {
        if (instance->lastTimePlayed() > 0 && instance->lastLaunch() > 0) {
            auto last = QDateTime::fromMSecsSinceEpoch(instance->lastLaunch());
            details << tr("Last played: %1").arg(QLocale().toString(last, QLocale::ShortFormat).remove(','))
                    << tr("for %1").arg(duration(instance->lastTimePlayed()));
        }
        if (instance->totalTimePlayed() > 0) {
            details << tr("Total played: %1").arg(duration(instance->totalTimePlayed()));
        }
    }
    if (instance->hasCrashed()) {
        details << tr("Has crashed");
    }
    return { { "id", instance->id() },
             { "name", instance->name() },
             { "icon", self->describeIcon(instance->iconKey(), 160) },
             { "version", version.isEmpty() ? QString() : tr("Minecraft %1").arg(version) },
             { "details", QJsonArray::fromStringList(details) },
             { "running", instance->isRunning() } };
}

QJsonObject PolyhedronBridge::describeAccount()
{
    auto account = APPLICATION->accounts()->defaultAccount();
    if (!account) {
        return {};
    }
    const auto& skin = account->accountData()->minecraftProfile.skin;
    return { { "name", account->displayName() }, { "portrait", renderSkin(skin.data, skin.variant.toUpper() == "SLIM") } };
}

QJsonObject PolyhedronBridge::describeIcon(const QString& key, int side)
{
    auto* icon = APPLICATION->icons()->icon(key);
    if (!icon) {
        icon = APPLICATION->icons()->icon("grass");
    }
    // Prism's own icons have an empty margin, which other icons don't. To look equally large, they have to be larger.
    bool hasMargin = icon && icon->isBuiltIn();
    auto& path = m_savedIcons[QString("%1:%2").arg(side).arg(key)];
    if (path.isEmpty()) {
        auto pixels = hasMargin ? side * 6 / 5 : side;
        path = saveImage(APPLICATION->icons()->getIcon(key).pixmap(QSize(pixels, pixels), 1.0).toImage());
    }
    return { { "path", path }, { "has_margin", hasMargin } };
}

QString PolyhedronBridge::pictureFolder() const
{
    return FS::PathCombine(QDir::currentPath(), "cache", "polyhedron");
}

QString PolyhedronBridge::saveImage(const QImage& image)
{
    if (image.isNull()) {
        return {};
    }
    QByteArray png;
    QBuffer buffer(&png);
    image.save(&buffer, "PNG");
    // Named after its content, so that an image that changed is one the interface hasn't loaded yet.
    auto name = QString::fromLatin1(QCryptographicHash::hash(png, QCryptographicHash::Sha1).toHex()) + ".png";
    auto directory = pictureFolder();
    auto path = FS::PathCombine(directory, name);
    if (!QFile::exists(path)) {
        QFile file(path);
        if (!FS::ensureFolderPathExists(directory) || !file.open(QIODevice::WriteOnly) || file.write(png) != png.size()) {
            qWarning() << "Couldn't save an image for the interface:" << path;
            return {};
        }
    }
    return path;
}

QString PolyhedronBridge::renderSkin(const QByteArray& skin, bool slim)
{
    if (skin == m_renderedSkin) {
        return m_renderedSkinPath;
    }
    m_renderedSkin = skin;
    m_renderedSkinPath.clear();

    QImage texture;
    if (!texture.loadFromData(skin, "PNG") || texture.width() != 64 || texture.height() < 32) {
        return {};
    }
    if (texture.height() == 32) {
        // Skins from before Minecraft 1.8 have one arm and one leg, which are used for both sides.
        QImage square(64, 64, QImage::Format_ARGB32);
        square.fill(Qt::transparent);
        QPainter painter(&square);
        painter.drawImage(0, 0, texture);
        painter.drawImage(16, 48, texture.copy(0, 16, 16, 16));
        painter.drawImage(32, 48, texture.copy(40, 16, 16, 16));
        painter.end();
        texture = square;
    }
    texture = texture.convertToFormat(QImage::Format_RGBA8888);

    QOpenGLContext context;
    QOffscreenSurface surface;
    if (!context.create()) {
        return {};
    }
    surface.setFormat(context.format());
    surface.create();
    if (!context.makeCurrent(&surface)) {
        return {};
    }

    // The interface shows this at 69 by 86 points. It is drawn larger and scaled down for smooth edges.
    constexpr int scale = 8;
    constexpr int width = 69 * scale;
    constexpr int height = 86 * scale;
    QImage portrait;
    {
        QOpenGLFramebufferObject target(width, height, QOpenGLFramebufferObject::Depth);
        QOpenGLShaderProgram program;
        if (target.bind() && program.addShaderFromSourceFile(QOpenGLShader::Vertex, ":/shaders/vshader_skin_model.glsl") &&
            program.addShaderFromSourceFile(QOpenGLShader::Fragment, ":/shaders/fshader.glsl") && program.link() && program.bind()) {
            auto* gl = context.functions();
            gl->glViewport(0, 0, width, height);
            gl->glClearColor(0, 0, 0, 0);
            gl->glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
            gl->glEnable(GL_DEPTH_TEST);
            gl->glEnable(GL_BLEND);
            gl->glBlendFuncSeparate(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA, GL_ONE, GL_ONE_MINUS_SRC_ALPHA);

            // The head and the upper body, seen from a little to the side and above.
            const float yaw = qDegreesToRadians(108.F);
            const float pitch = qDegreesToRadians(9.F);
            const float distance = 48;
            const QVector3D center(0, -1.5F, 0);
            QMatrix4x4 matrix;
            // Prism's shader expects the reversed depth of SkinOpenGLWindow::resizeGL.
            const float points_per_unit = 4;
            matrix(0, 0) = distance * points_per_unit * scale / (width / 2.F);
            matrix(1, 1) = distance * points_per_unit * scale / (height / 2.F);
            matrix(2, 2) = 0;
            matrix(3, 2) = -1;
            matrix(2, 3) = 15;
            matrix(3, 3) = 0;
            matrix.lookAt(center + distance * QVector3D(std::cos(pitch) * std::cos(yaw), std::sin(pitch), std::cos(pitch) * std::sin(yaw)),
                          center, QVector3D(0, 1, 0));
            program.setUniformValue("mvp_matrix", matrix);
            opengl::Scene scene(texture, slim, QImage(1, 1, QImage::Format_RGBA8888));
            scene.setCapeVisible(false);
            scene.draw(&program);
            program.release();
            portrait = cutToHexagon(target.toImage(), 14 * scale).scaled(width * 2 / scale, height * 2 / scale, Qt::IgnoreAspectRatio, Qt::SmoothTransformation);
        }
        target.release();
    }
    context.doneCurrent();
    m_renderedSkinPath = saveImage(portrait);
    return m_renderedSkinPath;
}
