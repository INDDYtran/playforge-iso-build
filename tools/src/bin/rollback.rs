//! Btrfs-Snapshot zurückholen – Ersatz für `playforge-rollback`.
//!
//! Läuft bewusst nur von einem Live-Medium oder Rettungssystem aus: Das
//! laufende Wurzel-Subvolume lässt sich nicht im Betrieb ersetzen.

use std::path::Path;

use playforge_tools::{out, outln};
use playforge_tools::{snapshots, util};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut root = String::new();
    let mut action = String::new();
    let mut name = String::new();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--root" => {
                if i + 1 >= args.len() {
                    util::die_code("--root braucht ein Verzeichnis.", 1);
                }
                root = args[i + 1].clone();
                i += 2;
            }
            "--list" => {
                action = "list".to_string();
                i += 1;
            }
            "--restore" => {
                if i + 1 >= args.len() {
                    util::die_code("--restore braucht einen Snapshot-Namen.", 1);
                }
                action = "restore".to_string();
                name = args[i + 1].clone();
                i += 2;
            }
            "-h" | "--help" => {
                usage();
                return;
            }
            other => util::die_code(&format!("Unbekannte Option: {other} (siehe --help)"), 1),
        }
    }

    if root.is_empty() {
        usage();
        std::process::exit(2);
    }
    if root == "/" {
        util::die_code("Nicht auf dem laufenden System ausführen – Live-Medium verwenden.", 1);
    }
    if !Path::new(&root).is_dir() {
        util::die_code(&format!("Zielverzeichnis fehlt: {root}"), 1);
    }
    if !util::have("btrfs") {
        util::die_code("btrfs-progs ist nicht installiert.", 1);
    }

    let root = root.trim_end_matches('/').to_string();
    let snapdir = format!("{root}/@snapshots");
    let wurzel = format!("{root}/@");
    if !Path::new(&wurzel).is_dir() {
        util::die_code(&format!("{wurzel} ist kein Btrfs-Subvolume."), 1);
    }
    if !util::quiet("btrfs", &["subvolume", "show", &wurzel]) {
        util::die_code(
            &format!("{wurzel} ist kein Btrfs-Subvolume (Top-Level mit subvolid=5 einhängen?)."),
            1,
        );
    }
    if !Path::new(&snapdir).is_dir() {
        util::die_code(&format!("Keine Snapshots unter {snapdir}."), 1);
    }
    if util::quiet("mountpoint", &["-q", &wurzel]) {
        util::die_code(&format!("{wurzel} ist eingehängt – bitte zuerst aushängen."), 1);
    }

    if action == "list" || action.is_empty() {
        outln!("Snapshots unter {snapdir}:");
        let mut namen = snapshots::list(&snapdir);
        namen.sort();
        for eintrag in namen.iter().rev() {
            outln!("{eintrag}");
        }
        return;
    }

    if !snapshots::is_name(&name) {
        util::die_code(&format!("Ungültiger Snapshot-Name: {name}"), 1);
    }
    if !Path::new(&format!("{snapdir}/{name}")).is_dir() {
        util::die_code(&format!("Snapshot nicht gefunden: {name}"), 1);
    }
    if !util::quiet("btrfs", &["subvolume", "show", &format!("{snapdir}/{name}")]) {
        util::die_code(&format!("{name} ist kein Btrfs-Subvolume."), 1);
    }

    let stamp = util::output_trim("date", &["-u", "+%Y%m%dT%H%M%SZ"]).unwrap_or_default();
    let alt = format!("{root}/@pre-rollback-{stamp}");
    if Path::new(&alt).exists() {
        util::die_code(&format!("Zielname existiert bereits: {alt}"), 1);
    }

    outln!("Ersetze @ durch @snapshots/{name}");
    if !util::quiet("mv", &["--", &wurzel, &alt]) {
        util::die_code("@ konnte nicht umbenannt werden.", 1);
    }
    if !util::quiet(
        "btrfs",
        &["subvolume", "snapshot", &format!("{snapdir}/{name}"), &wurzel],
    ) {
        util::quiet("mv", &["--", &alt, &wurzel]);
        util::die_code(
            "Snapshot konnte nicht als @ eingesetzt werden – alter Stand wiederhergestellt.",
            1,
        );
    }

    outln!("\nFertig. Bisheriger Stand: {alt}");
    outln!("Neu booten. Wenn alles läuft, alten Stand entfernen:");
    outln!("  sudo mount -o subvolid=5 <gerät> /mnt");
    outln!("  sudo btrfs subvolume delete /mnt/@pre-rollback-{stamp}");
    outln!("\n@home wurde nicht verändert.");
}

fn usage() {
    out!(
        "\
Nutzung: playforge-rollback --root <verzeichnis> [--list | --restore <name>]

  --root DIR    eingehängtes Btrfs-Top-Level-Subvolume (subvolid=5)
  --list        vorhandene Snapshots anzeigen
  --restore N   Snapshot N als neues @ einsetzen

Beispiel:
  sudo mount -o subvolid=5 /dev/nvme0n1p2 /mnt
  sudo playforge-rollback --root /mnt --list
  sudo playforge-rollback --root /mnt --restore 20261122T120000Z-auto
"
    );
}

