#pragma once

#include <QtCore/QObject>
#include <QtCore/QString>
#include <QtCore/QVariantList>
#include <QtGui/QRegion>
#include <QtGui/QScreen>
#include <QtQml/QQmlListProperty>
#include <QtQml/QQmlParserStatus>
#include <QtQml/qqml.h>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>

namespace ferrum {

class PanelAnchors : public QObject
{
    Q_OBJECT
    Q_PROPERTY(bool top MEMBER m_top NOTIFY changed)
    Q_PROPERTY(bool bottom MEMBER m_bottom NOTIFY changed)
    Q_PROPERTY(bool left MEMBER m_left NOTIFY changed)
    Q_PROPERTY(bool right MEMBER m_right NOTIFY changed)

public:
    explicit PanelAnchors(QObject *parent = nullptr)
        : QObject(parent)
    {
    }

    int flags() const
    {
        return (m_top ? 1 : 0) | (m_bottom ? 2 : 0) | (m_left ? 4 : 0) | (m_right ? 8 : 0);
    }

signals:
    void changed();

private:
    bool m_top = false;
    bool m_bottom = false;
    bool m_left = false;
    bool m_right = false;
};

class PanelMargins : public QObject
{
    Q_OBJECT
    Q_PROPERTY(int top MEMBER m_top NOTIFY changed)
    Q_PROPERTY(int bottom MEMBER m_bottom NOTIFY changed)
    Q_PROPERTY(int left MEMBER m_left NOTIFY changed)
    Q_PROPERTY(int right MEMBER m_right NOTIFY changed)

public:
    explicit PanelMargins(QObject *parent = nullptr)
        : QObject(parent)
    {
    }

    int top() const { return m_top; }
    int bottom() const { return m_bottom; }
    int left() const { return m_left; }
    int right() const { return m_right; }

signals:
    void changed();

private:
    int m_top = 0;
    int m_bottom = 0;
    int m_left = 0;
    int m_right = 0;
};

class PanelWindow : public QQuickWindow, public QQmlParserStatus
{
    Q_OBJECT
    Q_INTERFACES(QQmlParserStatus)
    Q_CLASSINFO("DefaultProperty", "data")
    Q_PROPERTY(QQmlListProperty<QObject> data READ data)
    Q_PROPERTY(bool visible READ isVisible WRITE setVisible)
    Q_PROPERTY(QScreen *screen READ screen WRITE setScreen)
    Q_PROPERTY(int layer READ layer WRITE setLayer NOTIFY layerChanged)
    Q_PROPERTY(int keyboard READ keyboard WRITE setKeyboard NOTIFY keyboardChanged)
    Q_PROPERTY(int exclusiveZone READ exclusiveZone WRITE setExclusiveZone NOTIFY exclusiveZoneChanged)
    Q_PROPERTY(QString scope READ scope WRITE setScope NOTIFY scopeChanged)
    Q_PROPERTY(QQuickItem *mask READ maskItem WRITE setMaskItem NOTIFY maskChanged)
    Q_PROPERTY(ferrum::PanelAnchors *anchors READ anchors CONSTANT)
    Q_PROPERTY(ferrum::PanelMargins *margins READ margins CONSTANT)

public:
    enum Level {
        Background = 0,
        Bottom = 1,
        Top = 2,
        Overlay = 3,
    };
    Q_ENUM(Level)

    enum Focus {
        FocusNone = 0,
        FocusExclusive = 1,
        FocusOnDemand = 2,
    };
    Q_ENUM(Focus)

    explicit PanelWindow(QWindow *parent = nullptr);

    QQmlListProperty<QObject> data();

    void setVisible(bool visible);
    QScreen *screen() const { return QWindow::screen(); }
    void setScreen(QScreen *screen);

    int layer() const { return m_layer; }
    void setLayer(int value);
    int keyboard() const { return m_keyboard; }
    void setKeyboard(int value);
    int exclusiveZone() const { return m_exclusiveZone; }
    void setExclusiveZone(int value);
    QString scope() const { return m_scope; }
    void setScope(const QString &value);
    QQuickItem *maskItem() const { return m_mask; }
    void setMaskItem(QQuickItem *item);
    PanelAnchors *anchors() const { return m_anchors; }
    PanelMargins *margins() const { return m_margins; }

    void classBegin() override;
    void componentComplete() override;

signals:
    void layerChanged();
    void keyboardChanged();
    void exclusiveZoneChanged();
    void scopeChanged();
    void maskChanged();

private:
    void updateMask();
    static void appendData(QQmlListProperty<QObject> *list, QObject *object);
    void apply();

    QQuickItem *m_mask = nullptr;
    QRegion m_appliedMask;
    PanelAnchors *m_anchors;
    PanelMargins *m_margins;
    bool m_wantVisible = false;
    bool m_complete = false;
    int m_layer = Top;
    int m_keyboard = FocusNone;
    int m_exclusiveZone = 0;
    QString m_scope = QStringLiteral("ferrum");
};

class ScreenModel : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QVariantList screens READ screens NOTIFY screensChanged)
    Q_PROPERTY(QScreen *primary READ primary NOTIFY screensChanged)

public:
    explicit ScreenModel(QObject *parent = nullptr);

    QVariantList screens() const;
    QScreen *primary() const;

signals:
    void screensChanged();
};

}

Q_DECLARE_METATYPE(ferrum::PanelAnchors *)
Q_DECLARE_METATYPE(ferrum::PanelMargins *)
