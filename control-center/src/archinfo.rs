//! Arch-Basis: Kernel, Keyring, Spiegelliste und Paketstand.
//!
//! Alles wird ohne root gelesen; geschrieben wird ausschließlich über den
//! Helfer in `actions.rs`.

use std::path::Path;
use std::process::Command;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::SystemTime;

#[derive(Clone, Debug, Default)]
pub struct Facts {
    /// Laufender Kernel, wie `uname -r` ihn meldet.
    pub running: String,
    pub arch: String,
    pub kernels: Vec<Kernel>,
    pub keyring: Option<String>,
    pub pacman: Option<String>,
    /// Alter der Spiegelliste in Tagen.
    pub mirror_days: Option<u64>,
    /// Ein anderer Kernel liegt in /usr/lib/modules – Neustart offen.
    pub reboot: bool,
    pub db_lock: bool,
}

#[derive(Clone, Debug)]
pub struct Kernel {
    pub package: &'static str,
    pub version: Option<String>,
}

impl Kernel {
    pub fn installed(&self) -> bool {
        self.version.is_some()
    }
}

pub struct Probe {
    pub facts: Option<Facts>,
    pub loading: bool,
    rx: Option<Receiver<Facts>>,
}

impl Probe {
    pub fn new() -> Self {
        Self {
            facts: None,
            loading: false,
            rx: None,
        }
    }

    pub fn start(&mut self) {
        if self.rx.is_some() {
            return;
        }
        self.loading = true;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(collect());
        });
        self.rx = Some(rx);
    }

    /// Erneut einlesen, auch wenn schon Daten vorliegen.
    pub fn refresh(&mut self) {
        if self.rx.is_some() {
            return;
        }
        self.start();
    }

    pub fn poll(&mut self) {
        let Some(rx) = &self.rx else {
            return;
        };
        match rx.try_recv() {
            Ok(facts) => {
                self.facts = Some(facts);
                self.rx = None;
                self.loading = false;
            }
            Err(TryRecvError::Disconnected) => {
                self.rx = None;
                self.loading = false;
            }
            Err(TryRecvError::Empty) => {}
        }
    }
}

fn out(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn package_version(package: &str) -> Option<String> {
    out("pacman", &["-Q", package]).and_then(|line| {
        line.split_whitespace()
            .nth(1)
            .map(|version| version.to_string())
    })
}

fn newest_module() -> Option<String> {
    let mut newest: Option<(SystemTime, String)> = None;
    for entry in std::fs::read_dir("/usr/lib/modules").ok()?.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if let Ok(modified) = entry.metadata().and_then(|meta| meta.modified()) {
            if newest.as_ref().map(|(when, _)| modified > *when).unwrap_or(true) {
                newest = Some((modified, name));
            }
        }
    }
    newest.map(|(_, name)| name)
}

fn collect() -> Facts {
    let running = out("uname", &["-r"]).unwrap_or_else(|| "—".to_string());
    let arch = out("uname", &["-m"]).unwrap_or_else(|| "—".to_string());

    let kernels = ["linux", "linux-zen", "linux-lts"]
        .iter()
        .map(|package| Kernel {
            package,
            version: package_version(package),
        })
        .collect::<Vec<_>>();

    let keyring = package_version("archlinux-keyring");
    let pacman = out("pacman", &["--version"])
        .and_then(|text| text.lines().next().map(|line| line.trim().to_string()));

    let mirror_days = std::fs::metadata("/etc/pacman.d/mirrorlist")
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
        .map(|age| age.as_secs() / 86_400);

    let reboot = newest_module()
        .map(|newest| newest != running)
        .unwrap_or(false);

    Facts {
        running,
        arch,
        kernels,
        keyring,
        pacman,
        mirror_days,
        reboot,
        db_lock: Path::new("/var/lib/pacman/db.lck").exists(),
    }
}

#[allow(dead_code)]
pub fn kernel_label(package: &str) -> &'static str {
    match package {
        "linux" => "Stable-Kernel",
        "linux-zen" => "Gaming-Kernel (zen)",
        "linux-lts" => "Langzeit-Kernel (LTS)",
        _ => "Kernel",
    }
}
