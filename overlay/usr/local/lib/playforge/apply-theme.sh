#!/usr/bin/env bash
# Playforge – richtet die systemweiten Theme-Komponenten ein.
# Wird vom Live-Setup und vom Installer im Zielsystem aufgerufen.
set -Eeuo pipefail

info() { printf '  %s\n' "$*"; }
warn() { printf 'Warnung: %s\n' "$*" >&2; }

setup_sddm_theme() {
    local base=/usr/share/sddm/themes/breeze
    local theme=/usr/share/sddm/themes/playforge
    local wallpaper=/usr/share/wallpapers/Playforge/contents/images/2560x1440.png
    local logo=/usr/share/pixmaps/playforge-logo.svg

    if [[ ! -d "$base" ]]; then
        warn "Breeze-SDDM-Theme nicht gefunden – SDDM bleibt beim Standarddesign."
        return 0
    fi

    rm -rf "$theme"
    cp -a "$base" "$theme"
    if [[ -f "$theme/metadata.desktop" ]]; then
        sed -i 's/^Name=.*/Name=Playforge/' "$theme/metadata.desktop"
    fi
    cat >"$theme/theme.conf" <<EOF
[General]
showlogo=shown
showClock=true
logo=$logo
type=image
color=#120f24
fontSize=10
background=$wallpaper
needsFullUserModel=false
EOF

    install -d -m 0755 /etc/sddm.conf.d
    cat >/etc/sddm.conf.d/20-playforge-theme.conf <<'EOF'
[Theme]
Current=playforge
EOF
    info "SDDM-Theme eingerichtet."
}

setup_fonts() {
    # Geist liegt als Overlay-Datei bei, also nach den Paket-Hooks: den Cache
    # einmal aufbauen, sonst suchen Programme die Schrift beim ersten Start.
    if command -v fc-cache >/dev/null 2>&1 && [[ -d /usr/share/fonts/Geist ]]; then
        fc-cache -f >/dev/null 2>&1 || warn "Schriftcache nicht aktualisiert."
        info "Schriften (Geist, Geist Mono) im Cache."
    fi
}

setup_fonts
setup_sddm_theme