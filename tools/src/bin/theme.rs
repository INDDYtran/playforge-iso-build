//! Wendet das Playforge-Theme in der laufenden Plasma-Sitzung an – Ersatz für
//! `playforge-theme` und `apply-user-theme.sh`.
//!
//! Wird beim ersten Login automatisch gestartet; mit `--force` manuell erneut.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::Duration;

use playforge_tools::util;

const WALLPAPER: &str = "/usr/share/wallpapers/Playforge/contents/images/2560x1440.png";
const LOOKANDFEEL: &str = "org.playforge.desktop";

fn main() {
    let force = std::env::args().skip(1).any(|arg| arg == "--force");

    let config_home = env_dir("XDG_CONFIG_HOME", ".config");
    let state_home = env_dir("XDG_STATE_HOME", ".local/state");
    let marker = config_home.join("playforge-theme-applied");

    let log_dir = state_home.join("playforge");
    util::mkdir_p(&log_dir);
    util::chmod(&log_dir, 0o700);

    let mut log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_dir.join("theme.log"))
        .ok();

    log_line(
        &mut log,
        &format!(
            "\n[{}] Playforge-Theme wird angewendet (force={force})",
            util::now_iso()
        ),
    );

    if !force && marker.is_file() {
        log_line(&mut log, "Bereits angewendet – nichts zu tun.");
        return;
    }

    // Globales Theme anwenden: Farben, Icons, Plasma-Stil und Splashscreen.
    if util::have("plasma-apply-lookandfeel") {
        util::quiet("plasma-apply-lookandfeel", &["-a", LOOKANDFEEL]);
    }
    if util::have("plasma-apply-colorscheme") {
        util::quiet("plasma-apply-colorscheme", &["Playforge"]);
    }
    if util::have("plasma-apply-desktoptheme") {
        util::quiet("plasma-apply-desktoptheme", &["Playforge"]);
    }
    if util::have("kwriteconfig6") {
        for args in [
            ["--file", "kdeglobals", "--group", "KDE", "--key", "LookAndFeelPackage", LOOKANDFEEL],
            ["--file", "kdeglobals", "--group", "General", "--key", "ColorScheme", "Playforge"],
            ["--file", "kdeglobals", "--group", "Icons", "--key", "Theme", "Playforge"],
            ["--file", "plasmarc", "--group", "Theme", "--key", "name", "Playforge"],
            ["--file", "ksplashrc", "--group", "KSplash", "--key", "Theme", LOOKANDFEEL],
            ["--file", "ksplashrc", "--group", "KSplash", "--key", "Engine", "KSplashQML"],
        ] {
            util::quiet("kwriteconfig6", &args);
        }
    }

    // Wallpaper erst setzen, wenn plasmashell über D-Bus erreichbar ist.
    let mut wallpaper_ok = false;
    if util::have("plasma-apply-wallpaperimage") && Path::new(WALLPAPER).is_file() {
        for _ in 0..30 {
            if util::quiet("plasma-apply-wallpaperimage", &[WALLPAPER]) {
                wallpaper_ok = true;
                break;
            }
            sleep(Duration::from_secs(1));
        }
    }

    if wallpaper_ok {
        util::mkdir_p(&config_home);
        util::chmod(&config_home, 0o700);
        let _ = std::fs::write(&marker, "");
        log_line(&mut log, "Theme erfolgreich angewendet.");
    } else {
        log_line(
            &mut log,
            "Wallpaper konnte noch nicht gesetzt werden – nächster Login versucht es erneut.",
        );
    }
}

fn env_dir(var: &str, fallback: &str) -> PathBuf {
    if let Ok(value) = std::env::var(var) {
        if !value.is_empty() {
            return PathBuf::from(value);
        }
    }
    let home = std::env::var("HOME").unwrap_or_default();
    PathBuf::from(format!("{home}/{fallback}"))
}

fn log_line(log: &mut Option<std::fs::File>, text: &str) {
    if let Some(file) = log.as_mut() {
        let _ = writeln!(file, "{text}");
    }
}
