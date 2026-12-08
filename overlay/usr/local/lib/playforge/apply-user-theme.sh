#!/usr/bin/env bash
# Playforge – wendet das Theme in der laufenden Sitzung an.
# Wird beim ersten Login automatisch gestartet; mit --force manuell erneut.
#
# Hyprland nimmt Farbe, Schrift, Cursor, Wallpaper und Leisten-Look aus
# /etc/hypr, /etc/waybar, /etc/kitty und /etc/fuzzel; das Theme-Paket
# liefert diesen Teil bereits beim Installieren ab. Hier bleibt deshalb
# nur noch das Wallpaper – der Rest liegt fest im Theme-Paket.
set -u

force=0
if [[ "${1:-}" == "--force" ]]; then
    force=1
fi

config_home="${XDG_CONFIG_HOME:-$HOME/.config}"
state_home="${XDG_STATE_HOME:-$HOME/.local/state}"
marker="$config_home/playforge-theme-applied"
hypr_bg="$config_home/hypr/hyprpaper.conf"

install -d -m 0700 "$state_home/playforge"
exec >>"$state_home/playforge/theme.log" 2>&1

printf '\n[%s] Playforge-Theme wird angewendet (force=%s)\n' "$(date -Is)" "$force"

if (( ! force )) && [[ -f "$marker" ]]; then
    printf 'Bereits angewendet – nichts zu tun.\n'
    exit 0
fi

# Hyprland liest seine Konfiguration nur beim Start – hyprpaper lädt das
# Wallpaper aber auch zur Laufzeit neu.
if command -v hyprctl >/dev/null 2>&1 && [[ -f "$hypr_bg" ]]; then
    if hyprctl hyprpaper reload ',/usr/share/wallpapers/Playforge/contents/images/2560x1440.png' >/dev/null 2>&1; then
        printf 'Wallpaper neu geladen.\n'
    else
        printf 'hyprpaper nicht erreichbar – Wallpaper gilt beim nächsten Anmelden.\n'
    fi
fi

install -d -m 0700 "$config_home"
touch "$marker"
printf 'Theme ist eingerichtet.\n'
