# Ferrum 1.0.0-prototype.4

QML shell runtime in Rust + cxx-qt with hot reload, layer-shell panels and system services.

## Build

    sudo pacman -S --needed rust qt6-base qt6-declarative qt6-wayland layer-shell-qt base-devel
    cargo build

If LayerShellQt is installed somewhere else, set `FERRUM_LAYERSHELL_PREFIX`. `FERRUM_NO_LAYER_SHELL=1` builds without panels.

## Run

    ferrum run [DIR] [--entry FILE] [--config FILE] [--import DIR]... [--cold] [--settle MS] [--trace] [--no-layers]
    ferrum check [DIR] [--entry FILE] [--config FILE]

Ferrum ignores SIGHUP and never fails on a closed terminal, so `ferrum run & disown` keeps running after the terminal closes. For autostart, put `exec-once = ferrum run` in your Hyprland config.

`DIR` defaults to `$FERRUM_DIR`, then `~/.config/ferrum`. `shell.qml` in it is the entry point and is reloaded on save.

## QML API

Everything except panels lives in one module: `import Ferrum` gives `Hyprland`, `Mpris`, `Notifications`, `Config` and `Runtime`. Panels and monitors come from `import Ferrum.Shell`.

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
| `width height color visible` | as on a normal window |

`Screens.screens` lists the monitors and updates on hotplug. One panel per monitor:

    Instantiator {
        model: Screens.screens
        delegate: PanelWindow {
            required property var modelData
            screen: modelData
        }
    }

### Hyprland

Properties: `available`, `activeWorkspace`, `activeWindowTitle`, `activeWindowClass`, `focusedMonitor`, `workspacesJson`, `monitorsJson`, `clientsJson`.
Methods: `dispatch(command)`, `request(command)` (for example `request("j/devices")`).
Signal: `eventReceived(name, data)` carries every raw Hyprland event.

### Mpris

Properties: `hasPlayer`, `player`, `status`, `title`, `artist`, `album`, `artUrl`, `length`, `position`.
Methods: `playPause()`, `play()`, `pause()`, `next()`, `previous()`, `stop()`.
The playing player wins, otherwise the first one found.

### Notifications

Ferrum becomes the notification daemon (fails quietly if dunst, mako or similar already owns the name).
Properties: `available`, `count`, `notificationsJson`.
Methods: `dismiss(id)`, `invokeAction(id, key)`, `clearAll()`.
Signal: `received(id, appName, summary, body, icon, urgency, timeout)`.

### Config

Your settings live in `~/.config/ferrum/config/configuration.lua` (override with `--config FILE` or `FERRUM_CONFIG`). The file returns a table and may use real Lua (conditions, functions, helpers). It reloads on save without restarting the shell, and a broken edit keeps the last good values and reports the error.

    return {
      clock = { format = "HH:mm", seconds = false },
      theme = { mode = ferrum.hour() >= 18 and "dark" or "light" },
      dock = { "firefox", "kitty" },
    }

QML: `Config.data.clock.format`, `Config.get("clock.seconds", false)`, `Config.error`, `Config.exists`, `Config.generation`, `Config.reload()`.

Inside the file the standard `math`, `string`, `table`, `utf8` and a trimmed `os` (date, time, clock, difftime) are available. `ferrum` adds `version`, `home`, `config_dir`, `env(name)`, `hostname()`, `hour()`, `exists(rel)`, `read(rel)` and `include(rel)`; the last three only reach files inside the config folder. There is no `io`, `require` or `os.execute`.

`ferrum check` validates the file and prints Lua errors with line numbers.

### Runtime


`Runtime.dir` and `Runtime.entry` give the config directory and entry URL.

## Examples

`examples/lua` the Lua config with its QML reader, `examples/hello` plain window, `examples/bar` bar on every monitor with workspaces, title, clock, media and notifications, `examples/hyprland` and `examples/services` print service output.

## Not yet

System tray, PipeWire, UPower, Bluetooth, networking, screencopy, session lock, idle inhibit.
