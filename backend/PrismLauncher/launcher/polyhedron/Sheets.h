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
#include <QJsonArray>
#include <QJsonObject>
#include <QPointer>
#include <QString>

class PolyhedronDialogs;
class QAbstractButton;
class QAbstractItemView;
class QAction;
class QComboBox;
class QDialog;
class QImage;
class QLabel;
class QLineEdit;
class QMessageBox;
class QModelIndex;
class QRadioButton;
class QSpinBox;
class QWidget;
class QWizard;

/**
 * Describes one of Prism's dialogs to the interface, which draws it as a sheet, and does with it what is done there.
 *
 * The dialog runs as usual, but is never on the screen. A sheet is a list of elements, such as text, fields and
 * lists. Those that can be used have an id, which stands for a widget of the dialog. Dialogs that aren't known here
 * are described widget by widget, so that no dialog is ever stuck out of sight.
 */
class PolyhedronSheet {
   public:
    PolyhedronSheet(QDialog* dialog, PolyhedronDialogs* dialogs);

    /// Whether the interface can stand in for a dialog. Those of the system stay as they are.
    static bool canDescribe(const QDialog* dialog);

    QJsonObject describe();
    void act(const QJsonObject& message);
    /// Does what closing the window of the dialog would do.
    void cancel();

   private:
    enum class Style { Rows, Grid, Tree };
    struct Columns {
        int name = 0;
        int detail = -1;
        int check = -1;
    };

    template <typename Widget>
    Widget* find(const char* name) const;
    /// Remembers a widget, and returns its id.
    QString add(QWidget* widget);
    QString add(QAction* action);

    QJsonObject text(const QString& text, const QString& tone = {}) const;
    QJsonObject document(QWidget* browser) const;
    QJsonObject field(QWidget* edit, const QString& title);
    QJsonObject toggle(QAbstractButton* button, const QString& title = {}, const QString& detail = {});
    QJsonObject choice(QComboBox* box, const QString& title);
    QJsonObject radios(const QList<QRadioButton*>& buttons, const QString& title);
    QJsonObject number(QSpinBox* box, const QString& title);
    QJsonObject list(QAbstractItemView* view, Style style, Columns columns);
    void addRows(QJsonArray& rows, QAbstractItemView* view, const QModelIndex& parent, const QString& path, int depth, Style style, Columns columns);
    QJsonObject picture(const QImage& image, int width, int height) const;
    QJsonObject identity(QWidget* iconButton, QLineEdit* name);
    static QJsonObject card(const QJsonArray& elements, const QString& title = {});
    static QJsonObject folded(const QString& title, const QJsonArray& elements);
    static QJsonObject columns(const QJsonArray& left, const QJsonArray& right, int leftWidth);

    /// Adds a button at the bottom. The role is `default`, `cancel`, `destructive`, `side` or empty.
    void button(QAbstractButton* button, const QString& role, const QString& title = {});
    /// Adds the buttons of the box at the bottom of most dialogs.
    void buttonBox(const QString& accept = {});

    void describeMessage(QMessageBox* box);
    void describeWizard(QWizard* wizard);
    void describeLog(QWidget* page);
    void describePacks(QWidget* page);
    void describeSkins();
    void describeLogin();
    void describeAnything(const QWidget* parent);

    QPointer<QDialog> m_dialog;
    PolyhedronDialogs* m_dialogs;
    QHash<QString, QPointer<QObject>> m_controls;
    /// The options of radio buttons, by the id of the first.
    QHash<QString, QList<QPointer<QRadioButton>>> m_radios;

    // What is being described.
    QString m_title;
    QString m_size;
    QString m_symbol;
    bool m_takesFiles = false;
    /// The number of the last thing that the interface did.
    qint64 m_done = 0;
    QJsonArray m_elements;
    QJsonArray m_buttons;
};
