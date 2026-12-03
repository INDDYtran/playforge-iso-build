//! Privilegierter Helfer des Control Centers – Ersatz für
//! `overlay/usr/local/lib/playforge/control-helper.sh`.
//!
//! Das Control Center schreibt selbst nie nach `/etc`: Es ruft dieses Programm
//! über `pkexec` auf (auf dem Live-Medium über das passwortlose sudo des
//! Benutzers gamer). Jeder Befehl prüft Anzahl und Wertebereich der Argumente;
//! Dienste und Profile stammen aus festen Listen, freie Pfade werden nie
//! übernommen.

use std::path::Path;

use playforge_tools::{ini, presets, util};

const GAMEMODE_CONF: &str = "/etc/gamemode.ini";
const ENVIRONMENT_CONF: &str = "/etc/environment.d/90-playforge.conf";
const SKEL_MANGOHUD: &str = "/etc/skel/.config/MangoHud/MangoHud.conf";
const SYSCTL_CONF: &str = "/etc/sysctl.d/99-playforge-zz-tuning.conf";
const CPU_CONF: &str = "/etc/playforge/cpu.conf";
const UPDATES_CONF: &str = "/etc/playforge/updates.conf";
const UPDATER: &str = "/usr/local/bin/playforge-update";
const TWEAKS: &str = "/usr/local/bin/playforge-tweaks";

const UNITS: &[&str] = &[
    "playforge-profile.service",
    "NetworkManager.service",
    "bluetooth.service",
    "power-profiles-daemon.service",
    "lactd.service",
    "sddm.service",
    "fstrim.timer",
    "reflector.timer",
    "systemd-timesyncd.service",
];

const IO_SCHEDULERS: &[&str] = &["none", "mq-deadline", "kyber", "bfq"];
const GOVERNORS: &[&str] = &[
    "performance",
    "powersave",
    "schedutil",
    "ondemand",
    "conservative",
];
const EPP_VALUES: &[&str] = &[
    "default",
    "performance",
    "balance_performance",
    "balance_power",
    "power",
];
const KERNELS: &[&str] = &["linux", "linux-zen", "linux-lts"];
const SHADER_CACHE: &[&str] = &["4G", "8G", "12G", "16G", "32G"];
const PRESET_NAMES: &[&str] = &["competitive", "balanced", "cinematic", "quiet", "handheld"];

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let command = if args.is_empty() {
        String::new()
    } else {
        args.remove(0)
    };

    if command.is_empty() || matches!(command.as_str(), "-h" | "--help" | "help") {
        usage();
        return;
    }
    if !util::is_root() {
        util::die("Dieser Helfer benötigt root-Rechte (Aufruf über das Control Center).");
    }
    std::process::exit(dispatch(&command, &args));
}

fn usage() {
    print!(
        "\
Nutzung: playforge-helper <Befehl> [Argumente]

Befehle:
  profile <performance|balanced|reset>
      Leistungsprofil über playforge-tweaks setzen
  shader-cache <4G|8G|12G|16G|32G>
      MESA_SHADER_CACHE_MAX_SIZE in /etc/environment.d setzen
  gamemode <key=value> [...]
      /etc/gamemode.ini anpassen (desiredgov, renice, softrealtime)
  mangohud <standard|compact|detailed|off>
      MangoHud-Profil für neue Konten und den aufrufenden Benutzer schreiben
  service <start|stop|restart|enable|disable> <unit>
      einen der freigegebenen systemd-Dienste schalten
  cpu <governor> <epp>
      CPU-Governor und Energy-Performance-Preference setzen und beim
      Booten über playforge-cpu-tune.service wiederherstellen
  sysctl <key=value> [...]
      vm.swappiness, vm.vfs_cache_pressure, vm.max_map_count und
      fs.inotify.max_user_watches dauerhaft setzen
  io-scheduler <none|mq-deadline|kyber|bfq>
      Datenträger-Scheduler per udev-Regel setzen
  graphics-env <KEY=WERT> [...]
      MESA_GLTHREAD, AMD_VULKAN_ICD und RADV_PERFTEST setzen
  updates apply [--flatpak] [--mirrors]
      pacman, optional Flatpak und die Paketspiegel aktualisieren
  autoupdate <off|daily|weekly>
      systemd-Timer für automatische Updates einrichten

Der Helfer gehört zum Playforge Control Center und wird mit
Administratorrechten aufgerufen.
"
    );
}

fn dispatch(command: &str, args: &[String]) -> i32 {
    match command {
        "profile" => {
            if args.len() != 1 {
                util::die("profile <performance|balanced|reset>");
            }
            match args[0].as_str() {
                "performance" | "balanced" | "reset" => {}
                other => util::die(&format!("Unbekanntes Profil: {other}")),
            }
            util::run_and_exit_code(TWEAKS, &[args[0].as_str()])
        }

        "shader-cache" => {
            if args.len() != 1 {
                util::die("shader-cache <4G|8G|12G|16G|32G>");
            }
            let size = args[0].as_str();
            if !SHADER_CACHE.contains(&size) {
                util::die(&format!("Unzulässige Größe: {size}"));
            }
            util::mkdir_p("/etc/environment.d");
            let current = util::read(ENVIRONMENT_CONF).unwrap_or_default();
            let updated = ini::set_conf_value(&current, "MESA_SHADER_CACHE_MAX_SIZE", Some(size));
            if !util::write(ENVIRONMENT_CONF, &updated) {
                util::die(&format!("{ENVIRONMENT_CONF} konnte nicht geschrieben werden."));
            }
            println!("Shader-Cache-Limit auf {size} gesetzt (wirkt nach der nächsten Anmeldung).");
            0
        }

        "gamemode" => {
            if args.is_empty() {
                util::die("gamemode <key=value> [...]");
            }
            for pair in args {
                let (key, value) = split_pair(pair);
                match key {
                    "desiredgov" => {
                        if !matches!(value, "performance" | "powersave") {
                            util::die(&format!("Unbekannte GameMode-Einstellung: {pair}"));
                        }
                    }
                    "softrealtime" => {
                        if !matches!(value, "auto" | "on" | "off") {
                            util::die(&format!("Unbekannte GameMode-Einstellung: {pair}"));
                        }
                    }
                    "inhibit_screensaver" => {
                        if !matches!(value, "0" | "1") {
                            util::die(&format!("Unbekannte GameMode-Einstellung: {pair}"));
                        }
                    }
                    "reaper_freq" => {
                        if !digits(value) || value.parse::<u64>().unwrap_or(u64::MAX) > 120 {
                            util::die("reaper_freq muss zwischen 0 und 120 liegen.");
                        }
                    }
                    "renice" => {
                        if !digits(value) || value.parse::<u64>().unwrap_or(u64::MAX) > 19 {
                            util::die("renice muss zwischen 0 und 19 liegen.");
                        }
                    }
                    _ => util::die(&format!("Unbekannte GameMode-Einstellung: {pair}")),
                }
            }
            for pair in args {
                let (key, value) = split_pair(pair);
                set_ini_file(GAMEMODE_CONF, "general", key, value);
            }
            println!("GameMode-Konfiguration aktualisiert: {}", args.join(" "));
            0
        }

        "mangohud" => {
            if args.len() != 1 {
                util::die("mangohud <standard|compact|detailed|off>");
            }
            let preset = args[0].as_str();
            let text = match presets::mangohud(preset) {
                Some(text) => text,
                None => util::die(&format!("Unbekanntes MangoHud-Profil: {preset}")),
            };
            util::mkdir_p("/etc/skel/.config/MangoHud");
            if !util::write(SKEL_MANGOHUD, text) {
                util::die(&format!("{SKEL_MANGOHUD} konnte nicht geschrieben werden."));
            }
            util::chmod(SKEL_MANGOHUD, 0o644);

            // Aufrufender Benutzer: pkexec setzt PKEXEC_UID, sudo SUDO_UID.
            if let Some(uid) = util::caller_uid() {
                if let Some(entry) = util::passwd_entry(uid) {
                    if !entry.home.is_empty() && Path::new(&entry.home).is_dir() {
                        let dir = format!("{}/.config/MangoHud", entry.home);
                        util::mkdir_p(&dir);
                        util::chmod(&dir, 0o755);
                        util::chown(&dir, uid, entry.gid);
                        let target = format!("{dir}/MangoHud.conf");
                        util::install(SKEL_MANGOHUD, &target, 0o644);
                        util::chown(&target, uid, entry.gid);
                    }
                }
            }
            println!("MangoHud-Profil \"{preset}\" geschrieben.");
            0
        }

        "service" => {
            if args.len() != 2 {
                util::die("service <start|stop|restart|enable|disable> <unit>");
            }
            let action = args[0].as_str();
            let unit = args[1].as_str();
            if !matches!(action, "start" | "stop" | "restart" | "enable" | "disable") {
                util::die(&format!("Unbekannte Aktion: {action}"));
            }
            if !UNITS.contains(&unit) {
                util::die(&format!("Nicht freigegebene Unit: {unit}"));
            }
            if unit == "sddm.service" && matches!(action, "stop" | "disable") {
                util::die(
                    "Der Anmeldebildschirm lässt sich hier nicht abschalten – sonst ist keine Anmeldung mehr möglich.",
                );
            }
            if !util::succeed("systemctl", &[action, unit]) {
                util::die(&format!("systemctl {action} {unit} ist fehlgeschlagen."));
            }
            println!("{unit}: {action} ausgeführt.");
            0
        }

        "cpu" => {
            if args.len() != 2 {
                util::die("cpu <governor> <epp>");
            }
            let governor = args[0].as_str();
            let epp = args[1].as_str();
            if !GOVERNORS.contains(&governor) {
                util::die(&format!("Unbekannter Governor: {governor}"));
            }
            if !EPP_VALUES.contains(&epp) {
                util::die(&format!("Unbekannte Energy-Performance-Preference: {epp}"));
            }
            util::mkdir_p("/etc/playforge");
            util::write(CPU_CONF, &format!("GOVERNOR={governor}\nEPP={epp}\n"));

            let unit = "\
[Unit]
Description=Playforge CPU-Tuning (Governor und EPP)
After=multi-user.target

[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=/usr/local/bin/playforge-helper cpu-restore

[Install]
WantedBy=multi-user.target
";
            util::write("/etc/systemd/system/playforge-cpu-tune.service", unit);
            util::chmod("/etc/systemd/system/playforge-cpu-tune.service", 0o644);
            util::quiet("systemctl", &["daemon-reload"]);
            util::quiet("systemctl", &["enable", "playforge-cpu-tune.service"]);
            apply_cpu(Some(governor), Some(epp))
        }

        "cpu-restore" => {
            let text = match util::read(CPU_CONF) {
                Some(text) => text,
                None => return 0,
            };
            let governor = ini::conf_value(&text, "GOVERNOR");
            let epp = ini::conf_value(&text, "EPP");
            apply_cpu(governor.as_deref(), epp.as_deref())
        }

        "sysctl" => {
            if args.is_empty() {
                util::die("sysctl <key=value> [...]");
            }
            util::mkdir_p("/etc/sysctl.d");
            for pair in args {
                let (key, value) = split_pair(pair);
                if !pair.contains('=') {
                    util::die(&format!("Ungültiges Paar: {pair}"));
                }
                if !digits(value) {
                    util::die(&format!("Wert für {key} muss eine Zahl sein."));
                }
                let number = value.parse::<u64>().unwrap_or(u64::MAX);
                match key {
                    "vm.swappiness" => {
                        if number > 200 {
                            util::die("vm.swappiness liegt zwischen 0 und 200.");
                        }
                    }
                    "vm.vfs_cache_pressure" => {
                        if number > 1000 {
                            util::die("vm.vfs_cache_pressure liegt zwischen 0 und 1000.");
                        }
                    }
                    "vm.max_map_count" => {
                        if !(65530..=2_147_483_642).contains(&number) {
                            util::die("vm.max_map_count liegt zwischen 65530 und 2147483642.");
                        }
                    }
                    "fs.inotify.max_user_watches" => {
                        if !(8192..=1_048_576).contains(&number) {
                            util::die("fs.inotify.max_user_watches liegt zwischen 8192 und 1048576.");
                        }
                    }
                    _ => util::die(&format!("Nicht freigegebener sysctl-Schlüssel: {key}")),
                }
            }
            for pair in args {
                let (key, value) = split_pair(pair);
                let current = util::read(SYSCTL_CONF).unwrap_or_default();
                let updated = ini::set_conf_value(&current, key, Some(value));
                util::write(SYSCTL_CONF, &updated);
                util::quiet("sysctl", &["-w", pair]);
            }
            println!("sysctl-Werte gesetzt ({SYSCTL_CONF}).");
            0
        }

        "io-scheduler" => {
            if args.len() != 1 {
                util::die("io-scheduler <none|mq-deadline|kyber|bfq>");
            }
            let scheduler = args[0].as_str();
            if !IO_SCHEDULERS.contains(&scheduler) {
                util::die(&format!("Unbekannter Scheduler: {scheduler}"));
            }
            util::mkdir_p("/etc/udev/rules.d");
            let rule = format!(
                "# Playforge Control Center – Scheduler für alle Datenträger\n\
                 ACTION==\"add|change\", SUBSYSTEM==\"block\", KERNEL==\"sd[a-z]|nvme[0-9]*n[0-9]*|mmcblk[0-9]*|vd[a-z]\", ATTR{{queue/scheduler}}=\"{scheduler}\"\n"
            );
            let path = "/etc/udev/rules.d/60-playforge-io-scheduler.rules";
            if !util::write(path, &rule) {
                util::die(&format!("{path} konnte nicht geschrieben werden."));
            }
            util::chmod(path, 0o644);

            for candidate in util::block_paths("queue/scheduler") {
                if let Some(current) = util::read(&candidate) {
                    if current.contains(scheduler) {
                        util::write_sysfs(&candidate, scheduler);
                    }
                }
            }
            util::quiet("udevadm", &["control", "--reload-rules"]);
            println!("Scheduler {scheduler} gesetzt.");
            0
        }

        "graphics-env" => {
            if args.is_empty() {
                util::die("graphics-env <KEY=WERT> [...]");
            }
            let mut pairs: Vec<(String, String)> = Vec::new();
            for pair in args {
                if !pair.contains('=') {
                    util::die(&format!("Ungültiges Paar: {pair}"));
                }
                let (key, value) = split_pair(pair);
                match key {
                    "MESA_GLTHREAD" => {
                        if !matches!(value, "true" | "false") {
                            util::die("MESA_GLTHREAD muss true oder false sein.");
                        }
                    }
                    "AMD_VULKAN_ICD" => {
                        if !matches!(value, "RADV" | "AMDVLK") {
                            util::die("AMD_VULKAN_ICD muss RADV oder AMDVLK sein.");
                        }
                    }
                    "RADV_PERFTEST" => {
                        if !(value.is_empty() || value == "gpl") {
                            util::die("RADV_PERFTEST erlaubt nur gpl oder leer.");
                        }
                    }
                    _ => util::die(&format!("Nicht freigegebene Variable: {key}")),
                }
                pairs.push((key.to_string(), value.to_string()));
            }
            util::mkdir_p("/etc/environment.d");
            for (key, value) in &pairs {
                let current = util::read(ENVIRONMENT_CONF).unwrap_or_default();
                let updated = ini::set_conf_value(&current, key, Some(value));
                util::write(ENVIRONMENT_CONF, &updated);
            }
            println!("Grafik-Umgebung aktualisiert; wirkt nach der nächsten Anmeldung.");
            0
        }

        "updates" => {
            let mut flatpak_flag = false;
            let mut mirrors_flag = false;
            for arg in args {
                match arg.as_str() {
                    "apply" => {}
                    "--flatpak" => flatpak_flag = true,
                    "--mirrors" => mirrors_flag = true,
                    other => util::die(&format!("Unbekannte Option: {other}")),
                }
            }
            util::mkdir_p("/var/lib/playforge");
            println!("== Playforge: Systemupdate {} ==", util::now_iso());

            if mirrors_flag && util::have("reflector") {
                println!("\n== Paketspiegel (reflector) ==");
                if !util::succeed(
                    "reflector",
                    &[
                        "--latest",
                        "20",
                        "--protocol",
                        "https",
                        "--sort",
                        "rate",
                        "--save",
                        "/etc/pacman.d/mirrorlist",
                    ],
                ) {
                    println!("reflector meldete einen Fehler – Spiegel bleiben unverändert.");
                }
            }

            println!("\n== pacman ==");
            if !util::succeed("pacman", &["-Syu", "--noconfirm", "--needed"]) {
                util::die("pacman -Syu ist fehlgeschlagen.");
            }

            if flatpak_flag && util::have("flatpak") {
                println!("\n== Flatpak (System) ==");
                if !util::succeed("flatpak", &["update", "-y", "--noninteractive"]) {
                    println!("Flatpak meldete einen Fehler.");
                }
                if let Some(uid) = util::caller_uid() {
                    if let Some(entry) = util::passwd_entry(uid) {
                        if !entry.name.is_empty() && !entry.home.is_empty() {
                            println!("\n== Flatpak ({}) ==", entry.name);
                            let ok = std::process::Command::new("runuser")
                                .args(["-u", &entry.name, "--", "env"])
                                .arg(format!("HOME={}", entry.home))
                                .args(["flatpak", "--user", "update", "-y", "--noninteractive"])
                                .status()
                                .map(|s| s.success())
                                .unwrap_or(false);
                            if !ok {
                                println!("Flatpak (Benutzer) meldete einen Fehler.");
                            }
                        }
                    }
                }
            }

            util::write("/var/lib/playforge/last-update", &format!("{}\n", util::now_epoch()));
            println!("\nFertig: {}", util::now_iso());
            0
        }

        "autoupdate" => {
            if args.len() != 1 {
                util::die("autoupdate <off|daily|weekly>");
            }
            util::mkdir_p("/etc/playforge");
            match args[0].as_str() {
                "off" => {
                    util::write(UPDATES_CONF, "MODE=off\n");
                    util::quiet("systemctl", &["disable", "--now", "playforge-autoupdate.timer"]);
                    println!("Automatische Updates deaktiviert.");
                }
                mode @ ("daily" | "weekly") => {
                    util::write(UPDATES_CONF, &format!("MODE={mode}\n"));
                    write_autoupdate_units(mode);
                    if !util::succeed("systemctl", &["enable", "--now", "playforge-autoupdate.timer"]) {
                        util::die("Der Update-Timer konnte nicht aktiviert werden.");
                    }
                    println!("Automatische Updates: {mode}.");
                }
                other => util::die(&format!("Unbekannter Modus: {other}")),
            }
            0
        }

        "kernel" => {
            if args.len() != 1 {
                util::die("kernel <linux|linux-zen|linux-lts>");
            }
            let kernel = args[0].as_str();
            if !KERNELS.contains(&kernel) {
                util::die(&format!("Unbekannter Kernel: {kernel}"));
            }
            let headers = format!("{kernel}-headers");
            if !util::succeed("pacman", &["-S", "--noconfirm", "--needed", kernel, &headers]) {
                util::die(&format!("Kernel {kernel} konnte nicht installiert werden."));
            }
            if !util::succeed("mkinitcpio", &["-P"]) {
                util::die("Initramfs konnte nicht gebaut werden.");
            }
            println!("Kernel {kernel} installiert; beim nächsten Start aktiv.");
            0
        }

        "keyring" => {
            if !util::succeed("pacman", &["-Sy", "--noconfirm", "--needed", "archlinux-keyring"]) {
                util::die("Keyring konnte nicht erneuert werden.");
            }
            println!("archlinux-keyring ist aktuell.");
            0
        }

        "mirrors" => {
            if !util::have("reflector") {
                util::die("reflector fehlt.");
            }
            if !util::succeed(
                "reflector",
                &[
                    "--latest",
                    "20",
                    "--protocol",
                    "https",
                    "--sort",
                    "rate",
                    "--save",
                    "/etc/pacman.d/mirrorlist",
                ],
            ) {
                util::die("reflector meldete einen Fehler.");
            }
            println!("Spiegelliste erneuert.");
            0
        }

        "initramfs" => {
            if !util::succeed("mkinitcpio", &["-P"]) {
                util::die("mkinitcpio meldete einen Fehler.");
            }
            println!("Initramfs neu gebaut.");
            0
        }

        "update-archive" => {
            if args.len() != 1 {
                util::die("update-archive <verzeichnis>");
            }
            let dir = args[0].as_str();
            if !archive_dir_allowed(dir) {
                util::die(&format!("Unzulässiger Pfad: {dir}"));
            }
            if !Path::new(dir).is_dir() {
                util::die(&format!("Verzeichnis fehlt: {dir}"));
            }
            for file in [
                "playforge-update.version",
                "playforge-update.version.sig",
                "playforge-update.tar.gz",
                "playforge-update.tar.gz.sha256",
                "playforge-update.tar.gz.sig",
            ] {
                if !Path::new(&format!("{dir}/{file}")).is_file() {
                    util::die(&format!("Datei fehlt: {file}"));
                }
            }
            util::quiet("chown", &["-R", "root:root", dir]);
            let base = format!("file://{dir}");
            let code = std::process::Command::new(UPDATER)
                .args(["--apply", "--force"])
                .env("PLAYFORGE_UPDATE_BASE", base)
                .status()
                .map(|s| s.code().unwrap_or(1))
                .unwrap_or(1);
            code
        }

        "update-rollback" => util::run_and_exit_code(UPDATER, &["--rollback"]),

        "preset-apply" => {
            if args.len() != 1 {
                util::die("preset-apply <competitive|balanced|cinematic|quiet|handheld>");
            }
            let preset = args[0].as_str();
            if !PRESET_NAMES.contains(&preset) {
                util::die(&format!("Unbekanntes Preset: {preset}"));
            }
            let steps = match presets::apply_steps(preset) {
                Some(steps) => steps,
                None => util::die(&format!("Unbekanntes Preset: {preset}")),
            };
            println!("== Playforge-Preset: {preset} ==");
            for (cmd, step_args) in steps {
                let owned: Vec<String> = step_args.iter().map(|s| s.to_string()).collect();
                let code = dispatch(cmd, &owned);
                if code != 0 {
                    return code;
                }
            }
            println!("Preset {preset} angewendet.");
            0
        }

        _ => {
            usage();
            2
        }
    }
}

/// Setzt einen Wert in einer INI-Datei; fehlt die Datei, bricht der Helfer ab.
fn set_ini_file(path: &str, section: &str, key: &str, value: &str) {
    let current = match util::read(path) {
        Some(text) => text,
        None => util::die(&format!("{path} ist nicht vorhanden.")),
    };
    if !util::write(path, &ini::set_ini_value(&current, section, key, value)) {
        util::die(&format!("{path} konnte nicht geschrieben werden."));
    }
}

/// Schreibt Governor und EPP in alle Cpufreq-Policies.
fn apply_cpu(governor: Option<&str>, epp: Option<&str>) -> i32 {
    let mut changed = 0u32;
    if let Some(governor) = governor {
        for path in util::cpufreq_paths("scaling_governor") {
            if util::write_sysfs(&path, governor) {
                changed += 1;
            }
        }
    }
    if let Some(epp) = epp {
        for path in util::cpufreq_paths("energy_performance_preference") {
            util::write_sysfs(&path, epp);
        }
    }
    println!(
        "CPU: Governor {}, EPP {} gesetzt ({} Policies).",
        governor.unwrap_or("—"),
        epp.unwrap_or("—"),
        changed
    );
    0
}

fn write_autoupdate_units(calendar: &str) {
    let service = "\
[Unit]
Description=Playforge – automatische Systemupdates
After=network-online.target
Wants=network-online.target

[Service]
Type=oneshot
Nice=10
ExecStart=/usr/local/bin/playforge-helper updates apply --flatpak
";
    let timer = format!(
        "\
[Unit]
Description=Playforge – automatische Systemupdates ({calendar})

[Timer]
OnCalendar={calendar}
Persistent=true
RandomizedDelaySec=30min

[Install]
WantedBy=timers.target
"
    );
    util::write(
        "/etc/systemd/system/playforge-autoupdate.service",
        service,
    );
    util::write("/etc/systemd/system/playforge-autoupdate.timer", &timer);
    util::chmod("/etc/systemd/system/playforge-autoupdate.service", 0o644);
    util::chmod("/etc/systemd/system/playforge-autoupdate.timer", 0o644);
    let _ = util::quiet("systemctl", &["daemon-reload"]);
}

fn split_pair(pair: &str) -> (&str, &str) {
    match pair.split_once('=') {
        Some((key, value)) => (key, value),
        None => (pair, ""),
    }
}

fn digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit())
}

/// Erlaubt sind nur Ablagen unter `/home/<name>/.cache/playforge/release-*`
/// und `/root/.cache/playforge/release-*` – wie im bisherigen Skript.
fn archive_dir_allowed(dir: &str) -> bool {
    if let Some(rest) = dir.strip_prefix("/root/.cache/playforge/release-") {
        return !rest.is_empty();
    }
    if let Some(rest) = dir.strip_prefix("/home/") {
        if let Some((user, tail)) = rest.split_once('/') {
            return !user.is_empty() && tail.starts_with(".cache/playforge/release-");
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn akzeptiert_nur_erlaubte_ablagen() {
        assert!(archive_dir_allowed(
            "/home/gamer/.cache/playforge/release-iso-abc123"
        ));
        assert!(archive_dir_allowed("/root/.cache/playforge/release-1"));
        assert!(!archive_dir_allowed("/tmp/release-1"));
        assert!(!archive_dir_allowed("/home/gamer/.cache/playforge"));
        // Das alte Glob `release-*` erlaubte auch ein leeres Suffix.
        assert!(archive_dir_allowed("/home/gamer/.cache/playforge/release-"));
        assert!(!archive_dir_allowed(
            "/home/a/b/.cache/playforge/release-1"
        ));
    }

    #[test]
    fn erkennt_zahlen() {
        assert!(digits("0"));
        assert!(digits("2147483642"));
        assert!(!digits(""));
        assert!(!digits("12a"));
    }

    #[test]
    fn trennt_paare() {
        assert_eq!(split_pair("renice=10"), ("renice", "10"));
        assert_eq!(split_pair("ohne"), ("ohne", ""));
    }
}
