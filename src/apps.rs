use core::pin::Pin;
use cxx_qt::{CxxQtThread, Threading};
use cxx_qt_lib::{QString, QVariant};
use notify::{RecursiveMode, Watcher};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::sync::Mutex;
use std::time::Duration;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;

        include!("shim.h");

        #[namespace = "ferrum"]
        fn set_icon_theme(name: &QString);
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(QVariant, entries)]
        #[qproperty(i32, count)]
        type Apps = super::AppsRust;
    }

    unsafe extern "RustQt" {
        #[qinvokable]
        fn launch(self: &Apps, id: &QString) -> bool;

        #[qinvokable]
        fn exec(self: &Apps, command: &QString) -> bool;

        #[qinvokable]
        fn find(self: &Apps, id: &QString) -> QVariant;

        #[qinvokable]
        fn resolve(self: &Apps, name: &QString) -> QVariant;

        #[qinvokable]
        fn search(self: &Apps, query: &QString) -> QVariant;

        #[qinvokable]
        #[cxx_name = "setIconTheme"]
        fn set_icon_theme_name(self: &Apps, name: &QString);

        #[qinvokable]
        fn reload(self: Pin<&mut Apps>);
    }

    impl cxx_qt::Threading for Apps {}
    impl cxx_qt::Initialize for Apps {}
}

#[derive(Default)]
pub struct AppsRust {
    entries: QVariant,
    count: i32,
}

#[derive(Clone)]
struct Entry {
    id: String,
    name: String,
    generic: String,
    comment: String,
    icon: String,
    exec: String,
    terminal: bool,
    categories: Vec<String>,
    keywords: Vec<String>,
    wm_class: String,
    path: String,
    file: String,
}

impl Entry {
    fn json(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "genericName": self.generic,
            "comment": self.comment,
            "icon": self.icon,
            "exec": self.exec,
            "terminal": self.terminal,
            "categories": self.categories,
            "keywords": self.keywords,
            "wmClass": self.wm_class,
            "path": self.path,
            "file": self.file,
        })
    }
}

static ENTRIES: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

fn application_dirs() -> Vec<PathBuf> {
    let mut bases: Vec<PathBuf> = Vec::new();
    match std::env::var_os("XDG_DATA_HOME") {
        Some(v) if !v.is_empty() => bases.push(PathBuf::from(v)),
        _ => bases.push(home().join(".local/share")),
    }
    let system = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
    let system = if system.is_empty() {
        "/usr/local/share:/usr/share".to_string()
    } else {
        system
    };
    for part in system.split(':').filter(|p| !p.is_empty()) {
        bases.push(PathBuf::from(part));
    }
    bases.push(home().join(".local/share/flatpak/exports/share"));
    bases.push(PathBuf::from("/var/lib/flatpak/exports/share"));
    let mut seen = HashSet::new();
    bases
        .into_iter()
        .filter(|b| seen.insert(b.clone()))
        .map(|b| b.join("applications"))
        .collect()
}

fn locales() -> Vec<String> {
    let raw = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|k| std::env::var(k).ok())
        .find(|v| !v.is_empty())
        .unwrap_or_default();
    let base = raw.split('.').next().unwrap_or("").split('@').next().unwrap_or("");
    let mut out = Vec::new();
    if !base.is_empty() && base != "C" && base != "POSIX" {
        out.push(base.to_string());
        if let Some(short) = base.split('_').next() {
            if short != base {
                out.push(short.to_string());
            }
        }
    }
    out
}

fn unescape(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

fn list(value: &str) -> Vec<String> {
    value
        .split(';')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn on_path(program: &str) -> bool {
    if program.contains('/') {
        return Path::new(program).exists();
    }
    std::env::var("PATH")
        .unwrap_or_default()
        .split(':')
        .any(|dir| !dir.is_empty() && Path::new(dir).join(program).exists())
}

fn parse(file: &Path, id: String, locales: &[String], desktops: &[String]) -> Option<Entry> {
    let text = std::fs::read_to_string(file).ok()?;
    let mut in_entry = false;
    let mut map: std::collections::HashMap<String, String> = Default::default();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            map.entry(key.trim().to_string())
                .or_insert_with(|| unescape(value.trim()));
        }
    }
    let get = |key: &str| map.get(key).cloned().unwrap_or_default();
    let localized = |key: &str| {
        for l in locales {
            if let Some(v) = map.get(&format!("{key}[{l}]")) {
                return v.clone();
            }
        }
        get(key)
    };
    if get("Type") != "Application" || get("NoDisplay") == "true" || get("Hidden") == "true" {
        return None;
    }
    let only = list(&get("OnlyShowIn"));
    if !only.is_empty() && !only.iter().any(|d| desktops.contains(d)) {
        return None;
    }
    if list(&get("NotShowIn")).iter().any(|d| desktops.contains(d)) {
        return None;
    }
    let try_exec = get("TryExec");
    if !try_exec.is_empty() && !on_path(&try_exec) {
        return None;
    }
    let exec = get("Exec");
    let name = localized("Name");
    if exec.is_empty() || name.is_empty() {
        return None;
    }
    Some(Entry {
        id,
        name,
        generic: localized("GenericName"),
        comment: localized("Comment"),
        icon: get("Icon"),
        exec,
        terminal: get("Terminal") == "true",
        categories: list(&get("Categories")),
        keywords: list(&localized("Keywords")),
        wm_class: get("StartupWMClass"),
        path: get("Path"),
        file: file.to_string_lossy().to_string(),
    })
}

fn collect(dir: &Path, root: &Path, depth: usize, out: &mut Vec<(PathBuf, String)>) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    for entry in read.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth < 4 {
                collect(&path, root, depth + 1, out);
            }
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
            continue;
        }
        let Ok(rel) = path.strip_prefix(root) else { continue };
        let id = rel
            .with_extension("")
            .to_string_lossy()
            .replace('/', "-");
        out.push((path, id));
    }
}

fn scan() -> Vec<Entry> {
    let locales = locales();
    let desktops: Vec<String> = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .split(':')
        .map(|s| s.to_string())
        .collect();
    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    for dir in application_dirs() {
        let mut files = Vec::new();
        collect(&dir, &dir, 0, &mut files);
        files.sort();
        for (path, id) in files {
            if !seen.insert(id.clone()) {
                continue;
            }
            if let Some(entry) = parse(&path, id, &locales, &desktops) {
                entries.push(entry);
            }
        }
    }
    entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    entries
}

fn split_exec(exec: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut started = false;
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                } else if c == '\\' && q == '"' {
                    if let Some(next) = chars.next() {
                        current.push(next);
                    }
                } else {
                    current.push(c);
                }
            }
            None => {
                if c == '"' || c == '\'' {
                    quote = Some(c);
                    started = true;
                } else if c.is_whitespace() {
                    if started || !current.is_empty() {
                        args.push(std::mem::take(&mut current));
                        started = false;
                    }
                } else if c == '\\' {
                    if let Some(next) = chars.next() {
                        current.push(next);
                    }
                } else {
                    current.push(c);
                }
            }
        }
    }
    if started || !current.is_empty() {
        args.push(current);
    }
    args
}

fn strip_codes(arg: &str) -> Option<String> {
    const CODES: &str = "fFuUdDnNickvm";
    let mut out = String::new();
    let mut chars = arg.chars();
    let mut removed = false;
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('%') => out.push('%'),
            Some(code) if CODES.contains(code) => removed = true,
            Some(other) => {
                out.push('%');
                out.push(other);
            }
            None => out.push('%'),
        }
    }
    if out.is_empty() && removed {
        None
    } else {
        Some(out)
    }
}

fn command_args(exec: &str) -> Vec<String> {
    split_exec(exec)
        .iter()
        .filter_map(|a| strip_codes(a))
        .collect()
}

fn terminal_prefix() -> Option<Vec<String>> {
    if let Ok(term) = std::env::var("TERMINAL") {
        let parts = split_exec(&term);
        if !parts.is_empty() {
            let mut prefix = parts;
            prefix.push("-e".to_string());
            return Some(prefix);
        }
    }
    let known: [(&str, &[&str]); 8] = [
        ("xdg-terminal-exec", &[]),
        ("kitty", &[]),
        ("foot", &[]),
        ("alacritty", &["-e"]),
        ("wezterm", &["start", "--"]),
        ("gnome-terminal", &["--"]),
        ("konsole", &["-e"]),
        ("xterm", &["-e"]),
    ];
    for (name, extra) in known {
        if on_path(name) {
            let mut prefix = vec![name.to_string()];
            prefix.extend(extra.iter().map(|s| s.to_string()));
            return Some(prefix);
        }
    }
    None
}

fn spawn_detached(program: &str, args: &[String], cwd: Option<&str>) -> bool {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(dir) = cwd.filter(|d| !d.is_empty() && Path::new(d).is_dir()) {
        command.current_dir(dir);
    }
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    match command.spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            true
        }
        Err(e) => {
            log!("ferrum: cannot start {program}: {e}");
            false
        }
    }
}

fn launch_entry(entry: &Entry) -> bool {
    let mut args = command_args(&entry.exec);
    if args.is_empty() {
        return false;
    }
    if entry.terminal {
        let Some(mut prefix) = terminal_prefix() else {
            log!("ferrum: no terminal found for {}", entry.name);
            return false;
        };
        let program = prefix.remove(0);
        prefix.extend(args);
        return spawn_detached(&program, &prefix, Some(&entry.path));
    }
    let program = args.remove(0);
    spawn_detached(&program, &args, Some(&entry.path))
}

fn norm(value: &str) -> String {
    value.trim().trim_end_matches(".desktop").to_lowercase()
}

fn resolve_entry(entries: &[Entry], name: &str) -> Option<Entry> {
    let wanted = norm(name);
    if wanted.is_empty() {
        return None;
    }
    let tests: [Box<dyn Fn(&Entry) -> bool>; 5] = [
        Box::new(|e: &Entry| norm(&e.id) == wanted),
        Box::new(|e: &Entry| norm(&e.id).rsplit('.').next() == Some(wanted.as_str())),
        Box::new(|e: &Entry| !e.wm_class.is_empty() && e.wm_class.to_lowercase() == wanted),
        Box::new(|e: &Entry| e.name.to_lowercase() == wanted),
        Box::new(|e: &Entry| {
            command_args(&e.exec)
                .first()
                .and_then(|p| Path::new(p).file_name())
                .map(|f| f.to_string_lossy().to_lowercase() == wanted)
                .unwrap_or(false)
        }),
    ];
    for test in tests.iter() {
        if let Some(found) = entries.iter().find(|e| test(e)) {
            return Some(found.clone());
        }
    }
    None
}

fn score(entry: &Entry, tokens: &[String]) -> Option<u32> {
    let name = entry.name.to_lowercase();
    let generic = entry.generic.to_lowercase();
    let comment = entry.comment.to_lowercase();
    let id = entry.id.to_lowercase();
    let keywords: Vec<String> = entry.keywords.iter().map(|k| k.to_lowercase()).collect();
    let categories: Vec<String> = entry.categories.iter().map(|c| c.to_lowercase()).collect();
    let mut total = 0;
    for token in tokens {
        let mut best = 0;
        if name.starts_with(token) {
            best = 100;
        } else if name.contains(token) {
            best = 60;
        } else if id.contains(token) {
            best = 25;
        } else if keywords.iter().any(|k| k.contains(token)) || generic.contains(token) {
            best = 30;
        } else if categories.iter().any(|c| c.contains(token)) {
            best = 10;
        } else if comment.contains(token) {
            best = 5;
        }
        if best == 0 {
            return None;
        }
        total += best;
    }
    Some(total)
}

fn to_variant(value: &Value) -> QVariant {
    crate::luaconfig::qobject::json_to_variant(&QString::from(value.to_string().as_str()))
}

fn publish(thread: &CxxQtThread<qobject::Apps>) -> bool {
    let entries = scan();
    let json = Value::Array(entries.iter().map(Entry::json).collect());
    let count = entries.len() as i32;
    if let Ok(mut shared) = ENTRIES.lock() {
        *shared = entries;
    }
    thread
        .queue(move |mut apps| {
            apps.as_mut().set_entries(to_variant(&json));
            apps.as_mut().set_count(count);
        })
        .is_ok()
}

fn follow(thread: CxxQtThread<qobject::Apps>) {
    if !publish(&thread) {
        return;
    }
    let (tx, rx) = mpsc::channel();
    let watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if res.is_ok() {
            let _ = tx.send(());
        }
    });
    let Ok(mut watcher) = watcher else { return };
    for dir in application_dirs() {
        if dir.is_dir() {
            let _ = watcher.watch(&dir, RecursiveMode::Recursive);
        }
    }
    loop {
        if rx.recv().is_err() {
            return;
        }
        while rx.recv_timeout(Duration::from_millis(600)).is_ok() {}
        if !publish(&thread) {
            return;
        }
    }
}

impl cxx_qt::Initialize for qobject::Apps {
    fn initialize(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        std::thread::spawn(move || follow(thread));
    }
}

impl qobject::Apps {
    pub fn launch(&self, id: &QString) -> bool {
        let entries = ENTRIES.lock().map(|e| e.clone()).unwrap_or_default();
        match resolve_entry(&entries, &id.to_string()) {
            Some(entry) => launch_entry(&entry),
            None => false,
        }
    }

    pub fn exec(&self, command: &QString) -> bool {
        spawn_detached("sh", &["-c".to_string(), command.to_string()], None)
    }

    pub fn find(&self, id: &QString) -> QVariant {
        let wanted = norm(&id.to_string());
        let entries = ENTRIES.lock().map(|e| e.clone()).unwrap_or_default();
        match entries.iter().find(|e| norm(&e.id) == wanted) {
            Some(entry) => to_variant(&entry.json()),
            None => QVariant::default(),
        }
    }

    pub fn resolve(&self, name: &QString) -> QVariant {
        let entries = ENTRIES.lock().map(|e| e.clone()).unwrap_or_default();
        match resolve_entry(&entries, &name.to_string()) {
            Some(entry) => to_variant(&entry.json()),
            None => QVariant::default(),
        }
    }

    pub fn search(&self, query: &QString) -> QVariant {
        let entries = ENTRIES.lock().map(|e| e.clone()).unwrap_or_default();
        let tokens: Vec<String> = query
            .to_string()
            .to_lowercase()
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();
        let mut scored: Vec<(u32, &Entry)> = entries
            .iter()
            .filter_map(|e| {
                if tokens.is_empty() {
                    Some((0, e))
                } else {
                    score(e, &tokens).map(|s| (s, e))
                }
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase())));
        let list: Vec<Value> = scored.iter().take(200).map(|(_, e)| e.json()).collect();
        to_variant(&Value::Array(list))
    }

    pub fn set_icon_theme_name(&self, name: &QString) {
        qobject::set_icon_theme(name);
    }

    pub fn reload(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            publish(&thread);
        });
    }
}
