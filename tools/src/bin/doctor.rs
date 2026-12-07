//! Systemdiagnose für Gaming – Ersatz für `playforge-doctor`.

use std::io::IsTerminal;
use std::path::Path;
use std::process::Command;

use playforge_tools::{out, outln};
use playforge_tools::util;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut bundle = false;
    match args.first().map(|s| s.as_str()) {
        Some("--bundle") => bundle = true,
        Some("-h") | Some("--help") => {
            usage();
            return;
        }
        Some("") | None => {}
        Some(other) => {
            eprintln!("Unbekannte Option: {other} (siehe --help)");
            std::process::exit(2);
        }
    }
    if bundle {
        std::process::exit(bundle_mode());
    }
    std::process::exit(check());
}

fn usage() {
    out!(
        "\
Nutzung: playforge-doctor [--bundle]

  (ohne Option)  Systemcheck ausführen
  --bundle       zusätzlich ein Support-Archiv mit Journal, dmesg, PCI- und
                 Vulkan-Infos schreiben (Pfad steht am Ende)
"
    );
}

// ------------------------------------------------------------------ Bundle

fn bundle_mode() -> i32 {
    let tmp = match std::env::temp_dir().canonicalize() {
        Ok(dir) => dir.join(format!("playforge-bundle-{}", std::process::id())),
        Err(_) => std::path::PathBuf::from(format!("/tmp/playforge-bundle-{}", std::process::id())),
    };
    let _ = std::fs::remove_dir_all(&tmp);
    if !util::mkdir_p(&tmp) {
        eprintln!("Temporäres Verzeichnis konnte nicht angelegt werden.");
        return 1;
    }

    // Der Check läuft im Kindprozess; sein Exit-Code bleibt erhalten.
    let mut status = 0;
    if let Ok(exe) = std::env::current_exe() {
        match Command::new(&exe).output() {
            Ok(out) => {
                let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
                text.push_str(&String::from_utf8_lossy(&out.stderr));
                let _ = std::fs::write(tmp.join("doctor.txt"), text);
                status = out.status.code().unwrap_or(1);
            }
            Err(error) => {
                let _ = std::fs::write(tmp.join("doctor.txt"), format!("Check fehlgeschlagen: {error}"));
                status = 1;
            }
        }
    }

    let mut system = String::new();
    system.push_str("Playforge Support-Bundle\n");
    system.push_str(&format!(
        "Erstellt: {}\n\n",
        util::output_trim("date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"]).unwrap_or_default()
    ));
    system.push_str(&util::output_trim("uname", &["-a"]).unwrap_or_default());
    system.push_str("\n\n");
    system.push_str(&util::read("/etc/os-release").unwrap_or_default());
    system.push_str("\nInstallierte Playforge-Version: ");
    system.push_str(&util::read_trim("/etc/playforge/version").unwrap_or_else(|| "unbekannt".into()));
    system.push_str("\n\n");
    for (prog, args) in [
        ("free", vec!["-h"]),
        ("df", vec!["-h"]),
        ("findmnt", vec!["-no", "SOURCE,FSTYPE,OPTIONS", "/"]),
    ] {
        system.push_str(&util::output(prog, &args).unwrap_or_default());
        system.push('\n');
    }
    let _ = std::fs::write(tmp.join("system.txt"), system);

    capture(&tmp, "lspci.txt", "lspci", &["-nnk"]);
    capture(&tmp, "lsusb.txt", "lsusb", &[]);
    capture(&tmp, "dmesg.txt", "dmesg", &[]);
    if util::have("journalctl") {
        capture(&tmp, "journal.txt", "journalctl", &["-b", "-n", "800", "--no-pager"]);
    }
    if util::have("vulkaninfo") {
        capture(&tmp, "vulkan.txt", "vulkaninfo", &["--summary"]);
    }
    if util::have("pacman") {
        capture(&tmp, "pakete.txt", "pacman", &["-Q"]);
    }

    // Persönliche Pfade, Benutzer-, Host- und Gerätenamen entschärfen.
    let home = std::env::var("HOME").unwrap_or_default();
    let user = util::output_trim("id", &["-un"]).unwrap_or_else(|| "unknown".into());
    let host = util::output_trim("hostname", &[]).unwrap_or_else(|| "unknown".into());
    if let Ok(entries) = std::fs::read_dir(&tmp) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("txt") {
                continue;
            }
            if let Some(text) = std::fs::read_to_string(&path).ok() {
                let _ = std::fs::write(&path, redact(&text, &home, &user, &host));
            }
        }
    }

    let stamp = util::output_trim("date", &["-u", "+%Y%m%d-%H%M%S"]).unwrap_or_default();
    let ausgabe = std::env::var("PLAYFORGE_BUNDLE_OUT").unwrap_or_else(|_| {
        format!("{home}/playforge-support-{stamp}.tar.gz")
    });
    let ok = util::succeed("tar", &["-czf", &ausgabe, "-C", &tmp.to_string_lossy(), "."]);
    let _ = std::fs::remove_dir_all(&tmp);
    if !ok {
        eprintln!("Support-Archiv konnte nicht geschrieben werden.");
        return 1;
    }
    outln!("\nSupport-Archiv: {ausgabe}");
    outln!("Enthält System- und Journaldaten. Vor dem Teilen kurz hineinsehen.");
    status
}

/// Schreibt die Ausgabe eines Diagnosebefehls – inklusive stderr, damit im
/// Support-Archiv auch "operation not permitted" ankommt statt einer leeren
/// Datei.
fn capture(dir: &Path, name: &str, prog: &str, args: &[&str]) {
    let text = match Command::new(prog).args(args).output() {
        Ok(out) => {
            let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
            text.push_str(&String::from_utf8_lossy(&out.stderr));
            text
        }
        Err(error) => format!("{prog} konnte nicht gestartet werden: {error}\n"),
    };
    let _ = std::fs::write(dir.join(name), text);
}

/// Ersetzt Home, Benutzer, Hostname und MAC-Adressen durch Platzhalter.
fn redact(text: &str, home: &str, user: &str, host: &str) -> String {
    // Längste Nadel zuerst: Sonst frisst ein kurzer Benutzername wie „gamer“
    // den Anfang des Hostnamens „gamerbox“ und der Rest bleibt stehen.
    let mut needles = [(home, "<home>"), (user, "<user>"), (host, "<host>")];
    needles.sort_by_key(|(needle, _)| std::cmp::Reverse(needle.len()));

    let mut out = text.to_string();
    for (needle, replacement) in needles {
        if !needle.is_empty() {
            out = out.replace(needle, replacement);
        }
    }
    redact_mac(&out)
}

fn redact_mac(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        match mac_len(&chars[i..]) {
            Some(len) => {
                out.push_str("<mac>");
                i += len;
            }
            None => {
                out.push(chars[i]);
                i += 1;
            }
        }
    }
    out
}

/// Länge einer MAC-Adresse (17 Zeichen) am Anfang von `rest`.
fn mac_len(rest: &[char]) -> Option<usize> {
    if rest.len() < 17 {
        return None;
    }
    for group in 0..6 {
        let base = group * 3;
        if !rest[base].is_ascii_hexdigit() || !rest[base + 1].is_ascii_hexdigit() {
            return None;
        }
        if group < 5 && rest[base + 2] != ':' {
            return None;
        }
    }
    Some(17)
}

// ------------------------------------------------------------------- Check

struct Zaehler {
    ok: u32,
    warnungen: u32,
    fehler: u32,
}

impl Zaehler {
    fn ok(&mut self, msg: &str) {
        outln!("  [{}OK{}]   {msg}", self.green(), self.reset());
        self.ok += 1;
    }
    fn warn(&mut self, msg: &str) {
        outln!("  [{}WARN{}] {msg}", self.yellow(), self.reset());
        self.warnungen += 1;
    }
    fn fail(&mut self, msg: &str) {
        outln!("  [{}FAIL{}] {msg}", self.red(), self.reset());
        self.fehler += 1;
    }
    fn farbe(&self, code: &str) -> String {
        if std::io::stdout().is_terminal() {
            format!("\u{1b}[{code}m")
        } else {
            String::new()
        }
    }
    fn green(&self) -> String {
        self.farbe("32")
    }
    fn yellow(&self) -> String {
        self.farbe("33")
    }
    fn red(&self) -> String {
        self.farbe("31")
    }
    fn bold(&self) -> String {
        self.farbe("1")
    }
    fn reset(&self) -> String {
        self.farbe("0")
    }
    fn section(&self, title: &str) {
        outln!("\n{}{title}{}", self.bold(), self.reset());
    }
}

fn check() -> i32 {
    let mut z = Zaehler {
        ok: 0,
        warnungen: 0,
        fehler: 0,
    };

    z.section("System");
    let os_release = util::read("/etc/os-release").unwrap_or_default();
    if Path::new("/etc/arch-release").exists() || os_release.contains("ID_LIKE=arch") {
        z.ok("Arch-basiertes System");
    } else {
        z.warn("Kein Arch-System erkannt");
    }
    let kernel = util::output_trim("uname", &["-r"]).unwrap_or_default();
    outln!("  Kernel: {kernel}");
    if kernel.contains("zen") {
        z.ok("linux-zen läuft");
    } else if kernel.contains("lts") {
        z.warn("LTS-Fallback-Kernel läuft (linux-zen prüfen)");
    } else {
        z.warn("Nicht der linux-zen-Kernel (Gaming-Profil empfohlen)");
    }

    z.section("Sicherer Start");
    if Path::new("/sys/firmware/efi").is_dir() {
        z.ok("UEFI-Boot");
        let sb_file =
            "/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c";
        match std::fs::read(sb_file) {
            Ok(bytes) if bytes.len() >= 5 => {
                if bytes[4] == 1 {
                    let nvidia = util::output("lsmod", &[]).unwrap_or_default();
                    if nvidia.lines().any(|line| line.starts_with("nvidia")) {
                        z.warn("Secure Boot aktiv + NVIDIA-DKMS: Module müssen signiert sein, sonst laden sie nicht");
                    } else {
                        z.warn("Secure Boot aktiv (unproblematisch ohne DKMS-Treiber)");
                    }
                } else {
                    z.ok("Secure Boot aus");
                }
            }
            _ => z.warn("Secure-Boot-Status nicht lesbar"),
        }
    } else {
        z.ok("BIOS/Legacy-Boot");
    }

    z.section("Grafik");
    let lspci_nn = util::output("lspci", &["-nn"]).unwrap_or_default();
    let mut gpu_count = 0;
    for line in lspci_nn.lines() {
        if line.contains("VGA compatible controller")
            || line.contains("3D controller")
            || line.contains("Display controller")
        {
            gpu_count += 1;
            outln!("  GPU: {line}");
        }
    }
    if gpu_count == 0 {
        z.warn("Keine GPU über lspci gefunden");
    }

    let mut treiber: Vec<&str> = Vec::new();
    let lspci_nnk = util::output("lspci", &["-nnk"]).unwrap_or_default();
    let mut gpu = false;
    for line in lspci_nnk.lines() {
        if line.contains("VGA compatible controller")
            || line.contains("3D controller")
            || line.contains("Display controller")
        {
            gpu = true;
            continue;
        }
        if gpu && line.contains("Kernel driver in use") {
            if let Some(name) = line.split_whitespace().last() {
                treiber.push(name);
            }
            gpu = false;
            continue;
        }
        if gpu && !line.starts_with(char::is_whitespace) {
            gpu = false;
        }
    }
    treiber.sort_unstable();
    treiber.dedup();
    let treiber_text = treiber.join(" ");
    if treiber_text.is_empty() {
        outln!("  Treiber: unbekannt");
    } else {
        outln!("  Treiber: {treiber_text}");
    }
    if treiber_text.contains("nvidia") {
        z.ok("NVIDIA-Treiber geladen");
    } else if treiber_text.contains("amdgpu") {
        z.ok("AMDGPU-Treiber geladen");
    } else if treiber_text.contains("i915") || treiber_text.contains("xe") {
        z.ok("Intel-Treiber geladen");
    } else if treiber_text.contains("nouveau") {
        z.warn("Nouveau aktiv – für Gaming den NVIDIA-Treiber installieren");
    } else {
        z.warn("Kein bekannter GPU-Treiber erkannt");
    }

    z.section("Vulkan und 32-Bit");
    let mut icds: Vec<String> = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/usr/share/vulkan/icd.d") {
        for entry in entries.flatten() {
            if entry.path().extension().and_then(|e| e.to_str()) == Some("json") {
                icds.push(entry.file_name().to_string_lossy().into_owned());
            }
        }
    }
    icds.sort();
    if icds.is_empty() {
        z.fail("Keine Vulkan-ICD gefunden (mesa/vulkan-radeon/vulkan-intel/nvidia-utils prüfen)");
    } else {
        z.ok(&format!("Vulkan-ICDs: {}", icds.join(" ")));
    }
    if util::have("vulkaninfo") {
        if util::quiet("vulkaninfo", &["--summary"]) {
            z.ok("vulkaninfo läuft");
        } else {
            z.warn("vulkaninfo meldet Fehler");
        }
    } else {
        z.warn("vulkan-tools (vulkaninfo) nicht installiert");
    }
    if Path::new("/usr/lib32/libvulkan.so.1").exists() {
        z.ok("32-Bit-Vulkan vorhanden (Steam/Proton)");
    } else {
        z.warn("32-Bit-Vulkan fehlt (lib32-vulkan-*)");
    }
    let repos = util::output("pacman-conf", &["--repo-list"]).unwrap_or_default();
    if repos.lines().any(|line| line.trim() == "multilib") {
        z.ok("[multilib] aktiv");
    } else {
        z.warn("[multilib] ist nicht aktiv");
    }

    z.section("Gaming-Stack");
    for tool in [
        "steam", "lutris", "gamemoderun", "mangohud", "gamescope", "goverlay", "flatpak",
    ] {
        if util::have(tool) {
            z.ok(&format!("{tool} installiert"));
        } else {
            z.warn(&format!("{tool} fehlt"));
        }
    }

    z.section("System-Tuning");
    let map_count = util::output_trim("sysctl", &["-n", "vm.max_map_count"])
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    if map_count >= 2_147_483_642 {
        z.ok(&format!("vm.max_map_count = {map_count}"));
    } else {
        z.warn(&format!(
            "vm.max_map_count = {map_count} (niedrig; einige Spiele brauchen mehr)"
        ));
    }
    if util::have("powerprofilesctl") {
        outln!(
            "  Power-Profil: {}",
            util::output_trim("powerprofilesctl", &["get"]).unwrap_or_else(|| "?".into())
        );
    }
    let governor = "/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor";
    if Path::new(governor).exists() {
        if let Some(value) = util::read_trim(governor) {
            outln!("  CPU-Governor: {value}");
        }
    }
    let zram = util::output("zramctl", &["--noheadings"]).unwrap_or_default();
    if zram.trim().is_empty() {
        z.warn("ZRAM nicht aktiv (zram-generator prüfen)");
    } else {
        z.ok("ZRAM aktiv");
    }

    z.section("Snapshots");
    let fstype = util::output_trim("findmnt", &["-no", "FSTYPE", "/"]).unwrap_or_default();
    if util::have("btrfs") && fstype == "btrfs" {
        let count = if util::quiet("mountpoint", &["-q", "/run/playforge/btrfs"]) {
            std::fs::read_dir("/run/playforge/btrfs/@snapshots")
                .map(|entries| entries.flatten().filter(|e| e.path().is_dir()).count())
                .unwrap_or(0)
        } else {
            util::output("btrfs", &["subvolume", "list", "/"])
                .unwrap_or_default()
                .lines()
                .filter(|line| line.contains("@snapshots/"))
                .count()
        };
        z.ok(&format!("Btrfs-Wurzel, Snapshots: {count}"));
    } else {
        outln!("  Wurzel ist kein Btrfs – pacman-Snapshots sind nicht aktiv.");
    }

    z.section("Ergebnis");
    outln!(
        "  OK: {}   Warnungen: {}   Fehler: {}",
        z.ok, z.warnungen, z.fehler
    );
    if z.fehler > 0 {
        outln!("\nMindestens ein Fehler – Details oben. Tipps: https://wiki.archlinux.org/title/Gaming");
        return 1;
    }
    outln!("\nKeine kritischen Probleme gefunden.");
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entschaerft_mac_adressen() {
        let text = "link aa:bb:cc:dd:ee:ff up";
        assert_eq!(redact_mac(text), "link <mac> up");
        assert_eq!(redact_mac("kein netz"), "kein netz");
    }

    #[test]
    fn entschaerft_pfade_und_namen() {
        let out = redact(
            "/home/gamer/log gamer auf gamerbox",
            "/home/gamer",
            "gamer",
            "gamerbox",
        );
        assert!(out.contains("<home>/log"));
        assert!(out.contains("<user> auf <host>"));
        assert!(!out.contains("box"));
    }
}
