#include "panel.h"

#include <QtCore/QMargins>
#include <QtQml/qqmlinfo.h>

#ifdef FERRUM_LAYER_SHELL
#include <LayerShellQt/Shell>
#include <LayerShellQt/Window>
#endif

namespace ferrum {

LayerAttached::LayerAttached(QWindow *window, QObject *parent)
    : QObject(parent)
    , m_window(window)
{
}

void LayerAttached::apply()
{
#ifdef FERRUM_LAYER_SHELL
    if (!m_window) {
        return;
    }
    auto *shell = LayerShellQt::Window::get(m_window);
    if (!shell) {
        return;
    }
    shell->setLayer(static_cast<LayerShellQt::Window::Layer>(m_layer));
    shell->setAnchors(LayerShellQt::Window::Anchors(m_anchors));
    shell->setExclusiveZone(m_exclusiveZone);
    shell->setKeyboardInteractivity(static_cast<LayerShellQt::Window::KeyboardInteractivity>(m_keyboard));
    shell->setScope(m_scope);
    shell->setMargins(QMargins(m_marginLeft, m_marginTop, m_marginRight, m_marginBottom));
#endif
}

#define FERRUM_LAYER_SETTER(Name, Type, Field) \
    void LayerAttached::set##Name(Type value) \
    { \
        if (Field == value) { \
            return; \
        } \
        Field = value; \
        apply(); \
        emit changed(); \
    }

FERRUM_LAYER_SETTER(Layer, int, m_layer)
FERRUM_LAYER_SETTER(Anchors, int, m_anchors)
FERRUM_LAYER_SETTER(ExclusiveZone, int, m_exclusiveZone)
FERRUM_LAYER_SETTER(Keyboard, int, m_keyboard)
FERRUM_LAYER_SETTER(Scope, const QString &, m_scope)
FERRUM_LAYER_SETTER(MarginTop, int, m_marginTop)
FERRUM_LAYER_SETTER(MarginBottom, int, m_marginBottom)
FERRUM_LAYER_SETTER(MarginLeft, int, m_marginLeft)
FERRUM_LAYER_SETTER(MarginRight, int, m_marginRight)

LayerAttached *Layer::qmlAttachedProperties(QObject *object)
{
    auto *window = qobject_cast<QWindow *>(object);
    if (!window) {
        qmlWarning(object) << "Layer can only be attached to a Window";
    }
    return new LayerAttached(window, object);
}

}
