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
#include <QList>
#include <QObject>
#include <QPersistentModelIndex>
#include <QPointer>
#include <QStringList>
#include <QTimer>
#include <memory>

class BasePage;
class PolyhedronBridge;
class PolyhedronPages;
class PolyhedronSheet;
class QAbstractItemView;
class QDialog;
class QIcon;
class QImage;
class QTextBrowser;
class QTextDocument;
class QWidget;
class Task;

/**
 * Shows some of Prism's dialogs in the interface.
 *
 * There are two kinds. The ones to download mods and to add instances are made of pages, and fill the whole
 * window of the interface. Prompts, for the progress of a task and to review what is about to happen, appear
 * on top of whatever it shows. All others are prompts as well, see PolyhedronSheet. The dialogs still do all the
 * work, but are never shown themselves.
 */
class PolyhedronDialogs : public QObject {
    Q_OBJECT
   public:
    explicit PolyhedronDialogs(PolyhedronBridge* bridge);

    /// Whether the interface can stand in for a dialog. It can't if that belongs to a window that Prism shows.
    static PolyhedronDialogs* instead(const QDialog* dialog);

    /// Take the place of the functions of QDialog with these names, for a dialog that is made of pages.
    void open(QDialog* dialog);
    int exec(QDialog* dialog);
    /// Takes the place of `exec` for a dialog that shows the progress of a task.
    int execProgress(QDialog* dialog, Task* task);
    /// Takes the place of `exec` for a ReviewMessageBox.
    int execReview(QDialog* dialog);
    /// Takes the place of `exec` for a dialog with a VersionSelectWidget, or with pages that are such widgets.
    int execVersions(QDialog* dialog);

    /// Keeps a dialog that is about to be shown off the screen.
    static void conceal(QDialog* dialog);
    /// Whether a widget is on the screen, rather than only believing that it is.
    static bool isOnScreen(const QWidget* widget);
    /// A dialog that was kept off the screen thinks that it is shown, or that it isn't anymore.
    void shown(QDialog* dialog);
    /// Returns whether it was one of those.
    bool hidden(const QObject* dialog);

    /// Handles a message, if it is about these dialogs or can't be handled while they wait for an answer.
    bool receive(const QString& command, const QJsonObject& message);

    /// Closes what waits for an answer that can't come anymore. Returns whether something is still open.
    bool abandon();

   private:
    struct Prompt {
        int id = 0;
        QPointer<QDialog> dialog;
        QPointer<Task> task;
        QByteArray lastState;
        /// Whether a version is chosen in it.
        bool isChoice = false;
        /// What describes it, if it isn't one of the kinds above.
        std::shared_ptr<PolyhedronSheet> sheet;
        /// Only for telling dialogs apart, because this one may be gone.
        const QObject* key = nullptr;
        QList<QPointer<PolyhedronPages>> pages;
    };

    /// The part of a page that has a list of projects.
    struct Shelf {
        QAbstractItemView* view = nullptr;
        QTextBrowser* description = nullptr;
    };

    int execPrompt(QDialog* dialog, Task* task, bool isChoice = false);
    void sendPrompt();
    QJsonObject describeProgress(const Prompt& prompt) const;
    QJsonObject describeReview(const Prompt& prompt);
    QJsonObject describeChoice(const Prompt& prompt);
    void answer(const QJsonObject& message);

    void act(const QString& name, const QJsonObject& message);
    void close(bool isForced);
    void closed(bool isAccepted);
    void update();
    BasePage* page() const;
    QWidget* pageWidget() const;
    Shelf shelf() const;
    void search();
    QJsonObject describe();
    QJsonObject describeCreation(QWidget* page) const;
    QJsonObject describeVersions(QWidget* page) const;
    QJsonArray describeFilters(QWidget* filter) const;
    QJsonObject describeProject();
    QString picture(const QIcon& icon);
    QString savePicture(const QImage& image);
    QString savePicture(const QIcon& icon);
    void closePrompt(int id);
    friend class PolyhedronSheet;

    /// Turns the text of a document into something that the interface can draw.
    QJsonArray describeText(const QTextDocument* document);
    /// Downloads a picture, unless it was already.
    QJsonObject describePicture(const QString& address);

    PolyhedronBridge* m_bridge;

    QList<Prompt> m_prompts;
    int m_lastPrompt = 0;
    QTimer m_promptTimer;

    QPointer<QDialog> m_dialog;
    QTimer m_timer;
    QTimer m_searchTimer;
    QByteArray m_lastState;
    QByteArray m_lastProject;
    /// How many rows the interface wants to have.
    int m_limit = 0;
    /// Tells apart rows with the same number from before and after a search.
    int m_serial = 0;
    QPointer<QAbstractItemView> m_watchedView;
    QPointer<QTextDocument> m_watchedText;
    QList<QMetaObject::Connection> m_connections;
    bool m_isTextStale = true;
    QJsonArray m_text;
    QHash<qint64, QString> m_icons;
    QHash<QString, QString> m_pageIcons;

    struct Picture {
        QString path;
        int width = 0;
        int height = 0;
    };
    QHash<QString, Picture> m_pictures;
};
