#pragma once

#include <QtCore/QObject>
#include <QtCore/QString>
#include <QtQml/QQmlParserStatus>
#include <QtQml/qqml.h>

namespace ferrum {

class IpcHandler : public QObject, public QQmlParserStatus
{
    Q_OBJECT
    Q_INTERFACES(QQmlParserStatus)
    Q_PROPERTY(QString name READ name WRITE setName NOTIFY nameChanged)
    Q_PROPERTY(bool enabled READ enabled WRITE setEnabled NOTIFY enabledChanged)

public:
    explicit IpcHandler(QObject *parent = nullptr);
    ~IpcHandler() override;

    QString name() const { return m_name; }
    void setName(const QString &name);
    bool enabled() const { return m_enabled; }
    void setEnabled(bool enabled);

    void classBegin() override;
    void componentComplete() override;

signals:
    void nameChanged();
    void enabledChanged();

private:
    void sync();

    QString m_name;
    bool m_enabled = true;
    bool m_complete = false;
    bool m_registered = false;
    QString m_registeredName;
};

}
