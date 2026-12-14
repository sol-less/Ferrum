use core::pin::Pin;
use cxx_qt::{CxxQtThread, Threading};
use cxx_qt_lib::QString;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::sync::Mutex;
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
        type Sockets = super::SocketsRust;
    }

    unsafe extern "RustQt" {
        #[qinvokable]
        fn connect(self: &Sockets, id: &QString, path: &QString);

        #[qinvokable]
        fn disconnect(self: &Sockets, id: &QString);

        #[qinvokable]
        fn send(self: &Sockets, id: &QString, line: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "isConnected"]
        fn is_connected(self: &Sockets, id: &QString) -> bool;

        #[qsignal]
        #[cxx_name = "lineReceived"]
        fn line_received(self: Pin<&mut Sockets>, id: QString, line: QString);

        #[qsignal]
        #[cxx_name = "connectionChanged"]
        fn connection_changed(self: Pin<&mut Sockets>, id: QString, connected: bool);
    }

    impl cxx_qt::Threading for Sockets {}
    impl cxx_qt::Initialize for Sockets {}
}

#[derive(Default)]
pub struct SocketsRust {}

struct Conn {
    generation: u64,
    writer: Option<UnixStream>,
}

static CONNS: Mutex<Option<HashMap<String, Conn>>> = Mutex::new(None);
static QT: Mutex<Option<CxxQtThread<qobject::Sockets>>> = Mutex::new(None);
static COUNTER: Mutex<u64> = Mutex::new(0);

fn current(id: &str, generation: u64) -> bool {
    CONNS
        .lock()
        .ok()
        .and_then(|guard| guard.as_ref().and_then(|map| map.get(id).map(|c| c.generation == generation)))
        .unwrap_or(false)
}

fn announce(id: &str, connected: bool) {
    let thread = QT.lock().ok().and_then(|t| t.clone());
    if let Some(thread) = thread {
        let id = id.to_string();
        let _ = thread.queue(move |mut sockets| {
            sockets
                .as_mut()
                .connection_changed(QString::from(id.as_str()), connected);
        });
    }
}

fn run(id: String, path: String, generation: u64) {
    while current(&id, generation) {
        match UnixStream::connect(&path) {
            Ok(stream) => {
                if let Ok(writer) = stream.try_clone() {
                    if let Ok(mut guard) = CONNS.lock() {
                        if let Some(conn) = guard.as_mut().and_then(|map| map.get_mut(&id)) {
                            if conn.generation == generation {
                                conn.writer = Some(writer);
                            }
                        }
                    }
                }
                announce(&id, true);
                for line in BufReader::new(stream).lines() {
                    let Ok(line) = line else { break };
                    if !current(&id, generation) {
                        return;
                    }
                    let thread = QT.lock().ok().and_then(|t| t.clone());
                    let Some(thread) = thread else { continue };
                    let id = id.clone();
                    let _ = thread.queue(move |mut sockets| {
                        sockets
                            .as_mut()
                            .line_received(QString::from(id.as_str()), QString::from(line.as_str()));
                    });
                }
                if let Ok(mut guard) = CONNS.lock() {
                    if let Some(conn) = guard.as_mut().and_then(|map| map.get_mut(&id)) {
                        if conn.generation == generation {
                            conn.writer = None;
                        }
                    }
                }
                if current(&id, generation) {
                    announce(&id, false);
                }
            }
            Err(_) => {}
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

impl cxx_qt::Initialize for qobject::Sockets {
    fn initialize(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        if let Ok(mut slot) = QT.lock() {
            *slot = Some(thread);
        }
    }
}

impl qobject::Sockets {
    pub fn connect(&self, id: &QString, path: &QString) {
        let id = id.to_string();
        let path = path.to_string();
        let generation = {
            let mut counter = COUNTER.lock().unwrap();
            *counter += 1;
            *counter
        };
        if let Ok(mut guard) = CONNS.lock() {
            let map = guard.get_or_insert_with(HashMap::new);
            map.insert(
                id.clone(),
                Conn {
                    generation,
                    writer: None,
                },
            );
        }
        std::thread::spawn(move || run(id, path, generation));
    }

    pub fn disconnect(&self, id: &QString) {
        if let Ok(mut guard) = CONNS.lock() {
            if let Some(map) = guard.as_mut() {
                map.remove(&id.to_string());
            }
        }
    }

    pub fn send(&self, id: &QString, line: &QString) -> bool {
        let mut writer = match CONNS.lock() {
            Ok(guard) => guard
                .as_ref()
                .and_then(|map| map.get(&id.to_string()))
                .and_then(|conn| conn.writer.as_ref())
                .and_then(|w| w.try_clone().ok()),
            Err(_) => None,
        };
        let Some(writer) = writer.as_mut() else {
            return false;
        };
        let mut text = line.to_string();
        text.push('\n');
        writer.write_all(text.as_bytes()).is_ok()
    }

    pub fn is_connected(&self, id: &QString) -> bool {
        CONNS
            .lock()
            .ok()
            .and_then(|guard| {
                guard
                    .as_ref()
                    .and_then(|map| map.get(&id.to_string()).map(|c| c.writer.is_some()))
            })
            .unwrap_or(false)
    }
}
