// SPDX-License-Identifier: GPL-3.0-only
/*
 *  Polyhedron Launcher
 *
 *  This program is free software: you can redistribute it and/or modify
 *  it under the terms of the GNU General Public License as published by
 *  the Free Software Foundation, version 3.
 */

#pragma once

#include <QAbstractItemView>
#include <QByteArray>
#include <QHash>
#include <QJsonArray>
#include <QJsonObject>
#include <QObject>
#include <QPersistentModelIndex>
#include <QPointer>
#include <QSet>
#include <QTimer>
#include <map>

#include "BaseInstance.h"
#include "ui/pages/BasePageContainer.h"

class BasePage;
class PolyhedronBridge;
class QAbstractProxyModel;
class QWidget;

/**
 * Shows what is on Prism's pages, such as the mods and worlds of an instance, in the interface.
 *
 * The pages are the ones Prism puts into its windows, but they are never shown. This describes their lists to
 * the interface, selects the rows that it asks for, and triggers the actions of their toolbars.
 */
class PolyhedronPages : public QObject, public BasePageContainer {
    Q_OBJECT
   public:
    explicit PolyhedronPages(PolyhedronBridge* bridge);
    ~PolyhedronPages() override;

    /// Handles a message, if it is about pages.
    bool receive(const QString& command, const QJsonObject& message);

    /// Whether these are the pages of an instance that is open.
    bool isOpen() const { return m_instance && !m_closesLater; }

    /// Keeps the pages from going away until `release`, because something of theirs is still running.
    void hold() { m_depth++; }
    void release();

    // What pages expect of the window that they are in.
    bool selectPage(QString) override { return false; }
    BasePage* selectedPage() const override { return nullptr; }
    BasePage* getPage(QString id) override;
    void refreshContainer() override;
    bool requestClose() override { return false; }

   private:
    struct Page {
        BasePage* page = nullptr;
        QWidget* widget = nullptr;
        bool isOpen = false;
        /// Pages can replace their list.
        QPointer<QAbstractItemView> view;
        /// The rows that the interface selected.
        QStringList selection;
        QByteArray lastState;
    };

    void send(QJsonObject message);
    void openInstance(const QString& id);
    void closeInstance();
    void closePages(QWidget*& host, std::map<QString, Page>& pages);
    void addPages(QWidget*& host, std::map<QString, Page>& pages, const QList<BasePage*>& created);
    void sendInstance();

    Page* find(const QString& id);
    void open(const QString& id);
    void schedule(const QString& id);
    void scheduleAll();
    void sendPending();
    void sendPage(const QString& id, Page& page);
    void bindView(const QString& id, Page& page);
    QJsonObject describeRow(const QString& id, const QModelIndex& index);
    QString keyOf(const QString& id, const QModelIndex& index) const;
    QModelIndex findRow(const QString& id, const Page& page, const QString& key) const;
    void select(const QString& id, Page& page, const QStringList& keys);
    void act(const QString& id, const QString& action, const QJsonObject& message);
    void renameRow(const QString& id, Page& page, const QString& key, const QString& name);
    void editServer(const QString& key, const QString& field, const QJsonValue& value);

    /// A picture of a file, which is made only once.
    template <typename Draw>
    QString cachedPicture(const QFileInfo& file, const Draw& draw);
    QString thumbnail(const QFileInfo& file);

    void sendPack();
    void chooseLog(const QString& source);
    void sendLog();
    void pressLogButton(const QString& button);

    PolyhedronBridge* m_bridge;

    QPointer<BaseInstance> m_instance;
    QString m_instanceId;
    QWidget* m_host = nullptr;
    std::map<QString, Page> m_pages;
    QByteArray m_lastInstance;

    /// Prism's own pages, which aren't about an instance.
    QWidget* m_globalHost = nullptr;
    std::map<QString, Page> m_globalPages;

    /// How many actions haven't returned. Pages must not go away before they do.
    int m_depth = 0;
    bool m_closesLater = false;

    QTimer m_timer;
    QSet<QString> m_pending;
    QHash<QString, QString> m_pictures;
    QSet<QString> m_thumbnails;

    QTimer m_logTimer;
    QString m_logSource;
    QPointer<QAbstractProxyModel> m_log;
    QList<QMetaObject::Connection> m_logConnections;
    /// How many lines the interface has.
    int m_sentLines = 0;
    bool m_resetsLog = true;
};
