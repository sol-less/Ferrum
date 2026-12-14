import QtQml
import Ferrum.Hyprland

QtObject {
    id: root

    property Connections watcher: Connections {
        target: Hyprland

        function onAvailableChanged() {
            console.log("available=" + Hyprland.available + " ws=" + Hyprland.activeWorkspace + " title=" + Hyprland.activeWindowTitle + " mon=" + Hyprland.focusedMonitor)
        }

        function onActiveWorkspaceChanged() {
            console.log("workspace now " + Hyprland.activeWorkspace + " class=" + Hyprland.activeWindowClass + " title=" + Hyprland.activeWindowTitle)
        }

        function onEventReceived(name, data) {
            console.log("event " + name + " | " + data)
        }
    }

    property Timer later: Timer {
        interval: 6000
        running: true
        onTriggered: {
            console.log("workspaces=" + Hyprland.workspacesJson.length + " bytes, clients=" + JSON.parse(Hyprland.clientsJson).length)
            console.log("dispatch reply: " + Hyprland.dispatch("workspace 3"))
            console.log("raw reply: " + Hyprland.request("j/activewindow"))
        }
    }
}
