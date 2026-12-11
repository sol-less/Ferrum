use std::sync::OnceLock;
use zbus::blocking::Connection;

static SESSION: OnceLock<Option<Connection>> = OnceLock::new();

pub fn session() -> Option<Connection> {
    SESSION
        .get_or_init(|| match Connection::session() {
            Ok(conn) => Some(conn),
            Err(e) => {
                log!("ferrum: no session bus: {e}");
                None
            }
        })
        .clone()
}
