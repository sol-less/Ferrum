use core::pin::Pin;
use cxx_qt::{CxxQtThread, Threading};
use cxx_qt_lib::QString;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;
use zbus::blocking::Connection;
use zbus::zvariant::OwnedValue;

use crate::bus;

const PREFIX: &str = "org.mpris.MediaPlayer2.";
const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";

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
        #[qproperty(bool, has_player, cxx_name = "hasPlayer")]
        #[qproperty(QString, player, cxx_name = "player")]
        #[qproperty(QString, status)]
        #[qproperty(QString, title)]
        #[qproperty(QString, artist)]
        #[qproperty(QString, album)]
        #[qproperty(QString, art_url, cxx_name = "artUrl")]
        #[qproperty(i64, length)]
        #[qproperty(i64, position)]
        type Mpris = super::MprisRust;
    }

    unsafe extern "RustQt" {
        #[qinvokable]
        #[cxx_name = "playPause"]
        fn play_pause(self: &Mpris);

        #[qinvokable]
        fn play(self: &Mpris);

        #[qinvokable]
        fn pause(self: &Mpris);

        #[qinvokable]
        fn next(self: &Mpris);

        #[qinvokable]
        fn previous(self: &Mpris);

        #[qinvokable]
        fn stop(self: &Mpris);
    }

    impl cxx_qt::Threading for Mpris {}
    impl cxx_qt::Initialize for Mpris {}
}

#[derive(Default)]
pub struct MprisRust {
    has_player: bool,
    player: QString,
    status: QString,
    title: QString,
    artist: QString,
    album: QString,
    art_url: QString,
    length: i64,
    position: i64,
}

#[derive(Clone, Default, PartialEq)]
struct Info {
    player: String,
    status: String,
    title: String,
    artist: String,
    album: String,
    art_url: String,
    length: i64,
    position: i64,
}

static CURRENT: Mutex<Option<String>> = Mutex::new(None);

fn player_proxy<'a>(conn: &Connection, name: &'a str) -> zbus::Result<zbus::blocking::Proxy<'a>> {
    zbus::blocking::proxy::Builder::new(conn)
        .destination(name)?
        .path(PATH)?
        .interface(PLAYER)?
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
}

fn text(value: Option<&OwnedValue>) -> String {
    value
        .and_then(|v| String::try_from(v.clone()).ok())
        .unwrap_or_default()
}

fn number(value: Option<&OwnedValue>) -> i64 {
    let Some(value) = value else { return 0 };
    if let Ok(n) = i64::try_from(value) {
        return n;
    }
    if let Ok(n) = u64::try_from(value) {
        return n as i64;
    }
    if let Ok(n) = i32::try_from(value) {
        return n as i64;
    }
    0
}

fn read(conn: &Connection, name: &str) -> Option<Info> {
    let proxy = player_proxy(conn, name).ok()?;
    let status: String = proxy.get_property("PlaybackStatus").ok()?;
    let metadata: HashMap<String, OwnedValue> = proxy.get_property("Metadata").unwrap_or_default();
    let position: i64 = proxy.get_property("Position").unwrap_or(0);
    let artist = metadata
        .get("xesam:artist")
        .and_then(|v| Vec::<String>::try_from(v.clone()).ok())
        .map(|list| list.join(", "))
        .unwrap_or_default();
    Some(Info {
        player: name.trim_start_matches(PREFIX).to_string(),
        status,
        title: text(metadata.get("xesam:title")),
        artist,
        album: text(metadata.get("xesam:album")),
        art_url: text(metadata.get("mpris:artUrl")),
        length: number(metadata.get("mpris:length")),
        position,
    })
}

fn pick(conn: &Connection) -> (Option<String>, Option<Info>) {
    let Ok(dbus) = zbus::blocking::fdo::DBusProxy::new(conn) else {
        return (None, None);
    };
    let Ok(names) = dbus.list_names() else {
        return (None, None);
    };
    let mut first = None;
    for name in names {
        let name = name.as_str();
        if !name.starts_with(PREFIX) {
            continue;
        }
        let Some(info) = read(conn, name) else { continue };
        if info.status == "Playing" {
            return (Some(name.to_string()), Some(info));
        }
        if first.is_none() {
            first = Some((name.to_string(), info));
        }
    }
    match first {
        Some((name, info)) => (Some(name), Some(info)),
        None => (None, None),
    }
}

fn follow(thread: CxxQtThread<qobject::Mpris>) {
    let Some(conn) = bus::session() else { return };
    let mut last: Option<Info> = None;
    loop {
        let (name, info) = pick(&conn);
        if let Ok(mut current) = CURRENT.lock() {
            *current = name;
        }
        if info != last {
            let snapshot = info.clone().unwrap_or_default();
            let present = info.is_some();
            let queued = thread.queue(move |mut mpris| {
                mpris.as_mut().set_player(QString::from(snapshot.player.as_str()));
                mpris.as_mut().set_artist(QString::from(snapshot.artist.as_str()));
                mpris.as_mut().set_album(QString::from(snapshot.album.as_str()));
                mpris.as_mut().set_art_url(QString::from(snapshot.art_url.as_str()));
                mpris.as_mut().set_length(snapshot.length);
                mpris.as_mut().set_position(snapshot.position);
                mpris.as_mut().set_status(QString::from(snapshot.status.as_str()));
                mpris.as_mut().set_title(QString::from(snapshot.title.as_str()));
                mpris.as_mut().set_has_player(present);
            });
            if queued.is_err() {
                return;
            }
            last = info;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn control(method: &'static str) {
    let Some(name) = CURRENT.lock().ok().and_then(|current| current.clone()) else {
        return;
    };
    std::thread::spawn(move || {
        let Some(conn) = bus::session() else { return };
        if let Ok(proxy) = player_proxy(&conn, &name) {
            let _ = proxy.call_method(method, &());
        }
    });
}

impl cxx_qt::Initialize for qobject::Mpris {
    fn initialize(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        std::thread::spawn(move || follow(thread));
    }
}

impl qobject::Mpris {
    pub fn play_pause(&self) {
        control("PlayPause");
    }

    pub fn play(&self) {
        control("Play");
    }

    pub fn pause(&self) {
        control("Pause");
    }

    pub fn next(&self) {
        control("Next");
    }

    pub fn previous(&self) {
        control("Previous");
    }

    pub fn stop(&self) {
        control("Stop");
    }
}
