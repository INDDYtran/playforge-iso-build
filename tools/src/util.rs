//! Kleine Helfer, die die bisherigen Bash-Funktionen ersetzen.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Meldet einen Fehler im selben Format wie die alten Skripte und beendet.
pub fn die(msg: &str) -> ! {
    die_code(msg, 2)
}

pub fn die_code(msg: &str, code: i32) -> ! {
    eprintln!("Fehler: {msg}");
    std::process::exit(code)
}

/// Sucht ein Programm im `PATH`.
pub fn which(prog: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(prog);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Entspricht `command -v <prog>`.
pub fn have(prog: &str) -> bool {
    which(prog).is_some()
}

/// Führt ein Programm aus, Ausgabe geht an das aufrufende Terminal.
pub fn status(prog: &str, args: &[&str]) -> std::io::Result<std::process::ExitStatus> {
    Command::new(prog).args(args).status()
}

/// Führt ein Programm aus und meldet nur den Erfolg.
pub fn succeed(prog: &str, args: &[&str]) -> bool {
    matches!(status(prog, args), Ok(s) if s.success())
}

/// Führt ein Programm still aus (Ausgabe verworfen), meldet den Erfolg.
pub fn quiet(prog: &str, args: &[&str]) -> bool {
    match Command::new(prog)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        Ok(s) => s.success(),
        Err(_) => false,
    }
}

/// Fängt die Standardausgabe ab; `None` bei Fehler oder Exitcode ungleich 0.
pub fn output(prog: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(prog).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Wie [`output`], aber ohne umgebende Leerzeichen.
pub fn output_trim(prog: &str, args: &[&str]) -> Option<String> {
    output(prog, args).map(|s| s.trim().to_string())
}

/// Ersetzt `exec prog args…` innerhalb eines Werkzeugs: führt aus und gibt den
/// Exitcode zurück, statt den Prozess zu ersetzen.
pub fn run_and_exit_code(prog: &str, args: &[&str]) -> i32 {
    match status(prog, args) {
        Ok(s) => s.code().unwrap_or(1),
        Err(e) => {
            eprintln!("Fehler: {prog} konnte nicht gestartet werden: {e}");
            1
        }
    }
}

pub fn read(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path).ok()
}

pub fn read_trim(path: impl AsRef<Path>) -> Option<String> {
    read(path).map(|s| s.trim().to_string())
}

pub fn write(path: impl AsRef<Path>, data: &str) -> bool {
    fs::write(path, data).is_ok()
}

/// Legt ein Verzeichnis samt Elternverzeichnissen an und meldet den Erfolg.
pub fn mkdir_p(path: impl AsRef<Path>) -> bool {
    fs::create_dir_all(path).is_ok()
}

/// `chmod`, ohne zusätzliche Abhängigkeit.
pub fn chmod(path: impl AsRef<Path>, mode: u32) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).is_ok()
}

/// Kopiert eine Datei und setzt Rechte und Besitzer wie `install -m`.
pub fn install(source: impl AsRef<Path>, target: impl AsRef<Path>, mode: u32) -> bool {
    let target = target.as_ref();
    if let Some(parent) = target.parent() {
        if !mkdir_p(parent) {
            return false;
        }
    }
    if fs::copy(source, target).is_err() {
        return false;
    }
    chmod(target, mode)
}

/// Liest die effektive UID aus `/proc/self/status` – entspricht `$EUID`.
pub fn euid() -> u32 {
    let status = match fs::read_to_string("/proc/self/status") {
        Ok(text) => text,
        Err(_) => return u32::MAX,
    };
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("Uid:") {
            if let Some(first) = rest.split_whitespace().next() {
                if let Ok(uid) = first.parse::<u32>() {
                    return uid;
                }
            }
        }
    }
    u32::MAX
}

/// Entspricht `[[ $EUID -eq 0 ]]`.
pub fn is_root() -> bool {
    euid() == 0
}

/// Die UID des aufrufenden Benutzers: pkexec setzt `PKEXEC_UID`, sudo
/// `SUDO_UID`. Leer, wenn der Helfer direkt als root läuft.
pub fn caller_uid() -> Option<u32> {
    for var in ["PKEXEC_UID", "SUDO_UID"] {
        if let Ok(value) = std::env::var(var) {
            let value = value.trim();
            if !value.is_empty() {
                if let Ok(uid) = value.parse::<u32>() {
                    return Some(uid);
                }
            }
        }
    }
    None
}

/// Ein Eintrag aus `/etc/passwd`.
pub struct PasswdEntry {
    pub name: String,
    pub gid: u32,
    pub home: String,
}

/// Entspricht `getent passwd <uid>`.
pub fn passwd_entry(uid: u32) -> Option<PasswdEntry> {
    let line = output("getent", &["passwd", &uid.to_string()])?;
    let line = line.lines().next()?.trim().to_string();
    let fields: Vec<&str> = line.split(':').collect();
    if fields.len() < 6 {
        return None;
    }
    Some(PasswdEntry {
        name: fields[0].to_string(),
        gid: fields[3].parse().unwrap_or(0),
        home: fields[5].to_string(),
    })
}

/// Setzt Besitzer wie `install -o <uid> -g <gid>`.
pub fn chown(path: impl AsRef<Path>, uid: u32, gid: u32) -> bool {
    let spec = format!("{uid}:{gid}");
    quiet("chown", &[&spec, &path.as_ref().to_string_lossy()])
}

/// Alle Cpufreq-Einträge unter `/sys/devices/system/cpu/cpu*/cpufreq/<name>`.
pub fn cpufreq_paths(name: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let entries = match fs::read_dir("/sys/devices/system/cpu") {
        Ok(entries) => entries,
        Err(_) => return paths,
    };
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let text = file_name.to_string_lossy();
        if !text.starts_with("cpu") || text.len() <= 3 {
            continue;
        }
        if !text[3..].chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let candidate = entry.path().join("cpufreq").join(name);
        if candidate.exists() {
            paths.push(candidate);
        }
    }
    paths.sort();
    paths
}

/// Alle Einträge unter `/sys/block/<disk>/<rest>`.
pub fn block_paths(rest: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let entries = match fs::read_dir("/sys/block") {
        Ok(entries) => entries,
        Err(_) => return paths,
    };
    for entry in entries.flatten() {
        let candidate = entry.path().join(rest);
        if candidate.exists() {
            paths.push(candidate);
        }
    }
    paths.sort();
    paths
}

/// Schreibt einen Wert in eine Sysfs-Datei; Fehler werden geschluckt, weil
/// einzelne Policies schreibgeschützt sein können.
pub fn write_sysfs(path: &Path, value: &str) -> bool {
    fs::write(path, value).is_ok()
}

/// Zeitstempel im Format von `date -Is`.
pub fn now_iso() -> String {
    output_trim("date", &["-Is"]).unwrap_or_default()
}

/// Unix-Zeit wie `date +%s`.
pub fn now_epoch() -> String {
    output_trim("date", &["+%s"]).unwrap_or_default()
}
