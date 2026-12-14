import QtQml
import Ferrum.Config

QtObject {
    id: root

    function show(tag) {
        console.log(tag + " gen=" + Config.generation + " exists=" + Config.exists + " err=[" + Config.error + "]"
                    + " clock=" + (Config.data.clock ? Config.data.clock.format : "-")
                    + " accent=" + (Config.data.theme ? Config.data.theme.accent : "-")
                    + " dock=" + (Config.data.dock ? Config.data.dock.join(",") : "-")
                    + " get=" + Config.get("clock.seconds", "none")
                    + " fallback=" + Config.get("nope.here", "dflt"))
    }

    property Connections watch: Connections {
        target: Config
        function onGenerationChanged() { root.show("changed") }
    }
}
