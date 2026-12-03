//! Leistungsprofile und Statusanzeige – Ersatz für `playforge-tweaks`.

use std::path::Path;

use playforge_tools::util;

const PROFILE_DIR: &str = "/etc/playforge";
const PROFILE_FILE: &str = "/etc/playforge/profile";
const GOVERNOR_PATH: &str = "/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor";
const EPP_PATH: &str = "/sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference";
const PLATFORM_PROFILE: &str = "/sys/firmware/acpi/platform_profile";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().map(|s| s.as_str()).unwrap_or("status");

    match command {
        "status" => show_status(),
        "apply" => {
            require_root("apply");
            apply_profile();
        }
        "performance" => {
            require_root("performance");
            save_profile("performance");
        }
        "balanced" => {
            require_root("balanced");
            save_profile("balanced");
        }
        "reset" => {
            require_root("reset");
            let _ = std::fs::remove_file(PROFILE_FILE);
            apply_profile();
        }
        "-h" | "--help" | "help" => usage(),
        _ => {
            usage();
            std::process::exit(2);
        }
    }
}

fn usage() {
    print!(
        "\
Nutzung: playforge-tweaks <Befehl>

Befehle:
  status             Aktuellen Zustand anzeigen
  apply              Gespeichertes Profil (erneut) anwenden
  performance        Profil \"performance\": maximale CPU-Leistung
  balanced           Profil \"balanced\": ausgewogen, leiser
  reset              Gespeichertes Profil entfernen, balanced anwenden

Das Profil wird in /etc/playforge/profile gespeichert und beim Booten von
playforge-profile.service angewendet. Änderungen benötigen root-Rechte.
"
    );
}

fn require_root(command: &str) {
    if !util::is_root() {
        eprintln!("Bitte mit root-Rechten ausführen (sudo playforge-tweaks {command}).");
        std::process::exit(1);
    }
}

fn show_status() {
    println!("Playforge – Status");
    println!(
        "  Kernel               : {}",
        util::output_trim("uname", &["-r"]).unwrap_or_default()
    );
    println!(
        "  Profil (gespeichert) : {}",
        util::read_trim(PROFILE_FILE).unwrap_or_else(|| "balanced (Standard)".to_string())
    );

    if util::have("powerprofilesctl") {
        println!(
            "  Power-Profile-Daemon : {}",
            util::output_trim("powerprofilesctl", &["get"]).unwrap_or_else(|| "n/a".to_string())
        );
    } else {
        println!("  Power-Profile-Daemon : nicht installiert");
    }

    if Path::new(GOVERNOR_PATH).exists() {
        if let Some(value) = util::read_trim(GOVERNOR_PATH) {
            println!("  CPU-Governor         : {value}");
        }
    }
    if Path::new(EPP_PATH).exists() {
        if let Some(value) = util::read_trim(EPP_PATH) {
            println!("  EPP                  : {value}");
        }
    }
    if Path::new(PLATFORM_PROFILE).exists() {
        if let Some(value) = util::read_trim(PLATFORM_PROFILE) {
            println!("  Platform-Profil      : {value}");
        }
    }

    if util::have("zramctl") {
        let zram = util::output_trim("zramctl", &["--noheadings", "--output", "NAME,ALGORITHM,DISKSIZE"])
            .unwrap_or_default()
            .replace('\n', " ");
        let zram = zram.trim();
        if zram.is_empty() {
            println!("  ZRAM                 : nicht aktiv");
        } else {
            println!("  ZRAM                 : {zram}");
        }
    }

    println!(
        "  vm.max_map_count     : {}",
        util::output_trim("sysctl", &["-n", "vm.max_map_count"]).unwrap_or_else(|| "?".to_string())
    );
    println!(
        "  TCP-Kongestion       : {}",
        util::output_trim("sysctl", &["-n", "net.ipv4.tcp_congestion_control"])
            .unwrap_or_else(|| "?".to_string())
    );

    if util::have("gamemoderun") {
        println!("  gamemode             : installiert");
    } else {
        println!("  gamemode             : NICHT installiert");
    }
    if util::have("mangohud") {
        println!("  MangoHud             : installiert");
    } else {
        println!("  MangoHud             : NICHT installiert");
    }

    println!("\n  Grafik:");
    if util::have("lspci") {
        if let Some(text) = util::output("lspci", &["-nnk"]) {
            let mut zeige_folgezeile = false;
            for line in text.lines() {
                let geraet = line.contains("VGA compatible controller")
                    || line.contains("3D controller")
                    || line.contains("Display controller");
                if geraet {
                    println!("    {line}");
                    zeige_folgezeile = true;
                } else if zeige_folgezeile && line.contains("Kernel driver in use") {
                    println!("    {line}");
                    zeige_folgezeile = false;
                }
            }
        }
    } else {
        println!("    lspci nicht verfügbar");
    }
}

/// Wählt einen passenden Governor aus den verfügbaren und schreibt ihn.
fn pick_governor(wanted: &str) {
    let available = util::read_trim("/sys/devices/system/cpu/cpu0/cpufreq/scaling_available_governors")
        .unwrap_or_default();
    if available.is_empty() {
        return;
    }
    let listed: Vec<&str> = available.split_whitespace().collect();
    let governor = match wanted {
        "performance" => {
            if listed.contains(&"performance") {
                Some("performance")
            } else {
                None
            }
        }
        "balanced" => ["powersave", "schedutil", "ondemand"]
            .iter()
            .find(|candidate| listed.contains(*candidate))
            .copied(),
        _ => None,
    };

    if let Some(governor) = governor {
        for path in util::cpufreq_paths("scaling_governor") {
            util::write_sysfs(&path, governor);
        }
    }
}

fn set_epp(value: &str) {
    if !Path::new(EPP_PATH).exists() {
        return;
    }
    for path in util::cpufreq_paths("energy_performance_preference") {
        util::write_sysfs(&path, value);
    }
}

fn set_platform_profile(value: &str) {
    if util::have("powerprofilesctl") {
        return;
    }
    if !Path::new(PLATFORM_PROFILE).exists() {
        return;
    }
    util::write_sysfs(Path::new(PLATFORM_PROFILE), value);
}

fn apply_profile() {
    let mut profile = util::read_trim(PROFILE_FILE).unwrap_or_else(|| "balanced".to_string());
    if !matches!(profile.as_str(), "performance" | "balanced") {
        eprintln!("Ungültiges Profil \"{profile}\" in {PROFILE_FILE} – nutze balanced.");
        profile = "balanced".to_string();
    }

    if util::have("powerprofilesctl") {
        util::quiet("powerprofilesctl", &["set", &profile]);
    }

    match profile.as_str() {
        "performance" => {
            pick_governor("performance");
            set_epp("performance");
            set_platform_profile("performance");
        }
        _ => {
            pick_governor("balanced");
            set_epp("balance_power");
            set_platform_profile("balanced");
        }
    }
    println!("Profil \"{profile}\" angewendet.");
}

fn save_profile(profile: &str) {
    util::mkdir_p(PROFILE_DIR);
    if !util::write(PROFILE_FILE, &format!("{profile}\n")) {
        util::die(&format!("{PROFILE_FILE} konnte nicht geschrieben werden."));
    }
    apply_profile();
}
