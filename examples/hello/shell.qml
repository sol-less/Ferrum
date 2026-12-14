import QtQuick
import QtQuick.Window
import Ferrum.Runtime

Window {
    width: 420
    height: 220
    visible: true
    title: "Ferrum"
    color: "#14110f"

    Text {
        anchors.centerIn: parent
        color: "#f2e7dc"
        font.pixelSize: 32
        text: "Hello, Ferrum"
    }

    Component.onCompleted: console.log("shell loaded from " + Runtime.dir)
}
