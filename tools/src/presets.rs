//! MangoHud-Profile und die Preset-Abläufe des Control Centers.
//!
//! Die MangoHud-Texte müssen inhaltlich zu `ui::gaming::preset_conf` im
//! Control Center passen; die Preset-Schritte zu `presets.rs` dort.

/// Inhalt der MangoHud-Konfiguration für ein Profil.
pub fn mangohud(preset: &str) -> Option<&'static str> {
    let text = match preset {
        "standard" => STANDARD,
        "compact" => COMPACT,
        "detailed" => DETAILED,
        "off" => OFF,
        _ => return None,
    };
    Some(text)
}

const STANDARD: &str = "\
# Playforge-Preset: standard
gpu_stats
cpu_stats
ram
vram
fps
frametime
frame_timing
gpu_temp
cpu_temp
position=top-left
font_size=18
background_alpha=0.35
round_corners=8
";

const COMPACT: &str = "\
# Playforge-Preset: compact
gpu_stats
cpu_stats
fps
frametime
position=top-right
font_size=14
background_alpha=0.25
round_corners=6
";

const DETAILED: &str = "\
# Playforge-Preset: detailed
gpu_stats
gpu_temp
gpu_power
gpu_clock
cpu_stats
cpu_temp
cpu_power
cpu_mhz
ram
vram
fps
frametime
frame_timing
position=top-left
font_size=16
background_alpha=0.4
round_corners=8
toggle_hud=Shift_R+F12
";

const OFF: &str = "\
# Playforge-Preset: off
no_display
";

/// Ein Schritt eines Presets: Helfer-Befehl mit Argumenten.
pub type Step = (&'static str, &'static [&'static str]);

const COMPETITIVE: &[Step] = &[
    ("profile", &["performance"]),
    ("cpu", &["performance", "performance"]),
    ("shader-cache", &["16G"]),
    (
        "gamemode",
        &[
            "desiredgov=performance",
            "renice=10",
            "softrealtime=auto",
            "inhibit_screensaver=1",
            "reaper_freq=5",
        ],
    ),
    ("mangohud", &["compact"]),
    (
        "sysctl",
        &[
            "vm.swappiness=10",
            "vm.vfs_cache_pressure=50",
            "vm.max_map_count=2147483642",
            "fs.inotify.max_user_watches=1048576",
        ],
    ),
    ("io-scheduler", &["mq-deadline"]),
    (
        "graphics-env",
        &[
            "MESA_GLTHREAD=true",
            "AMD_VULKAN_ICD=RADV",
            "RADV_PERFTEST=gpl",
        ],
    ),
];

const BALANCED: &[Step] = &[
    ("profile", &["balanced"]),
    ("cpu", &["schedutil", "balance_power"]),
    ("shader-cache", &["12G"]),
    (
        "gamemode",
        &[
            "desiredgov=powersave",
            "renice=5",
            "softrealtime=auto",
            "inhibit_screensaver=1",
            "reaper_freq=5",
        ],
    ),
    ("mangohud", &["standard"]),
    ("sysctl", &["vm.swappiness=60"]),
    ("io-scheduler", &["mq-deadline"]),
    (
        "graphics-env",
        &["MESA_GLTHREAD=true", "AMD_VULKAN_ICD=RADV"],
    ),
];

const CINEMATIC: &[Step] = &[
    ("profile", &["performance"]),
    ("cpu", &["performance", "performance"]),
    ("shader-cache", &["32G"]),
    (
        "gamemode",
        &[
            "desiredgov=performance",
            "renice=10",
            "softrealtime=auto",
            "inhibit_screensaver=1",
            "reaper_freq=5",
        ],
    ),
    ("mangohud", &["detailed"]),
    ("sysctl", &["vm.swappiness=10", "vm.max_map_count=2147483642"]),
    (
        "graphics-env",
        &[
            "MESA_GLTHREAD=true",
            "AMD_VULKAN_ICD=RADV",
            "RADV_PERFTEST=gpl",
        ],
    ),
];

const QUIET: &[Step] = &[
    ("profile", &["reset"]),
    ("cpu", &["powersave", "power"]),
    ("shader-cache", &["4G"]),
    (
        "gamemode",
        &[
            "desiredgov=powersave",
            "renice=0",
            "softrealtime=off",
            "inhibit_screensaver=0",
            "reaper_freq=0",
        ],
    ),
    ("mangohud", &["off"]),
    ("sysctl", &["vm.swappiness=100"]),
    ("io-scheduler", &["bfq"]),
    (
        "graphics-env",
        &["MESA_GLTHREAD=false", "AMD_VULKAN_ICD=RADV"],
    ),
];

const HANDHELD: &[Step] = &[
    ("profile", &["balanced"]),
    ("cpu", &["schedutil", "balance_power"]),
    ("shader-cache", &["8G"]),
    (
        "gamemode",
        &[
            "desiredgov=powersave",
            "renice=5",
            "softrealtime=auto",
            "inhibit_screensaver=1",
            "reaper_freq=5",
        ],
    ),
    ("mangohud", &["compact"]),
    ("sysctl", &["vm.swappiness=100"]),
    ("io-scheduler", &["kyber"]),
    (
        "graphics-env",
        &["MESA_GLTHREAD=true", "AMD_VULKAN_ICD=RADV"],
    ),
];

/// Schritte für `preset-apply <name>`.
pub fn apply_steps(preset: &str) -> Option<&'static [Step]> {
    Some(match preset {
        "competitive" => COMPETITIVE,
        "balanced" => BALANCED,
        "cinematic" => CINEMATIC,
        "quiet" => QUIET,
        "handheld" => HANDHELD,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alle_profile_haben_texte() {
        for preset in ["standard", "compact", "detailed", "off"] {
            assert!(mangohud(preset).is_some(), "{preset}");
        }
        assert!(mangohud("gibt-es-nicht").is_none());
    }

    #[test]
    fn alle_presets_haben_schritte() {
        for preset in ["competitive", "balanced", "cinematic", "quiet", "handheld"] {
            let steps = apply_steps(preset).expect(preset);
            assert!(!steps.is_empty());
            assert_eq!(steps[0].0, "profile");
        }
        assert!(apply_steps("unbekannt").is_none());
    }

    #[test]
    fn presets_nutzen_bekannte_befehle() {
        let bekannt = [
            "profile",
            "cpu",
            "shader-cache",
            "gamemode",
            "mangohud",
            "sysctl",
            "io-scheduler",
            "graphics-env",
        ];
        for preset in ["competitive", "balanced", "cinematic", "quiet", "handheld"] {
            for (cmd, _) in apply_steps(preset).expect(preset) {
                assert!(bekannt.contains(cmd), "{preset}: {cmd}");
            }
        }
    }
}
