use core::pin::Pin;
use cxx_qt::{CxxQtThread, Threading};
use cxx_qt_lib::QString;
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::{HashSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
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
        type Files = super::FilesRust;
    }

    unsafe extern "RustQt" {
        #[qinvokable]
        fn read(self: &Files, path: &QString) -> QString;

        #[qinvokable]
        fn exists(self: &Files, path: &QString) -> bool;

        #[qinvokable]
        fn expand(self: &Files, path: &QString) -> QString;

        #[qinvokable]
        fn watch(self: &Files, path: &QString);

        #[qinvokable]
        fn env(self: &Files, name: &QString) -> QString;

        #[qinvokable]
        fn home(self: &Files) -> QString;

        #[qinvokable]
        #[cxx_name = "configHome"]
        fn config_home(self: &Files) -> QString;

        #[qinvokable]
        #[cxx_name = "stateHome"]
        fn state_home(self: &Files) -> QString;

        #[qinvokable]
        #[cxx_name = "cacheHome"]
        fn cache_home(self: &Files) -> QString;

        #[qsignal]
        #[cxx_name = "fileChanged"]
        fn file_changed(self: Pin<&mut Files>, path: QString);
    }

    impl cxx_qt::Threading for Files {}
    impl cxx_qt::Initialize for Files {}
}

#[derive(Default)]
pub struct FilesRust {}

struct Hub {
    watcher: RecommendedWatcher,
    dirs: HashSet<PathBuf>,
}

static HUB: Mutex<Option<Hub>> = Mutex::new(None);
static FILES: Mutex<Option<HashMap<PathBuf, String>>> = Mutex::new(None);

fn home_dir() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

fn xdg(name: &str, fallback: &str) -> PathBuf {
    match std::env::var_os(name) {
        Some(value) if !value.is_empty() => PathBuf::from(value),
        _ => home_dir().join(fallback),
    }
}

fn expand_path(raw: &str) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("file://") {
        return PathBuf::from(rest);
    }
    if raw == "~" {
        return home_dir();
    }
    if let Some(rest) = raw.strip_prefix("~/") {
        return home_dir().join(rest);
    }
    PathBuf::from(raw)
}

fn text(path: &Path) -> QString {
    QString::from(path.to_string_lossy().as_ref())
}

fn start(thread: CxxQtThread<qobject::Files>) {
    let (tx, rx) = mpsc::channel::<String>();
    let watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(event) = res else { return };
        let relevant = matches!(
            event.kind,
            EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)
        );
        if !relevant {
            return;
        }
        let guard = FILES.lock().ok();
        let Some(files) = guard.as_ref().and_then(|g| g.as_ref()) else {
            return;
        };
        for path in &event.paths {
            if let Some(original) = files.get(path) {
                let _ = tx.send(original.clone());
            }
        }
    });
    let watcher = match watcher {
        Ok(w) => w,
        Err(e) => {
            log!("ferrum: file watching unavailable: {e}");
            return;
        }
    };
    if let Ok(mut hub) = HUB.lock() {
        *hub = Some(Hub {
            watcher,
            dirs: HashSet::new(),
        });
    }

    loop {
        let Ok(first) = rx.recv() else { return };
        let mut changed = HashSet::new();
        changed.insert(first);
        while let Ok(next) = rx.recv_timeout(Duration::from_millis(60)) {
            changed.insert(next);
        }
        for path in changed {
            let queued = thread.queue(move |mut files| {
                files.as_mut().file_changed(QString::from(path.as_str()));
            });
            if queued.is_err() {
                return;
            }
        }
    }
}

impl cxx_qt::Initialize for qobject::Files {
    fn initialize(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        std::thread::spawn(move || start(thread));
    }
}

impl qobject::Files {
    pub fn read(&self, path: &QString) -> QString {
        let path = expand_path(&path.to_string());
        QString::from(std::fs::read_to_string(path).unwrap_or_default().as_str())
    }

    pub fn exists(&self, path: &QString) -> bool {
        expand_path(&path.to_string()).exists()
    }

    pub fn expand(&self, path: &QString) -> QString {
        text(&expand_path(&path.to_string()))
    }

    pub fn watch(&self, path: &QString) {
        let original = path.to_string();
        let expanded = expand_path(&original);
        if let Ok(mut files) = FILES.lock() {
            files
                .get_or_insert_with(HashMap::new)
                .insert(expanded.clone(), original);
        }
        let Some(dir) = expanded.parent().map(Path::to_path_buf) else {
            return;
        };
        if let Ok(mut hub) = HUB.lock() {
            if let Some(hub) = hub.as_mut() {
                if !hub.dirs.contains(&dir) && dir.is_dir() {
                    if hub.watcher.watch(&dir, RecursiveMode::NonRecursive).is_ok() {
                        hub.dirs.insert(dir);
                    }
                }
            }
        }
    }

    pub fn env(&self, name: &QString) -> QString {
        QString::from(std::env::var(name.to_string()).unwrap_or_default().as_str())
    }

    pub fn home(&self) -> QString {
        text(&home_dir())
    }

    pub fn config_home(&self) -> QString {
        text(&xdg("XDG_CONFIG_HOME", ".config"))
    }

    pub fn state_home(&self) -> QString {
        text(&xdg("XDG_STATE_HOME", ".local/state"))
    }

    pub fn cache_home(&self) -> QString {
        text(&xdg("XDG_CACHE_HOME", ".cache"))
    }
}
