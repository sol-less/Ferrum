#include "shim.h"

#include "panelwindow.h"
#include "ipc.h"

#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonParseError>

#ifdef FERRUM_LAYER_SHELL
#include <LayerShellQt/Shell>
#endif

namespace ferrum {

void clear_component_cache(QQmlEngine &engine)
{
    engine.clearComponentCache();
}

void keep_alive_without_windows(QGuiApplication &app)
{
    app.setQuitOnLastWindowClosed(false);
}

bool use_layer_shell()
{
#ifdef FERRUM_LAYER_SHELL
    LayerShellQt::Shell::useLayerShell();
    return true;
#else
    return false;
#endif
}

void register_types()
{
    qmlRegisterType<PanelWindow>("Ferrum.Shell", 1, 0, "PanelWindow");
    qmlRegisterUncreatableType<PanelAnchors>("Ferrum.Shell", 1, 0, "PanelAnchors", "PanelAnchors is a grouped property");
    qmlRegisterUncreatableType<PanelMargins>("Ferrum.Shell", 1, 0, "PanelMargins", "PanelMargins is a grouped property");
    qmlRegisterType<IpcHandler>("Ferrum.Ipc", 1, 0, "IpcHandler");
    qmlRegisterSingletonType<ScreenModel>("Ferrum.Shell", 1, 0, "Screens", [](QQmlEngine *, QJSEngine *) -> QObject * {
        return new ScreenModel;
    });
}

QVariant json_to_variant(const QString &json)
{
    QJsonParseError error;
    const QJsonDocument doc = QJsonDocument::fromJson(("[" + json + "]").toUtf8(), &error);
    if (error.error != QJsonParseError::NoError || !doc.isArray() || doc.array().isEmpty()) {
        return QVariant();
    }
    return doc.array().at(0).toVariant();
}

}
