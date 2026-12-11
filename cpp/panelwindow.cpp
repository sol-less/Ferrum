#include "panelwindow.h"

#include <QtGui/QGuiApplication>
#include <QtQuick/QQuickItem>

#ifdef FERRUM_LAYER_SHELL
#include <LayerShellQt/Shell>
#include <LayerShellQt/Window>
#endif

namespace ferrum {

#ifdef FERRUM_LAYER_SHELL
namespace {

template<typename W>
auto pinOutput(W *window, QScreen *screen, int) -> decltype(window->setDesiredOutput(screen), void())
{
    window->setDesiredOutput(screen);
}

template<typename W>
void pinOutput(W *, QScreen *, long)
{
}

template<typename W>
auto followWindowScreen(W *window, int) -> decltype(window->setScreenConfiguration(W::ScreenFromQWindow), void())
{
    window->setScreenConfiguration(W::ScreenFromQWindow);
}

template<typename W>
void followWindowScreen(W *, long)
{
}

}
#endif

PanelWindow::PanelWindow(QWindow *parent)
    : QQuickWindow(parent)
    , m_anchors(new PanelAnchors(this))
    , m_margins(new PanelMargins(this))
{
    connect(m_anchors, &PanelAnchors::changed, this, &PanelWindow::apply);
    connect(m_margins, &PanelMargins::changed, this, &PanelWindow::apply);
}

void PanelWindow::classBegin()
{
}

void PanelWindow::componentComplete()
{
    m_complete = true;
    apply();
    if (m_wantVisible) {
        QWindow::setVisible(true);
    }
}

void PanelWindow::setVisible(bool visible)
{
    m_wantVisible = visible;
    if (m_complete || !visible) {
        QWindow::setVisible(visible);
    }
}

void PanelWindow::setScreen(QScreen *screen)
{
    if (screen && screen != QWindow::screen()) {
        QWindow::setScreen(screen);
    }
    if (m_complete) {
        apply();
    }
}

QQmlListProperty<QObject> PanelWindow::data()
{
    return QQmlListProperty<QObject>(this, nullptr, &PanelWindow::appendData, nullptr, nullptr, nullptr);
}

void PanelWindow::appendData(QQmlListProperty<QObject> *list, QObject *object)
{
    auto *self = static_cast<PanelWindow *>(list->object);
    if (auto *item = qobject_cast<QQuickItem *>(object)) {
        item->setParentItem(self->contentItem());
    } else {
        object->setParent(self);
    }
}

void PanelWindow::apply()
{
#ifdef FERRUM_LAYER_SHELL
    auto *shell = LayerShellQt::Window::get(this);
    if (!shell) {
        return;
    }
    shell->setLayer(static_cast<LayerShellQt::Window::Layer>(m_layer));
    shell->setAnchors(LayerShellQt::Window::Anchors(m_anchors->flags()));
    shell->setExclusiveZone(m_exclusiveZone);
    shell->setKeyboardInteractivity(static_cast<LayerShellQt::Window::KeyboardInteractivity>(m_keyboard));
    shell->setScope(m_scope);
    shell->setMargins(QMargins(m_margins->left(), m_margins->top(), m_margins->right(), m_margins->bottom()));
    followWindowScreen(shell, 0);
    pinOutput(shell, QWindow::screen(), 0);
#endif
}

#define FERRUM_PANEL_SETTER(Name, Type, Field, Signal) \
    void PanelWindow::set##Name(Type value) \
    { \
        if (Field == value) { \
            return; \
        } \
        Field = value; \
        apply(); \
        emit Signal(); \
    }

FERRUM_PANEL_SETTER(Layer, int, m_layer, layerChanged)
FERRUM_PANEL_SETTER(Keyboard, int, m_keyboard, keyboardChanged)
FERRUM_PANEL_SETTER(ExclusiveZone, int, m_exclusiveZone, exclusiveZoneChanged)
FERRUM_PANEL_SETTER(Scope, const QString &, m_scope, scopeChanged)

ScreenModel::ScreenModel(QObject *parent)
    : QObject(parent)
{
    auto *app = qGuiApp;
    connect(app, &QGuiApplication::screenAdded, this, &ScreenModel::screensChanged);
    connect(app, &QGuiApplication::screenRemoved, this, &ScreenModel::screensChanged);
    connect(app, &QGuiApplication::primaryScreenChanged, this, &ScreenModel::screensChanged);
}

QVariantList ScreenModel::screens() const
{
    QVariantList list;
    const auto screens = QGuiApplication::screens();
    for (QScreen *screen : screens) {
        list.append(QVariant::fromValue(screen));
    }
    return list;
}

QScreen *ScreenModel::primary() const
{
    return QGuiApplication::primaryScreen();
}

}
