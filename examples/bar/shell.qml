import QtQuick
import QtQml
import Ferrum.Shell
import Ferrum.Hyprland
import Ferrum.Mpris
import Ferrum.Notifications

Instantiator {
    model: Screens.screens

    delegate: PanelWindow {
        id: bar
        required property var modelData

        property var workspaces: {
            try {
                return JSON.parse(Hyprland.workspacesJson).sort((a, b) => a.id - b.id)
            } catch (e) {
                return []
            }
        }

        screen: modelData
        layer: PanelWindow.Top
        exclusiveZone: height
        keyboard: PanelWindow.FocusNone
        scope: "ferrum-bar"

        anchors {
            top: true
            left: true
            right: true
        }

        margins {
            top: 6
            left: 8
            right: 8
        }

        height: 36
        color: "#1c1714"
        visible: true

        Row {
            id: dots
            anchors.verticalCenter: parent.verticalCenter
            anchors.left: parent.left
            anchors.leftMargin: 14
            spacing: 6

            Repeater {
                model: bar.workspaces

                delegate: Rectangle {
                    required property var modelData

                    width: modelData.id === Hyprland.activeWorkspace ? 22 : 9
                    height: 9
                    radius: 4.5
                    color: modelData.id === Hyprland.activeWorkspace ? "#f2b27a" : "#6b5a4e"

                    Behavior on width {
                        NumberAnimation { duration: 140 }
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: Hyprland.dispatch("workspace " + parent.modelData.id)
                    }
                }
            }
        }

        Text {
            anchors.verticalCenter: parent.verticalCenter
            anchors.left: dots.right
            anchors.leftMargin: 18
            width: Math.max(0, clock.x - x - 18)
            elide: Text.ElideRight
            color: "#f2e7dc"
            font.pixelSize: 14
            text: Hyprland.activeWindowTitle
        }

        Text {
            id: clock
            anchors.centerIn: parent
            color: "#f2e7dc"
            font.pixelSize: 15
            text: Qt.formatTime(new Date(), "hh:mm")
        }

        Row {
            anchors.verticalCenter: parent.verticalCenter
            anchors.right: parent.right
            anchors.rightMargin: 14
            spacing: 16

            Text {
                visible: Mpris.hasPlayer
                color: "#c9b8a8"
                font.pixelSize: 14
                text: (Mpris.status === "Playing" ? "▶ " : "⏸ ") + Mpris.title
            }

            Text {
                color: Notifications.count > 0 ? "#f2b27a" : "#6b5a4e"
                font.pixelSize: 14
                text: "● " + Notifications.count
            }
        }

        Timer {
            interval: 1000
            running: true
            repeat: true
            onTriggered: clock.text = Qt.formatTime(new Date(), "hh:mm")
        }
    }
}
