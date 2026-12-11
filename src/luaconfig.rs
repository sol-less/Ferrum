use core::pin::Pin;
use cxx_qt::{CxxQtThread, Threading};
use cxx_qt_lib::{QString, QVariant};
use mlua::{Function, Lua, LuaOptions, LuaSerdeExt, StdLib, Table, Value};
use notify::{EventKind, RecursiveMode, Watcher};
use serde_json::Value as Json;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::config;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;

        include!("shim.h");

        #[namespace = "ferrum"]
        fn json_to_variant(json: &QString) -> QVariant;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(QVariant, data)]
        #[qproperty(QString, path)]
        #[qproperty(bool, exists)]
        #[qproperty(QString, error)]
        #[qproperty(i32, generation)]
        type Config = super::ConfigRust;
    }

    unsafe extern "RustQt" {
        #[qinvokable]
        fn get(self: &Config, path: &QString, fallback: &QVariant) -> QVariant;

        #[qinvokable]
        fn reload(self: Pin<&mut Config>);
    }

    impl cxx_qt::Threading for Config {}
    impl cxx_qt::Initialize for Config {}
}

#[derive(Default)]
pub struct ConfigRust {
    data: QVariant,
    path: QString,
    exists: bool,
    error: QString,
    generation: i32,
}

static CURRENT: Mutex<Json> = Mutex::new(Json::Null);

pub fn evaluate(path: &Path) -> Result<Json, String> {
    let source = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let lua = Lua::new_with(
        StdLib::MATH | StdLib::STRING | StdLib::TABLE | StdLib::OS | StdLib::UTF8,
        LuaOptions::default(),
    )
    .map_err(|e| e.to_string())?;
    let base = path.parent().map(Path::to_path_buf).unwrap_or_default();
    sandbox(&lua, &base).map_err(|e| e.to_string())?;

    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "configuration.lua".to_string());
    let value: Value = lua
        .load(&source)
        .set_name(format!("@{name}"))
        .eval()
        .map_err(|e| e.to_string())?;

    match value {
        Value::Nil => Ok(Json::Object(Default::default())),
        Value::Table(_) => {
            let options = mlua::DeserializeOptions::new().deny_unsupported_types(false);
            lua.from_value_with::<Json>(value, options)
                .map_err(|e| e.to_string())
        }
        other => Err(format!(
            "configuration must return a table, got {}",
            other.type_name()
        )),
    }
}

fn inside(base: &Path, relative: &str) -> mlua::Result<PathBuf> {
    let rel = Path::new(relative);
    let safe = rel
        .components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
    if rel.is_absolute() || !safe {
        return Err(mlua::Error::runtime(format!(
            "path must stay inside the config folder: {relative}"
        )));
    }
    Ok(base.join(rel))
}

fn sandbox(lua: &Lua, base: &Path) -> mlua::Result<()> {
    let globals = lua.globals();
    for name in ["dofile", "loadfile", "require", "collectgarbage", "load"] {
        globals.set(name, Value::Nil)?;
    }
    let os: Table = globals.get("os")?;
    for name in [
        "execute", "exit", "remove", "rename", "tmpname", "setlocale", "getenv",
    ] {
        os.set(name, Value::Nil)?;
    }

    let ferrum = lua.create_table()?;
    ferrum.set("version", env!("CARGO_PKG_VERSION"))?;
    ferrum.set("config_dir", base.to_string_lossy().to_string())?;
    ferrum.set(
        "home",
        std::env::var("HOME").unwrap_or_default(),
    )?;
    ferrum.set(
        "env",
        lua.create_function(|_, name: String| Ok(std::env::var(name).ok()))?,
    )?;
    ferrum.set(
        "hostname",
        lua.create_function(|_, ()| {
            let name = std::fs::read_to_string("/etc/hostname")
                .ok()
                .map(|s| s.trim().to_string())
                .or_else(|| std::env::var("HOSTNAME").ok())
                .unwrap_or_default();
            Ok(name)
        })?,
    )?;

    let root = base.to_path_buf();
    ferrum.set(
        "exists",
        lua.create_function(move |_, rel: String| Ok(inside(&root, &rel)?.exists()))?,
    )?;

    let root = base.to_path_buf();
    ferrum.set(
        "read",
        lua.create_function(move |_, rel: String| {
            let path = inside(&root, &rel)?;
            std::fs::read_to_string(&path)
                .map_err(|e| mlua::Error::runtime(format!("{}: {e}", path.display())))
        })?,
    )?;

    let root = base.to_path_buf();
    let depth = Arc::new(Mutex::new(0usize));
    ferrum.set(
        "include",
        lua.create_function(move |lua, rel: String| {
            let path = inside(&root, &rel)?;
            {
                let mut level = depth.lock().unwrap();
                if *level >= 8 {
                    return Err(mlua::Error::runtime("include nested too deeply"));
                }
                *level += 1;
            }
            let source = std::fs::read_to_string(&path)
                .map_err(|e| mlua::Error::runtime(format!("{}: {e}", path.display())));
            let result = source.and_then(|src| {
                lua.load(&src)
                    .set_name(format!("@{rel}"))
                    .eval::<Value>()
            });
            *depth.lock().unwrap() -= 1;
            result
        })?,
    )?;
    let hour: Function = lua.create_function(|lua, ()| {
        let date: Table = lua
            .globals()
            .get::<Table>("os")?
            .get::<Function>("date")?
            .call("*t")?;
        date.get::<i64>("hour")
    })?;
    ferrum.set("hour", hour)?;

    globals.set("ferrum", ferrum)?;
    Ok(())
}

fn lookup<'a>(value: &'a Json, path: &str) -> Option<&'a Json> {
    let mut current = value;
    for part in path.split('.').filter(|p| !p.is_empty()) {
        current = match current {
            Json::Object(map) => map.get(part)?,
            Json::Array(list) => list.get(part.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(current)
}

fn to_variant(value: &Json) -> QVariant {
    qobject::json_to_variant(&QString::from(value.to_string().as_str()))
}

fn apply(thread: &CxxQtThread<qobject::Config>, path: &Path) -> bool {
    let outcome = evaluate(path);
    let exists = path.exists();
    if let Ok(value) = &outcome {
        if let Ok(mut current) = CURRENT.lock() {
            *current = value.clone();
        }
    }
    thread
        .queue(move |mut cfg| {
            match outcome {
                Ok(value) => {
                    log!("ferrum: configuration loaded");
                    cfg.as_mut().set_data(to_variant(&value));
                    cfg.as_mut().set_error(QString::from(""));
                }
                Err(message) => {
                    log!("ferrum: configuration error: {message}");
                    cfg.as_mut().set_error(QString::from(message.as_str()));
                }
            }
            cfg.as_mut().set_exists(exists);
            let next = *cfg.generation() + 1;
            cfg.as_mut().set_generation(next);
        })
        .is_ok()
}

fn relevant(event: &notify::Result<notify::Event>) -> bool {
    match event {
        Ok(event) => {
            matches!(
                event.kind,
                EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)
            ) && event.paths.iter().any(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("lua"))
                    .unwrap_or(false)
            })
        }
        Err(_) => false,
    }
}

fn follow(thread: CxxQtThread<qobject::Config>, path: PathBuf, settle: Duration) {
    if !apply(&thread, &path) {
        return;
    }
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    loop {
        if !dir.is_dir() {
            std::thread::sleep(Duration::from_secs(1));
            if dir.is_dir() && !apply(&thread, &path) {
                return;
            }
            continue;
        }
        let (tx, rx) = mpsc::channel();
        let mut watcher = match notify::recommended_watcher(move |res| {
            let _ = tx.send(res);
        }) {
            Ok(w) => w,
            Err(e) => {
                log!("ferrum: cannot watch configuration: {e}");
                return;
            }
        };
        if watcher.watch(&dir, RecursiveMode::Recursive).is_err() {
            std::thread::sleep(Duration::from_secs(1));
            continue;
        }
        loop {
            let first = match rx.recv() {
                Ok(event) => event,
                Err(_) => break,
            };
            let mut touched = relevant(&first);
            while let Ok(next) = rx.recv_timeout(settle) {
                touched |= relevant(&next);
            }
            if touched && !apply(&thread, &path) {
                return;
            }
        }
    }
}

impl cxx_qt::Initialize for qobject::Config {
    fn initialize(mut self: Pin<&mut Self>) {
        let cfg = config::get();
        let path = cfg.config_path.clone();
        self.as_mut()
            .set_path(QString::from(path.to_string_lossy().as_ref()));
        let thread = self.qt_thread();
        let settle = cfg.settle;
        std::thread::spawn(move || follow(thread, path, settle));
    }
}

impl qobject::Config {
    pub fn get(&self, path: &QString, fallback: &QVariant) -> QVariant {
        let found = CURRENT
            .lock()
            .ok()
            .and_then(|current| lookup(&current, &path.to_string()).cloned());
        match found {
            Some(value) => to_variant(&value),
            None => fallback.clone(),
        }
    }

    pub fn reload(self: Pin<&mut Self>) {
        let path = config::get().config_path.clone();
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            apply(&thread, &path);
        });
    }
}
