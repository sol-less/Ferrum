use core::pin::Pin;
use cxx_qt::{CxxQtThread, Threading};
use cxx_qt_lib::QString;
use std::collections::HashMap;
use std::sync::Mutex;
use zbus::blocking::connection::Builder;
use zbus::blocking::Connection;
use zbus::zvariant::OwnedValue;

use crate::bus;

const PATH: &str = "/org/freedesktop/Notifications";
const NAME: &str = "org.freedesktop.Notifications";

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
        #[qproperty(i32, count)]
        #[qproperty(QString, notifications_json, cxx_name = "notificationsJson")]
        type Notifications = super::NotificationsRust;
    }

    unsafe extern "RustQt" {
        #[qinvokable]
        fn dismiss(self: Pin<&mut Notifications>, id: u32);

        #[qinvokable]
        #[cxx_name = "invokeAction"]
        fn invoke_action(self: Pin<&mut Notifications>, id: u32, key: &QString);

        #[qinvokable]
        #[cxx_name = "clearAll"]
        fn clear_all(self: Pin<&mut Notifications>);

        #[qsignal]
        fn received(
            self: Pin<&mut Notifications>,
            id: u32,
            app_name: QString,
            summary: QString,
            body: QString,
            icon: QString,
            urgency: i32,
            timeout: i32,
        );
    }

    impl cxx_qt::Threading for Notifications {}
    impl cxx_qt::Initialize for Notifications {}
}

#[derive(Default)]
pub struct NotificationsRust {
    available: bool,
    count: i32,
    notifications_json: QString,
}

#[derive(Clone)]
struct Item {
    id: u32,
    app_name: String,
    app_icon: String,
    summary: String,
    body: String,
    actions: Vec<String>,
    urgency: i32,
    timeout: i32,
}

struct State {
    next_id: u32,
    items: Vec<Item>,
}

static STATE: Mutex<State> = Mutex::new(State {
    next_id: 1,
    items: Vec::new(),
});
static QT: Mutex<Option<CxxQtThread<qobject::Notifications>>> = Mutex::new(None);
static CONN: Mutex<Option<Connection>> = Mutex::new(None);

fn to_json(items: &[Item]) -> String {
    let list: Vec<serde_json::Value> = items
        .iter()
        .map(|i| {
            serde_json::json!({
                "id": i.id,
                "appName": i.app_name,
                "appIcon": i.app_icon,
                "summary": i.summary,
                "body": i.body,
                "actions": i.actions,
                "urgency": i.urgency,
                "timeout": i.timeout,
            })
        })
        .collect();
    serde_json::Value::Array(list).to_string()
}

fn snapshot() -> (String, i32) {
    let state = STATE.lock().unwrap();
    (to_json(&state.items), state.items.len() as i32)
}

fn push_list(thread: &CxxQtThread<qobject::Notifications>) {
    let (json, count) = snapshot();
    let _ = thread.queue(move |mut n| {
        n.as_mut().set_notifications_json(QString::from(json.as_str()));
        n.as_mut().set_count(count);
    });
}

fn emit(signal: &'static str, id: u32, argument: SignalArg) {
    std::thread::spawn(move || {
        let conn = CONN.lock().ok().and_then(|c| c.clone());
        let Some(conn) = conn else { return };
        let _ = match argument {
            SignalArg::Reason(reason) => {
                conn.emit_signal(None::<&str>, PATH, NAME, signal, &(id, reason))
            }
            SignalArg::Key(key) => conn.emit_signal(None::<&str>, PATH, NAME, signal, &(id, key)),
        };
    });
}

enum SignalArg {
    Reason(u32),
    Key(String),
}

struct Server;

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Server {
    fn get_capabilities(&self) -> Vec<String> {
        ["body", "actions", "icon-static", "persistence"]
            .iter()
            .map(|s| s.to_string())
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
    ) -> u32 {
        let urgency = hints
            .get("urgency")
            .and_then(|v| u8::try_from(v).ok())
            .unwrap_or(1) as i32;
        let id;
        {
            let mut state = STATE.lock().unwrap();
            id = if replaces_id != 0 {
                replaces_id
            } else {
                let next = state.next_id;
                state.next_id += 1;
                next
            };
            let item = Item {
                id,
                app_name: app_name.clone(),
                app_icon: app_icon.clone(),
                summary: summary.clone(),
                body: body.clone(),
                actions,
                urgency,
                timeout: expire_timeout,
            };
            match state.items.iter_mut().find(|i| i.id == id) {
                Some(existing) => *existing = item,
                None => state.items.push(item),
            }
        }
        let thread = QT.lock().ok().and_then(|t| t.clone());
        if let Some(thread) = thread {
            push_list(&thread);
            let _ = thread.queue(move |mut n| {
                n.as_mut().received(
                    id,
                    QString::from(app_name.as_str()),
                    QString::from(summary.as_str()),
                    QString::from(body.as_str()),
                    QString::from(app_icon.as_str()),
                    urgency,
                    expire_timeout,
                );
            });
        }
        id
    }

    fn close_notification(&self, id: u32) {
        let removed = {
            let mut state = STATE.lock().unwrap();
            let before = state.items.len();
            state.items.retain(|i| i.id != id);
            before != state.items.len()
        };
        if removed {
            if let Some(thread) = QT.lock().ok().and_then(|t| t.clone()) {
                push_list(&thread);
            }
            emit("NotificationClosed", id, SignalArg::Reason(3));
        }
    }

    fn get_server_information(&self) -> (String, String, String, String) {
        (
            "Ferrum".to_string(),
            "Ferrum".to_string(),
            env!("CARGO_PKG_VERSION").to_string(),
            "1.2".to_string(),
        )
    }
}

fn serve(thread: CxxQtThread<qobject::Notifications>) {
    let Some(_) = bus::session() else { return };
    let built = Builder::session()
        .and_then(|b| b.name(NAME))
        .and_then(|b| b.serve_at(PATH, Server))
        .and_then(|b| b.build());
    match built {
        Ok(conn) => {
            if let Ok(mut slot) = CONN.lock() {
                *slot = Some(conn);
            }
            if let Ok(mut slot) = QT.lock() {
                *slot = Some(thread.clone());
            }
            let _ = thread.queue(|mut n| n.as_mut().set_available(true));
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            }
        }
        Err(e) => {
            log!("ferrum: notification server unavailable ({e}), another daemon may own {NAME}");
        }
    }
}

impl cxx_qt::Initialize for qobject::Notifications {
    fn initialize(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        std::thread::spawn(move || serve(thread));
    }
}

impl qobject::Notifications {
    pub fn dismiss(mut self: Pin<&mut Self>, id: u32) {
        let removed = {
            let mut state = STATE.lock().unwrap();
            let before = state.items.len();
            state.items.retain(|i| i.id != id);
            before != state.items.len()
        };
        if removed {
            let (json, count) = snapshot();
            self.as_mut().set_notifications_json(QString::from(json.as_str()));
            self.as_mut().set_count(count);
            emit("NotificationClosed", id, SignalArg::Reason(2));
        }
    }

    pub fn invoke_action(self: Pin<&mut Self>, id: u32, key: &QString) {
        emit("ActionInvoked", id, SignalArg::Key(key.to_string()));
    }

    pub fn clear_all(mut self: Pin<&mut Self>) {
        let ids: Vec<u32> = {
            let mut state = STATE.lock().unwrap();
            let ids = state.items.iter().map(|i| i.id).collect();
            state.items.clear();
            ids
        };
        self.as_mut().set_notifications_json(QString::from("[]"));
        self.as_mut().set_count(0);
        for id in ids {
            emit("NotificationClosed", id, SignalArg::Reason(2));
        }
    }
}
