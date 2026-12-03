#!/usr/bin/env bash
# Playforge – baut die Systemwerkzeuge (Rust) und legt sie in out/tools ab.
# Für das ISO und das Update-Archiv übernehmen build.sh und pack-update.sh
# diesen Schritt mit; dieses Skript ist für lokale Tests gedacht.
set -Eeuo pipefail

repo_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
tools_dir="$repo_dir/tools"
out_dir="$repo_dir/out/tools"

bins=(
    playforge-helper
    playforge-tweaks
    playforge-snapshot
    playforge-rollback
    playforge-run
    playforge-doctor
    playforge-proton
    playforge-repo-enable
    playforge-theme
)

msg() { printf '\n==> %s\n' "$*"; }
die() {
    printf 'Fehler: %s\n' "$*" >&2
    exit 1
}

command -v cargo >/dev/null 2>&1 ||
    die "cargo fehlt. Installieren: pacman -S --needed rust (oder rustup)."
[[ -f "$tools_dir/Cargo.toml" ]] || die "tools/Cargo.toml fehlt."

msg "Baue Playforge-Systemwerkzeuge"
cargo build --release --locked --manifest-path "$tools_dir/Cargo.toml"

mkdir -p "$out_dir"
for bin in "${bins[@]}"; do
    [[ -x "$tools_dir/target/release/$bin" ]] || die "Binary wurde nicht erzeugt: $bin"
    install -m 0755 "$tools_dir/target/release/$bin" "$out_dir/$bin"
done

msg "Fertig"
printf 'Verzeichnis: %s\n' "$out_dir"
printf 'Werkzeuge:   %s\n' "${#bins[@]}"
