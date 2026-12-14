use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn socket_path(custom: Option<&PathBuf>) -> PathBuf {
    if let Some(path) = custom {
        return path.clone();
    }
    if let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        return PathBuf::from(dir).join("ferrum.sock");
    }
    PathBuf::from(format!("/tmp/ferrum-{}.sock", unsafe { libc::getuid() }))
}

pub fn request(path: &Path, payload: &Value) -> Result<Value, String> {
    let mut stream = UnixStream::connect(path)
        .map_err(|e| format!("no running ferrum at {} ({e})", path.display()))?;
    stream
        .set_read_timeout(Some(Duration::from_secs(6)))
        .map_err(|e| e.to_string())?;
    let mut line = payload.to_string();
    line.push('\n');
    stream.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
    let mut reply = String::new();
    BufReader::new(stream)
        .read_line(&mut reply)
        .map_err(|e| e.to_string())?;
    serde_json::from_str(reply.trim()).map_err(|e| format!("bad reply from ferrum: {e}"))
}

pub fn alive(path: &Path) -> bool {
    request(path, &json!({ "cmd": "ping" }))
        .map(|reply| reply["ok"] == json!(true))
        .unwrap_or(false)
}
