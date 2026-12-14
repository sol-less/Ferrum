# Ferrum 1.0.0-prototype.8

QML shell runtime in Rust + cxx-qt with hot reload, layer-shell panels and system services.

## Build

    sudo pacman -S --needed rust qt6-base qt6-declarative qt6-wayland layer-shell-qt base-devel
    cargo build

If LayerShellQt is installed somewhere else, set `FERRUM_LAYERSHELL_PREFIX`. `FERRUM_NO_LAYER_SHELL=1` builds without panels.

## Run

    ferrum run [DIR] [--entry FILE] [--config FILE] [--import DIR]... [--cold] [--settle MS] [--trace] [--no-layers] [--socket FILE] [--force]
    ferrum check [DIR] [--entry FILE] [--config FILE]
    ferrum call <NAME> <SECTION> [VALUE]...
    ferrum call --list

Ferrum ignores SIGHUP and never fails on a closed terminal, so `ferrum run & disown` keeps running after the terminal closes. For autostart, put `exec-once = ferrum run` in your Hyprland config.

A second `ferrum run` refuses to start while one is already running (use `--force` to override).

`DIR` defaults to `$FERRUM_DIR`, then `~/.config/ferrum`. `shell.qml` in it is the entry point and is reloaded on save.

## QML API

Each service is its own module: `Ferrum.Shell` (panels and monitors), `Ferrum.Hyprland`, `Ferrum.Mpris`, `Ferrum.Notifications`, `Ferrum.Config`, `Ferrum.System`, `Ferrum.Io` and `Ferrum.Runtime`. Services start when your QML first uses them.

### Ferrum.Shell

`PanelWindow` is a layer-shell window.

| Property | Meaning |
|---|---|
| `anchors { top bottom left right }` | edges to stick to |
| `margins { top bottom left right }` | gap to the edges |
| `exclusiveZone` | pixels reserved (0 none, -1 ignore other zones) |
| `layer` | `PanelWindow.Background / Bottom / Top / Overlay` |
| `keyboard` | `PanelWindow.FocusNone / FocusOnDemand / FocusExclusive` |
| `scope` | namespace string for compositor rules |
| `screen` | which monitor |
| `mask` | an item: only that area receives input, the rest of the window lets clicks through |
| `width height color visible` | as on a normal window |

Resizing a panel after it is on screen only works with newer layer-shell-qt (6.x). To stay compatible, make the panel full width or height and use `mask` on the part you draw, as Cornea's dock does.

`Screens.screens` lists the monitors and updates on hotplug. One panel per monitor:

    Instantiator {
        model: Screens.screens
        delegate: PanelWindow {
            required property var modelData
            screen: modelData
        }
    }

### Ferrum.Ipc and `ferrum call`

`IpcHandler` makes functions in your QML callable from a terminal or a keybind:

    import Ferrum.Ipc

    IpcHandler {
        name: "theme"
        function toggle() { return "toggled" }
        function mode(value) { return "mode is " + value }
        function add(a: int, b: int): int { return a + b }
    }

    ferrum call theme toggle
    ferrum call theme mode dark
    ferrum call theme add 2 40
    ferrum call --list

`NAME` is the handler name, `SECTION` is the function, and every `VALUE` after it is an argument. Arguments arrive as strings, or are converted when the function declares a type (`int`, `real`, `bool`). Whatever the function returns is printed (objects and lists as JSON). Errors go to stderr with exit code 1: unknown handler, unknown function, wrong number of arguments, or an argument that does not convert. `enabled: false` hides a handler.

The socket is `$XDG_RUNTIME_DIR/ferrum.sock`; `--socket FILE` or `FERRUM_SOCKET` changes it.

### Ferrum.Apps

`Apps` reads desktop entries from `$XDG_DATA_HOME`, `$XDG_DATA_DIRS` and the Flatpak export folders, skipping hidden entries and ones for other desktops, and updates when files are added or removed.

Properties: `entries` (list of objects: `id`, `name`, `genericName`, `comment`, `icon`, `exec`, `terminal`, `categories`, `keywords`, `wmClass`, `path`, `file`) and `count`.
Methods: `launch(id)`, `exec(command)` (run a shell command detached), `find(id)`, `resolve(name)` (best match by id, short id, window class, name or program), `search(query)` (ranked list), `setIconTheme(name)`, `reload()`.

Icons: `Image { source: "image://icon/" + entry.icon }` draws theme icons by name, absolute paths, and a generic icon when missing. Set the theme with `Apps.setIconTheme("Adwaita")` if Qt does not pick yours up.

### Ferrum.Hyprland

Properties: `available`, `activeWorkspace`, `activeWindowTitle`, `activeWindowClass`, `focusedMonitor`, `workspacesJson`, `monitorsJson`, `clientsJson`.
Methods: `dispatch(command)`, `request(command)` (for example `request("j/devices")`).
Signal: `eventReceived(name, data)` carries every raw Hyprland event.

### Ferrum.Mpris

Properties: `hasPlayer`, `player`, `status`, `title`, `artist`, `album`, `artUrl`, `length`, `position`.
Methods: `playPause()`, `play()`, `pause()`, `next()`, `previous()`, `stop()`.
The playing player wins, otherwise the first one found.

### Ferrum.Notifications

Ferrum becomes the notification daemon (fails quietly if dunst, mako or similar already owns the name).
Properties: `available`, `count`, `notificationsJson`.
Methods: `dismiss(id)`, `invokeAction(id, key)`, `clearAll()`.
Signal: `received(id, appName, summary, body, icon, urgency, timeout)`.

### Ferrum.Config

Your settings live in `~/.config/ferrum/config/configuration.lua` (override with `--config FILE` or `FERRUM_CONFIG`). The file returns a table and may use real Lua (conditions, functions, helpers). It reloads on save without restarting the shell, and a broken edit keeps the last good values and reports the error.

    return {
      clock = { format = "HH:mm", seconds = false },
      theme = { mode = ferrum.hour() >= 18 and "dark" or "light" },
      dock = { "firefox", "kitty" },
    }

QML: `Config.data.clock.format`, `Config.get("clock.seconds", false)`, `Config.error`, `Config.exists`, `Config.generation`, `Config.reload()`.

Inside the file the standard `math`, `string`, `table`, `utf8` and a trimmed `os` (date, time, clock, difftime) are available. `ferrum` adds `version`, `home`, `config_dir`, `env(name)`, `hostname()`, `hour()`, `exists(rel)`, `read(rel)` and `include(rel)`; the last three only reach files inside the config folder. There is no `io`, `require` or `os.execute`.

`ferrum check` validates the file and prints Lua errors with line numbers.

### Ferrum.System

Properties: `cpu` (percent), `memory` (percent), `memoryUsed` and `memoryTotal` (GB), `temperature` (Celsius, -1 when no sensor is found), `uptime` (seconds), `hasBattery`, `battery` (percent) and `charging`. Sampled every two seconds.

### Ferrum.Io

`Files` reads and watches files.

Methods: `read(path)` (empty string if missing), `exists(path)`, `expand(path)` (resolves `~` and `file://`), `watch(path)`, `env(name)`, `home()`, `configHome()`, `stateHome()`, `cacheHome()`.
Signal: `fileChanged(path)`, sent once per change (debounced) for every path you passed to `watch`. Replacing a file atomically (write then rename, as theme tools do) is detected.

    Component.onCompleted: Files.watch("~/.local/state/x.json")
    Connections {
        target: Files
        function onFileChanged(path) { text = Files.read(path) }
    }

`Sockets` is a client for local (unix) sockets that speak lines of text. It reconnects every two seconds, so the service may start later than your shell.

Methods: `connect(name, path)`, `disconnect(name)`, `send(name, line)` (true if sent), `isConnected(name)`.
Signals: `lineReceived(name, line)`, `connectionChanged(name, connected)`.

    Component.onCompleted: Sockets.connect("theme", "/run/user/1000/iris-theme.sock")
    Connections {
        target: Sockets
        function onLineReceived(name, line) { console.log(name, line) }
    }

### Ferrum.Runtime


`Runtime.dir` and `Runtime.entry` give the config directory and entry URL.

## Examples

`examples/lua` the Lua config with its QML reader, `examples/hello` plain window, `examples/bar` bar on every monitor with workspaces, title, clock, media and notifications, `examples/hyprland` and `examples/services` print service output.

## Not yet

System tray, PipeWire, UPower, Bluetooth, networking, screencopy, session lock, idle inhibit.
