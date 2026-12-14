#include "ipc.h"
#include "shim.h"

#include <QtCore/QCoreApplication>
#include <QtQml/QJSValue>
#include <QtCore/QHash>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QMetaMethod>
#include <QtCore/QPointer>
#include <QtCore/QTimer>
#include <QtNetwork/QLocalServer>
#include <QtNetwork/QLocalSocket>

namespace ferrum {

namespace {

QHash<QString, QPointer<IpcHandler>> &registry()
{
    static QHash<QString, QPointer<IpcHandler>> handlers;
    return handlers;
}

QJsonObject failure(const QString &message)
{
    return QJsonObject{{"ok", false}, {"error", message}};
}

int firstUserMethod()
{
    return IpcHandler::staticMetaObject.methodCount();
}

QJsonArray parameterNames(const QMetaMethod &method)
{
    QJsonArray names;
    const auto list = method.parameterNames();
    for (int i = 0; i < method.parameterCount(); ++i) {
        const QString name = i < list.size() && !list.at(i).isEmpty() ? QString::fromUtf8(list.at(i)) : QStringLiteral("arg%1").arg(i + 1);
        names.append(name);
    }
    return names;
}

QJsonObject describe()
{
    QJsonArray handlers;
    QStringList names = registry().keys();
    names.sort();
    for (const QString &name : names) {
        IpcHandler *handler = registry().value(name);
        if (!handler) {
            continue;
        }
        QJsonArray functions;
        const QMetaObject *meta = handler->metaObject();
        for (int i = firstUserMethod(); i < meta->methodCount(); ++i) {
            const QMetaMethod method = meta->method(i);
            if ((method.methodType() != QMetaMethod::Method && method.methodType() != QMetaMethod::Slot)) {
                continue;
            }
            functions.append(QJsonObject{{"name", QString::fromUtf8(method.name())}, {"params", parameterNames(method)}});
        }
        handlers.append(QJsonObject{{"name", name}, {"functions", functions}});
    }
    return QJsonObject{{"ok", true}, {"handlers", handlers}};
}

QString stringify(const QVariant &input)
{
    QVariant value = input;
    if (value.metaType() == QMetaType::fromType<QJSValue>()) {
        value = value.value<QJSValue>().toVariant();
    }
    if (!value.isValid() || value.isNull()) {
        return QString();
    }
    switch (value.typeId()) {
    case QMetaType::QVariantList:
    case QMetaType::QStringList:
    case QMetaType::QVariantMap:
        return QString::fromUtf8(QJsonDocument::fromVariant(value).toJson(QJsonDocument::Compact));
    case QMetaType::Bool:
        return value.toBool() ? QStringLiteral("true") : QStringLiteral("false");
    default:
        return value.toString();
    }
}

QJsonObject invoke(const QString &name, const QString &function, const QStringList &args)
{
    IpcHandler *handler = registry().value(name);
    if (!handler) {
        return failure(QStringLiteral("no handler named '%1'").arg(name));
    }
    if (args.size() > 8) {
        return failure(QStringLiteral("too many arguments"));
    }

    const QMetaObject *meta = handler->metaObject();
    QMetaMethod found;
    bool nameSeen = false;
    QStringList arities;
    for (int i = firstUserMethod(); i < meta->methodCount(); ++i) {
        const QMetaMethod method = meta->method(i);
        if ((method.methodType() != QMetaMethod::Method && method.methodType() != QMetaMethod::Slot)) {
            continue;
        }
        if (QString::fromUtf8(method.name()) != function) {
            continue;
        }
        nameSeen = true;
        arities << QString::number(method.parameterCount());
        if (method.parameterCount() == args.size()) {
            found = method;
            break;
        }
    }
    if (!found.isValid()) {
        if (nameSeen) {
            return failure(QStringLiteral("'%1' takes %2 argument(s), got %3").arg(function, arities.join(QStringLiteral(" or ")), QString::number(args.size())));
        }
        return failure(QStringLiteral("handler '%1' has no function '%2'").arg(name, function));
    }

    QVariant holders[8];
    QGenericArgument values[8];
    for (int i = 0; i < args.size(); ++i) {
        const QMetaType type = found.parameterMetaType(i);
        holders[i] = QVariant(args.at(i));
        if (type.isValid() && type.id() != QMetaType::QVariant) {
            if (!holders[i].convert(type)) {
                return failure(QStringLiteral("argument %1 cannot be converted to %2").arg(i + 1).arg(QString::fromUtf8(type.name())));
            }
            values[i] = QGenericArgument(type.name(), holders[i].constData());
        } else {
            values[i] = QGenericArgument("QVariant", &holders[i]);
        }
    }

    const QMetaType returnType = found.returnMetaType();
    QVariant result;
    bool ok;
    if (returnType.id() == QMetaType::Void || !returnType.isValid()) {
        ok = found.invoke(handler, Qt::DirectConnection, values[0], values[1], values[2], values[3], values[4], values[5], values[6], values[7]);
    } else if (returnType.id() == QMetaType::QVariant) {
        QGenericReturnArgument ret("QVariant", &result);
        ok = found.invoke(handler, Qt::DirectConnection, ret, values[0], values[1], values[2], values[3], values[4], values[5], values[6], values[7]);
    } else {
        result = QVariant(returnType);
        QGenericReturnArgument ret(returnType.name(), result.data());
        ok = found.invoke(handler, Qt::DirectConnection, ret, values[0], values[1], values[2], values[3], values[4], values[5], values[6], values[7]);
    }
    if (!ok) {
        return failure(QStringLiteral("call to '%1' failed").arg(function));
    }
    return QJsonObject{{"ok", true}, {"result", stringify(result)}};
}

QJsonObject handle(const QByteArray &line)
{
    QJsonParseError error;
    const QJsonDocument doc = QJsonDocument::fromJson(line, &error);
    if (error.error != QJsonParseError::NoError || !doc.isObject()) {
        return failure(QStringLiteral("invalid request"));
    }
    const QJsonObject request = doc.object();
    const QString cmd = request.value("cmd").toString();
    if (cmd == QLatin1String("ping")) {
        return QJsonObject{{"ok", true}, {"pid", static_cast<qint64>(QCoreApplication::applicationPid())}};
    }
    if (cmd == QLatin1String("list")) {
        return describe();
    }
    if (cmd == QLatin1String("call")) {
        QStringList args;
        const QJsonArray values = request.value("args").toArray();
        for (const QJsonValue &value : values) {
            args << value.toString();
        }
        return invoke(request.value("name").toString(), request.value("function").toString(), args);
    }
    return failure(QStringLiteral("unknown command"));
}

QLocalServer *g_server = nullptr;

}

IpcHandler::IpcHandler(QObject *parent)
    : QObject(parent)
{
}

IpcHandler::~IpcHandler()
{
    if (m_registered && registry().value(m_registeredName) == this) {
        registry().remove(m_registeredName);
    }
}

void IpcHandler::classBegin()
{
}

void IpcHandler::componentComplete()
{
    m_complete = true;
    sync();
}

void IpcHandler::setName(const QString &name)
{
    if (m_name == name) {
        return;
    }
    m_name = name;
    sync();
    emit nameChanged();
}

void IpcHandler::setEnabled(bool enabled)
{
    if (m_enabled == enabled) {
        return;
    }
    m_enabled = enabled;
    sync();
    emit enabledChanged();
}

void IpcHandler::sync()
{
    if (m_registered && registry().value(m_registeredName) == this) {
        registry().remove(m_registeredName);
    }
    m_registered = false;
    if (!m_complete || !m_enabled || m_name.isEmpty()) {
        return;
    }
    registry().insert(m_name, this);
    m_registered = true;
    m_registeredName = m_name;
}

bool start_ipc_server(const QString &path)
{
    if (g_server) {
        return true;
    }
    QLocalServer::removeServer(path);
    g_server = new QLocalServer(qApp);
    g_server->setSocketOptions(QLocalServer::UserAccessOption);
    QObject::connect(g_server, &QLocalServer::newConnection, g_server, [] {
        while (QLocalSocket *socket = g_server->nextPendingConnection()) {
            auto *buffer = new QByteArray;
            QObject::connect(socket, &QLocalSocket::readyRead, socket, [socket, buffer] {
                buffer->append(socket->readAll());
                const int end = buffer->indexOf('\n');
                if (end < 0 && buffer->size() < 65536) {
                    return;
                }
                const QByteArray line = end < 0 ? *buffer : buffer->left(end);
                const QByteArray reply = QJsonDocument(handle(line)).toJson(QJsonDocument::Compact) + '\n';
                socket->write(reply);
                socket->disconnectFromServer();
            });
            QObject::connect(socket, &QLocalSocket::disconnected, socket, [socket, buffer] {
                delete buffer;
                socket->deleteLater();
            });
            QTimer::singleShot(5000, socket, [socket] {
                if (socket->state() != QLocalSocket::UnconnectedState) {
                    socket->abort();
                }
            });
        }
    });
    return g_server->listen(path);
}

}
