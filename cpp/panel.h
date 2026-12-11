#pragma once

#include <QtCore/QObject>
#include <QtCore/QString>
#include <QtGui/QWindow>
#include <QtQml/qqml.h>

namespace ferrum {

class LayerAttached : public QObject
{
    Q_OBJECT
    Q_PROPERTY(int layer READ layer WRITE setLayer NOTIFY changed)
    Q_PROPERTY(int anchors READ anchors WRITE setAnchors NOTIFY changed)
    Q_PROPERTY(int exclusiveZone READ exclusiveZone WRITE setExclusiveZone NOTIFY changed)
    Q_PROPERTY(int keyboard READ keyboard WRITE setKeyboard NOTIFY changed)
    Q_PROPERTY(QString scope READ scope WRITE setScope NOTIFY changed)
    Q_PROPERTY(int marginTop READ marginTop WRITE setMarginTop NOTIFY changed)
    Q_PROPERTY(int marginBottom READ marginBottom WRITE setMarginBottom NOTIFY changed)
    Q_PROPERTY(int marginLeft READ marginLeft WRITE setMarginLeft NOTIFY changed)
    Q_PROPERTY(int marginRight READ marginRight WRITE setMarginRight NOTIFY changed)

public:
    explicit LayerAttached(QWindow *window, QObject *parent);

    int layer() const { return m_layer; }
    int anchors() const { return m_anchors; }
    int exclusiveZone() const { return m_exclusiveZone; }
    int keyboard() const { return m_keyboard; }
    QString scope() const { return m_scope; }
    int marginTop() const { return m_marginTop; }
    int marginBottom() const { return m_marginBottom; }
    int marginLeft() const { return m_marginLeft; }
    int marginRight() const { return m_marginRight; }

    void setLayer(int value);
    void setAnchors(int value);
    void setExclusiveZone(int value);
    void setKeyboard(int value);
    void setScope(const QString &value);
    void setMarginTop(int value);
    void setMarginBottom(int value);
    void setMarginLeft(int value);
    void setMarginRight(int value);

signals:
    void changed();

private:
    void apply();

    QWindow *m_window;
    int m_layer = 2;
    int m_anchors = 0;
    int m_exclusiveZone = 0;
    int m_keyboard = 0;
    QString m_scope = QStringLiteral("ferrum");
    int m_marginTop = 0;
    int m_marginBottom = 0;
    int m_marginLeft = 0;
    int m_marginRight = 0;
};

class Layer : public QObject
{
    Q_OBJECT
    QML_ATTACHED(LayerAttached)

public:
    enum Level {
        Background = 0,
        Bottom = 1,
        Top = 2,
        Overlay = 3,
    };
    Q_ENUM(Level)

    enum Edge {
        AnchorTop = 1,
        AnchorBottom = 2,
        AnchorLeft = 4,
        AnchorRight = 8,
    };
    Q_ENUM(Edge)

    enum Focus {
        FocusNone = 0,
        FocusExclusive = 1,
        FocusOnDemand = 2,
    };
    Q_ENUM(Focus)

    explicit Layer(QObject *parent = nullptr)
        : QObject(parent)
    {
    }

    static LayerAttached *qmlAttachedProperties(QObject *object);
};

}
