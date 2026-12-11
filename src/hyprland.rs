use core::pin::Pin;
use cxx_qt::{CxxQtThread, Threading};
use cxx_qt_lib::QString;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(bool, available)]
        #[qproperty(i32, active_workspace, cxx_name = "activeWorkspace")]
        #[qproperty(QString, active_window_title, cxx_name = "activeWindowTitle")]
        #[qproperty(QString, active_window_class, cxx_name = "activeWindowClass")]
        #[qproperty(QString, focused_monitor, cxx_name = "focusedMonitor")]
        #[qproperty(QString, workspaces_json, cxx_name = "workspacesJson")]
        #[qproperty(QString, monitors_json, cxx_name = "monitorsJson")]
        #[qproperty(QString, clients_json, cxx_name = "clientsJson")]
        type Hyprland = super::HyprlandRust;
    }

    unsafe extern "RustQt" {
        #[qinvokable]
        fn dispatch(self: &Hyprland, command: &QString) -> QString;

        #[qinvokable]
        fn request(self: &Hyprland, command: &QString) -> QString;

        #[qsignal]
        #[cxx_name = "eventReceived"]
        fn event_received(self: Pin<&mut Hyprland>, name: QString, data: QString);
    }

    impl cxx_qt::Threading for Hyprland {}
    impl cxx_qt::Initialize for Hyprland {}
}

#[derive(Default)]
pub struct HyprlandRust {
    available: bool,
    active_workspace: i32,
    active_window_title: QString,
    active_window_class: QString,
    focused_monitor: QString,
    workspaces_json: QString,
    monitors_json: QString,
    clients_json: QString,
}

struct Snapshot {
    active_workspace: i32,
    active_window_title: String,
    active_window_class: String,
    focused_monitor: String,
    workspaces_json: String,
    monitors_json: String,
    clients_json: String,
}

fn socket_dir() -> Option<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")?;
    let signature = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    Some(PathBuf::from(runtime).join("hypr").join(signature))
}

fn send(command: &str) -> std::io::Result<String> {
    let dir = socket_dir().ok_or_else(|| std::io::Error::other("no hyprland instance"))?;
    let mut stream = UnixStream::connect(dir.join(".socket.sock"))?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.write_all(command.as_bytes())?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply)?;
    Ok(reply)
}

fn query(command: &str) -> String {
    send(command).unwrap_or_default()
}

fn snapshot() -> Snapshot {
    let workspaces = query("j/workspaces");
    let monitors = query("j/monitors");
    let clients = query("j/clients");
    let window: serde_json::Value = serde_json::from_str(&query("j/activewindow")).unwrap_or_default();
    let workspace: serde_json::Value =
        serde_json::from_str(&query("j/activeworkspace")).unwrap_or_default();
    let monitor_list: serde_json::Value = serde_json::from_str(&monitors).unwrap_or_default();

    let focused_monitor = monitor_list
        .as_array()
        .and_then(|list| list.iter().find(|m| m["focused"].as_bool() == Some(true)))
        .and_then(|m| m["name"].as_str())
        .unwrap_or_default()
        .to_string();

    Snapshot {
        active_workspace: workspace["id"].as_i64().unwrap_or(0) as i32,
        active_window_title: window["title"].as_str().unwrap_or_default().to_string(),
        active_window_class: window["class"].as_str().unwrap_or_default().to_string(),
        focused_monitor,
        workspaces_json: workspaces,
        monitors_json: monitors,
        clients_json: clients,
    }
}

fn publish(thread: &CxxQtThread<qobject::Hyprland>) -> bool {
    let snap = snapshot();
    thread
        .queue(move |mut hypr| {
            hypr.as_mut()
                .set_workspaces_json(QString::from(snap.workspaces_json.as_str()));
            hypr.as_mut()
                .set_monitors_json(QString::from(snap.monitors_json.as_str()));
            hypr.as_mut()
                .set_clients_json(QString::from(snap.clients_json.as_str()));
            hypr.as_mut()
                .set_active_window_title(QString::from(snap.active_window_title.as_str()));
            hypr.as_mut()
                .set_active_window_class(QString::from(snap.active_window_class.as_str()));
            hypr.as_mut()
                .set_focused_monitor(QString::from(snap.focused_monitor.as_str()));
            hypr.as_mut().set_active_workspace(snap.active_workspace);
            hypr.as_mut().set_available(true);
        })
        .is_ok()
}

fn follow(thread: CxxQtThread<qobject::Hyprland>) {
    let Some(dir) = socket_dir() else {
        log!("ferrum: hyprland not detected (HYPRLAND_INSTANCE_SIGNATURE unset)");
        return;
    };
    loop {
        match UnixStream::connect(dir.join(".socket2.sock")) {
            Ok(stream) => {
                if !publish(&thread) {
                    return;
                }
                for line in BufReader::new(stream).lines() {
                    let Ok(line) = line else { break };
                    let (name, data) = line.split_once(">>").unwrap_or((line.as_str(), ""));
                    let name = QString::from(name);
                    let data = QString::from(data);
                    let queued = thread.queue(move |mut hypr| {
                        hypr.as_mut().event_received(name, data);
                    });
                    if queued.is_err() || !publish(&thread) {
                        return;
                    }
                }
                let gone = thread.queue(|mut hypr| hypr.as_mut().set_available(false));
                if gone.is_err() {
                    return;
                }
            }
            Err(_) => {}
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

impl cxx_qt::Initialize for qobject::Hyprland {
    fn initialize(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        std::thread::spawn(move || follow(thread));
    }
}

impl qobject::Hyprland {
    pub fn request(&self, command: &QString) -> QString {
        QString::from(query(&command.to_string()).as_str())
    }

    pub fn dispatch(&self, command: &QString) -> QString {
        let reply = query(&format!("dispatch {}", command));
        QString::from(reply.as_str())
    }
}
