use core::pin::Pin;
use cxx_qt::{CxxQtThread, Threading};
use std::fs;
use std::path::Path;
use std::time::Duration;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(f64, cpu)]
        #[qproperty(f64, memory)]
        #[qproperty(f64, memory_used, cxx_name = "memoryUsed")]
        #[qproperty(f64, memory_total, cxx_name = "memoryTotal")]
        #[qproperty(f64, temperature)]
        #[qproperty(i64, uptime)]
        #[qproperty(bool, has_battery, cxx_name = "hasBattery")]
        #[qproperty(i32, battery)]
        #[qproperty(bool, charging)]
        type System = super::SystemRust;
    }

    impl cxx_qt::Threading for System {}
    impl cxx_qt::Initialize for System {}
}

pub struct SystemRust {
    cpu: f64,
    memory: f64,
    memory_used: f64,
    memory_total: f64,
    temperature: f64,
    uptime: i64,
    has_battery: bool,
    battery: i32,
    charging: bool,
}

impl Default for SystemRust {
    fn default() -> Self {
        Self {
            cpu: 0.0,
            memory: 0.0,
            memory_used: 0.0,
            memory_total: 0.0,
            temperature: -1.0,
            uptime: 0,
            has_battery: false,
            battery: -1,
            charging: false,
        }
    }
}

#[derive(Clone, Copy)]
struct CpuTimes {
    idle: u64,
    total: u64,
}

fn cpu_times() -> Option<CpuTimes> {
    let stat = fs::read_to_string("/proc/stat").ok()?;
    let line = stat.lines().next()?;
    let numbers: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|n| n.parse().ok())
        .collect();
    if numbers.len() < 5 {
        return None;
    }
    let idle = numbers[3] + numbers.get(4).copied().unwrap_or(0);
    Some(CpuTimes {
        idle,
        total: numbers.iter().sum(),
    })
}

fn memory() -> Option<(f64, f64)> {
    let info = fs::read_to_string("/proc/meminfo").ok()?;
    let mut total = None;
    let mut available = None;
    for line in info.lines() {
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("MemTotal:") => total = parts.next().and_then(|n| n.parse::<f64>().ok()),
            Some("MemAvailable:") => available = parts.next().and_then(|n| n.parse::<f64>().ok()),
            _ => {}
        }
    }
    let total = total?;
    let available = available?;
    Some((total / 1048576.0, (total - available) / 1048576.0))
}

fn read_number(path: &Path) -> Option<f64> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn temperature() -> f64 {
    const PREFERRED: [&str; 6] = ["k10temp", "coretemp", "zenpower", "cpu_thermal", "acpitz", "thinkpad"];
    let mut found: Vec<(usize, f64)> = Vec::new();
    if let Ok(entries) = fs::read_dir("/sys/class/hwmon") {
        for entry in entries.flatten() {
            let dir = entry.path();
            let name = fs::read_to_string(dir.join("name")).unwrap_or_default();
            let name = name.trim();
            let Some(rank) = PREFERRED.iter().position(|p| *p == name) else {
                continue;
            };
            if let Some(milli) = read_number(&dir.join("temp1_input")) {
                found.push((rank, milli / 1000.0));
            }
        }
    }
    found.sort_by_key(|(rank, _)| *rank);
    if let Some((_, value)) = found.first() {
        return *value;
    }
    read_number(Path::new("/sys/class/thermal/thermal_zone0/temp"))
        .map(|milli| milli / 1000.0)
        .unwrap_or(-1.0)
}

fn uptime() -> i64 {
    fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next().and_then(|n| n.parse::<f64>().ok()))
        .map(|secs| secs as i64)
        .unwrap_or(0)
}

fn battery() -> Option<(i32, bool)> {
    let entries = fs::read_dir("/sys/class/power_supply").ok()?;
    for entry in entries.flatten() {
        let dir = entry.path();
        let kind = fs::read_to_string(dir.join("type")).unwrap_or_default();
        if kind.trim() != "Battery" {
            continue;
        }
        let level = read_number(&dir.join("capacity"))? as i32;
        let status = fs::read_to_string(dir.join("status")).unwrap_or_default();
        let charging = matches!(status.trim(), "Charging" | "Full");
        return Some((level, charging));
    }
    None
}

fn follow(thread: CxxQtThread<qobject::System>) {
    let mut previous = cpu_times();
    let mut delay = Duration::from_millis(700);
    loop {
        std::thread::sleep(delay);
        delay = Duration::from_secs(2);
        let current = cpu_times();
        let cpu = match (previous, current) {
            (Some(a), Some(b)) if b.total > a.total => {
                let busy = (b.total - a.total) - (b.idle - a.idle);
                busy as f64 * 100.0 / (b.total - a.total) as f64
            }
            _ => 0.0,
        };
        previous = current;
        let (total, used) = memory().unwrap_or((0.0, 0.0));
        let percent = if total > 0.0 { used * 100.0 / total } else { 0.0 };
        let temp = temperature();
        let up = uptime();
        let bat = battery();
        let queued = thread.queue(move |mut sys| {
            sys.as_mut().set_cpu(cpu);
            sys.as_mut().set_memory(percent);
            sys.as_mut().set_memory_used(used);
            sys.as_mut().set_memory_total(total);
            sys.as_mut().set_temperature(temp);
            sys.as_mut().set_uptime(up);
            match bat {
                Some((level, charging)) => {
                    sys.as_mut().set_battery(level);
                    sys.as_mut().set_charging(charging);
                    sys.as_mut().set_has_battery(true);
                }
                None => sys.as_mut().set_has_battery(false),
            }
        });
        if queued.is_err() {
            return;
        }
    }
}

impl cxx_qt::Initialize for qobject::System {
    fn initialize(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        std::thread::spawn(move || follow(thread));
    }
}
