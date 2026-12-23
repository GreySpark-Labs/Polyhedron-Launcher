// SPDX-License-Identifier: GPL-3.0-only
/*
 *  Polyhedron Launcher
 *
 *  This program is free software: you can redistribute it and/or modify
 *  it under the terms of the GNU General Public License as published by
 *  the Free Software Foundation, version 3.
 */

#pragma once

#include <QByteArray>
#include <QHash>
#include <QJsonArray>
#include <QJsonObject>
#include <QObject>
#include <QPointer>
#include <QTimer>

class BaseInstance;
class PolyhedronBridge;
class QWidget;
class SettingsObject;

/**
 * Lets the interface read and change settings: Prism's own, or those of an instance.
 *
 * Changes take effect right away. They do the same as Prism's settings pages do when those are applied.
 */
class PolyhedronSettings : public QObject {
    Q_OBJECT
   public:
    explicit PolyhedronSettings(PolyhedronBridge* bridge);

    /// Handles a message, if it is about settings.
    bool receive(const QString& command, const QJsonObject& message);

    /// The value of every setting that an instance has.
    static QJsonObject describe(BaseInstance* instance);

   private:
    void watch(bool isWatching);
    void sendState();
    QJsonObject describeChoices() const;

    static SettingsObject* settingsOf(BaseInstance* instance);
    static QJsonValue read(SettingsObject* settings, const QString& key);
    void write(BaseInstance* instance, const QString& key, const QJsonValue& value);
    void setOverride(BaseInstance* instance, const QJsonArray& gates, const QJsonArray& keys, bool isOverriding);
    void press(BaseInstance* instance, const QString& page, const QString& button);

    PolyhedronBridge* m_bridge;
    QTimer m_timer;
    QByteArray m_lastState;
    /// What only changes with new themes and languages, and takes a while to find out.
    QJsonObject m_choices;
    bool m_isWatching = false;
    /// Prism's pages, which are never shown, but have the buttons that open its dialogs.
    QPointer<QWidget> m_page;
};
