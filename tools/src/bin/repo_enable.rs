//! Richtet die signierte Playforge-Paketquelle ein – Ersatz für
//! `playforge-repo-enable`.
//!
//! Der Befehl ist idempotent. Auf bestehenden Installationen ersetzt er die
//! bisher per Overlay verteilten Dateien durch die Pakete und meldet sie bei
//! pacman an, damit sie danach mit Versionen, Updates und Downgrade verwaltet
//! werden.

use std::path::Path;

use playforge_tools::{out, outln};
use playforge_tools::util;

const REPO_CONF: &str = "/etc/pacman.d/playforge.conf";
const PACMAN_CONF: &str = "/etc/pacman.conf";
const DEFAULT_URL: &str = "https://inddytran.github.io/playforge-iso-build/x86_64";

/// Derselbe Schlüssel, den auch das Paket unter
/// `/usr/share/playforge/pacman-repo.asc` mitbringt. Er steckt zusätzlich im
/// Programm, damit die Migration auf Systemen klappt, deren alter
/// Tar-Updater die neue Datei noch nicht kennt.
const EMBEDDED_KEY: &str = include_str!("../../assets/pacman-repo.asc");

const PACKAGES: &[&str] = &[
    "playforge-tools",
    "playforge-theme",
    "playforge-control-center",
    "playforge-files",
];

const OVERWRITES: &[&str] = &[
    "/usr/local/bin/playforge-*",
    "/usr/local/lib/playforge/*",
    "/usr/local/share/playforge/*",
    "/usr/share/playforge/*",
    "/usr/share/plymouth/themes/playforge/*",
    "/usr/share/plasma/look-and-feel/org.playforge.desktop/*",
    "/usr/share/wallpapers/Playforge/*",
    "/usr/share/icons/Playforge/*",
    "/usr/share/icons/hicolor/scalable/apps/org.playforge.controlcenter.svg",
    "/usr/share/icons/hicolor/scalable/apps/org.playforge.files.svg",
    "/usr/share/color-schemes/Playforge.colors",
    "/usr/share/pixmaps/playforge-*",
    "/usr/share/applications/org.playforge.controlcenter.desktop",
    "/usr/share/applications/org.playforge.files.desktop",
    "/usr/share/libalpm/hooks/95-playforge-snapshot.hook",
    "/etc/plymouth/plymouthd.conf",
    "/etc/xdg/*",
    "/etc/environment.d/90-playforge.conf",
    "/etc/gamemode.ini",
    "/etc/modules-load.d/playforge.conf",
    "/etc/security/limits.d/20-playforge.conf",
    "/etc/sysctl.d/90-playforge.conf",
    "/etc/systemd/system/playforge-*",
    "/etc/systemd/zram-generator.conf",
    "/etc/udev/rules.d/60-playforge-*",
    "/etc/skel/.config/*",
    "/etc/pacman.d/playforge.conf",
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut install_packages = true;
    for arg in &args {
        match arg.as_str() {
            "--no-install" => install_packages = false,
            "--yes" => {}
            "-h" | "--help" => {
                usage();
                return;
            }
            other => util::die_code(&format!("Unbekannte Option: {other} (siehe --help)"), 1),
        }
    }

    if !util::is_root() {
        util::die_code(
            "bitte mit Administratorrechten ausführen: sudo playforge-repo-enable",
            1,
        );
    }
    if !util::have("pacman") {
        util::die_code("pacman fehlt – ist das ein Playforge-System?", 1);
    }
    if !util::have("pacman-key") {
        util::die_code("pacman-key fehlt.", 1);
    }
    if !util::have("gpg") {
        util::die_code("gpg fehlt (gnupg installieren).", 1);
    }

    let repo_url = std::env::var("PLAYFORGE_REPO_URL")
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_URL.to_string());

    // Schlüssel: Datei aus der Umgebung oder der eingebettete Block.
    let mut created_tmp = false;
    let key_path = match std::env::var("PLAYFORGE_REPO_KEY").ok().filter(|v| !v.is_empty()) {
        Some(path) => path,
        None => {
            let path = std::env::temp_dir().join(format!("playforge-repo-key-{}.asc", std::process::id()));
            if !util::write(&path, EMBEDDED_KEY) {
                util::die_code("Schlüsseldatei konnte nicht geschrieben werden.", 1);
            }
            util::chmod(&path, 0o600);
            created_tmp = true;
            path.to_string_lossy().into_owned()
        }
    };
    if !Path::new(&key_path).is_file() {
        util::die_code(&format!("Schlüsseldatei fehlt: {key_path}"), 1);
    }

    outln!("  Repository: {repo_url}");
    outln!("  Schlüssel:   {key_path}");

    util::mkdir_p("/etc/pacman.d");
    let conf_text = util::read(REPO_CONF).unwrap_or_default();
    if !conf_text.lines().any(|line| line.starts_with("[playforge]")) {
        let inhalt = format!(
            "# Playforge-Paketquelle – verwaltet von playforge-repo-enable\n[playforge]\nSigLevel = Required DatabaseRequired\nServer = {repo_url}\n"
        );
        if !util::write(REPO_CONF, &inhalt) {
            util::die_code(&format!("{REPO_CONF} konnte nicht geschrieben werden."), 1);
        }
        util::chmod(REPO_CONF, 0o644);
    } else {
        outln!("  Paketquelle ist bereits konfiguriert.");
    }

    if !Path::new("/etc/pacman.d/gnupg").is_dir() {
        outln!("  Initialisiere pacman-Schlüsselring …");
        if !util::succeed("pacman-key", &["--init"]) {
            util::die_code("pacman-key --init ist fehlgeschlagen.", 1);
        }
        util::quiet("pacman-key", &["--populate", "archlinux"]);
    }

    let colon_output = util::output(
        "gpg",
        &[
            "--batch",
            "--with-colons",
            "--import-options",
            "show-only",
            "--import",
            &key_path,
        ],
    )
    .unwrap_or_default();
    let fingerprint = colon_output
        .lines()
        .find(|line| line.starts_with("fpr:"))
        .and_then(|line| line.split(':').nth(9))
        .map(|value| value.to_string())
        .unwrap_or_else(|| {
            util::die_code("Fingerprint des Repository-Schlüssels nicht lesbar.", 1)
        });
    outln!("  Fingerprint: {fingerprint}");

    if util::quiet("pacman-key", &["--list-keys", &fingerprint]) {
        outln!("  Repository-Schlüssel ist bereits importiert ({fingerprint}).");
    } else {
        outln!("  Importiere Repository-Schlüssel {fingerprint} …");
        if !util::succeed("pacman-key", &["--add", &key_path]) {
            util::die_code("pacman-key --add ist fehlgeschlagen.", 1);
        }
    }
    // Auch bei vorhandenem Schlüssel lokal signieren: ohne LSign bleibt er
    // „unknown trust“ und die signierte Datenbank wird abgelehnt.
    if !util::succeed("pacman-key", &["--lsign-key", &fingerprint]) {
        util::die_code(
            "Der Repository-Schlüssel konnte nicht lokal signiert werden.",
            1,
        );
    }
    // Ab hier hat pacman-key den Schlüssel übernommen; die temporäre Datei
    // braucht niemand mehr.
    if created_tmp {
        let _ = std::fs::remove_file(&key_path);
    }

    let include = "Include = /etc/pacman.d/playforge.conf";
    // Nicht `unwrap_or_default`: Ein unlesbares pacman.conf würde sonst durch
    // den bloßen Include-Schnipsel ersetzt. Lieber abbrechen und nichts ändern.
    let pacman_conf = match util::read(PACMAN_CONF) {
        Some(text) => text,
        None => util::die_code(
            &format!("{PACMAN_CONF} konnte nicht gelesen werden – es wurde nichts geändert."),
            1,
        ),
    };
    if !pacman_conf.lines().any(|line| line.trim() == include) {
        let mut ergaenzt = pacman_conf;
        if !ergaenzt.ends_with('\n') {
            ergaenzt.push('\n');
        }
        ergaenzt.push_str("\n# Playforge-Paketquelle\n");
        ergaenzt.push_str(include);
        ergaenzt.push('\n');
        if !util::write(PACMAN_CONF, &ergaenzt) {
            util::die_code(&format!("{PACMAN_CONF} konnte nicht geschrieben werden."), 1);
        }
        outln!("  /etc/pacman.conf um die Paketquelle ergänzt.");
    } else {
        outln!("  Paketquelle ist bereits in /etc/pacman.conf eingebunden.");
    }

    outln!("  Synchronisiere Paketdatenbank …");
    if !util::succeed("pacman", &["-Sy", "--noconfirm"]) {
        util::die_code("pacman -Sy ist fehlgeschlagen.", 1);
    }

    if install_packages {
        outln!("  Installiere Playforge-Pakete (ersetzt die bisherigen Overlay-Dateien) …");
        let mut args: Vec<&str> = vec!["-S", "--needed", "--noconfirm"];
        for pattern in OVERWRITES {
            args.push("--overwrite");
            args.push(pattern);
        }
        args.extend_from_slice(PACKAGES);
        if !util::succeed("pacman", &args) {
            util::die_code("Die Playforge-Pakete konnten nicht installiert werden.", 1);
        }
        outln!("  Installiert:");
        let mut query: Vec<&str> = vec!["-Q"];
        query.extend_from_slice(PACKAGES);
        let _ = util::status("pacman", &query);
    }

    outln!("\nFertig. Künftige Updates: sudo pacman -Syu (oder Control Center → Updates).");
}

fn usage() {
    out!(
        "\
Nutzung: playforge-repo-enable [--no-install]

Richtet die signierte Playforge-Paketquelle in /etc/pacman.conf ein, importiert
den Repository-Schlüssel und installiert playforge-tools, playforge-theme,
playforge-control-center und playforge-files. Danach laufen Updates über:

  sudo pacman -Syu

Optionen:
  --no-install   nur Schlüssel und Quelle einrichten, keine Pakete installieren
  -h, --help     diese Hilfe
"
    );
}
