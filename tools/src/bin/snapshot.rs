//! Btrfs-Snapshot vor Paketänderungen – Ersatz für `playforge-snapshot`.
//!
//! Snapshots liegen im Top-Level-Subvolume unter `@snapshots`, also außerhalb
//! von `@` und `@home`. Dadurch sind sie unabhängig vom laufenden System und
//! lassen sich mit `playforge-rollback` von einem Live-Medium zurückholen.

use std::path::Path;

use playforge_tools::{out, outln};
use playforge_tools::{snapshots, util};

const DEFAULT_KEEP: u32 = 10;
const DEFAULT_MOUNT: &str = "/run/playforge/btrfs";

/// Hängt das Top-Level-Subvolume beim Verlassen wieder aus.
struct Mount {
    path: String,
    aktiv: bool,
}

impl Drop for Mount {
    fn drop(&mut self) {
        if self.aktiv {
            let _ = util::quiet("umount", &[&self.path]);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = match args.first().map(|s| s.as_str()) {
        None | Some("--manual") => "manual",
        Some("--auto") => "auto",
        Some("--list") | Some("list") => "list",
        Some("-h") | Some("--help") => {
            usage();
            return;
        }
        Some(other) => {
            eprintln!("Fehler: Unbekannte Option: {other} (siehe --help)");
            std::process::exit(2);
        }
    };

    let keep = std::env::var("PLAYFORGE_SNAPSHOT_KEEP")
        .ok()
        .filter(|value| !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|value| value.parse::<u32>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(DEFAULT_KEEP);

    let mnt = std::env::var("PLAYFORGE_SNAPSHOT_MOUNT")
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_MOUNT.to_string());
    let snapdir = format!("{mnt}/@snapshots");

    // Im Hook darf ein fehlendes btrfs oder ein Mountfehler pacman nie blockieren.
    let fail = |msg: &str| -> ! {
        if mode == "auto" {
            eprintln!("Playforge-Snapshot übersprungen: {msg}");
            std::process::exit(0);
        }
        util::die_code(msg, 1)
    };

    if !util::is_root() {
        fail("bitte mit Administratorrechten ausführen (sudo playforge-snapshot)");
    }
    if !util::have("btrfs") {
        fail("btrfs-progs ist nicht installiert.");
    }
    let fstype = util::output_trim("findmnt", &["-no", "FSTYPE", "/"]).unwrap_or_default();
    if fstype != "btrfs" {
        fail(&format!("das Wurzelsystem ist kein btrfs ({fstype})."));
    }
    let root_src = util::output_trim("findmnt", &["-no", "SOURCE", "/"]).unwrap_or_default();
    if root_src.is_empty() {
        fail("Gerät des Wurzelsystems nicht ermittelbar.");
    }

    util::mkdir_p(&mnt);
    let mut mount = Mount {
        path: mnt.clone(),
        aktiv: false,
    };

    if !util::quiet("mountpoint", &["-q", &mnt]) {
        let top_level = "subvolid=5";
        if !util::succeed("mount", &["-o", top_level, "--", &root_src, &mnt]) {
            fail(&format!(
                "Top-Level-Subvolume von {root_src} konnte nicht eingehängt werden."
            ));
        }
        mount.aktiv = true;
    }

    if !Path::new(&format!("{mnt}/@")).is_dir() {
        fail(&format!("Subvolume @ wurde in {root_src} nicht gefunden."));
    }
    if !util::quiet("btrfs", &["subvolume", "show", &snapdir]) {
        if Path::new(&snapdir).exists() {
            fail(&format!("{snapdir} existiert, ist aber kein Btrfs-Subvolume."));
        }
        if !util::quiet("btrfs", &["subvolume", "create", &snapdir]) {
            fail("@snapshots konnte nicht angelegt werden.");
        }
    }

    if mode == "list" {
        for name in snapshots::list(&snapdir) {
            outln!("{name}");
        }
        return;
    }

    let stamp = util::output_trim("date", &["-u", "+%Y%m%dT%H%M%SZ"]).unwrap_or_default();
    let name = format!("{stamp}-{mode}");
    let target = format!("{snapdir}/{name}");
    if Path::new(&target).exists() {
        fail(&format!("Snapshot {name} existiert bereits."));
    }
    if !util::quiet("btrfs", &["subvolume", "snapshot", "-r", &format!("{mnt}/@"), &target]) {
        fail("Snapshot konnte nicht angelegt werden (Platz frei?).");
    }

    // Alte Snapshots aufräumen – nur unser eigenes Namensschema anfassen.
    let mut vorhanden = snapshots::list(&snapdir);
    vorhanden.sort();
    let ueberzaehlig = vorhanden.len().saturating_sub(keep as usize);
    for entry in vorhanden.into_iter().take(ueberzaehlig) {
        util::quiet("btrfs", &["subvolume", "delete", &format!("{snapdir}/{entry}")]);
    }

    outln!("Snapshot angelegt: @snapshots/{name}");
    outln!("Aufbewahrt: {keep} (älteste werden automatisch entfernt)");
}

fn usage() {
    out!(
        "\
Nutzung: playforge-snapshot [--auto | --list]

  (ohne Option)  Snapshot des Wurzelsystems anlegen
  --list         vorhandene Snapshots anzeigen
  --auto         für den pacman-Hook: Fehler werden nur gemeldet

Aufbewahrt werden die letzten 10 Snapshots
(PLAYFORGE_SNAPSHOT_KEEP überschreibt das).
"
    );
}

