//! Eingebaute Presets: je ein Bündel validierter Einstellungen.
//!
//! Die Werte müssen zu `preset-apply` in control-helper.sh passen – dort
//! laufen sie durch dieselben Prüfungen wie eine manuelle Änderung.

pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub tag: &'static str,
    pub desc: &'static str,
    pub rows: &'static [(&'static str, &'static str)],
}

pub const ALL: [Preset; 5] = [
    Preset {
        id: "competitive",
        name: "Competitive",
        tag: "FPS",
        desc: "Maximale Bilder pro Sekunde, minimale Latenz. CPU auf Anschlag, HUD knapp.",
        rows: &[
            ("Leistungsprofil", "performance"),
            ("CPU-Governor", "performance"),
            ("Energy-Pref", "performance"),
            ("Shader-Cache", "16 GB"),
            ("GameMode", "an"),
            ("MangoHud", "kompakt"),
            ("vm.swappiness", "10"),
            ("max_map_count", "2147483642"),
            ("IO-Scheduler", "mq-deadline"),
            ("Mesa", "glthread + RADV GPL"),
        ],
    },
    Preset {
        id: "balanced",
        name: "Balanced",
        tag: "DAILY",
        desc: "Standard für Alltag und Gaming: volle Leistung nur unter Last.",
        rows: &[
            ("Leistungsprofil", "balanced"),
            ("CPU-Governor", "schedutil"),
            ("Energy-Pref", "balance_power"),
            ("Shader-Cache", "12 GB"),
            ("GameMode", "an"),
            ("MangoHud", "standard"),
            ("vm.swappiness", "60"),
            ("IO-Scheduler", "mq-deadline"),
            ("Mesa", "glthread an"),
        ],
    },
    Preset {
        id: "cinematic",
        name: "Kino",
        tag: "BILD",
        desc: "Bildqualität vor Framerate: großer Shader-Cache, detailliertes Overlay.",
        rows: &[
            ("Leistungsprofil", "performance"),
            ("CPU-Governor", "performance"),
            ("Energy-Pref", "performance"),
            ("Shader-Cache", "32 GB"),
            ("GameMode", "an"),
            ("MangoHud", "detailliert"),
            ("vm.swappiness", "10"),
            ("max_map_count", "2147483642"),
            ("RADV_PERFTEST", "gpl"),
        ],
    },
    Preset {
        id: "quiet",
        name: "Leise",
        tag: "LEISE",
        desc: "Wenig Wärme, leise Lüfter, kein Overlay. Gut fürs Arbeiten am Abend.",
        rows: &[
            ("Leistungsprofil", "reset"),
            ("CPU-Governor", "powersave"),
            ("Energy-Pref", "power"),
            ("Shader-Cache", "4 GB"),
            ("GameMode", "aus"),
            ("MangoHud", "aus"),
            ("vm.swappiness", "100"),
            ("IO-Scheduler", "bfq"),
            ("Mesa", "glthread aus"),
        ],
    },
    Preset {
        id: "handheld",
        name: "Handheld",
        tag: "AKKU",
        desc: "Für Handhelds und Akkubetrieb: mittlere Leistung, kompaktes Overlay.",
        rows: &[
            ("Leistungsprofil", "balanced"),
            ("CPU-Governor", "schedutil"),
            ("Energy-Pref", "balance_power"),
            ("Shader-Cache", "8 GB"),
            ("GameMode", "an"),
            ("MangoHud", "kompakt"),
            ("vm.swappiness", "100"),
            ("IO-Scheduler", "kyber"),
            ("Power-Profil", "balanced"),
        ],
    },
];

pub fn find(id: &str) -> Option<&'static Preset> {
    ALL.iter().find(|preset| preset.id == id)
}

/// Ob das aktuell gesetzte Leistungsprofil zu diesem Preset gehört.
///
/// Mehrere Presets teilen sich ein Profil (Competitive und Kino fahren beide
/// `performance`); deshalb wird über das Profil verglichen, nicht über die ID.
pub fn profile_matches(preset: &str, profile: &str) -> bool {
    match preset {
        "competitive" | "cinematic" => profile.starts_with("perf"),
        "quiet" => profile.starts_with("reset"),
        _ => profile == "balanced",
    }
}
