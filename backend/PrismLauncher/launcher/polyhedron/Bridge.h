// SPDX-License-Identifier: GPL-3.0-only
/*
 *  Polyhedron Launcher
 *
 *  This program is free software: you can redistribute it and/or modify
 *  it under the terms of the GNU General Public License as published by
 *  the Free Software Foundation, version 3.
 */

#pragma once

#include <QHash>
#include <QIcon>
#include <QImage>
#include <QJsonArray>
#include <QJsonObject>
#include <QObject>
#include <QDialog>
#include <QPointer>
#include <QTimer>

class InstanceView;
class MainWindow;
class PolyhedronDialogs;
class PolyhedronPages;
class PolyhedronSettings;
class QAction;
class QAbstractItemModel;
class BaseInstance;
class QMenu;

/**
 * Lets Polyhedron's interface stand in for Prism's main window.
 *
 * The MainWindow still exists and does all the work, but is never shown. This tells the interface what the
 * window would show, and triggers the window's own actions when the interface asks for it. Messages are JSON
 * objects, one per line, on the standard input and output.
 */
class PolyhedronBridge : public QObject {
    Q_OBJECT
   public:
    explicit PolyhedronBridge(QObject* parent);

    /// Whether this process was started by Polyhedron, rather than as a launcher of its own.
    static bool isRequested();

    /// Takes the place of showing the window.
    void present(MainWindow* window);

    /// Takes the place of showing the window of an instance.
    void showInstance(const QString& id, const QString& page);

    /// Takes the place of closing that window when the game ended.
    void instanceEnded(const QString& id);

    /// Takes the place of Prism's own settings, and of the window with its log.
    void showSettings(const QString& page);
    void showLauncherLog();

    /// Closes the window of the interface. `present` opens it again.
    void dismiss();

    MainWindow* window() const;
    PolyhedronDialogs* dialogs() const { return m_dialogs; }

    /// Keeps all pages from going away until they are released, because a dialog of one of them is open.
    QList<QPointer<PolyhedronPages>> holdPages() const;
    static void releasePages(const QList<QPointer<PolyhedronPages>>& pages);
    /// Deletes the pages of an instance once they have closed.
    void forget(PolyhedronPages* pages);

    /// Selects an instance, because most of what the main window does is about the selected one.
    void select(const QString& id);

    void send(const QJsonObject& message);

    /// Saves an image for the interface, and returns the path. It is empty if there is no image.
    QString saveImage(const QImage& image);
    QString pictureFolder() const;
    QJsonObject describeIcon(const QString& key, int side);

    bool eventFilter(QObject* object, QEvent* event) override;

   private:
    /// Keeps the hidden main window out of sight while its dialogs are open.
    void conceal();
    void returnFocus();
    void receive(const QByteArray& line);
    void interfaceIsGone();

    void scheduleState();
    void sendState();
    QJsonObject describeSelection() const;
    QJsonObject describeAccount();
    QJsonArray describeGroups();

    void trigger(const QString& action, const QString& group);
    /// Triggers an action, unless the interface has a page of its own for what it opens.
    void run(QAction* action);
    QList<QAction*> menuActions(const QString& name);
    /// Other ways to launch the selected instance, from those that Prism offers.
    QList<QAction*> launchActions(const QList<QAction*>& prisms);
    void makeLaunchActions(BaseInstance* instance);
    QJsonArray describeMenu(const QList<QAction*>& actions);
    /// All menus by name, so that they open right away and can be in the menu bar.
    QJsonObject describeMenus();

    QString renderSkin(const QByteArray& skin, bool slim);

    /// Prism's own pages, which aren't about an instance.
    PolyhedronPages* m_pages;
    /// The pages of the instances that are open, by their ids.
    QHash<QString, PolyhedronPages*> m_instancePages;
    PolyhedronDialogs* m_dialogs;
    /// Only there once Prism has settings.
    PolyhedronSettings* m_settings = nullptr;
    QPointer<QDialog> m_log;
    QPointer<MainWindow> m_window;
    QPointer<InstanceView> m_view;
    QTimer m_stateTimer;
    QByteArray m_lastState;

    /// What is in the menus, by the ids that the interface knows.
    QHash<QString, QPointer<QAction>> m_menuActions;
    /// Owns the actions that only the menu for launching has.
    QPointer<QObject> m_launchMenu;
    /// What that menu was made for.
    QString m_launchMenuKey;
    QPointer<QAction> m_resumeAction;
    QPointer<QAction> m_launchSettingsAction;
    QHash<QString, QString> m_savedIcons;
    QByteArray m_renderedSkin;
    QString m_renderedSkinPath;
};
