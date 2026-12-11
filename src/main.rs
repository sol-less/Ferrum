macro_rules! log {
    ($($arg:tt)*) => {{
        use std::io::Write;
        let _ = writeln!(std::io::stderr(), $($arg)*);
    }};
}

mod bus;
mod cli;
mod config;
mod hyprland;
mod luaconfig;
mod mpris;
mod notifications;
mod runtime;

use clap::Parser;
use cli::{CheckArgs, Cli, Command, RunArgs};
use config::Config;
use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};
use std::process::ExitCode;
use std::time::Duration;

const BOOTSTRAP: &str = "qrc:/qt/qml/Ferrum/qml/Bootstrap.qml";

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Run(args) => run(args),
        Command::Check(args) => check(args),
    }
}

fn wants_wayland() -> bool {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return false;
    }
    match std::env::var("QT_QPA_PLATFORM") {
        Ok(platform) => platform.starts_with("wayland"),
        Err(_) => true,
    }
}

fn announce_layers(disabled: bool) {
    if disabled {
        log!("ferrum: layer shell off (--no-layers)");
        return;
    }
    if !wants_wayland() {
        let display = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "unset".into());
        let platform = std::env::var("QT_QPA_PLATFORM").unwrap_or_else(|_| "unset".into());
        log!(
            "ferrum: layer shell off, not a Wayland session (WAYLAND_DISPLAY={display}, QT_QPA_PLATFORM={platform})"
        );
        return;
    }
    if runtime::use_layer_shell() {
        log!("ferrum: layer shell on");
    } else {
        log!("ferrum: layer shell off, this binary was built without it, rebuild with layer-shell-qt installed");
    }
}

fn check(args: CheckArgs) -> ExitCode {
    let (dir, entry) = match config::resolve_entry(args.dir, &args.entry) {
        Ok(found) => found,
        Err(message) => {
            log!("ferrum: {message}");
            return ExitCode::FAILURE;
        }
    };
    println!("ok  dir={}  entry={}", dir.display(), entry.display());

    let path = args.config.unwrap_or_else(config::default_config_path);
    if !path.exists() {
        println!("--  config={} (not found, using empty config)", path.display());
        return ExitCode::SUCCESS;
    }
    match luaconfig::evaluate(&path) {
        Ok(value) => {
            let keys = value.as_object().map(|map| map.len()).unwrap_or(0);
            println!("ok  config={}  keys={keys}", path.display());
            ExitCode::SUCCESS
        }
        Err(message) => {
            log!("ferrum: config error in {}\n{message}", path.display());
            ExitCode::FAILURE
        }
    }
}

fn detach_from_terminal() {
    unsafe {
        libc::signal(libc::SIGHUP, libc::SIG_IGN);
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }
}

fn run(args: RunArgs) -> ExitCode {
    detach_from_terminal();
    let (dir, entry) = match config::resolve_entry(args.dir, &args.entry) {
        Ok(found) => found,
        Err(message) => {
            log!("ferrum: {message}");
            return ExitCode::FAILURE;
        }
    };

    let mut imports = vec![dir.clone()];
    if let Some(list) = std::env::var_os("FERRUM_IMPORT_PATH") {
        imports.extend(std::env::split_paths(&list));
    }
    imports.extend(args.imports);

    config::install(Config {
        dir,
        entry_url: config::file_url(&entry),
        cold: args.cold,
        settle: Duration::from_millis(args.settle),
        trace: args.trace,
        imports: imports.clone(),
        config_path: args.config.unwrap_or_else(config::default_config_path),
    });

    announce_layers(args.no_layers);

    let mut app = QGuiApplication::new();
    runtime::register_types();
    let mut engine = QQmlApplicationEngine::new();

    if let Some(app) = app.as_mut() {
        runtime::keep_alive(app);
    }
    if let Some(mut engine) = engine.as_mut() {
        for path in &imports {
            engine
                .as_mut()
                .add_import_path(&QString::from(path.to_string_lossy().as_ref()));
        }
        runtime::register_engine(engine.as_mut().as_qqmlengine());
        engine.as_mut().load(&QUrl::from(BOOTSTRAP));
    }

    let code = match app.as_mut() {
        Some(app) => app.exec(),
        None => 1,
    };
    ExitCode::from(code.clamp(0, 255) as u8)
}
