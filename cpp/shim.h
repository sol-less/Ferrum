#pragma once

#include <QtGui/QGuiApplication>
#include <QtCore/QString>
#include <QtCore/QVariant>
#include <QtQml/QQmlEngine>

namespace ferrum {

void clear_component_cache(QQmlEngine &engine);
void keep_alive_without_windows(QGuiApplication &app);
bool use_layer_shell();
void register_types();
QVariant json_to_variant(const QString &json);
bool start_ipc_server(const QString &path);
void install_icon_provider(QQmlEngine &engine);
void set_icon_theme(const QString &name);

}
