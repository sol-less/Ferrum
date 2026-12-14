use cxx_qt_build::{CxxQtBuilder, QmlModule};
use std::path::PathBuf;

struct LayerShell {
    include: PathBuf,
    libdir: PathBuf,
}

fn find_layer_shell() -> Result<Option<LayerShell>, String> {
    println!("cargo::rerun-if-env-changed=FERRUM_LAYERSHELL_PREFIX");
    println!("cargo::rerun-if-env-changed=FERRUM_NO_LAYER_SHELL");
    if std::env::var_os("FERRUM_NO_LAYER_SHELL").is_some() {
        return Ok(None);
    }
    let prefix = std::env::var("FERRUM_LAYERSHELL_PREFIX").unwrap_or_else(|_| "/usr".into());
    let prefix = PathBuf::from(prefix);
    let include = prefix.join("include");
    let header = include.join("LayerShellQt").join("shell.h");
    println!("cargo::rerun-if-changed={}", header.display());
    if !header.is_file() {
        return Err(format!(
            "LayerShellQt headers not found at {}",
            header.display()
        ));
    }
    let candidates = [
        prefix.join("lib"),
        prefix.join("lib64"),
        prefix.join("lib").join("x86_64-linux-gnu"),
        prefix.join("lib").join("aarch64-linux-gnu"),
    ];
    for dir in &candidates {
        println!(
            "cargo::rerun-if-changed={}",
            dir.join("libLayerShellQtInterface.so").display()
        );
    }
    let libdir = candidates
        .into_iter()
        .find(|dir| dir.join("libLayerShellQtInterface.so").exists())
        .ok_or_else(|| "libLayerShellQtInterface.so not found".to_string())?;
    Ok(Some(LayerShell { include, libdir }))
}

fn main() {
    let layer_shell = match find_layer_shell() {
        Ok(found) => found,
        Err(reason) => panic!(
            "{reason}. Install layer-shell-qt (Arch: sudo pacman -S layer-shell-qt), \
             set FERRUM_LAYERSHELL_PREFIX, or set FERRUM_NO_LAYER_SHELL=1 to build without panels"
        ),
    };

    CxxQtBuilder::new()
        .qt_module("Qml")
        .qt_module("Quick")
        .qt_module("Network")
        .qml_module(QmlModule {
            uri: "Ferrum.Runtime",
            rust_files: &["src/runtime.rs"],
            qml_files: &["qml/Bootstrap.qml"],
            ..Default::default()
        })
        .qml_module(QmlModule {
            uri: "Ferrum.Hyprland",
            rust_files: &["src/hyprland.rs"],
            qml_files: &[] as &[&str],
            ..Default::default()
        })
        .qml_module(QmlModule {
            uri: "Ferrum.Mpris",
            rust_files: &["src/mpris.rs"],
            qml_files: &[] as &[&str],
            ..Default::default()
        })
        .qml_module(QmlModule {
            uri: "Ferrum.Notifications",
            rust_files: &["src/notifications.rs"],
            qml_files: &[] as &[&str],
            ..Default::default()
        })
        .qml_module(QmlModule {
            uri: "Ferrum.System",
            rust_files: &["src/system.rs"],
            qml_files: &[] as &[&str],
            ..Default::default()
        })
        .qml_module(QmlModule {
            uri: "Ferrum.Io",
            rust_files: &["src/files.rs", "src/sockets.rs"],
            qml_files: &[] as &[&str],
            ..Default::default()
        })
        .qml_module(QmlModule {
            uri: "Ferrum.Apps",
            rust_files: &["src/apps.rs"],
            qml_files: &[] as &[&str],
            ..Default::default()
        })
        .qml_module(QmlModule {
            uri: "Ferrum.Config",
            rust_files: &["src/luaconfig.rs"],
            qml_files: &[] as &[&str],
            ..Default::default()
        })
        .qobject_header("cpp/panelwindow.h")
        .qobject_header("cpp/ipc.h")
        .cc_builder(|cc| {
            cc.include("cpp");
            cc.file("cpp/shim.cpp");
            cc.file("cpp/panelwindow.cpp");
            cc.file("cpp/ipc.cpp");
            cc.file("cpp/icons.cpp");
            if let Some(found) = &layer_shell {
                cc.include(&found.include);
                cc.define("FERRUM_LAYER_SHELL", None);
            }
        })
        .build();

    match &layer_shell {
        Some(found) => {
            println!("cargo::rustc-link-search=native={}", found.libdir.display());
            println!("cargo::rustc-link-arg=-Wl,-rpath,{}", found.libdir.display());
            println!("cargo::rustc-link-lib=LayerShellQtInterface");
        }
        None => {
            println!("cargo::warning=building without layer shell, windows will be plain");
        }
    }

    println!("cargo::rerun-if-changed=cpp/shim.h");
    println!("cargo::rerun-if-changed=cpp/shim.cpp");
    println!("cargo::rerun-if-changed=cpp/panelwindow.h");
    println!("cargo::rerun-if-changed=cpp/panelwindow.cpp");
    println!("cargo::rerun-if-changed=cpp/ipc.h");
    println!("cargo::rerun-if-changed=cpp/ipc.cpp");
    println!("cargo::rerun-if-changed=cpp/icons.cpp");
}
