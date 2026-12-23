// SPDX-License-Identifier: GPL-3.0-only
/*
 *  Polyhedron Launcher
 *
 *  This program is free software: you can redistribute it and/or modify
 *  it under the terms of the GNU General Public License as published by
 *  the Free Software Foundation, version 3.
 */

#include "polyhedron/Dialogs.h"

#include <QAbstractItemView>
#include <QAbstractTextDocumentLayout>
#include <QApplication>
#include <QCheckBox>
#include <QComboBox>
#include <QCryptographicHash>
#include <QDesktopServices>
#include <QDialog>
#include <QDialogButtonBox>
#include <QEventLoop>
#include <QGroupBox>
#include <QIcon>
#include <QImageReader>
#include <QJsonDocument>
#include <QLabel>
#include <QLineEdit>
#include <QProgressBar>
#include <QPushButton>
#include <QRadioButton>
#include <QTabWidget>
#include <QTextBlock>
#include <QTextBrowser>
#include <QTextDocument>
#include <QTextList>
#include <QToolButton>
#include <QTreeWidget>
#include <QWizard>

#include "Application.h"
#include "BaseVersionList.h"
#include "net/ApiDownload.h"
#include "net/NetJob.h"
#include "polyhedron/Bridge.h"
#include "polyhedron/Pages.h"
#include "polyhedron/Sheets.h"
#include "tasks/Task.h"
#include "ui/MainWindow.h"
#include "ui/dialogs/NewInstanceDialog.h"
#include "ui/dialogs/ResourceDownloadDialog.h"
#include "ui/pages/BasePage.h"
#include "ui/widgets/CheckComboBox.h"
#include "ui/widgets/ModFilterWidget.h"
#include "ui/widgets/PageContainer.h"
#include "ui/widgets/ProgressWidget.h"
#include "ui/widgets/ProjectItem.h"
#include "ui/widgets/VersionSelectWidget.h"

namespace {
/// How many projects the interface gets at once.
constexpr int s_batch = 40;
/// Few descriptions have more pictures, and those that do are mostly pictures.
constexpr int s_maxPictures = 80;

/// Whether a widget would be visible if the dialog was.
bool isShown(const QWidget* widget, const QWidget* ancestor)
{
    return widget && widget->isVisibleTo(ancestor);
}

/// The text of a button, in which an ampersand marks the letter that presses it.
QString titleOf(QString text)
{
    return text.replace("&&", QChar(0)).remove('&').replace(QChar(0), '&').replace("...", "…");
}

QPushButton* mainButton(const QWidget* parent)
{
    for (auto* box : parent->findChildren<QDialogButtonBox*>()) {
        if (auto* button = box->button(QDialogButtonBox::Ok); button && !box->isHidden()) {
            return button;
        }
    }
    return nullptr;
}

/// Prism shows the page to choose another version of a mod in the same dialog, without the list of projects.
bool isForOneProject(const QDialog* dialog)
{
    auto* container = dialog->findChild<PageContainer*>();
    auto* page = container ? dynamic_cast<QWidget*>(container->selectedPage()) : nullptr;
    auto* list = page ? page->findChild<QAbstractItemView*>("packView") : nullptr;
    return list && list->isHidden();
}

bool isBusy(const QWidget* page)
{
    for (auto* progress : page->findChildren<ProgressWidget*>()) {
        if (!progress->isHidden()) {
            return true;
        }
    }
    return false;
}

/// A list that is loaded again loses its selection, and the instance would be made without the mod loader.
void selectSomething(VersionSelectWidget* list)
{
    auto* progress = list ? list->findChild<QProgressBar*>("sneakyProgressBar") : nullptr;
    if (!progress || !progress->isHidden()) {
        return;
    }
    auto* view = list->view();
    if (view->model() && view->model()->rowCount() > 0 && !view->currentIndex().isValid()) {
        list->selectRecommended();
    }
}

QJsonObject describeVersionList(const VersionSelectWidget* list)
{
    QJsonArray versions;
    auto* view = const_cast<VersionSelectWidget*>(list)->view();
    auto* model = view->model();
    for (int row = 0; model && row < model->rowCount(); row++) {
        auto index = model->index(row, 0);
        versions.append(QJsonObject{ { "id", index.data(BaseVersionList::VersionIdRole).toString() },
                                     { "kind", index.data(BaseVersionList::TypeRole).toString() },
                                     { "recommended", index.data(BaseVersionList::RecommendedRole).toBool() },
                                     // Only versions of Java have these.
                                     { "path", index.data(BaseVersionList::PathRole).toString() },
                                     { "architecture", index.data(BaseVersionList::CPUArchitectureRole).toString() } });
    }
    auto* progress = list->findChild<QProgressBar*>("sneakyProgressBar");
    return { { "versions", versions },
             { "selected", view->currentIndex().isValid() ? view->currentIndex().row() : -1 },
             { "loading", progress && !progress->isHidden() } };
}

void chooseVersion(VersionSelectWidget* list, const QString& id)
{
    auto* view = list ? list->view() : nullptr;
    auto* model = view ? view->model() : nullptr;
    for (int row = 0; model && row < model->rowCount(); row++) {
        auto index = model->index(row, 0);
        if (index.data(BaseVersionList::VersionIdRole).toString() == id) {
            view->selectionModel()->setCurrentIndex(index, QItemSelectionModel::ClearAndSelect | QItemSelectionModel::Rows);
            return;
        }
    }
}

/// The list of a dialog that is about versions. With pages, it is the one of the page that is shown.
VersionSelectWidget* versionListOf(const QDialog* dialog)
{
    if (auto* container = dialog->findChild<PageContainer*>()) {
        return dynamic_cast<VersionSelectWidget*>(container->selectedPage());
    }
    return dialog->findChild<VersionSelectWidget*>();
}
}  // namespace

PolyhedronDialogs::PolyhedronDialogs(PolyhedronBridge* bridge) : QObject(bridge), m_bridge(bridge)
{
    // Not everything that Prism's widgets show has a signal for when it changes.
    m_timer.setInterval(150);
    connect(&m_timer, &QTimer::timeout, this, &PolyhedronDialogs::update);
    m_promptTimer.setInterval(80);
    connect(&m_promptTimer, &QTimer::timeout, this, &PolyhedronDialogs::sendPrompt);
    m_searchTimer.setInterval(350);
    m_searchTimer.setSingleShot(true);
    connect(&m_searchTimer, &QTimer::timeout, this, &PolyhedronDialogs::search);
}

PolyhedronDialogs* PolyhedronDialogs::instead(const QDialog* dialog)
{
    auto* bridge = APPLICATION->bridge();
    if (!bridge) {
        return nullptr;
    }
    auto* parent = dialog->parentWidget() ? dialog->parentWidget()->window() : nullptr;
    if (isOnScreen(QApplication::activeModalWidget()) || (parent && parent != bridge->window() && isOnScreen(parent))) {
        return nullptr;
    }
    return bridge->dialogs();
}

bool PolyhedronDialogs::isOnScreen(const QWidget* widget)
{
    return widget && widget->isVisible() && !widget->testAttribute(Qt::WA_DontShowOnScreen);
}

void PolyhedronDialogs::conceal(QDialog* dialog)
{
    if (PolyhedronSheet::canDescribe(dialog)) {
        dialog->setAttribute(Qt::WA_DontShowOnScreen);
    }
}

void PolyhedronDialogs::shown(QDialog* dialog)
{
    for (const auto& prompt : m_prompts) {
        if (prompt.dialog == dialog) {
            return;
        }
    }
    const int id = ++m_lastPrompt;
    // The setup also has a list of versions, among other things.
    Prompt prompt{ id, dialog, {}, {}, !qobject_cast<QWizard*>(dialog) && versionListOf(dialog) };
    prompt.key = dialog;
    if (!prompt.isChoice) {
        prompt.sheet = std::make_shared<PolyhedronSheet>(dialog, this);
    }
    prompt.pages = m_bridge->holdPages();
    m_prompts.append(prompt);
    connect(dialog, &QObject::destroyed, this, [this, id] { closePrompt(id); });
    m_promptTimer.start();
    // It is shown before everything is in it.
    QTimer::singleShot(0, this, &PolyhedronDialogs::sendPrompt);
}

bool PolyhedronDialogs::hidden(const QObject* dialog)
{
    for (const auto& prompt : m_prompts) {
        if (prompt.key == dialog) {
            closePrompt(prompt.id);
            return true;
        }
    }
    return false;
}

void PolyhedronDialogs::closePrompt(int id)
{
    for (int index = 0; index < m_prompts.size(); index++) {
        if (m_prompts[index].id == id) {
            const auto prompt = m_prompts.takeAt(index);
            m_bridge->send({ { "event", "prompt-closed" }, { "id", id } });
            if (m_prompts.isEmpty()) {
                m_promptTimer.stop();
            } else {
                m_prompts.last().lastState.clear();
                QTimer::singleShot(0, this, &PolyhedronDialogs::sendPrompt);
            }
            PolyhedronBridge::releasePages(prompt.pages);
            return;
        }
    }
}

// ---- Prompts

int PolyhedronDialogs::execProgress(QDialog* dialog, Task* task)
{
    return execPrompt(dialog, task);
}

int PolyhedronDialogs::execReview(QDialog* dialog)
{
    return execPrompt(dialog, nullptr);
}

int PolyhedronDialogs::execVersions(QDialog* dialog)
{
    return execPrompt(dialog, nullptr, true);
}

int PolyhedronDialogs::execPrompt(QDialog* dialog, Task* task, bool isChoice)
{
    QEventLoop loop;
    QPointer<QDialog> guard(dialog);
    dialog->setResult(QDialog::Rejected);
    connect(dialog, &QDialog::finished, &loop, &QEventLoop::quit);
    connect(dialog, &QObject::destroyed, &loop, &QEventLoop::quit);
    if (task) {
        // Prism only hides the dialog if the task was aborted.
        connect(task, &Task::finished, &loop, &QEventLoop::quit);
        connect(task, &QObject::destroyed, &loop, &QEventLoop::quit);
    }
    const int id = ++m_lastPrompt;
    m_prompts.append({ id, dialog, task, {}, isChoice, {}, nullptr, m_bridge->holdPages() });
    if (!task) {
        sendPrompt();
    }
    // A task that ends sooner than this isn't worth showing.
    m_promptTimer.start();
    loop.exec(QEventLoop::DialogExec);

    closePrompt(id);
    return guard ? guard->result() : QDialog::Rejected;
}

void PolyhedronDialogs::sendPrompt()
{
    if (m_prompts.isEmpty() || !m_prompts.last().dialog) {
        return;
    }
    // Describing one can't take long enough for another to open.
    auto& prompt = m_prompts.last();
    if (prompt.sheet) {
        const auto sheet = prompt.sheet;
        const auto described = sheet->describe();
        QJsonObject state{ { "event", "prompt" }, { "id", prompt.id }, { "title", described["title"] }, { "sheet", described } };
        auto serialized = QJsonDocument(state).toJson(QJsonDocument::Compact);
        if (serialized != prompt.lastState) {
            prompt.lastState = serialized;
            m_bridge->send(state);
        }
        return;
    }
    auto state = prompt.isChoice ? describeChoice(prompt) : prompt.task ? describeProgress(prompt) : describeReview(prompt);
    state["event"] = "prompt";
    state["id"] = prompt.id;
    state["title"] = titleOf(prompt.dialog->windowTitle());
    auto serialized = QJsonDocument(state).toJson(QJsonDocument::Compact);
    if (serialized != prompt.lastState) {
        prompt.lastState = serialized;
        m_bridge->send(state);
    }
}

QJsonObject PolyhedronDialogs::describeProgress(const Prompt& prompt) const
{
    auto* abort = prompt.dialog->findChild<QPushButton*>("skipButton");
    auto total = prompt.task->getTotalProgress();
    return { { "status", prompt.task->getStatus() },
             { "details", prompt.task->getDetails() },
             { "progress", total > 0 ? std::clamp(static_cast<double>(prompt.task->getProgress()) / static_cast<double>(total), 0.0, 1.0) : -1.0 },
             { "abort", abort && !abort->isHidden() ? titleOf(abort->text()) : QString() },
             { "can_abort", abort && abort->isEnabled() } };
}

QJsonObject PolyhedronDialogs::describeReview(const Prompt& prompt)
{
    QJsonArray items;
    auto* tree = prompt.dialog->findChild<QTreeWidget*>("modTreeWidget");
    for (int row = 0; tree && row < tree->topLevelItemCount(); row++) {
        auto* item = tree->topLevelItem(row);
        QJsonArray details;
        QJsonArray changes;
        for (int child = 0; child < item->childCount(); child++) {
            auto* detail = item->child(child);
            QStringList parts;
            for (int part = 0; part < detail->childCount(); part++) {
                if (auto* text = qobject_cast<QTextBrowser*>(tree->itemWidget(detail->child(part), 0))) {
                    changes = describeText(text->document());
                } else {
                    parts.append(detail->child(part)->text(0));
                }
            }
            if (changes.isEmpty() || !parts.isEmpty() || detail->childCount() == 0) {
                details.append((detail->text(0) + ' ' + parts.join(", ")).trimmed());
            }
        }
        items.append(QJsonObject{ { "name", item->text(0) },
                                  { "note", item->toolTip(0) },
                                  { "checked", item->checkState(0) == Qt::Checked },
                                  { "details", details },
                                  { "changes", changes } });
    }
    auto* explanation = prompt.dialog->findChild<QLabel*>("explainLabel");
    return { { "review", true }, { "status", explanation ? explanation->text() : QString() }, { "items", items } };
}

QJsonObject PolyhedronDialogs::describeChoice(const Prompt& prompt)
{
    auto* container = prompt.dialog->findChild<PageContainer*>();
    QJsonArray kinds;
    if (container) {
        for (auto* page : container->getPages()) {
            auto& icon = m_pageIcons["loader/" + page->id()];
            if (icon.isEmpty()) {
                icon = m_bridge->saveImage(page->icon().pixmap(QSize(96, 96), 1.0).toImage());
            }
            kinds.append(QJsonObject{ { "id", page->id() },
                                      { "title", page->displayName() },
                                      { "icon", icon },
                                      { "on", page == container->selectedPage() } });
        }
    }
    auto* list = versionListOf(prompt.dialog);
    selectSomething(list);
    auto* accept = mainButton(prompt.dialog);
    return { { "choice", true },
             { "kinds", kinds },
             { "versions", list ? describeVersionList(list) : QJsonObject() },
             { "can_accept", accept && accept->isEnabled() && list && list->selectedVersion() != nullptr } };
}

void PolyhedronDialogs::answer(const QJsonObject& message)
{
    if (m_prompts.isEmpty() || m_prompts.last().id != message["id"].toInt() || !m_prompts.last().dialog) {
        return;
    }
    auto prompt = m_prompts.last();
    if (prompt.sheet) {
        if (message.contains("accepted")) {
            prompt.sheet->cancel();
        } else {
            prompt.sheet->act(message);
        }
        sendPrompt();
        return;
    }
    if (prompt.isChoice && message.contains("act")) {
        auto act = message["act"].toString();
        auto text = message["text"].toString();
        auto* list = versionListOf(prompt.dialog);
        if (act == "kind") {
            if (auto* container = prompt.dialog->findChild<PageContainer*>()) {
                container->selectPage(text);
            }
        } else if (act == "version") {
            chooseVersion(list, text);
        } else if (act == "reload" && list) {
            list->loadList();
        }
        sendPrompt();
        return;
    }
    if (prompt.isChoice && message["accepted"].toBool()) {
        if (auto* accept = mainButton(prompt.dialog)) {
            accept->click();
        }
        return;
    }
    if (prompt.task) {
        if (auto* abort = prompt.dialog->findChild<QPushButton*>("skipButton")) {
            abort->click();
        }
        return;
    }
    if (!message["accepted"].toBool()) {
        prompt.dialog->reject();
        return;
    }
    if (auto* tree = prompt.dialog->findChild<QTreeWidget*>("modTreeWidget")) {
        auto checked = message["checked"].toArray();
        for (int row = 0; row < tree->topLevelItemCount(); row++) {
            tree->topLevelItem(row)->setCheckState(0, checked.contains(row) ? Qt::Checked : Qt::Unchecked);
        }
    }
    prompt.dialog->accept();
}

// ---- Dialogs with pages

void PolyhedronDialogs::open(QDialog* dialog)
{
    if (m_dialog) {
        close(true);
    }
    m_dialog = dialog;
    m_lastState.clear();
    m_lastProject.clear();
    m_watchedView.clear();
    m_watchedText.clear();
    m_isTextStale = true;
    m_limit = s_batch;
    connect(dialog, &QDialog::accepted, this, [this, dialog] {
        if (m_dialog == dialog) {
            closed(true);
        }
    });
    connect(dialog, &QDialog::rejected, this, [this, dialog] {
        if (m_dialog == dialog) {
            closed(false);
        }
    });
    connect(dialog, &QObject::destroyed, this, [this] {
        if (!m_dialog && m_timer.isActive()) {
            closed(false);
        }
    });
    m_timer.start();
    update();
}

int PolyhedronDialogs::exec(QDialog* dialog)
{
    QEventLoop loop;
    QPointer<QDialog> guard(dialog);
    dialog->setResult(QDialog::Rejected);
    connect(dialog, &QDialog::finished, &loop, &QEventLoop::quit);
    connect(dialog, &QObject::destroyed, &loop, &QEventLoop::quit);
    open(dialog);
    loop.exec(QEventLoop::DialogExec);
    return guard ? guard->result() : QDialog::Rejected;
}

void PolyhedronDialogs::close(bool isForced)
{
    if (!m_dialog) {
        return;
    }
    if (isForced && dynamic_cast<NewInstanceDialog*>(m_dialog.data()) == nullptr) {
        // Unlike `reject`, this doesn't ask whether to give up what was selected.
        m_dialog->done(QDialog::Rejected);
    } else {
        m_dialog->reject();
    }
}

void PolyhedronDialogs::closed(bool isAccepted)
{
    m_dialog.clear();
    m_timer.stop();
    m_searchTimer.stop();
    for (auto& connection : m_connections) {
        disconnect(connection);
    }
    m_connections.clear();
    m_text = {};
    m_icons.clear();
    m_bridge->send({ { "event", "catalog-closed" }, { "accepted", isAccepted } });
}

bool PolyhedronDialogs::abandon()
{
    if (!m_prompts.isEmpty()) {
        auto prompt = m_prompts.last();
        if (prompt.sheet && prompt.dialog) {
            prompt.sheet->cancel();
        } else if (!prompt.task && prompt.dialog) {
            prompt.dialog->reject();
        }
        return true;
    }
    if (m_dialog) {
        close(true);
        return true;
    }
    return false;
}

BasePage* PolyhedronDialogs::page() const
{
    auto* container = m_dialog ? m_dialog->findChild<PageContainer*>() : nullptr;
    return container ? container->selectedPage() : nullptr;
}

QWidget* PolyhedronDialogs::pageWidget() const
{
    return dynamic_cast<QWidget*>(page());
}

PolyhedronDialogs::Shelf PolyhedronDialogs::shelf() const
{
    auto* page = pageWidget();
    if (!page) {
        return {};
    }
    // The page for older FTB packs has three lists.
    if (auto* tabs = page->findChild<QTabWidget*>("tabWidget"); tabs && tabs->findChild<QAbstractItemView*>("publicPackList")) {
        auto name = QStringList{ "publicPack", "thirdPartyPack", "privatePack" }.value(tabs->currentIndex());
        return { page->findChild<QAbstractItemView*>(name + "List"), page->findChild<QTextBrowser*>(name + "Description") };
    }
    auto* view = page->findChild<QAbstractItemView*>("packView");
    if (!view) {
        view = page->findChild<QAbstractItemView*>("modpackList");
    }
    return { view, page->findChild<QTextBrowser*>("packDescription") };
}

bool PolyhedronDialogs::receive(const QString& command, const QJsonObject& message)
{
    if (command == "prompt-answer") {
        answer(message);
        return true;
    }
    if (command == "repeat-prompt") {
        // The window that showed it is gone.
        if (!m_prompts.isEmpty()) {
            m_prompts.last().lastState.clear();
            sendPrompt();
        }
        return true;
    }
    if (!m_prompts.isEmpty()) {
        // Like Prism's main window while such a dialog is open.
        return true;
    }
    if (command == "catalog") {
        if (m_dialog) {
            const auto pages = m_bridge->holdPages();
            act(message["act"].toString(), message);
            PolyhedronBridge::releasePages(pages);
            if (m_dialog) {
                update();
            }
        }
        return true;
    }
    // These open such a dialog, and there is only one at a time. Prism's pages also only know the one they opened
    // last, and would delete that one when an earlier one closes.
    static const QStringList s_openers{ "actionDownloadItem", "actionChangeVersion", "actionAddInstance" };
    if (m_dialog && s_openers.contains(message["action"].toString())) {
        close(true);
    }
    return false;
}

void PolyhedronDialogs::search()
{
    if (auto* page = pageWidget()) {
        m_limit = s_batch;
        QMetaObject::invokeMethod(page, "triggerSearch");
    }
}

void PolyhedronDialogs::act(const QString& name, const QJsonObject& message)
{
    auto* page = pageWidget();
    if (name == "cancel") {
        close(message["force"].toBool());
        return;
    }
    if (!page) {
        return;
    }
    auto text = message["text"].toString();
    auto number = message["index"].toInt(-1);
    auto [view, description] = shelf();

    if (name == "accept") {
        if (auto* button = mainButton(m_dialog)) {
            button->click();
        }
    } else if (name == "page") {
        m_searchTimer.stop();
        m_limit = s_batch;
        m_dialog->findChild<PageContainer*>()->selectPage(text);
    } else if (name == "search") {
        if (auto* field = page->findChild<QLineEdit*>("searchEdit"); field && field->text() != text) {
            field->setText(text);
            m_searchTimer.start();
        }
        if (message["now"].toBool() && m_searchTimer.isActive()) {
            m_searchTimer.stop();
            search();
        }
    } else if (name == "sort") {
        if (auto* sorts = page->findChild<QComboBox*>("sortByBox")) {
            m_limit = s_batch;
            sorts->setCurrentIndex(number);
        }
    } else if (name == "tab") {
        if (auto* tabs = page->findChild<QTabWidget*>("tabWidget")) {
            m_limit = s_batch;
            tabs->setCurrentIndex(number);
        }
    } else if (name == "more") {
        if (view) {
            auto* model = view->model();
            if (model->rowCount() > m_limit) {
                m_limit += s_batch;
            } else if (model->canFetchMore({}) && !isBusy(page)) {
                m_limit += s_batch;
                model->fetchMore({});
            }
        }
    } else if (name == "open") {
        if (view && (number < 0 || message["serial"].toInt() == m_serial)) {
            auto index = number < 0 ? QModelIndex() : view->model()->index(number, 0);
            view->selectionModel()->setCurrentIndex(index, QItemSelectionModel::ClearAndSelect | QItemSelectionModel::Rows);
        }
    } else if (name == "toggle") {
        if (view && message["serial"].toInt() == m_serial) {
            if (auto index = view->model()->index(number, 0); index.isValid()) {
                QMetaObject::invokeMethod(page, "onResourceToggle", Q_ARG(QModelIndex, index));
            }
        }
    } else if (name == "choose") {
        if (auto* button = page->findChild<QPushButton*>("resourceSelectionButton")) {
            button->click();
        }
    } else if (name == "version") {
        if (auto* versions = page->findChild<QComboBox*>("versionSelectionBox")) {
            versions->setCurrentIndex(number);
        }
    } else if (name == "link") {
        QUrl url(text);
        if (url.scheme() == "http" || url.scheme() == "https") {
            // Links to other projects open here.
            if (!QMetaObject::invokeMethod(page, "openUrl", Q_ARG(QUrl, url))) {
                QDesktopServices::openUrl(url);
            }
        }
    } else if (name == "filter") {
        if (auto* filter = page->findChild<ModFilterWidget*>()) {
            auto boxes = filter->findChildren<QCheckBox*>();
            if (number >= 0 && number < boxes.size()) {
                m_limit = s_batch;
                boxes[number]->setChecked(message["on"].toBool());
            }
        }
    } else if (name == "game-version") {
        if (auto* filter = page->findChild<ModFilterWidget*>()) {
            m_limit = s_batch;
            if (auto* versions = filter->findChild<CheckComboBox*>("versions"); isShown(versions, filter)) {
                // The box toggles an item whatever state it is given.
                for (const auto& old : versions->checkedItems()) {
                    if (old != text) {
                        versions->setItemCheckState(versions->findText(old), Qt::Unchecked);
                    }
                }
                if (!text.isEmpty() && !versions->checkedItems().contains(text)) {
                    versions->setItemCheckState(versions->findText(text), Qt::Checked);
                }
            } else if (auto* version = filter->findChild<QComboBox*>("version")) {
                version->setCurrentIndex(text.isEmpty() ? 0 : version->findText(text));
            }
        }
    } else if (name == "button") {
        if (auto* button = page->findChild<QPushButton*>(text)) {
            button->click();
        }
    } else if (name == "name") {
        if (auto* field = m_dialog->findChild<QLineEdit*>("instNameTextBox")) {
            field->setText(text);
        }
    } else if (name == "group") {
        if (auto* groups = m_dialog->findChild<QComboBox*>("groupBox")) {
            groups->setCurrentText(text);
        }
    } else if (name == "icon") {
        if (auto* button = m_dialog->findChild<QToolButton*>("iconButton")) {
            button->click();
        }
    } else if (name == "path") {
        if (auto* path = page->findChild<QLineEdit*>("modpackEdit")) {
            path->setText(text);
        }
    } else if (name == "kind") {
        if (auto* box = page->findChild<QCheckBox*>(text)) {
            box->setChecked(message["on"].toBool());
        }
    } else if (name == "game") {
        chooseVersion(page->findChild<VersionSelectWidget*>("versionList"), text);
    } else if (name == "loader") {
        if (auto* loader = page->findChild<QRadioButton*>(text)) {
            loader->setChecked(true);
        }
    } else if (name == "loader-version") {
        chooseVersion(page->findChild<VersionSelectWidget*>("loaderVersionList"), text);
    }
}

void PolyhedronDialogs::update()
{
    if (!m_dialog && m_timer.isActive()) {
        // It was deleted without being closed.
        closed(false);
    }
    if (!m_dialog || !page()) {
        return;
    }
    for (const auto* name : { "versionList", "loaderVersionList" }) {
        selectSomething(m_dialog->findChild<VersionSelectWidget*>(name));
    }
    auto [view, description] = shelf();
    auto* document = description ? description->document() : nullptr;
    if (view != m_watchedView || document != m_watchedText) {
        for (auto& connection : m_connections) {
            disconnect(connection);
        }
        m_connections.clear();
        m_watchedView = view;
        m_watchedText = document;
        m_isTextStale = true;
        m_serial++;
        auto isOther = [this] { m_serial++; };
        if (view) {
            auto* model = view->model();
            m_connections << connect(model, &QAbstractItemModel::modelReset, this, isOther)
                          << connect(model, &QAbstractItemModel::layoutChanged, this, isOther)
                          << connect(model, &QAbstractItemModel::rowsRemoved, this, isOther);
        }
        if (document) {
            m_connections << connect(document, &QTextDocument::contentsChanged, this, [this] { m_isTextStale = true; });
        }
    }

    auto state = describe();
    auto serialized = QJsonDocument(state).toJson(QJsonDocument::Compact);
    if (serialized != m_lastState) {
        m_lastState = serialized;
        m_bridge->send(state);
    }
    auto project = describeProject();
    serialized = QJsonDocument(project).toJson(QJsonDocument::Compact);
    if (serialized != m_lastProject) {
        m_lastProject = serialized;
        m_bridge->send(project);
    }
}

QString PolyhedronDialogs::picture(const QIcon& icon)
{
    // An icon with a name is the one that the theme has for projects without a picture.
    if (icon.isNull() || !icon.name().isEmpty()) {
        return {};
    }
    auto known = m_icons.constFind(icon.cacheKey());
    if (known != m_icons.constEnd()) {
        return known.value();
    }
    auto path = m_bridge->saveImage(icon.pixmap(QSize(144, 144), 1.0).toImage());
    m_icons.insert(icon.cacheKey(), path);
    return path;
}

QString PolyhedronDialogs::savePicture(const QIcon& icon)
{
    if (icon.isNull()) {
        return {};
    }
    auto& path = m_icons[icon.cacheKey()];
    if (path.isEmpty()) {
        path = m_bridge->saveImage(icon.pixmap(QSize(144, 144), 1.0).toImage());
    }
    return path;
}

QString PolyhedronDialogs::savePicture(const QImage& image)
{
    if (image.isNull()) {
        return {};
    }
    return m_bridge->saveImage(image);
}

QJsonObject PolyhedronDialogs::describe()
{
    auto* page = pageWidget();
    auto* container = m_dialog->findChild<PageContainer*>();
    auto [view, description] = shelf();

    QJsonArray pages;
    for (auto* other : container->getPages()) {
        if (other->shouldDisplay()) {
            auto id = other->id();
            if (!m_pageIcons.contains(id)) {
                m_pageIcons.insert(id, m_bridge->saveImage(other->icon().pixmap(QSize(48, 48), 1.0).toImage()));
            }
            pages.append(QJsonObject{ { "id", id }, { "name", other->displayName() }, { "icon", m_pageIcons.value(id) } });
        }
    }
    auto* accept = mainButton(m_dialog);
    QJsonObject state{ { "event", "catalog" },
                       { "title", titleOf(m_dialog->windowTitle()) },
                       { "pages", pages },
                       { "page", this->page()->id() },
                       { "can_accept", accept && accept->isEnabled() },
                       { "accept", accept ? titleOf(accept->text()) : QString() },
                       { "one_project", isForOneProject(m_dialog) } };

    if (view) {
        auto* model = view->model();
        QJsonArray rows;
        const int count = std::min(model->rowCount(), m_limit);
        for (int row = 0; row < count; row++) {
            auto index = model->index(row, 0);
            auto name = index.data(UserDataTypes::TITLE).toString();
            auto details = index.data(UserDataTypes::DESCRIPTION).toString();
            if (name.isEmpty()) {
                name = index.data(Qt::DisplayRole).toString();
                details = index.data(Qt::ToolTipRole).toString();
            }
            if (Qt::mightBeRichText(details)) {
                QTextDocument plain;
                plain.setHtml(details);
                details = plain.toPlainText();
            }
            rows.append(QJsonObject{ { "name", name },
                                     { "description", details.left(300).simplified() },
                                     { "icon", picture(index.data(Qt::DecorationRole).value<QIcon>()) },
                                     { "installed", index.data(UserDataTypes::INSTALLED).toBool() },
                                     { "chosen", index.data(Qt::CheckStateRole).toInt() == Qt::Checked } });
        }
        auto* term = page->findChild<QLineEdit*>("searchEdit");
        state["list"] = QJsonObject{ { "serial", m_serial },
                                     { "rows", rows },
                                     { "current", view->currentIndex().isValid() ? view->currentIndex().row() : -1 },
                                     { "query", term ? term->text() : QString() },
                                     { "loading", isBusy(page) || m_searchTimer.isActive() },
                                     { "more", model->rowCount() > m_limit || model->canFetchMore({}) } };
        if (auto* sorts = page->findChild<QComboBox*>("sortByBox")) {
            QJsonArray names;
            for (int index = 0; index < sorts->count(); index++) {
                names.append(sorts->itemText(index));
            }
            state["sorts"] = names;
            state["sort"] = sorts->currentIndex();
        }
        if (auto* tabs = page->findChild<QTabWidget*>("tabWidget"); tabs && !dynamic_cast<ModFilterWidget*>(tabs)) {
            QJsonArray names;
            for (int index = 0; index < tabs->count(); index++) {
                names.append(tabs->tabText(index));
            }
            state["tabs"] = names;
            state["tab"] = tabs->currentIndex();
        }
        QJsonArray buttons;
        for (const auto* name : { "browseButton", "addPackBtn", "removePackBtn" }) {
            auto* button = page->findChild<QPushButton*>(name);
            if (button && isShown(button, page)) {
                buttons.append(QJsonObject{ { "id", name }, { "title", titleOf(button->text()) }, { "enabled", button->isEnabled() } });
            }
        }
        state["buttons"] = buttons;
        if (auto* filter = page->findChild<ModFilterWidget*>(); filter && !isForOneProject(m_dialog)) {
            state["filters"] = describeFilters(filter);
            QJsonArray names;
            QString chosen;
            if (auto* versions = filter->findChild<CheckComboBox*>("versions"); isShown(versions, filter)) {
                for (int index = 0; index < versions->count(); index++) {
                    names.append(versions->itemText(index));
                }
                chosen = versions->checkedItems().value(0);
            } else if (auto* version = filter->findChild<QComboBox*>("version")) {
                for (int index = 1; index < version->count(); index++) {
                    names.append(version->itemText(index));
                }
                chosen = version->currentIndex() > 0 ? version->currentText() : QString();
            }
            state["game_versions"] = names;
            state["game_version"] = chosen;
        }
    }
    if (auto* downloads = dynamic_cast<ResourceDownload::ResourceDownloadDialog*>(m_dialog.data())) {
        QJsonArray chosen;
        for (const auto& task : downloads->getTasks()) {
            chosen.append(task->getName());
        }
        state["kind"] = downloads->resourcesString();
        state["chosen"] = chosen;
    } else {
        state["creation"] = describeCreation(page);
    }
    return state;
}

QJsonArray PolyhedronDialogs::describeFilters(QWidget* filter) const
{
    QJsonArray groups;
    const auto boxes = filter->findChildren<QCheckBox*>();
    for (int number = 0; number < boxes.size(); number++) {
        auto* box = boxes[number];
        // Prism only lists the common loaders at first.
        if (!isShown(box, filter) && !box->isChecked()) {
            continue;
        }
        QString title;
        for (auto* parent = box->parentWidget(); parent && parent != filter; parent = parent->parentWidget()) {
            if (auto* group = qobject_cast<QGroupBox*>(parent)) {
                title = group->title();
                break;
            }
        }
        auto name = titleOf(box->text());
        if (box->font().capitalization() == QFont::Capitalize && !name.isEmpty()) {
            name[0] = name[0].toUpper();
        }
        QJsonObject option{ { "index", number }, { "title", name }, { "on", box->isChecked() } };
        bool isKnown = false;
        for (auto&& value : groups) {
            auto group = value.toObject();
            if (group["title"].toString() == title) {
                auto options = group["options"].toArray();
                options.append(option);
                group["options"] = options;
                value = group;
                isKnown = true;
            }
        }
        if (!isKnown) {
            groups.append(QJsonObject{ { "title", title }, { "options", QJsonArray{ option } } });
        }
    }
    return groups;
}

QJsonObject PolyhedronDialogs::describeCreation(QWidget* page) const
{
    QJsonObject state;
    if (auto* name = m_dialog->findChild<QLineEdit*>("instNameTextBox")) {
        state["name"] = name->text();
        state["suggestion"] = name->placeholderText();
    }
    if (auto* groups = m_dialog->findChild<QComboBox*>("groupBox")) {
        QJsonArray names;
        for (int index = 0; index < groups->count(); index++) {
            if (!groups->itemText(index).isEmpty()) {
                names.append(groups->itemText(index));
            }
        }
        state["groups"] = names;
        state["group"] = groups->currentText();
    }
    if (auto* icon = m_dialog->findChild<QToolButton*>("iconButton")) {
        auto* self = const_cast<PolyhedronDialogs*>(this);
        state["icon"] = self->picture(icon->icon());
    }
    if (auto* path = page->findChild<QLineEdit*>("modpackEdit")) {
        state["path"] = path->text();
        state["is_import"] = true;
    }
    if (page->findChild<VersionSelectWidget*>("versionList")) {
        state["game"] = describeVersions(page);
    }
    return state;
}

QJsonObject PolyhedronDialogs::describeVersions(QWidget* page) const
{
    QJsonArray kinds;
    for (const auto* name : { "releaseFilter", "snapshotFilter", "betaFilter", "alphaFilter", "experimentsFilter" }) {
        if (auto* box = page->findChild<QCheckBox*>(name)) {
            kinds.append(QJsonObject{ { "id", name }, { "title", titleOf(box->text()) }, { "on", box->isChecked() } });
        }
    }
    QJsonArray loaders;
    for (const auto* name : { "noneFilter", "fabricFilter", "neoForgeFilter", "forgeFilter", "quiltFilter", "liteLoaderFilter" }) {
        if (auto* button = page->findChild<QRadioButton*>(name)) {
            loaders.append(QJsonObject{ { "id", name }, { "title", titleOf(button->text()) }, { "on", button->isChecked() } });
        }
    }
    return { { "kinds", kinds },
             { "minecraft", describeVersionList(page->findChild<VersionSelectWidget*>("versionList")) },
             { "loaders", loaders },
             { "loader", describeVersionList(page->findChild<VersionSelectWidget*>("loaderVersionList")) } };
}

QJsonObject PolyhedronDialogs::describeProject()
{
    QJsonObject state{ { "event", "catalog-project" } };
    auto* page = pageWidget();
    auto [view, description] = shelf();
    if (!view || !view->currentIndex().isValid()) {
        state["open"] = false;
        return state;
    }
    auto index = view->currentIndex();
    auto name = index.data(UserDataTypes::TITLE).toString();
    state["open"] = true;
    state["name"] = name.isEmpty() ? index.data(Qt::DisplayRole).toString() : name;
    state["icon"] = picture(index.data(Qt::DecorationRole).value<QIcon>());
    if (auto* versions = page->findChild<QComboBox*>("versionSelectionBox")) {
        QJsonArray names;
        for (int item = 0; item < versions->count(); item++) {
            names.append(versions->itemText(item));
        }
        state["versions"] = names;
        state["version"] = versions->currentIndex();
    }
    if (auto* button = page->findChild<QPushButton*>("resourceSelectionButton")) {
        state["can_choose"] = button->isEnabled();
        state["chosen"] = index.data(Qt::CheckStateRole).toInt() == Qt::Checked;
    }
    if (description) {
        if (m_isTextStale) {
            m_isTextStale = false;
            m_text = describeText(description->document());
        }
        state["text"] = m_text;
    }
    return state;
}

// ---- Text

QJsonArray PolyhedronDialogs::describeText(const QTextDocument* document)
{
    QJsonArray blocks;
    int pictures = 0;
    for (auto block = document->begin(); block.isValid(); block = block.next()) {
        auto format = block.blockFormat();
        if (format.hasProperty(QTextFormat::BlockTrailingHorizontalRulerWidth)) {
            blocks.append(QJsonObject{ { "kind", "rule" } });
            continue;
        }
        QJsonObject common;
        if (format.alignment() & Qt::AlignHCenter) {
            common["center"] = true;
        }
        QString kind = "text";
        if (format.headingLevel() > 0) {
            kind = "heading";
            common["level"] = format.headingLevel();
        } else if (auto* list = block.textList()) {
            kind = "item";
            common["level"] = std::max(1, list->format().indent());
            auto style = list->format().style();
            common["marker"] = style == QTextListFormat::ListDisc || style == QTextListFormat::ListCircle || style == QTextListFormat::ListSquare
                                   ? QStringLiteral("•")
                                   : list->itemText(block);
        } else if (format.nonBreakableLines()) {
            kind = "code";
        }

        QJsonArray runs;
        QJsonArray images;
        bool isEmpty = true;
        auto flushRuns = [&] {
            if (!isEmpty) {
                auto part = common;
                part["kind"] = kind;
                part["runs"] = runs;
                blocks.append(part);
            }
            runs = {};
            isEmpty = true;
        };
        auto flushImages = [&] {
            if (!images.isEmpty()) {
                auto part = common;
                part["kind"] = "images";
                part["images"] = images;
                blocks.append(part);
            }
            images = {};
        };
        for (auto part = block.begin(); !part.atEnd(); part++) {
            auto fragment = part.fragment();
            auto style = fragment.charFormat();
            if (style.isImageFormat()) {
                auto source = style.toImageFormat();
                auto image = pictures++ < s_maxPictures ? describePicture(source.name()) : QJsonObject();
                if (!image.isEmpty()) {
                    flushRuns();
                    // A size that the author chose.
                    if (source.width() > 0) {
                        image["shown_width"] = source.width();
                    }
                    if (source.height() > 0) {
                        image["shown_height"] = source.height();
                    }
                    image["link"] = style.anchorHref();
                    images.append(image);
                }
                continue;
            }
            auto text = fragment.text();
            text.replace(QChar::LineSeparator, '\n').remove(QChar::ObjectReplacementCharacter);
            if (text.trimmed().isEmpty() && isEmpty) {
                continue;
            }
            flushImages();
            isEmpty = false;
            QJsonObject run{ { "text", text } };
            if (style.fontWeight() >= QFont::DemiBold) {
                run["bold"] = true;
            }
            if (style.fontItalic()) {
                run["italic"] = true;
            }
            if (style.fontStrikeOut()) {
                run["strike"] = true;
            }
            if (style.fontFixedPitch() || style.fontFamilies().toStringList().contains("monospace")) {
                run["code"] = true;
            }
            if (style.isAnchor() && !style.anchorHref().isEmpty()) {
                run["link"] = style.anchorHref();
            }
            runs.append(run);
        }
        flushImages();
        flushRuns();
    }
    return blocks;
}

QJsonObject PolyhedronDialogs::describePicture(const QString& address)
{
    QUrl url(address);
    if (url.scheme() != "http" && url.scheme() != "https") {
        return {};
    }
    auto known = m_pictures.constFind(address);
    if (known == m_pictures.constEnd()) {
        m_pictures.insert(address, {});
        // The same way as in VariableSizedImageObject, which only does it for what is visible.
        auto name = QString::fromLatin1(QCryptographicHash::hash(url.toEncoded(), QCryptographicHash::Sha1).toHex());
        auto entry = APPLICATION->metacache()->resolveEntry("general", "images/" + name);
        auto* job = new NetJob(QString("Load Image: %1").arg(url.fileName()), APPLICATION->network());
        job->setAskRetry(false);
        job->addNetAction(Net::ApiDownload::makeCached(url, entry));
        connect(job, &NetJob::succeeded, this, [this, address, file = entry->getFullPath()] {
            QImageReader reader(file);
            reader.setDecideFormatFromContent(true);
            auto size = reader.size();
            // Vector graphics and screenshots, in as many pixels as the interface can use.
            const int widest = 1200;
            const bool isVector = reader.format().startsWith("svg");
            if (size.isValid() && (size.width() > widest || isVector)) {
                reader.setScaledSize(isVector ? size * 2 : size.scaled(widest, size.height(), Qt::KeepAspectRatio));
            }
            auto image = reader.read();
            if (image.isNull()) {
                return;
            }
            auto shown = isVector ? size : size.isValid() ? size : image.size();
            m_pictures[address] = { m_bridge->saveImage(image), shown.width(), shown.height() };
            m_isTextStale = true;
        });
        connect(job, &NetJob::finished, job, &NetJob::deleteLater);
        job->start();
        return {};
    }
    if (known->path.isEmpty()) {
        return {};
    }
    return { { "path", known->path }, { "width", known->width }, { "height", known->height } };
}
