use core::pin::Pin;
use cxx_qt::{CxxQtThread, Threading};
use cxx_qt_lib::{QQmlEngine, QString};
use notify::{EventKind, RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use crate::config;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("cxx-qt-lib/qqmlengine.h");
        type QQmlEngine = cxx_qt_lib::QQmlEngine;

        include!("cxx-qt-lib/qguiapplication.h");
        type QGuiApplication = cxx_qt_lib::QGuiApplication;

        include!("shim.h");

        #[namespace = "ferrum"]
        fn clear_component_cache(engine: Pin<&mut QQmlEngine>);

        #[namespace = "ferrum"]
        fn keep_alive_without_windows(app: Pin<&mut QGuiApplication>);

        #[namespace = "ferrum"]
        fn use_layer_shell() -> bool;

        #[namespace = "ferrum"]
        fn register_types();

        #[namespace = "ferrum"]
        fn start_ipc_server(path: &QString) -> bool;

        #[namespace = "ferrum"]
        fn install_icon_provider(engine: Pin<&mut QQmlEngine>);
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(QString, entry)]
        #[qproperty(QString, dir)]
        type Runtime = super::RuntimeRust;
    }

    unsafe extern "RustQt" {
        #[qinvokable]
        fn start(self: Pin<&mut Runtime>);

        #[qinvokable]
        fn clear_cache(self: Pin<&mut Runtime>);

        #[qsignal]
        fn reload_requested(self: Pin<&mut Runtime>);
    }

    impl cxx_qt::Threading for Runtime {}
}

pub struct RuntimeRust {
    entry: QString,
    dir: QString,
}

impl Default for RuntimeRust {
    fn default() -> Self {
        let cfg = config::get();
        Self {
            entry: QString::from(cfg.entry_url.as_str()),
            dir: QString::from(cfg.dir.to_string_lossy().as_ref()),
        }
    }
}

static ENGINE: AtomicPtr<QQmlEngine> = AtomicPtr::new(std::ptr::null_mut());

pub fn register_engine(engine: Pin<&mut QQmlEngine>) {
    let ptr = unsafe { engine.get_unchecked_mut() as *mut QQmlEngine };
    ENGINE.store(ptr, Ordering::SeqCst);
}

pub fn use_layer_shell() -> bool {
    qobject::use_layer_shell()
}

pub fn start_ipc(path: &str) -> bool {
    qobject::start_ipc_server(&QString::from(path))
}

pub fn install_icons(engine: Pin<&mut QQmlEngine>) {
    qobject::install_icon_provider(engine);
}

pub fn register_types() {
    qobject::register_types();
}

pub fn keep_alive(app: Pin<&mut cxx_qt_lib::QGuiApplication>) {
    qobject::keep_alive_without_windows(app);
}

fn clear_engine_cache() {
    let ptr = ENGINE.load(Ordering::SeqCst);
    if ptr.is_null() {
        return;
    }
    let engine = unsafe { Pin::new_unchecked(&mut *ptr) };
    qobject::clear_component_cache(engine);
}

impl qobject::Runtime {
    pub fn start(self: Pin<&mut Self>) {
        let cfg = config::get();
        if cfg.cold {
            log!("ferrum: cold mode, watching disabled");
            return;
        }
        let thread = self.qt_thread();
        let dir = cfg.dir.clone();
        let settle = cfg.settle;
        let trace = cfg.trace;
        std::thread::spawn(move || watch(dir, settle, trace, thread));
    }

    pub fn clear_cache(self: Pin<&mut Self>) {
        clear_engine_cache();
        log!("ferrum: reloaded");
    }
}

const WATCHED: &[&str] = &[
    "qml", "js", "mjs", "json", "svg", "png", "jpg", "jpeg", "webp", "ttf", "otf",
];

fn relevant(event: &notify::Result<notify::Event>, trace: bool) -> bool {
    let Ok(event) = event else {
        return false;
    };
    let kind_ok = matches!(
        event.kind,
        EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)
    );
    if !kind_ok {
        return false;
    }
    let hit = event.paths.iter().any(|p| is_watched(p));
    if trace && hit {
        for path in &event.paths {
            log!("ferrum: change {}", path.display());
        }
    }
    hit
}

fn is_watched(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| WATCHED.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn watch(dir: PathBuf, settle: Duration, trace: bool, thread: CxxQtThread<qobject::Runtime>) {
    let (tx, rx) = mpsc::channel();
    let mut watcher = match notify::recommended_watcher(move |res| {
        let _ = tx.send(res);
    }) {
        Ok(w) => w,
        Err(e) => {
            log!("ferrum: watcher failed: {e}");
            return;
        }
    };
    if let Err(e) = watcher.watch(&dir, RecursiveMode::Recursive) {
        log!("ferrum: cannot watch {}: {e}", dir.display());
        return;
    }
    log!("ferrum: watching {}", dir.display());

    loop {
        let first = match rx.recv() {
            Ok(event) => event,
            Err(_) => return,
        };
        let mut touched = relevant(&first, trace);
        while let Ok(next) = rx.recv_timeout(settle) {
            touched |= relevant(&next, trace);
        }
        if !touched {
            continue;
        }
        let queued = thread.queue(|runtime| {
            runtime.reload_requested();
        });
        if queued.is_err() {
            return;
        }
    }
}
