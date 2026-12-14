import QtQml
import Ferrum.Mpris
import Ferrum.Notifications

QtObject {
    id: root

    property Connections media: Connections {
        target: Mpris

        function onTitleChanged() {
            console.log("media: " + Mpris.player + " | " + Mpris.status + " | " + Mpris.title + " | " + Mpris.artist + " | " + Mpris.album + " | len=" + Mpris.length + " art=" + Mpris.artUrl)
        }

        function onStatusChanged() {
            console.log("media status -> " + Mpris.status)
        }
    }

    property Connections notes: Connections {
        target: Notifications

        function onAvailableChanged() {
            console.log("notifications available=" + Notifications.available)
        }

        function onReceived(id, app, summary, body, icon, urgency, timeout) {
            console.log("notify #" + id + " [" + app + "] " + summary + " / " + body + " urgency=" + urgency + " timeout=" + timeout)
        }

        function onCountChanged() {
            console.log("notification count=" + Notifications.count)
        }
    }

    property Timer controls: Timer {
        interval: 4000
        running: true
        onTriggered: {
            Mpris.next()
            Mpris.playPause()
        }
    }

    property Timer cleanup: Timer {
        interval: 8000
        running: true
        onTriggered: {
            console.log("list before dismiss: " + Notifications.notificationsJson)
            Notifications.dismiss(1)
            Notifications.clearAll()
        }
    }
}
