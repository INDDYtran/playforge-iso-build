//! Gemeinsame Bausteine der Playforge-Systemwerkzeuge.
//!
//! Die Binaries in `src/bin/` ersetzen die früheren Bash-Skripte aus
//! `overlay/usr/local/bin` und `overlay/usr/local/lib/playforge`. Sie bleiben
//! bei derselben Arbeitsteilung wie vorher: Systemzustand über die Werkzeuge
//! des Systems (`pacman`, `systemctl`, `btrfs`, `curl`, `openssl`), eigene
//! Logik in Rust.

pub mod ini;
pub mod presets;
pub mod snapshots;
pub mod util;

/// Wie `println!`, aber ein geschlossenes Ziel beendet das Programm nicht mit
/// einem Panic. `playforge-tweaks status | head -5` soll wie zuvor einfach
/// aufhören zu schreiben, statt abzubrechen.
#[macro_export]
macro_rules! outln {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stdout(), $($arg)*);
    }};
}

/// Wie `print!`, mit demselben Verhalten bei geschlossenem Ziel.
#[macro_export]
macro_rules! out {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let _ = write!(std::io::stdout(), $($arg)*);
    }};
}
