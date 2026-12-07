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
