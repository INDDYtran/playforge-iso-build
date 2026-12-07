//! Snapshot-Namen und -Listen für `playforge-snapshot` und
//! `playforge-rollback`. Beide Werkzeuge müssen dasselbe Namensschema
//! erkennen; deshalb liegt es an einer Stelle.

/// Entspricht `^[0-9]{8}T[0-9]{6}Z-(auto|manual)$`.
pub fn is_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.len() < 17 {
        return false;
    }
    if !bytes[..8].iter().all(|b| b.is_ascii_digit()) || bytes[8] != b'T' {
        return false;
    }
    if !bytes[9..15].iter().all(|b| b.is_ascii_digit()) || bytes[15] != b'Z' {
        return false;
    }
    if bytes[16] != b'-' {
        return false;
    }
    matches!(&name[17..], "auto" | "manual")
}

/// Namen im Schema, aufsteigend sortiert. Fehlt das Verzeichnis, ist die
/// Liste leer.
pub fn list(dir: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return names,
    };
    for entry in entries.flatten() {
        if !entry.path().is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_name(&name) {
            names.push(name);
        }
    }
    names.sort();
    names
}

#[cfg(test)]
mod tests {
    use super::is_name;

    #[test]
    fn erkennt_eigene_namen() {
        assert!(is_name("20261122T120000Z-auto"));
        assert!(is_name("20261122T120000Z-manual"));
        assert!(!is_name("20261122T120000Z-other"));
        assert!(!is_name("2026112T120000Z-auto"));
        assert!(!is_name("mein-snapshot"));
        assert!(!is_name(""));
    }
}
