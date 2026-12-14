#include "shim.h"

#include <QtCore/QFileInfo>
#include <QtGui/QIcon>
#include <QtGui/QPixmap>
#include <QtQuick/QQuickImageProvider>

namespace ferrum {

namespace {

class IconProvider : public QQuickImageProvider
{
public:
    IconProvider()
        : QQuickImageProvider(QQuickImageProvider::Pixmap)
    {
    }

    QPixmap requestPixmap(const QString &rawId, QSize *size, const QSize &requestedSize) override
    {
        const QString id = rawId.left(rawId.indexOf(QLatin1Char('?')) < 0 ? rawId.size() : rawId.indexOf(QLatin1Char('?')));
        const QSize wanted = requestedSize.isValid() && !requestedSize.isEmpty() ? requestedSize : QSize(64, 64);
        QPixmap pixmap;
        if (id.startsWith(QLatin1Char('/'))) {
            pixmap.load(id);
            if (!pixmap.isNull()) {
                pixmap = pixmap.scaled(wanted, Qt::KeepAspectRatio, Qt::SmoothTransformation);
            }
        } else {
            QIcon icon = QIcon::fromTheme(id);
            if (icon.isNull()) {
                icon = QIcon::fromTheme(QStringLiteral("application-x-executable"));
            }
            pixmap = icon.pixmap(wanted);
        }
        if (size) {
            *size = pixmap.size();
        }
        return pixmap;
    }
};

}

void install_icon_provider(QQmlEngine &engine)
{
    engine.addImageProvider(QStringLiteral("icon"), new IconProvider);
}

void set_icon_theme(const QString &name)
{
    if (!name.isEmpty()) {
        QIcon::setThemeName(name);
    }
}

}
