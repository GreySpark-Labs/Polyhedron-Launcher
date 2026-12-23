// SPDX-License-Identifier: GPL-3.0-only
/*
 *  Polyhedron Launcher
 *
 *  This program is free software: you can redistribute it and/or modify
 *  it under the terms of the GNU General Public License as published by
 *  the Free Software Foundation, version 3.
 */

#include "polyhedron/Sheets.h"

#include <QAbstractItemView>
#include <QAction>
#include <QApplication>
#include <QCheckBox>
#include <QColorDialog>
#include <QComboBox>
#include <QDialog>
#include <QDialogButtonBox>
#include <QDropEvent>
#include <QFileDialog>
#include <QFontDialog>
#include <QIcon>
#include <QInputDialog>
#include <QLabel>
#include <QLayout>
#include <QLineEdit>
#include <QListWidget>
#include <QMessageBox>
#include <QMimeData>
#include <QPlainTextEdit>
#include <QProgressBar>
#include <QProgressDialog>
#include <QPushButton>
#include <QRadioButton>
#include <QRegularExpression>
#include <QSpinBox>
#include <QStackedWidget>
#include <QTabWidget>
#include <QTextBlock>
#include <QTextBrowser>
#include <QTextDocument>
#include <QTextEdit>
#include <QTreeView>
#include <QTreeWidget>
#include <QUrl>
#include <QWizard>

#include "Application.h"
#include "BuildConfig.h"
#include "polyhedron/Dialogs.h"
#include "ui/dialogs/BlockedModsDialog.h"
#include "ui/pages/instance/DataPackPage.h"
#include "ui/pages/instance/OtherLogsPage.h"
#include "ui/widgets/PageContainer.h"
#include "ui/widgets/VersionListView.h"
#include "ui/widgets/VersionSelectWidget.h"

namespace {
/// The most lines of a log that the interface gets.
constexpr int s_maxLines = 3000;
/// The most rows of a list. Folders can have any number of files.
constexpr int s_maxRows = 5000;

/// The text of a button, in which an ampersand marks the letter that presses it.
QString titleOf(QString text)
{
    return text.replace("&&", QChar(0)).remove('&').replace(QChar(0), '&').replace("...", "…").trimmed();
}

/// The title of a field, without what separates it from the field.
QString labelOf(const QString& text)
{
    auto title = titleOf(text);
    while (title.endsWith(':')) {
        title.chop(1);
    }
    return title;
}

QString plain(const QString& text)
{
    if (!Qt::mightBeRichText(text)) {
        return text;
    }
    QTextDocument document;
    document.setHtml(text);
    return document.toPlainText().trimmed();
}

bool isNamed(const QObject* object, const char* name)
{
    return object->inherits(name);
}

QImage imageOf(const QVariant& decoration, int side)
{
    if (decoration.canConvert<QIcon>() && decoration.typeId() == QMetaType::QIcon) {
        return decoration.value<QIcon>().pixmap(QSize(side, side), 1.0).toImage();
    }
    if (decoration.typeId() == QMetaType::QPixmap) {
        return decoration.value<QPixmap>().toImage();
    }
    if (decoration.typeId() == QMetaType::QImage) {
        return decoration.value<QImage>();
    }
    return {};
}

/// Skins are so small that they have to be made larger here to stay sharp.
QImage enlarged(const QImage& image, int factor)
{
    return image.isNull() ? image : image.scaled(image.size() * factor, Qt::KeepAspectRatio, Qt::FastTransformation);
}

QModelIndex indexAt(const QAbstractItemView* view, const QString& key)
{
    auto index = view->rootIndex();
    for (const auto& part : key.split('/')) {
        index = view->model() ? view->model()->index(part.toInt(), 0, index) : QModelIndex();
        if (!index.isValid()) {
            return {};
        }
    }
    return index;
}
}  // namespace

PolyhedronSheet::PolyhedronSheet(QDialog* dialog, PolyhedronDialogs* dialogs) : m_dialog(dialog), m_dialogs(dialogs) {}

bool PolyhedronSheet::canDescribe(const QDialog* dialog)
{
    return !qobject_cast<const QFileDialog*>(dialog) && !qobject_cast<const QColorDialog*>(dialog) &&
           !qobject_cast<const QFontDialog*>(dialog);
}

template <typename Widget>
Widget* PolyhedronSheet::find(const char* name) const
{
    return m_dialog->findChild<Widget*>(name);
}

QString PolyhedronSheet::add(QWidget* widget)
{
    // Some widgets have no name, and those of pages can have the same.
    auto id = QString("%1#%2").arg(widget->objectName()).arg(reinterpret_cast<quintptr>(widget), 0, 16);
    m_controls[id] = widget;
    return id;
}

QString PolyhedronSheet::add(QAction* action)
{
    auto id = QString("%1#%2").arg(action->objectName()).arg(reinterpret_cast<quintptr>(action), 0, 16);
    m_controls[id] = action;
    return id;
}

// ---- Elements

QJsonObject PolyhedronSheet::text(const QString& text, const QString& tone) const
{
    QTextDocument document;
    if (Qt::mightBeRichText(text)) {
        document.setHtml(text);
    } else {
        document.setPlainText(text);
    }
    return { { "kind", "text" }, { "tone", tone }, { "blocks", m_dialogs->describeText(&document) } };
}

QJsonObject PolyhedronSheet::document(QWidget* browser) const
{
    auto* edit = qobject_cast<QTextEdit*>(browser);
    return { { "kind", "document" }, { "blocks", edit ? m_dialogs->describeText(edit->document()) : QJsonArray() } };
}

QJsonObject PolyhedronSheet::field(QWidget* widget, const QString& title)
{
    QJsonObject element{ { "kind", "field" }, { "id", add(widget) }, { "title", labelOf(title) }, { "enabled", widget->isEnabled() } };
    if (auto* edit = qobject_cast<QLineEdit*>(widget)) {
        element["value"] = edit->text();
        element["placeholder"] = edit->placeholderText();
        element["secure"] = edit->echoMode() == QLineEdit::Password;
    } else if (auto* area = qobject_cast<QPlainTextEdit*>(widget)) {
        element["value"] = area->toPlainText();
        element["placeholder"] = area->placeholderText();
        element["multiline"] = true;
    } else if (auto* rich = qobject_cast<QTextEdit*>(widget)) {
        element["value"] = rich->toPlainText();
        element["placeholder"] = rich->placeholderText();
        element["multiline"] = true;
    }
    return element;
}

QJsonObject PolyhedronSheet::toggle(QAbstractButton* button, const QString& title, const QString& detail)
{
    return { { "kind", "toggle" },
             { "id", add(button) },
             { "title", title.isEmpty() ? labelOf(button->text()) : title },
             { "detail", detail },
             { "on", button->isChecked() },
             { "enabled", button->isEnabled() } };
}

QJsonObject PolyhedronSheet::choice(QComboBox* box, const QString& title)
{
    QJsonArray options;
    for (int index = 0; index < box->count(); index++) {
        options.append(titleOf(box->itemText(index)));
    }
    QJsonObject element{ { "kind", box->isEditable() ? "combo" : "choice" },
                         { "id", add(box) },
                         { "title", labelOf(title) },
                         { "options", options },
                         { "selected", box->currentIndex() },
                         { "enabled", box->isEnabled() } };
    if (box->isEditable()) {
        element["value"] = box->currentText();
        element["placeholder"] = box->lineEdit()->placeholderText();
    }
    return element;
}

QJsonObject PolyhedronSheet::radios(const QList<QRadioButton*>& buttons, const QString& title)
{
    QJsonArray options;
    QList<QPointer<QRadioButton>> known;
    int selected = -1;
    for (auto* button : buttons) {
        if (button->isChecked()) {
            selected = static_cast<int>(known.size());
        }
        known.append(button);
        options.append(labelOf(button->text()));
    }
    if (known.isEmpty()) {
        return {};
    }
    auto id = add(buttons.first());
    m_radios[id] = known;
    return { { "kind", "segments" },
             { "id", id },
             { "title", title },
             { "options", options },
             { "selected", selected },
             { "enabled", buttons.first()->isEnabled() } };
}

QJsonObject PolyhedronSheet::number(QSpinBox* box, const QString& title)
{
    return { { "kind", "number" },
             { "id", add(box) },
             { "title", labelOf(title) },
             { "number", box->value() },
             { "least", box->minimum() },
             { "most", box->maximum() },
             { "step", box->singleStep() },
             { "unit", box->suffix().trimmed() },
             { "enabled", box->isEnabled() } };
}

QJsonObject PolyhedronSheet::list(QAbstractItemView* view, Style style, Columns columns)
{
    QJsonArray rows;
    if (view->model()) {
        addRows(rows, view, view->rootIndex(), {}, 0, style, columns);
    }
    return { { "kind", style == Style::Grid ? "grid" : "list" }, { "id", add(view) }, { "rows", rows }, { "enabled", view->isEnabled() } };
}

void PolyhedronSheet::addRows(QJsonArray& rows,
                              QAbstractItemView* view,
                              const QModelIndex& parent,
                              const QString& path,
                              int depth,
                              Style style,
                              Columns columns)
{
    auto* model = view->model();
    // Views only do this for what they draw.
    if (model->canFetchMore(parent)) {
        model->fetchMore(parent);
    }
    auto* tree = qobject_cast<QTreeView*>(view);
    for (int row = 0; row < model->rowCount(parent) && rows.size() < s_maxRows; row++) {
        auto index = model->index(row, 0, parent);
        auto name = index.siblingAtColumn(columns.name);
        auto key = path.isEmpty() ? QString::number(row) : QString("%1/%2").arg(path).arg(row);
        QJsonObject item{ { "key", key },
                          { "title", plain(name.data(Qt::DisplayRole).toString()) },
                          { "selected", view->selectionModel() && view->selectionModel()->isSelected(index) },
                          { "enabled", bool(name.flags() & Qt::ItemIsEnabled) } };
        if (columns.detail >= 0) {
            const auto detail = plain(index.siblingAtColumn(columns.detail).data(Qt::DisplayRole).toString());
            // Folders have no size.
            item["detail"] = detail == "--" ? QString() : detail;
        }
        if (columns.check >= 0) {
            item["check"] = index.siblingAtColumn(columns.check).data(Qt::CheckStateRole).toInt();
        }
        if (style == Style::Tree) {
            const bool isFolder = model->hasChildren(index);
            item["depth"] = depth;
            item["folder"] = isFolder;
            item["open"] = isFolder && tree && tree->isExpanded(index);
        } else if (!view->inherits("VersionListView")) {
            // Versions only have a star there, or an empty picture to make up for it.
            auto decoration = name.data(Qt::DecorationRole);
            if (decoration.typeId() == QMetaType::QIcon) {
                item["icon"] = m_dialogs->savePicture(decoration.value<QIcon>());
            } else if (auto image = imageOf(decoration, 96); !image.isNull()) {
                item["icon"] = m_dialogs->savePicture(image);
            }
        }
        rows.append(item);
        if (item["open"].toBool()) {
            addRows(rows, view, index, key, depth + 1, style, columns);
        }
    }
}

QJsonObject PolyhedronSheet::picture(const QImage& image, int width, int height) const
{
    return { { "kind", "picture" }, { "path", m_dialogs->savePicture(image) }, { "width", width }, { "height", height } };
}

QJsonObject PolyhedronSheet::identity(QWidget* iconButton, QLineEdit* name)
{
    auto element = field(name, QObject::tr("Name"));
    element["kind"] = "identity";
    if (auto* button = qobject_cast<QAbstractButton*>(iconButton)) {
        element["press"] = add(button);
        element["path"] = m_dialogs->savePicture(button->icon());
    }
    return element;
}

QJsonObject PolyhedronSheet::card(const QJsonArray& elements, const QString& title)
{
    return { { "kind", "card" }, { "title", title }, { "elements", elements } };
}

QJsonObject PolyhedronSheet::folded(const QString& title, const QJsonArray& elements)
{
    return { { "kind", "folded" }, { "title", title }, { "elements", elements } };
}

QJsonObject PolyhedronSheet::columns(const QJsonArray& left, const QJsonArray& right, int leftWidth)
{
    return { { "kind", "columns" }, { "elements", left }, { "right", right }, { "width", leftWidth } };
}

void PolyhedronSheet::button(QAbstractButton* button, const QString& role, const QString& title)
{
    if (button && !button->isHidden()) {
        m_buttons.append(QJsonObject{ { "id", add(button) },
                                      { "title", title.isEmpty() ? titleOf(button->text()) : title },
                                      { "role", role },
                                      { "enabled", button->isEnabled() } });
    }
}

void PolyhedronSheet::buttonBox(const QString& accept)
{
    auto* box = m_dialog->findChild<QDialogButtonBox*>();
    if (!box) {
        return;
    }
    QList<QAbstractButton*> last;
    for (auto* item : box->buttons()) {
        switch (box->buttonRole(item)) {
            case QDialogButtonBox::AcceptRole:
            case QDialogButtonBox::YesRole:
            case QDialogButtonBox::ApplyRole:
                last.append(item);
                break;
            case QDialogButtonBox::RejectRole:
            case QDialogButtonBox::NoRole:
                last.prepend(item);
                break;
            default:
                button(item, "side");
        }
    }
    for (auto* item : last) {
        auto role = box->buttonRole(item);
        const bool isCancel = role == QDialogButtonBox::RejectRole || role == QDialogButtonBox::NoRole;
        button(item, isCancel ? "cancel" : "default", isCancel ? QString() : accept);
    }
}

// ---- Dialogs

QJsonObject PolyhedronSheet::describe()
{
    m_controls.clear();
    m_radios.clear();
    m_elements = {};
    m_buttons = {};
    m_symbol.clear();
    m_size = "form";
    m_takesFiles = false;
    m_title = titleOf(m_dialog->windowTitle());

    if (auto* message = qobject_cast<QMessageBox*>(m_dialog.data())) {
        describeMessage(message);
    } else if (auto* input = qobject_cast<QInputDialog*>(m_dialog.data())) {
        m_size = "alert";
        if (input->inputMode() == QInputDialog::TextInput) {
            m_elements.append(text(input->labelText()));
            if (auto* box = input->findChild<QComboBox*>(); box && !box->isHidden()) {
                m_elements.append(choice(box, {}));
            } else if (auto* edit = input->findChild<QLineEdit*>()) {
                m_elements.append(field(edit, {}));
            }
            buttonBox();
        } else {
            describeAnything(input);
        }
    } else if (auto* progress = qobject_cast<QProgressDialog*>(m_dialog.data())) {
        m_size = "alert";
        if (m_title.isEmpty()) {
            m_title = QObject::tr("Please wait…");
        }
        const auto total = progress->maximum() - progress->minimum();
        m_elements.append(QJsonObject{ { "kind", "progress" },
                                       { "title", progress->labelText() },
                                       { "progress", total > 0 ? static_cast<double>(progress->value()) / total : -1.0 } });
        for (auto* item : progress->findChildren<QPushButton*>()) {
            button(item, "cancel");
        }
    } else if (auto* wizard = qobject_cast<QWizard*>(m_dialog.data())) {
        describeWizard(wizard);
    } else if (auto* log = m_dialog->findChild<OtherLogsPage*>()) {
        describeLog(log);
    } else if (auto* packs = m_dialog->findChild<DataPackPage*>()) {
        describePacks(packs);
    } else if (isNamed(m_dialog, "IconPickerDialog")) {
        m_title = QObject::tr("Choose an icon");
        m_size = "wide";
        m_takesFiles = true;
        for (auto* edit : m_dialog->findChildren<QLineEdit*>(Qt::FindDirectChildrenOnly)) {
            auto search = field(edit, {});
            search["kind"] = "search";
            search["placeholder"] = QObject::tr("Search icons");
            m_elements.append(search);
        }
        m_elements.append(list(find<QAbstractItemView>("iconView"), Style::Grid, {}));
        buttonBox(QObject::tr("Use Icon"));
    } else if (isNamed(m_dialog, "CopyInstanceDialog")) {
        m_title = QObject::tr("Duplicate instance");
        m_elements.append(identity(find<QWidget>("iconButton"), find<QLineEdit>("instNameTextBox")));
        m_elements.append(card({ choice(find<QComboBox>("groupBox"), QObject::tr("Group")) }));
        QJsonArray copied;
        for (const auto* name : { "copySavesCheckbox", "copyModsCheckbox", "copyResPacksCheckbox", "copyShaderPacksCheckbox",
                                  "copyGameOptionsCheckbox", "copyServersCheckbox", "copyScreenshotsCheckbox", "keepPlaytimeCheckbox" }) {
            auto* box = find<QCheckBox>(name);
            auto title = titleOf(box->text());
            // The heading already says what happens to them.
            title.remove(QRegularExpression("^(Copy|Keep) "));
            copied.append(toggle(box, title.left(1).toUpper() + title.mid(1)));
        }
        m_elements.append(QJsonObject{ { "kind", "checks" },
                                       { "title", QObject::tr("What to copy") },
                                       { "elements", copied },
                                       { "all", toggle(find<QCheckBox>("selectAllCheckbox")) } });
        m_elements.append(folded(QObject::tr("Save space with links"),
                                 { toggle(find<QCheckBox>("useCloneCheckbox"), {}, plain(find<QLabel>("cloneSupportedLabel")->text())),
                                   toggle(find<QCheckBox>("symbolicLinksCheckbox"), {}, QObject::tr("Both instances share the same files.")),
                                   toggle(find<QCheckBox>("hardLinksCheckbox")), toggle(find<QCheckBox>("recursiveLinkCheckbox")),
                                   toggle(find<QCheckBox>("dontLinkSavesCheckbox")) }));
        buttonBox(QObject::tr("Duplicate"));
    } else if (isNamed(m_dialog, "ExportInstanceDialog")) {
        m_size = "wide";
        m_elements.append(text(QObject::tr("Choose which files to put into the export."), "secondary"));
        m_elements.append(list(find<QAbstractItemView>("treeView"), Style::Tree, { 0, 1, 0 }));
        buttonBox(QObject::tr("Export…"));
    } else if (isNamed(m_dialog, "ExportPackDialog")) {
        m_size = "wide";
        QJsonArray facts;
        for (const auto& [name, title] : { std::pair{ "name", QObject::tr("Name") }, std::pair{ "version", QObject::tr("Version") },
                                           std::pair{ "author", QObject::tr("Author") } }) {
            if (auto* edit = find<QLineEdit>(name); !edit->isHidden()) {
                facts.append(field(edit, title));
            }
        }
        if (auto* summary = find<QPlainTextEdit>("summary"); !summary->isHidden()) {
            facts.append(field(summary, QObject::tr("Summary")));
        }
        if (!find<QWidget>("recommendedMemoryWidget")->isHidden()) {
            facts.append(toggle(find<QCheckBox>("recommendedMemoryCheckBox"), QObject::tr("Recommend an amount of memory")));
            if (find<QCheckBox>("recommendedMemoryCheckBox")->isChecked()) {
                facts.append(number(find<QSpinBox>("recommendedMemory"), QObject::tr("Memory")));
            }
        }
        facts.append(toggle(find<QCheckBox>("optionalFiles")));
        m_elements.append(card(facts));
        m_elements.append(list(find<QAbstractItemView>("files"), Style::Tree, { 0, 1, 0 }));
        buttonBox(QObject::tr("Export…"));
    } else if (isNamed(m_dialog, "CreateShortcutDialog")) {
        m_title = QObject::tr("Create a shortcut");
        m_elements.append(identity(find<QWidget>("iconButton"), find<QLineEdit>("instNameTextBox")));
        m_elements.append(card({ choice(find<QComboBox>("saveTargetSelectionBox"), QObject::tr("Save to")) }));
        auto* account = find<QCheckBox>("overrideAccountCheckbox");
        QJsonArray accounts{ toggle(account, QObject::tr("Use a specific account")) };
        if (account->isChecked()) {
            accounts.append(choice(find<QComboBox>("accountSelectionBox"), QObject::tr("Account")));
        }
        m_elements.append(card(accounts));
        auto* target = find<QCheckBox>("targetCheckbox");
        QJsonArray targets{ toggle(target, QObject::tr("Join a world or server")) };
        if (target->isChecked()) {
            auto* world = find<QRadioButton>("worldTarget");
            if (auto* server = find<QRadioButton>("serverTarget"); !world->isChecked() && !server->isChecked()) {
                // Prism leaves this open, but shows it as if there was a choice.
                (world->isHidden() || !world->isEnabled() ? server : world)->click();
            }
            if (!world->isHidden()) {
                targets.append(radios({ world, find<QRadioButton>("serverTarget") }, QObject::tr("Join")));
            }
            if (world->isChecked()) {
                targets.append(choice(find<QComboBox>("worldSelectionBox"), QObject::tr("World")));
            } else {
                targets.append(field(find<QLineEdit>("serverAddressBox"), QObject::tr("Server address")));
            }
        }
        m_elements.append(card(targets));
        m_elements.append(
            text(QObject::tr("If you move the shortcut, it stays when the instance is deleted, and you have to delete it yourself."), "note"));
        buttonBox(QObject::tr("Create"));
    } else if (isNamed(m_dialog, "ExportToModListDialog")) {
        m_title = QObject::tr("Export a list of mods");
        m_size = "wide";
        QJsonArray options{ choice(find<QComboBox>("formatComboBox"), QObject::tr("Format")) };
        // Prism shows one of these, depending on the format.
        auto* infos = find<QWidget>("optionsGroup");
        auto* pattern = find<QWidget>("templateGroup");
        const bool isCustom = find<QComboBox>("formatComboBox")->currentIndex() == 5;
        if (isCustom && pattern) {
            options.append(field(find<QTextEdit>("templateText"), QObject::tr("Template")));
        }
        m_elements.append(card(options));
        QJsonArray parts;
        for (const auto* name : { "versionCheckBox", "authorsCheckBox", "urlCheckBox", "filenameCheckBox" }) {
            auto* box = find<QCheckBox>(name);
            if (!isCustom && infos && box->isVisibleTo(m_dialog)) {
                parts.append(toggle(box));
            }
        }
        if (!parts.isEmpty()) {
            m_elements.append(QJsonObject{ { "kind", "checks" }, { "title", QObject::tr("Include") }, { "elements", parts } });
        }
        if (isCustom) {
            QJsonArray inserted;
            for (const auto* name : { "versionButton", "authorsButton", "urlButton", "filenameButton" }) {
                auto* item = find<QPushButton>(name);
                inserted.append(QJsonObject{ { "id", add(item) }, { "title", titleOf(item->text()) }, { "enabled", item->isEnabled() } });
            }
            m_elements.append(QJsonObject{ { "kind", "actions" }, { "title", QObject::tr("Insert") }, { "buttons", inserted } });
        }
        m_elements.append(QJsonObject{ { "kind", "log" }, { "value", find<QPlainTextEdit>("finalText")->toPlainText() } });
        m_elements.append(text(find<QLabel>("warningLabel")->text(), "note"));
        button(find<QPushButton>("copyButton"), "side");
        buttonBox(QObject::tr("Save…"));
    } else if (isNamed(m_dialog, "ImportResourceDialog")) {
        m_title = QObject::tr("Choose an instance");
        m_size = "wide";
        m_elements.append(text(find<QLabel>("label")->text()));
        m_elements.append(text(find<QLabel>("label_file_path")->text(), "note"));
        m_elements.append(list(find<QAbstractItemView>("instanceView"), Style::Grid, {}));
        buttonBox(QObject::tr("Import"));
    } else if (isNamed(m_dialog, "ChooseProviderDialog")) {
        m_elements.append(text(find<QLabel>("explanationLabel")->text()));
        m_elements.append(card({ radios(m_dialog->findChildren<QRadioButton*>(), QObject::tr("Provider")),
                                 toggle(find<QCheckBox>("tryOthersCheckbox"), QObject::tr("Try the other one if this one fails")) }));
        for (const auto& [name, role] : { std::pair{ "skipAllButton", "side" }, std::pair{ "skipOneButton", "cancel" },
                                          std::pair{ "confirmAllButton", "" }, std::pair{ "confirmOneButton", "default" } }) {
            button(find<QPushButton>(name), role);
        }
    } else if (isNamed(m_dialog, "ScrollMessageBox")) {
        m_size = "wide";
        m_elements.append(text(find<QLabel>("label")->text()));
        m_elements.append(document(find<QTextBrowser>("textBrowser")));
        if (auto* option = find<QCheckBox>("optionCheckBox"); !option->isHidden()) {
            m_elements.append(card({ toggle(option) }));
        }
        buttonBox();
    } else if (isNamed(m_dialog, "NewComponentDialog")) {
        m_title = QObject::tr("Add an empty component");
        m_elements.append(card({ field(find<QLineEdit>("nameTextBox"), QObject::tr("Name")), field(find<QLineEdit>("uidTextBox"), QObject::tr("ID")) }));
        buttonBox(QObject::tr("Add"));
    } else if (auto* blocked = qobject_cast<BlockedModsDialog*>(m_dialog.data())) {
        m_size = "wide";
        m_takesFiles = true;
        m_elements.append(text(find<QLabel>("labelDescription")->text()));
        QJsonArray rows;
        for (const auto& mod : blocked->mods()) {
            rows.append(QJsonObject{ { "key", QString::number(rows.size()) },
                                     { "title", mod.name },
                                     { "detail", mod.matched ? QObject::tr("Found at %1").arg(mod.localPath) : QObject::tr("Not found yet") },
                                     { "done", mod.matched },
                                     { "link", mod.matched ? QString() : mod.websiteUrl },
                                     { "enabled", true } });
        }
        m_elements.append(QJsonObject{ { "kind", "list" }, { "id", "blocked" }, { "rows", rows }, { "enabled", true } });
        auto folders = find<QTextBrowser>("textBrowserWatched")->toPlainText().split('\n', Qt::SkipEmptyParts);
        m_elements.append(text(QObject::tr("Download them in your browser, or drop the files here. Polyhedron looks for them in %1.")
                                   .arg(folders.isEmpty() ? QObject::tr("no folder") : folders.mid(0, 3).join(", ")),
                               "note"));
        button(find<QPushButton>("downloadFolderButton"), "side", QObject::tr("Add Folder…"));
        button(find<QPushButton>("openMissingButton"), "side", QObject::tr("Open All Pages"));
        buttonBox();
    } else if (isNamed(m_dialog, "MSALoginDialog")) {
        describeLogin();
    } else if (isNamed(m_dialog, "ChooseOfflineNameDialog")) {
        m_title = QObject::tr("Choose a name");
        m_elements.append(text(find<QLabel>("label")->text()));
        m_elements.append(field(find<QLineEdit>("usernameTextBox"), {}));
        m_elements.append(card({ toggle(find<QCheckBox>("allowInvalidUsernames"), QObject::tr("Allow any name"),
                                        QObject::tr("Servers may refuse names that aren't 3 to 16 letters, digits and underscores.")) }));
        buttonBox();
    } else if (isNamed(m_dialog, "ProfileSelectDialog")) {
        m_title = QObject::tr("Choose an account");
        if (auto* label = find<QLabel>("msgLabel"); !label->isHidden()) {
            m_elements.append(text(label->text()));
        }
        m_elements.append(list(find<QAbstractItemView>("view"), Style::Rows, { 0, 1, -1 }));
        QJsonArray defaults;
        for (const auto& [name, title] : { std::pair{ "globalDefaultCheck", QObject::tr("Always use this account") },
                                           std::pair{ "instDefaultCheck", QObject::tr("Always use it for this instance") } }) {
            if (auto* box = find<QCheckBox>(name); !box->isHidden()) {
                defaults.append(toggle(box, title));
            }
        }
        if (!defaults.isEmpty()) {
            m_elements.append(card(defaults));
        }
        buttonBox(QObject::tr("Use Account"));
    } else if (isNamed(m_dialog, "ProfileSetupDialog")) {
        m_title = QObject::tr("Choose your Minecraft name");
        m_elements.append(text(find<QLabel>("descriptionLabel")->text()));
        m_elements.append(field(find<QLineEdit>("nameEdit"), {}));
        if (auto* error = find<QLabel>("errorLabel"); !error->isHidden()) {
            m_elements.append(text(error->text(), "error"));
        }
        buttonBox(QObject::tr("Use Name"));
    } else if (isNamed(m_dialog, "AboutDialog")) {
        m_size = "wide";
        // Pictures are remembered by their icon, so this has to be the same one every time.
        static const QIcon s_logo(":/polyhedron/icon.svg");
        m_elements.append(QJsonObject{ { "kind", "header" },
                                       { "path", m_dialogs->savePicture(s_logo) },
                                       { "title", find<QLabel>("title")->text() },
                                       { "detail", qEnvironmentVariable("POLYHEDRON_VERSION") } });
        auto* tabs = find<QTabWidget>("tabWidget");
        QJsonArray names;
        for (int index = 0; index < tabs->count(); index++) {
            names.append(titleOf(tabs->tabText(index)));
        }
        m_elements.append(QJsonObject{ { "kind", "segments" },
                                       { "id", add(tabs) },
                                       { "options", names },
                                       { "selected", tabs->currentIndex() },
                                       { "enabled", true } });
        if (tabs->currentIndex() == 0) {
            for (const auto* name : { "aboutLabel", "urlLabel" }) {
                m_elements.append(text(find<QLabel>(name)->text()));
            }
            QStringList facts;
            for (const auto* name : { "copyLabel", "platformLabel", "buildDateLabel", "commitLabel", "channelLabel" }) {
                if (auto* label = find<QLabel>(name); !label->isHidden()) {
                    facts.append(plain(label->text()).toHtmlEscaped().replace('\n', "<br>"));
                }
            }
            facts.append(QObject::tr("Based on Prism Launcher %1").arg(find<QLabel>("versionLabel")->text().toHtmlEscaped()));
            m_elements.append(text("<p>" + facts.join("<br>") + "</p>", "note"));
        } else {
            m_elements.append(document(find<QTextEdit>(tabs->currentIndex() == 1 ? "creditsText" : "licenseText")));
        }
        button(find<QPushButton>("aboutQt"), "side");
        button(find<QPushButton>("aboutHavasu"), "side");
        button(find<QPushButton>("closeButton"), "default", QObject::tr("Done"));
    } else if (isNamed(m_dialog, "NewsDialog")) {
        m_size = "news";
        m_elements.append(columns({ list(find<QAbstractItemView>("articleListWidget"), Style::Rows, {}) },
                                  { text(find<QLabel>("articleTitleLabel")->text(), "heading"),
                                    document(find<QTextEdit>("currentArticleContentBrowser")) },
                                  240));
        button(find<QPushButton>("closeButton"), "default", QObject::tr("Done"));
    } else if (isNamed(m_dialog, "NetworkJobFailedDialog")) {
        m_title = QObject::tr("Some downloads failed");
        m_symbol = "warning";
        m_size = "wide";
        m_elements.append(text(find<QLabel>("failLabel")->text() + "\n" + find<QLabel>("requestCountLabel")->text()));
        m_elements.append(list(find<QTreeWidget>("detailsTable"), Style::Rows, { 0, 1, -1 }));
        buttonBox();
    } else if (isNamed(m_dialog, "SkinManageDialog")) {
        describeSkins();
    } else if (isNamed(m_dialog, "Java::InstallDialog")) {
        m_title = QObject::tr("Download Java");
        m_size = "large";
        auto* container = m_dialog->findChild<PageContainer*>();
        QJsonArray names;
        int selected = -1;
        for (auto* page : container->getPages()) {
            if (page == container->selectedPage()) {
                selected = static_cast<int>(names.size());
            }
            names.append(page->displayName());
        }
        m_elements.append(QJsonObject{ { "kind", "segments" }, { "id", add(container) }, { "options", names }, { "selected", selected }, { "enabled", true } });
        auto lists = dynamic_cast<QWidget*>(container->selectedPage())->findChildren<VersionSelectWidget*>();
        m_elements.append(columns({ list(lists.value(0)->view(), Style::Rows, {}) }, { list(lists.value(1)->view(), Style::Rows, { 0, 1, -1 }) }, 190));
        m_elements.append(card({ toggle(m_dialog->findChild<QCheckBox*>(), QObject::tr("Only recommended versions")) }));
        for (auto* item : m_dialog->findChildren<QPushButton*>()) {
            if (!qobject_cast<QDialogButtonBox*>(item->parentWidget()) && item->isVisibleTo(m_dialog) && !item->text().isEmpty()) {
                button(item, "side");
            }
        }
        buttonBox(QObject::tr("Download"));
    } else if (isNamed(m_dialog, "OptionalModDialog")) {
        m_title = QObject::tr("Choose optional mods");
        m_size = "wide";
        m_elements.append(text(find<QLabel>("label")->text(), "secondary"));
        m_elements.append(list(find<QListWidget>("list"), Style::Rows, { 0, -1, 0 }));
        button(find<QPushButton>("selectAllButton"), "side");
        button(find<QPushButton>("clearAllButton"), "side");
        buttonBox(QObject::tr("Continue"));
    } else if (isNamed(m_dialog, "AtlOptionalModDialog")) {
        m_title = QObject::tr("Choose optional mods");
        m_size = "wide";
        m_elements.append(list(find<QTreeView>("treeView"), Style::Rows, { 1, 2, 0 }));
        button(find<QPushButton>("shareCodeButton"), "side", QObject::tr("Share Code…"));
        button(find<QPushButton>("selectRecommendedButton"), "side", QObject::tr("Recommended"));
        button(find<QPushButton>("clearAllButton"), "side", QObject::tr("None"));
        button(find<QPushButton>("installButton"), "default");
    } else {
        describeAnything(m_dialog);
    }
    return { { "title", m_title },         { "size", m_size },       { "symbol", m_symbol },
             { "takes_files", m_takesFiles }, { "elements", m_elements }, { "buttons", m_buttons },
             { "seq", m_done } };
}

void PolyhedronSheet::describeMessage(QMessageBox* box)
{
    m_size = "alert";
    switch (box->icon()) {
        case QMessageBox::Warning:
            m_symbol = "warning";
            break;
        case QMessageBox::Critical:
            m_symbol = "error";
            break;
        case QMessageBox::Question:
            m_symbol = "question";
            break;
        default:
            m_symbol = "info";
    }
    if (m_title.isEmpty()) {
        m_title = titleOf(box->property("title").toString());
    }
    // The symbol says as much.
    static const QStringList s_empty{ QObject::tr("Error"), QObject::tr("Error!"), QObject::tr("Warning"), QObject::tr("Question") };
    if (s_empty.contains(m_title)) {
        m_title.clear();
    }
    auto message = box->text();
    if (m_title.isEmpty()) {
        // Without one, a short message or its first sentence says what it is about.
        const auto whole = plain(message);
        const auto end = whole.indexOf(QRegularExpression("[.!?:](\\s|$)|\n"));
        const auto first = end < 0 ? whole : whole.left(end + 1).trimmed();
        if (first.size() <= 90 && !Qt::mightBeRichText(message)) {
            m_title = first.endsWith('.') || first.endsWith(':') ? first.chopped(1) : first;
            message = whole.mid(first.size()).trimmed();
        } else {
            m_title = box->icon() == QMessageBox::Critical ? QObject::tr("Something went wrong") : BuildConfig.LAUNCHER_DISPLAYNAME;
        }
    }
    if (!message.isEmpty()) {
        m_elements.append(text(message));
    }
    if (!box->informativeText().isEmpty()) {
        m_elements.append(text(box->informativeText(), "secondary"));
    }
    if (!box->detailedText().isEmpty()) {
        m_elements.append(QJsonObject{ { "kind", "log" }, { "value", box->detailedText() } });
    }
    if (auto* option = box->checkBox()) {
        m_elements.append(card({ toggle(option) }));
    }
    // Prism makes "No" the default for what can't be undone.
    auto* preferred = box->defaultButton();
    const bool isRisky = box->icon() == QMessageBox::Warning && preferred &&
                         (box->buttonRole(preferred) == QMessageBox::NoRole || box->buttonRole(preferred) == QMessageBox::RejectRole);
    QList<QAbstractButton*> refusing;
    QList<QAbstractButton*> agreeing;
    for (auto* item : box->buttons()) {
        // This only unfolds the details, which are always there.
        if (box->buttonRole(item) == QMessageBox::ActionRole && !box->detailedText().isEmpty() && box->standardButton(item) == QMessageBox::NoButton) {
            continue;
        }
        switch (box->buttonRole(item)) {
            case QMessageBox::RejectRole:
            case QMessageBox::NoRole:
                refusing.append(item);
                break;
            case QMessageBox::HelpRole:
                button(item, "side");
                break;
            default:
                agreeing.append(item);
        }
    }
    const bool isOnly = agreeing.size() + refusing.size() == 1;
    for (auto* item : refusing) {
        button(item, isOnly ? "default" : "cancel");
    }
    for (auto* item : agreeing) {
        const bool isMain = preferred ? item == preferred : item == agreeing.last();
        const bool isDestructive = isRisky || box->buttonRole(item) == QMessageBox::DestructiveRole;
        button(item, isDestructive ? "destructive" : isOnly || isMain ? "default" : "");
    }
}

void PolyhedronSheet::describeLogin()
{
    m_title = QObject::tr("Add a Microsoft account");
    auto* browser = find<QStackedWidget>("stackedWidget2");
    auto* device = find<QStackedWidget>("stackedWidget");
    const bool hasFailed = device->currentIndex() == 0 && find<QLabel>("status")->text().contains("<font");
    if (hasFailed) {
        m_symbol = "error";
        m_elements.append(text(plain(find<QLabel>("status")->text())));
        buttonBox();
        return;
    }
    auto waiting = [this](const char* status) {
        auto title = plain(find<QLabel>(status)->text());
        m_elements.append(QJsonObject{ { "kind", "progress" }, { "title", title == "Status" ? QObject::tr("Please wait…") : title }, { "progress", -1 } });
    };
    if (browser->currentIndex() == 1) {
        m_elements.append(text(QObject::tr("Sign in with the account that owns Minecraft. Your browser opens, and this closes by itself once you are done."),
                               "secondary"));
        auto* login = find<QPushButton>("loginButton");
        m_elements.append(QJsonObject{ { "kind", "main-action" }, { "id", add(login) }, { "title", QObject::tr("Sign in with Microsoft") }, { "enabled", login->isEnabled() } });
    } else {
        waiting("status2");
    }
    if (device->currentIndex() == 1) {
        m_elements.append(QJsonObject{ { "kind", "separator" }, { "title", QObject::tr("or use another device") } });
        // The code is somewhere else than in Prism's own dialog.
        auto message = find<QLabel>("qrMessage")->text();
        message.replace("scan the QR and enter the above code if needed", "scan this, and enter the code if it asks for one");
        m_elements.append(QJsonObject{ { "kind", "code" },
                                       { "id", add(find<QPushButton>("copyCode")) },
                                       { "value", find<QLabel>("code")->text() },
                                       { "path", m_dialogs->savePicture(enlarged(find<QLabel>("qr")->pixmap().toImage(), 2)) },
                                       { "blocks", text(message)["blocks"] } });
    } else if (browser->currentIndex() == 1) {
        waiting("status");
    }
    buttonBox();
}

void PolyhedronSheet::describeSkins()
{
    m_title = QObject::tr("Skins");
    m_size = "large";
    m_takesFiles = true;
    auto* view = find<QAbstractItemView>("listView");
    auto skins = list(view, Style::Grid, {});
    QJsonArray preview;
    if (auto index = view->currentIndex(); index.isValid()) {
        // The front is on the left half.
        auto image = imageOf(index.data(Qt::DecorationRole), 36);
        auto front = image.width() == 36 ? image.copy(0, 1, 16, 34) : image;
        preview.append(picture(enlarged(front, 16), 96, 204));
    }
    auto rows = skins["rows"].toArray();
    for (int row = 0; row < rows.size(); row++) {
        auto item = rows[row].toObject();
        auto image = imageOf(view->model()->index(row, 0).data(Qt::DecorationRole), 36);
        if (image.width() == 36) {
            item["icon"] = m_dialogs->savePicture(enlarged(image.copy(0, 1, 16, 34).copy(-9, 0, 34, 34), 8));
        }
        rows[row] = item;
    }
    skins["rows"] = rows;
    preview.append(card({ radios({ find<QRadioButton>("steveBtn"), find<QRadioButton>("alexBtn") }, {}), choice(find<QComboBox>("capeCombo"), QObject::tr("Cape")) }));
    if (auto cape = find<QLabel>("capeImage")->pixmap(); !cape.isNull()) {
        preview.append(picture(cape.toImage(), 45, 72));
    }

    QJsonArray buttons;
    for (const auto& [name, title] :
         { std::pair{ "fileBtn", QObject::tr("Add File…") }, std::pair{ "openDirBtn", QObject::tr("Open Folder") } }) {
        buttons.append(QJsonObject{ { "id", add(find<QPushButton>(name)) }, { "title", title }, { "enabled", true } });
    }
    auto* remove = find<QAction>("action_Delete_Skin");
    buttons.append(QJsonObject{ { "id", add(remove) }, { "title", QObject::tr("Delete…") }, { "enabled", view->currentIndex().isValid() } });
    auto from = field(find<QLineEdit>("urlLine"), {});
    from["placeholder"] = QObject::tr("Name of a player, or address of a skin");
    QJsonArray sources;
    for (const auto& [name, title] : { std::pair{ "userBtn", QObject::tr("From Player") }, std::pair{ "urlBtn", QObject::tr("From Address") } }) {
        sources.append(QJsonObject{ { "id", add(find<QPushButton>(name)) }, { "title", title }, { "enabled", !from["value"].toString().isEmpty() } });
    }
    m_elements.append(columns(preview,
                              { skins, QJsonObject{ { "kind", "actions" }, { "buttons", buttons } }, from,
                                QJsonObject{ { "kind", "actions" }, { "buttons", sources } } },
                              190));
    button(find<QPushButton>("resetBtn"), "side");
    buttonBox(QObject::tr("Use Skin"));
}

void PolyhedronSheet::describeLog(QWidget* page)
{
    m_title = QObject::tr("Launcher log");
    m_size = "large";
    m_elements.append(card({ choice(page->findChild<QComboBox*>("selectLogBox"), QObject::tr("Log")) }));
    QStringList lines;
    if (auto* view = page->findChild<QPlainTextEdit*>("text")) {
        auto* document = view->document();
        auto block = document->findBlockByNumber(std::max(0, document->blockCount() - s_maxLines));
        for (; block.isValid(); block = block.next()) {
            lines.append(block.text());
        }
    }
    m_elements.append(QJsonObject{ { "kind", "log" }, { "value", lines.join('\n') }, { "follow", true } });
    for (const auto& [name, title] : { std::pair{ "btnCopy", QObject::tr("Copy") }, std::pair{ "btnPaste", QObject::tr("Upload…") },
                                       std::pair{ "btnReload", QObject::tr("Reload") }, std::pair{ "btnDelete", QObject::tr("Delete…") },
                                       std::pair{ "btnClean", QObject::tr("Delete All…") } }) {
        button(page->findChild<QPushButton*>(name), "side", title);
    }
    m_buttons.append(QJsonObject{ { "id", "close" }, { "title", QObject::tr("Done") }, { "role", "default" }, { "enabled", true } });
}

void PolyhedronSheet::describePacks(QWidget* page)
{
    m_size = "wide";
    m_takesFiles = true;
    auto search = field(page->findChild<QLineEdit*>("filterEdit"), {});
    search["kind"] = "search";
    m_elements.append(search);
    m_elements.append(list(page->findChild<QAbstractItemView*>("treeView"), Style::Rows, { 2, 3, 0 }));
    QJsonArray buttons;
    for (const auto& [name, title] : { std::pair{ "actionDownloadItem", QObject::tr("Download…") }, std::pair{ "actionAddItem", QObject::tr("Add Files…") },
                                       std::pair{ "actionUpdateItem", QObject::tr("Update") }, std::pair{ "actionChangeVersion", QObject::tr("Version…") },
                                       std::pair{ "actionRemoveItem", QObject::tr("Delete…") }, std::pair{ "actionViewFolder", QObject::tr("Folder") } }) {
        if (auto* action = page->findChild<QAction*>(name)) {
            buttons.append(QJsonObject{ { "id", add(action) }, { "title", title }, { "enabled", action->isEnabled() } });
        }
    }
    m_elements.append(QJsonObject{ { "kind", "actions" }, { "buttons", buttons } });
    m_buttons.append(QJsonObject{ { "id", "close" }, { "title", QObject::tr("Done") }, { "role", "default" }, { "enabled", true } });
}

void PolyhedronSheet::describeWizard(QWizard* wizard)
{
    m_size = "wide";
    auto* page = wizard->currentPage();
    if (!page) {
        return;
    }
    const auto pages = wizard->pageIds();
    m_elements.append(QJsonObject{ { "kind", "steps" }, { "number", static_cast<int>(pages.indexOf(wizard->currentId())) }, { "most", static_cast<int>(pages.size()) } });
    auto* first = page->findChild<QRadioButton*>("defaultSettingsRadioButton");
    auto* second = page->findChild<QRadioButton*>("previousSettingsRadioButton");
    if (isNamed(page, "LanguageWizardPage")) {
        m_title = QObject::tr("Choose your language");
        m_elements.append(list(page->findChild<QAbstractItemView*>("languageView"), Style::Rows, { 0, 1, -1 }));
        m_elements.append(card({ toggle(page->findChild<QCheckBox*>("formatCheckbox"), QObject::tr("Use the system's formats for dates and numbers")) }));
        m_elements.append(text(page->findChild<QLabel*>("helpUsLabel")->text(), "note"));
    } else if (isNamed(page, "JavaWizardPage")) {
        m_title = QObject::tr("Set up Java");
        m_elements.append(card({ number(page->findChild<QSpinBox*>("minMemSpinBox"), QObject::tr("Memory at the start")),
                                 number(page->findChild<QSpinBox*>("maxMemSpinBox"), QObject::tr("Most memory")) }));
        QJsonArray automatic{ toggle(page->findChild<QCheckBox*>("autodetectJavaCheckBox"), QObject::tr("Choose the right Java for each instance")) };
        if (auto* download = page->findChild<QCheckBox*>("autodownloadCheckBox")) {
            automatic.append(toggle(download, QObject::tr("Download Java when it is needed")));
        }
        m_elements.append(card(automatic));
        if (auto* path = page->findChild<QLineEdit*>("javaPathTextBox"); path && !path->isHidden()) {
            for (auto* view : page->findChildren<QAbstractItemView*>()) {
                if (isNamed(view, "VersionListView")) {
                    m_elements.append(list(view, Style::Rows, { 0, 2, -1 }));
                    break;
                }
            }
            m_elements.append(card({ field(path, QObject::tr("Java")) }));
            QJsonArray buttons;
            for (auto* item : page->findChildren<QPushButton*>()) {
                if (item->isVisibleTo(page) && !item->text().isEmpty()) {
                    buttons.append(QJsonObject{ { "id", add(item) }, { "title", titleOf(item->text()) }, { "enabled", item->isEnabled() } });
                }
            }
            m_elements.append(QJsonObject{ { "kind", "actions" }, { "buttons", buttons } });
        }
    } else if (isNamed(page, "AutoJavaWizardPage") && first && second) {
        m_title = QObject::tr("Download Java automatically?");
        m_elements.append(text(page->findChild<QLabel*>("label_2")->text()));
        m_elements.append(radios({ first, second }, {}));
    } else if (isNamed(page, "PasteWizardPage") && first && second) {
        m_title = QObject::tr("Where to upload logs");
        m_elements.append(text(page->findChild<QLabel*>("label")->text()));
        m_elements.append(radios({ first, second }, {}));
    } else if (isNamed(page, "LoginWizardPage")) {
        m_title = QObject::tr("Add your account");
        m_elements.append(text(page->findChild<QLabel*>("label_2")->text()));
        auto* login = page->findChild<QPushButton*>("pushButton");
        m_elements.append(QJsonObject{ { "kind", "main-action" }, { "id", add(login) }, { "title", QObject::tr("Add Microsoft Account…") }, { "enabled", login->isEnabled() } });
    } else {
        m_title = page->title();
        describeAnything(page);
        m_buttons = {};
    }
    if (wizard->button(QWizard::CustomButton1)->isVisibleTo(wizard)) {
        button(wizard->button(QWizard::CustomButton1), "side");
    }
    if (wizard->currentId() != pages.first()) {
        button(wizard->button(QWizard::BackButton), "", QObject::tr("Back"));
    }
    const bool isLast = wizard->currentId() == pages.last();
    button(wizard->button(isLast ? QWizard::FinishButton : QWizard::NextButton), "default", isLast ? QObject::tr("Finish") : QObject::tr("Continue"));
}

void PolyhedronSheet::describeAnything(const QWidget* parent)
{
    QString label;
    QList<QRadioButton*> options;
    auto flush = [&] {
        if (!label.isEmpty()) {
            m_elements.append(text(label));
            label.clear();
        }
    };
    for (auto* widget : parent->findChildren<QWidget*>()) {
        // Views and combo boxes have widgets of their own.
        auto* owner = widget->parentWidget();
        if (!widget->isVisibleTo(parent) || qobject_cast<QAbstractItemView*>(owner) || qobject_cast<QComboBox*>(owner) ||
            qobject_cast<QAbstractSpinBox*>(owner) || qobject_cast<QDialogButtonBox*>(owner) || qobject_cast<QLineEdit*>(owner)) {
            continue;
        }
        if (auto* title = qobject_cast<QLabel*>(widget)) {
            flush();
            label = title->text();
        } else if (auto* edit = qobject_cast<QLineEdit*>(widget)) {
            m_elements.append(card({ field(edit, plain(label)) }));
            label.clear();
        } else if (auto* box = qobject_cast<QComboBox*>(widget)) {
            m_elements.append(card({ choice(box, plain(label)) }));
            label.clear();
        } else if (auto* spin = qobject_cast<QSpinBox*>(widget)) {
            m_elements.append(card({ number(spin, plain(label)) }));
            label.clear();
        } else if (auto* check = qobject_cast<QCheckBox*>(widget)) {
            flush();
            m_elements.append(card({ toggle(check) }));
        } else if (auto* radio = qobject_cast<QRadioButton*>(widget)) {
            options.append(radio);
        } else if (auto* view = qobject_cast<QAbstractItemView*>(widget)) {
            flush();
            m_elements.append(list(view, Style::Rows, {}));
        } else if (auto* browser = qobject_cast<QTextEdit*>(widget)) {
            flush();
            m_elements.append(browser->isReadOnly() ? document(browser) : field(browser, {}));
        } else if (auto* area = qobject_cast<QPlainTextEdit*>(widget)) {
            flush();
            m_elements.append(area->isReadOnly() ? QJsonObject{ { "kind", "log" }, { "value", area->toPlainText() } } : field(area, {}));
        } else if (auto* item = qobject_cast<QPushButton*>(widget)) {
            button(item, "side");
        }
    }
    flush();
    if (!options.isEmpty()) {
        m_elements.append(radios(options, {}));
    }
    buttonBox();
    if (m_buttons.isEmpty()) {
        m_buttons.append(QJsonObject{ { "id", "close" }, { "title", QObject::tr("Close") }, { "role", "default" }, { "enabled", true } });
    }
}

// ---- Answers

void PolyhedronSheet::act(const QJsonObject& message)
{
    auto act = message["act"].toString();
    auto id = message["control"].toString();
    auto value = message["value"];
    m_done = message["seq"].toInteger(m_done);
    if (act == "cancel" || (act == "press" && id == "close")) {
        cancel();
        return;
    }
    if (act == "drop") {
        QMimeData data;
        QList<QUrl> urls;
        for (auto path : value.toArray()) {
            urls.append(QUrl::fromLocalFile(path.toString()));
        }
        data.setUrls(urls);
        for (const auto* name : { "iconView", "listView", "treeView" }) {
            if (auto* view = find<QAbstractItemView>(name); view && view->model()) {
                view->model()->dropMimeData(&data, Qt::CopyAction, -1, -1, {});
                return;
            }
        }
        QDropEvent event({}, Qt::CopyAction, &data, Qt::LeftButton, Qt::NoModifier);
        QCoreApplication::sendEvent(m_dialog, &event);
        return;
    }

    auto* control = m_controls.value(id).data();
    if (auto* action = qobject_cast<QAction*>(control)) {
        action->trigger();
        return;
    }
    auto* widget = qobject_cast<QWidget*>(control);
    if (!widget || !widget->isEnabled()) {
        return;
    }
    if (act == "press") {
        if (auto* button = qobject_cast<QAbstractButton*>(widget)) {
            button->click();
        }
    } else if (act == "row") {
        auto* view = qobject_cast<QAbstractItemView*>(widget);
        auto index = view ? indexAt(view, message["row"].toString()) : QModelIndex();
        if (!index.isValid()) {
            return;
        }
        // The list may have changed since it was drawn.
        const auto columns = view->model()->columnCount(index.parent());
        bool isSame = false;
        for (int column = 0; column < columns && !isSame; column++) {
            isSame = plain(index.siblingAtColumn(column).data().toString()) == message["title"].toString();
        }
        if (!isSame) {
            return;
        }
        auto what = value.toString();
        if (what == "check") {
            auto state = index.data(Qt::CheckStateRole).toInt() == Qt::Checked ? Qt::Unchecked : Qt::Checked;
            view->model()->setData(index, state, Qt::CheckStateRole);
        } else if (what == "unfold") {
            if (auto* tree = qobject_cast<QTreeView*>(view)) {
                tree->setExpanded(index, !tree->isExpanded(index));
            }
        } else {
            view->setCurrentIndex(index);
            if (what == "open") {
                emit view->doubleClicked(index);
            }
        }
    } else if (act == "set") {
        if (m_radios.contains(id)) {
            if (auto button = m_radios[id].value(value.toInt(-1))) {
                button->click();
            }
        } else if (auto* button = qobject_cast<QAbstractButton*>(widget)) {
            if (button->isChecked() != value.toBool()) {
                button->click();
            }
        } else if (auto* edit = qobject_cast<QLineEdit*>(widget)) {
            edit->setText(value.toString());
            // Unlike the user, this doesn't make it say so itself.
            emit edit->textEdited(edit->text());
        } else if (auto* area = qobject_cast<QPlainTextEdit*>(widget)) {
            area->setPlainText(value.toString());
        } else if (auto* rich = qobject_cast<QTextEdit*>(widget)) {
            rich->setPlainText(value.toString());
        } else if (auto* spin = qobject_cast<QSpinBox*>(widget)) {
            spin->setValue(value.toInt());
        } else if (auto* container = qobject_cast<PageContainer*>(widget)) {
            if (auto* page = container->getPages().value(value.toInt(-1))) {
                container->selectPage(page->id());
            }
        } else if (auto* tabs = qobject_cast<QTabWidget*>(widget)) {
            tabs->setCurrentIndex(value.toInt());
        } else if (auto* box = qobject_cast<QComboBox*>(widget)) {
            if (value.isString()) {
                box->setEditText(value.toString());
            } else {
                box->setCurrentIndex(value.toInt());
                emit box->activated(box->currentIndex());
            }
        }
    }
}

void PolyhedronSheet::cancel()
{
    if (auto* box = qobject_cast<QMessageBox*>(m_dialog.data())) {
        // This one doesn't always close on its own.
        const auto buttons = box->buttons();
        QAbstractButton* refusing = buttons.size() == 1 ? buttons.first() : box->escapeButton();
        for (auto role : { QMessageBox::RejectRole, QMessageBox::NoRole }) {
            for (auto* item : buttons) {
                if (!refusing && box->buttonRole(item) == role) {
                    refusing = item;
                }
            }
        }
        if (refusing) {
            refusing->click();
            return;
        }
    }
    // Some dialogs stop what they are doing when this button is pressed, but not when they close.
    if (auto* box = m_dialog->findChild<QDialogButtonBox*>(); box) {
        for (auto* item : box->buttons()) {
            if (box->buttonRole(item) == QDialogButtonBox::RejectRole && item->isEnabled()) {
                item->click();
                return;
            }
        }
    }
    m_dialog->close();
}
