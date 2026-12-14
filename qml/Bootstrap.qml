import QtQml
import Ferrum.Runtime

QtObject {
    id: root

    property var current: null

    function unload() {
        if (current) {
            current.destroy()
            current = null
        }
    }

    function finish(component) {
        if (component.status === Component.Ready) {
            current = component.createObject(null)
            if (!current)
                console.error("ferrum: entry created no object")
        } else if (component.status === Component.Error) {
            console.error(component.errorString())
        }
    }

    function load() {
        const component = Qt.createComponent(Runtime.entry, Component.PreferSynchronous)
        if (component.status === Component.Loading) {
            component.statusChanged.connect(function () {
                root.finish(component)
            })
        } else {
            finish(component)
        }
    }

    property Connections watcher: Connections {
        target: Runtime

        function onReload_requested() {
            root.unload()
            Runtime.clear_cache()
            Qt.callLater(root.load)
        }
    }

    Component.onCompleted: {
        Runtime.start()
        load()
    }
}
