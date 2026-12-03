//! Bearbeiten von Konfigurationsdateien – Ersatz für die `awk`-Aufrufe der
//! bisherigen Helfer-Skripte.

/// Setzt `key = value` in der Sektion `[section]` einer INI-Datei und lässt
/// alles Übrige unverändert. Vorhandene Einträge werden ersetzt, fehlende am
/// Ende der Sektion ergänzt.
pub fn set_ini_value(text: &str, section: &str, key: &str, value: &str) -> String {
    let header = format!("[{section}]");
    let entry = format!("{key} = {value}");
    let mut out: Vec<String> = Vec::new();
    let mut in_section = false;
    let mut written = false;

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            if in_section && !written {
                out.push(entry.clone());
                written = true;
            }
            in_section = trimmed == header;
            out.push(line.to_string());
            continue;
        }
        if in_section && is_key_line(line, key) {
            if !written {
                out.push(entry.clone());
                written = true;
            }
            continue;
        }
        out.push(line.to_string());
    }
    if in_section && !written {
        out.push(entry);
    }
    join(out)
}

/// Prüft, ob die Zeile den Schlüssel `key` gefolgt von `=` zuweist.
fn is_key_line(line: &str, key: &str) -> bool {
    match line.trim_start().strip_prefix(key) {
        Some(rest) => rest.trim_start().starts_with('='),
        None => false,
    }
}

/// Setzt oder entfernt eine `KEY=WERT`-Zeile in einer flachen Datei.
/// `None` entfernt den Schlüssel.
pub fn set_conf_value(text: &str, key: &str, value: Option<&str>) -> String {
    let prefix = format!("{key}=");
    let mut out: Vec<String> = Vec::new();
    let mut done = false;

    for line in text.lines() {
        if line.starts_with(&prefix) {
            if let Some(v) = value {
                if !done {
                    out.push(format!("{prefix}{v}"));
                    done = true;
                }
            }
            continue;
        }
        out.push(line.to_string());
    }
    if let Some(v) = value {
        if !done {
            out.push(format!("{prefix}{v}"));
        }
    }
    join(out)
}

/// Liest einen Wert aus einer flachen `KEY=WERT`-Datei.
pub fn conf_value(text: &str, key: &str) -> Option<String> {
    let prefix = format!("{key}=");
    text.lines()
        .find(|line| line.starts_with(&prefix))
        .map(|line| line[prefix.len()..].trim().to_string())
}

/// Entspricht der Ausgabe von `awk` mit `print`: jede Zeile mit Zeilenumbruch.
fn join(lines: Vec<String>) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAMEMODE: &str = "\
[general]
renice = 0
desiredgov = powersave

[custom]
key = 1
";

    #[test]
    fn ersetzt_vorhandenen_schluessel() {
        let out = set_ini_value(GAMEMODE, "general", "renice", "10");
        assert!(out.contains("renice = 10\n"));
        assert!(!out.contains("renice = 0"));
        assert!(out.contains("[custom]\nkey = 1\n"));
    }

    /// Wie im bisherigen `awk`: Fehlt der Schlüssel, wird er unmittelbar vor
    /// der nächsten Abschnittszeile eingefügt – Leerzeilen davor bleiben stehen.
    #[test]
    fn ergaenzt_fehlenden_schluessel_am_sektionsende() {
        let out = set_ini_value(GAMEMODE, "general", "softrealtime", "auto");
        let erwartet = "\
[general]
renice = 0
desiredgov = powersave

softrealtime = auto
[custom]
key = 1
";
        assert_eq!(out, erwartet);
    }

    #[test]
    fn legt_unbekannte_sektion_nicht_an() {
        let out = set_ini_value(GAMEMODE, "fehlt", "key", "2");
        assert_eq!(out, GAMEMODE);
    }

    #[test]
    fn ersetzt_schluessel_in_letzter_sektion() {
        let out = set_ini_value(GAMEMODE, "custom", "key", "9");
        assert!(out.ends_with("[custom]\nkey = 9\n"));
    }

    #[test]
    fn setzt_flachen_wert() {
        let out = set_conf_value("A=1\nB=2\n", "B", Some("3"));
        assert_eq!(out, "A=1\nB=3\n");
    }

    #[test]
    fn haengt_flachen_wert_an() {
        let out = set_conf_value("A=1\n", "B", Some("2"));
        assert_eq!(out, "A=1\nB=2\n");
    }

    #[test]
    fn entfernt_flachen_wert() {
        let out = set_conf_value("A=1\nB=2\nA=3\n", "A", None);
        assert_eq!(out, "B=2\n");
    }

    #[test]
    fn liest_flachen_wert() {
        assert_eq!(conf_value("A=1\nB=2\n", "B").as_deref(), Some("2"));
        assert_eq!(conf_value("A=1\n", "C"), None);
    }
}
