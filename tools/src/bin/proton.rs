//! GE-Proton in Steam installieren – Ersatz für `playforge-proton`.
//!
//! Lädt ausschließlich von den offiziellen GE-Proton-Releases und prüft die
//! SHA512-Prüfsumme, bevor etwas entpackt wird.
//!
//! Die beiden JSON-Felder aus der GitHub-Antwort werden von Hand gelesen:
//! Die Crate kommt ohne Abhängigkeiten aus, damit `cargo build --locked` im
//! Builder-Container ohne Netzzugriff genügt.

use std::path::{Path, PathBuf};

use playforge_tools::{out, outln};
use playforge_tools::util;

const API: &str = "https://api.github.com/repos/GloriousEggroll/proton-ge-custom/releases";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut action = "install";
    let mut version = String::new();
    let mut steam_dir = std::env::var("STEAM_DIR").unwrap_or_default();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--list" => {
                action = "list";
                i += 1;
            }
            "--remove" => {
                if i + 1 >= args.len() {
                    util::die_code("--remove braucht einen Namen.", 1);
                }
                action = "remove";
                version = args[i + 1].clone();
                i += 2;
            }
            "--dir" => {
                if i + 1 >= args.len() {
                    util::die_code("--dir braucht einen Pfad.", 1);
                }
                steam_dir = args[i + 1].clone();
                i += 2;
            }
            "--version" => {
                if i + 1 >= args.len() {
                    util::die_code("--version braucht eine Kennung.", 1);
                }
                version = args[i + 1].clone();
                i += 2;
            }
            "-h" | "--help" => {
                usage();
                return;
            }
            other => util::die_code(&format!("Unbekannte Option: {other} (siehe --help)"), 1),
        }
    }

    if steam_dir.is_empty() {
        steam_dir = find_steam().unwrap_or_else(|| {
            util::die_code("Kein Steam-Verzeichnis gefunden. Mit --dir PFAD angeben.", 1)
        });
    }
    if !Path::new(&steam_dir).is_dir() {
        util::die_code(&format!("Steam-Verzeichnis fehlt: {steam_dir}"), 1);
    }
    let tools_dir = format!("{steam_dir}/compatibilitytools.d");

    match action {
        "list" => {
            if !Path::new(&tools_dir).is_dir() {
                outln!("Noch keine GE-Proton-Installation vorhanden.");
                return;
            }
            let mut namen: Vec<String> = std::fs::read_dir(&tools_dir)
                .map(|entries| {
                    entries
                        .flatten()
                        .filter(|e| e.path().is_dir())
                        .map(|e| e.file_name().to_string_lossy().into_owned())
                        .collect()
                })
                .unwrap_or_default();
            namen.sort();
            for name in namen {
                outln!("{name}");
            }
            return;
        }
        "remove" => {
            if !is_proton_name(&version) {
                util::die_code(&format!("Ungültiger Name: {version}"), 1);
            }
            let path = format!("{tools_dir}/{version}");
            if !Path::new(&path).is_dir() {
                util::die_code(&format!("{version} ist nicht installiert."), 1);
            }
            if !util::quiet("rm", &["-rf", "--", &path]) {
                util::die_code(&format!("{version} konnte nicht entfernt werden."), 1);
            }
            outln!("Entfernt: {version}");
            outln!("Steam neu starten, damit die Auswahl verschwindet.");
            return;
        }
        _ => {}
    }

    let tarball_url = if version.is_empty() {
        outln!("Suche neueste GE-Proton-Version …");
        let release = util::output(
            "curl",
            &[
                "-fsSL",
                "--retry",
                "3",
                "--retry-delay",
                "2",
                "--max-time",
                "60",
                "-H",
                "Accept: application/vnd.github+json",
                &format!("{API}/latest"),
            ],
        )
        .unwrap_or_else(|| util::die_code("GitHub-API nicht erreichbar.", 1));

        version = json_field(&release, "tag_name")
            .unwrap_or_else(|| util::die_code("Version konnte nicht ermittelt werden.", 1));
        json_values(&release, "browser_download_url")
            .into_iter()
            .find(|url| url.contains("GE-Proton") && url.ends_with(".tar.gz"))
            .unwrap_or_else(|| util::die_code("Kein GE-Proton-Archiv im Release gefunden.", 1))
    } else {
        format!("https://github.com/GloriousEggroll/proton-ge-custom/releases/download/{version}/{version}.tar.gz")
    };

    if !is_proton_name(&version) {
        util::die_code(&format!("Unerwartete Versionskennung: {version}"), 1);
    }

    util::mkdir_p(&tools_dir);
    let ziel = format!("{tools_dir}/{version}");
    if Path::new(&ziel).is_dir() {
        outln!("{version} ist bereits installiert:");
        outln!("  {ziel}");
        return;
    }

    let tmp = std::env::temp_dir().join(format!("playforge-proton-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    if !util::mkdir_p(&tmp) {
        util::die_code("Temporäres Verzeichnis konnte nicht angelegt werden.", 1);
    }

    outln!("Lade {version} …");
    let archive = tmp.join(format!("{version}.tar.gz"));
    let archive_text = archive.to_string_lossy().into_owned();
    if !util::succeed(
        "curl",
        &[
            "-fL",
            "--retry",
            "3",
            "--retry-delay",
            "2",
            "--max-time",
            "900",
            "-o",
            &archive_text,
            &tarball_url,
        ],
    ) {
        let _ = std::fs::remove_dir_all(&tmp);
        util::die_code("Download fehlgeschlagen.", 1);
    }

    let sha_base = tarball_url.rsplit_once('/').map(|(base, _)| base).unwrap_or(tarball_url.as_str());
    let sha_url = format!("{sha_base}/{version}.sha512sum");
    let sha_file = tmp.join(format!("{version}.sha512sum"));
    let sha_text = sha_file.to_string_lossy().into_owned();
    if !util::succeed(
        "curl",
        &["-fsSL", "--retry", "2", "--max-time", "60", "-o", &sha_text, &sha_url],
    ) {
        let _ = std::fs::remove_dir_all(&tmp);
        util::die_code(&format!("Prüfsummendatei fehlt: {sha_url}"), 1);
    }
    let sums = util::read(&sha_file).unwrap_or_default();
    let expected = sums
        .lines()
        .find(|line| line.contains(&format!("{version}.tar.gz")))
        .and_then(|line| line.split_whitespace().next())
        .map(|value| value.to_string())
        .or_else(|| find_sha512(&sums))
        .unwrap_or_else(|| {
            let _ = std::fs::remove_dir_all(&tmp);
            util::die_code("Prüfsumme konnte nicht gelesen werden.", 1)
        });

    let actual = util::output("sha512sum", &[&archive_text])
        .and_then(|text| text.split_whitespace().next().map(|v| v.to_string()))
        .unwrap_or_default();
    if expected.to_lowercase() != actual.to_lowercase() {
        let _ = std::fs::remove_dir_all(&tmp);
        util::die_code(
            &format!("Prüfsumme stimmt nicht (erwartet {expected}, erhalten {actual})."),
            1,
        );
    }

    outln!("Entpacke …");
    if !util::succeed("tar", &["-xzf", &archive_text, "-C", &tmp.to_string_lossy()]) {
        let _ = std::fs::remove_dir_all(&tmp);
        util::die_code("Archiv konnte nicht entpackt werden.", 1);
    }

    let mut quelle = tmp.join(&version);
    if !quelle.is_dir() {
        quelle = std::fs::read_dir(&tmp)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|e| e.path())
                    .find(|p| {
                        p.is_dir()
                            && p.file_name()
                                .and_then(|n| n.to_str())
                                .map(|n| n.starts_with("GE-Proton"))
                                .unwrap_or(false)
                    })
            })
            .unwrap_or(None)
            .unwrap_or_else(|| {
                let _ = std::fs::remove_dir_all(&tmp);
                util::die_code("Archivinhalt unerwartet.", 1)
            });
    }

    if !util::quiet("mv", &["--", &quelle.to_string_lossy(), &ziel]) {
        let _ = std::fs::remove_dir_all(&tmp);
        util::die_code("Installation konnte nicht abgeschlossen werden.", 1);
    }
    let _ = std::fs::remove_dir_all(&tmp);

    outln!();
    outln!("Installiert: {ziel}");
    outln!("Steam neu starten und in den Spieleigenschaften unter");
    outln!("'Force the use of a specific Steam Play compatibility tool' auswählen.");
}

fn usage() {
    out!(
        "\
Nutzung: playforge-proton [Option]

  (ohne Option)     neueste GE-Proton-Version installieren
  --list            installierte Versionen anzeigen
  --remove NAME     installierte Version entfernen
  --dir PFAD        Steam-Verzeichnis erzwingen
  -h, --help        diese Hilfe

Installiert wird nach <Steam>/compatibilitytools.d. Danach Steam neu starten
und das Proton in den Spieleigenschaften auswählen. Root-Rechte sind nicht
nötig.
"
    );
}

fn find_steam() -> Option<String> {
    let home = std::env::var("HOME").ok()?;
    for candidate in [
        format!("{home}/.steam/steam"),
        format!("{home}/.local/share/Steam"),
        format!("{home}/.var/app/com.valvesoftware.Steam/data/Steam"),
        format!("{home}/.var/app/com.valvesoftware.Steam/.local/share/Steam"),
    ] {
        if PathBuf::from(&candidate).join("steamapps").is_dir() {
            return Some(candidate);
        }
    }
    None
}

/// Entspricht `^GE-Proton[0-9A-Za-z._-]+$`.
fn is_proton_name(name: &str) -> bool {
    match name.strip_prefix("GE-Proton") {
        Some(rest) => {
            !rest.is_empty()
                && rest
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        }
        None => false,
    }
}

/// Erster Zeichenkettenwert zu `"key": "wert"`.
fn json_field(text: &str, key: &str) -> Option<String> {
    json_values(text, key).into_iter().next()
}

/// Alle Zeichenkettenwerte zu `"key": "wert"`.
fn json_values(text: &str, key: &str) -> Vec<String> {
    let needle = format!("\"{key}\"");
    let mut values = Vec::new();
    let mut rest = text;
    while let Some(pos) = rest.find(&needle) {
        rest = &rest[pos + needle.len()..];
        let trimmed = rest.trim_start();
        let trimmed = match trimmed.strip_prefix(':') {
            Some(after) => after.trim_start(),
            None => continue,
        };
        if let Some(after_quote) = trimmed.strip_prefix('"') {
            if let Some(end) = after_quote.find('"') {
                values.push(after_quote[..end].to_string());
            }
        }
    }
    values
}

/// Sucht die erste 128-stellige Hex-Folge (SHA512).
fn find_sha512(text: &str) -> Option<String> {
    let bytes: Vec<char> = text.chars().collect();
    let mut start = 0;
    while start < bytes.len() {
        if bytes[start].is_ascii_hexdigit() {
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_hexdigit() {
                end += 1;
            }
            if end - start == 128 {
                return Some(bytes[start..end].iter().collect());
            }
            start = end;
        } else {
            start += 1;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prueft_versionsnamen() {
        assert!(is_proton_name("GE-Proton9-20"));
        assert!(!is_proton_name("Proton9-20"));
        assert!(!is_proton_name("GE-Proton"));
        assert!(!is_proton_name("GE-Proton../etc"));
    }

    #[test]
    fn liest_json_felder() {
        let text = r#"{"tag_name":"GE-Proton9-20","assets":[{"browser_download_url":"https://x/GE-Proton9-20.tar.gz"}]}"#;
        assert_eq!(json_field(text, "tag_name").as_deref(), Some("GE-Proton9-20"));
        assert_eq!(
            json_values(text, "browser_download_url"),
            vec!["https://x/GE-Proton9-20.tar.gz".to_string()]
        );
    }

    #[test]
    fn findet_sha512() {
        let hash = "a".repeat(128);
        assert_eq!(find_sha512(&format!("xx {hash} datei")).as_deref(), Some(hash.as_str()));
        assert_eq!(find_sha512("zu kurz"), None);
    }
}
