//! Spiele mit GameMode, MangoHud und optional Gamescope starten – Ersatz für
//! `playforge-run`.

use std::process::Command;

use playforge_tools::{out, outln};
use playforge_tools::util;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut hud = false;
    let mut use_gamemode = true;
    let mut use_gamescope = false;
    let mut fullscreen = true;
    let mut resolution = String::new();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--hud" | "-m" => hud = true,
            "--no-gamemode" => use_gamemode = false,
            "--gamescope" => use_gamescope = true,
            "--windowed" => fullscreen = false,
            "--resolution" => {
                if i + 1 >= args.len() {
                    util::die_code("--resolution benötigt einen Wert, z. B. 2560x1440.", 1);
                }
                resolution = args[i + 1].clone();
                i += 1;
            }
            "-h" | "--help" => {
                usage();
                return;
            }
            "--" => {
                i += 1;
                break;
            }
            _ => break,
        }
        i += 1;
    }

    let command: Vec<String> = args[i..].to_vec();
    if command.is_empty() {
        usage();
        std::process::exit(1);
    }

    let mut wrapper: Vec<String> = Vec::new();

    if use_gamemode {
        if !util::have("gamemoderun") {
            util::die_code("gamemoderun fehlt. Installieren: sudo pacman -S gamemode", 1);
        }
        wrapper.push("gamemoderun".to_string());
    }

    if hud {
        if !util::have("mangohud") {
            util::die_code("mangohud fehlt. Installieren: sudo pacman -S mangohud", 1);
        }
        wrapper.push("mangohud".to_string());
    }

    if use_gamescope {
        if !util::have("gamescope") {
            util::die_code("gamescope fehlt. Installieren: sudo pacman -S gamescope", 1);
        }
        let has_display = std::env::var_os("WAYLAND_DISPLAY").is_some()
            || std::env::var_os("DISPLAY").is_some();
        if !has_display {
            eprintln!("Warnung: keine grafische Sitzung erkannt (WAYLAND_DISPLAY/DISPLAY leer).");
        }
        if resolution.is_empty() {
            resolution = "1920x1080".to_string();
        }
        let (width, height) = match resolution.split_once('x') {
            Some((w, h)) => (w.to_string(), h.to_string()),
            None => util::die_code(
                &format!("Ungültige Auflösung: {resolution} (erwartet z. B. 2560x1440)."),
                1,
            ),
        };
        if !ist_zahl(&width) || !ist_zahl(&height) {
            util::die_code(
                &format!("Ungültige Auflösung: {resolution} (erwartet z. B. 2560x1440)."),
                1,
            );
        }
        let mut gamescope = vec![
            "gamescope".to_string(),
            "-W".to_string(),
            width,
            "-H".to_string(),
            height,
        ];
        if fullscreen {
            gamescope.push("-f".to_string());
        }
        gamescope.push("--".to_string());
        gamescope.extend(wrapper);
        wrapper = gamescope;
    }

    let mut befehl = wrapper;
    befehl.extend(command);

    let mut process = Command::new(&befehl[0]);
    process.args(&befehl[1..]);
    if hud {
        process.env("MANGOHUD", "1");
    }

    match process.status() {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(error) => util::die_code(&format!("Start fehlgeschlagen: {error}"), 1),
    }
}

fn ist_zahl(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit())
}

fn usage() {
    out!(
        "\
Nutzung: playforge-run [Optionen] -- <Befehl> [Argumente...]

Optionen:
  --hud, -m        MangoHud-Overlay aktivieren
  --no-gamemode    GameMode nicht verwenden
  --gamescope      In einer Gamescope-Session starten (Mikro-Compositor)
  --windowed       Mit Gamescope im Fenster statt Vollbild starten
  --resolution WxH Auflösung für Gamescope (Standard: 1920x1080)
  -h, --help       Diese Hilfe anzeigen

Beispiele:
  playforge-run --hud -- %command%                       # Steam-Startoption
  playforge-run --hud -- ./spiel
  playforge-run --gamescope --resolution 2560x1440 -- %command%
"
    );
}
