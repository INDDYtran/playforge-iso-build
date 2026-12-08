# Playforge – Projektkontext

> **Stand:** 7. Dezember 2026 · Branch `main` · Commit `a3556a8`
> **Zweck:** Selbsttragender Überblick über Architektur, Build, Auslieferung und
> Betrieb von Playforge – für Mitwirkende und KI-Agenten.
> **Abgrenzung:** Dies ist keine Installations- oder Bedienungsanleitung; die
> steht in [`README.md`](README.md). Maßgeblich ist immer der Code. Dieses
> Dokument ist ein Snapshot und muss bei strukturellen Änderungen mitgepflegt
> werden (siehe Abschnitt 18).

## 1. Kurzfassung für Agenten

Playforge ist eine auf Arch Linux basierende Gaming-Distribution. Sie wird mit
dem offiziellen `archiso`-Releng-Profil gebaut, startet als Live-Medium in
Hyprland (Wayland) und bringt einen interaktiven Installer, ein Gaming-Paketset,
ein eigenes Theme sowie zwei Rust-Anwendungen mit. Die Playforge-eigenen
Bestandteile liegen als vier signierte pacman-Pakete in einer eigenen Quelle;
ein Tar-Updater bleibt als Notfallweg für ältere Installationen. ISOs werden
von GitHub Actions gebaut, geprüft und als geteilte Release-Assets
veröffentlicht.

### Auf einen Blick

| Bereich | Fakt |
| --- | --- |
| Repository | `INDDYtran/playforge-iso-build`, Branch `main` |
| ISO-Release | Tag `iso-<commit-kurz>`, Assets in Teilen unter 2 GiB |
| Build | `bash build.sh` auf Arch; sonst Builder-Container via `scripts/build-iso-container.sh` |
| Live-System | Benutzer `gamer`, passwortloses sudo, SDDM-Autologin, Hyprland Wayland |
| Zielsystem | `linux-zen`, optional `linux-lts`-Fallback; systemd-boot (UEFI) oder GRUB (BIOS) |
| Paketquelle | `https://inddytran.github.io/playforge-iso-build/x86_64` (Branch `gh-pages`) |
| Pakete | `playforge-tools`, `playforge-theme`, `playforge-control-center`, `playforge-files` |
| Systemupdate | Release `system-update`; **muss** `releases/latest` bleiben |
| Signaturen | Ed25519 (ISO-/Update-Prüfsummen) und OpenPGP (pacman) – zwei getrennte Schlüssel |
| Anwendungen | Control Center und Dateibrowser, Rust/egui, ein Binary je App |
| Plattform | ausschließlich x86_64 |

### Wichtigste Befehle

```bash
# ISO inklusive Strukturprüfung, QEMU-Boottest und BUILD-INFO
bash scripts/build-iso-container.sh

# ISO direkt auf einem Arch-Host
bash build.sh

# Rust-Anwendungen einzeln bauen
bash scripts/build-control-center.sh
bash scripts/build-file-browser.sh

# Tar-Update-Archiv (nach den beiden App-Builds)
bash scripts/pack-update.sh

# Paketabdeckung prüfen (nach `git add`)
bash packaging/pacman/check-coverage.sh

# ISO prüfen bzw. booten
bash scripts/verify-iso.sh out/playforge-*.iso
bash scripts/boot-smoke-test.sh out/playforge-*.iso
bash scripts/install-smoke-test.sh out/playforge-*.iso
```

### Invarianten, die man nicht brechen darf

1. **`releases/latest` bleibt `system-update`.** `playforge-update` lädt über
   `releases/latest/download`; ein ISO-Release darf diese Position nie
   übernehmen. `publish-iso.yml` erstellt Releases deshalb mit
   `--latest=false`, `publish-update.yml` setzt `system-update` ausdrücklich
   auf `latest`.
2. **Kein Release-Asset über 2 GiB.** GitHub begrenzt einzelne Assets; das ISO
   wird mit `split` in 1800-MiB-Teile zerlegt. Einzelne Teile sind kein
   bootfähiges ISO.
3. **Zwei getrennte Signaturschlüssel.** `update-signing.pub` (Ed25519,
   OpenSSL) prüft ISO-Prüfsummen und Tar-Updates; `pacman-repo.asc` (OpenPGP)
   signiert Pakete und die pacman-Datenbank. Der private Teil liegt nur in
   GitHub-Secrets, nie im Repository.
4. **`packaging/pacman/*/stage/` ist generiert.** Die Inhalte entstehen aus
   `overlay/` durch `stage.sh`; Änderungen gehören in `overlay/` oder in die
   `PKGBUILD`-Logik, nicht in die Staging-Verzeichnisse.
5. **`overlay/` ist dreifach relevant:** Es wird ins Live-System kopiert, vom
   Installer ins Zielsystem übernommen und von `pack-update.sh` als
   Tar-Update-Payload gepackt. `etc/pacman.conf` ist dabei die Ausnahme: Sie
   wird ins ISO und Zielsystem kopiert, aber **nicht** per Tar-Update verteilt.
6. **Paketverwaltete Systeme aktualisieren mit pacman.** `playforge-update`
   erkennt `playforge-tools` und verweist auf `pacman -Syu`; nur
   `PLAYFORGE_UPDATE_LEGACY=1` erzwingt den Tar-Weg.
7. **Drei verschiedene Versionsbegriffe.** ISO-Datum (`YYYY.MM.DD`),
   Update-/ISO-Commit (`<12 Zeichen SHA>`) und Paketversion
   (`YYYY.MM.DD.r<commit-anzahl>.g<sha7>`) sind nicht austauschbar.
8. **Der Boot-Smoke-Test belegt nur das Live-Setup.** Marker
   `PLAYFORGE_LIVE_READY` und `PLAYFORGE_SESSION` zeigen, dass Overlay,
   Benutzer und Sitzungswahl abgeschlossen sind – nicht, dass Sitzung, GPU,
   Audio oder Netzwerk funktionieren.

## 2. Projektzweck und Abgrenzung

- **Ziel:** Ein sofort spielbares Arch-System – Live-Desktop zum Ausprobieren,
  Installer für ein dauerhaftes System, vorbereitete Grafik-/Gaming-Pakete und
  ein auf Spiele abgestimmtes Tuning.
- **Kein offizielles Arch-Projekt:** Playforge ist ein eigenständiges Profil
  auf Arch-Basis. Support für das Basissystem kommt aus dem Arch Wiki.
- **Architektur:** nur x86_64; UEFI und BIOS; Installation benötigt Internet;
  der Installer löscht den gewählten Datenträger vollständig.
- **Kein vollständiges Distributions-Repository:** Die eigene Quelle enthält
  genau die vier Playforge-Bestandteile. Alles andere kommt aus den offiziellen
  Arch-Repos; AUR ist nicht vorkonfiguriert.
- **Kein Offline-Installer, keine LUKS-Verschlüsselung, kein
  Secure-Boot-Signing** (siehe Abschnitt 17).

## 3. Architekturüberblick

Drei Ebenen und zwei Auslieferungskanäle:

```
Quellbaum
├─ profile/            nur Live-System (airootfs, GRUB-Konfiguration)
├─ overlay/            Live + Installation + Tar-Update-Payload
├─ packages.target     Paketliste für Live und Ziel
├─ control-center/     Rust-App (Control Center)
└─ file-browser/       Rust-App (Dateibrowser)
          │
          │ build.sh / Builder-Container / GitHub Actions
          ▼
  playforge-<datum>-x86_64.iso
          │                              ┌─ Release iso-<sha>
          │ dd / VM                      │  Teile < 1800 MiB, .sha256, .sig,
          ▼                              └─ REJOIN.txt; nur ein iso-* bleibt
  Live-System (gamer, Hyprland Wayland)
          │ playforge-install
          ▼
  Zielsystem (linux-zen, Bootloader, Playforge-Paketquelle)
          │                                    ▲
          │ sudo pacman -Syu                   │ gh-pages
          ▼                                    │
  Paketquelle [playforge] ◄── publish-pacman ──┘
          │
          └─ Legacy-Kanal: Release system-update (Tar-Update)
```

| Ebene | Entsteht aus | Wird ausgeliefert als |
| --- | --- | --- |
| ISO | `profile/` + `overlay/` + Paketliste + Rust-Binaries | GitHub-Release `iso-<sha>` in Teilen |
| Live-System | ISO; kopiert `overlay/` beim Start nach `/` | Live-Medium, QEMU-Test |
| Zielsystem | Installer: `pacstrap` + Overlay + `configure-target.sh` | Installation auf Datenträger |
| Paketkanal | `overlay/` + Binaries → vier Pakete | `gh-pages`/GitHub Pages, `pacman -Syu` |
| Tar-Kanal | `overlay/` + Binaries → `playforge-update.tar.gz` | Release `system-update` |

## 4. Repo-Landkarte

| Pfad | Verantwortung |
| --- | --- |
| `build.sh` | Baut das ISO auf einem Arch-Host: Releng-Profil kopieren, Overlay einlegen, Plymouth/Initramfs, Rust-Apps, Paketprüfung, `mkarchiso`, Initramfs-Kontrolle, SHA256 |
| `Dockerfile` | Gepinnter Arch-Builder-Container; installiert `archiso`, QEMU, OVMF, Rust und Grafik-Dev-Pakete in einem cachebaren Layer |
| `README.md` | Nutzer- und Entwicklerdokumentation: Bauen, Installieren, Update, Theme, Grenzen |
| `PROJECT-CONTEXT.md` | Dieses Dokument: code-belegter Gesamtüberblick |
| `.github/workflows/` | Fünf Workflows: ISO bauen, ISO veröffentlichen, Paketquelle, Systemupdate, alte ISOs löschen |
| `.gitignore`, `.gitattributes`, `.dockerignore` | Ignorierte Build-Artefakte, LF-Regeln für Skripte/Konfiguration und Build-Kontext des Containers |
| `profile/` | Overlay auf das archiso-Releng-Profil: `profiledef.sh`, `airootfs/` (nur Live), `grub/grub.cfg` |
| `overlay/etc/` | Systemkonfiguration: `pacman.conf` (multilib), sysctl, zram, GameMode, udev, Limits, SDDM-Defaults, Hyprland (`etc/hypr`), waybar, mako, fuzzel, `etc/playforge/session` |
| `overlay/usr/local/bin/` | Werkzeuge: `playforge-install`, `-doctor`, `-tweaks`, `-run`, `-update`, `-proton`, `-snapshot`, `-rollback`, `-theme`, `-hyprland`, `-repo-enable` |
| `overlay/usr/local/lib/playforge/` | Installer-Logik (`configure-target.sh`), Root-Helfer (`control-helper.sh`), Sitzungserkennung, Theme-Skripte |
| `overlay/usr/local/share/playforge/` | `packages.target`, Update-Signaturschlüssel, Branding |
| `overlay/usr/share/` | Theme, Wallpaper, Icons, Menüeinträge, Plymouth-Theme, Snapshot-Hook (KDE-Dateien optional für nachinstalliertes Plasma) |
| `packaging/pacman/` | Paketquelle: `PKGBUILD`s, `stage.sh`, `build-repo.sh`, `check-coverage.sh`, `playforge.conf`, öffentlicher Repo-Schlüssel |
| `control-center/` | Control Center (Rust/egui): Fenster, elf Tabs, Systemabfragen, Aktionen |
| `file-browser/` | Dateibrowser (Rust/egui): Navigation, Vorschau, Dateisystemaktionen |
| `scripts/` | Build-/Release-/Prüfskripte: Container, App-Builds, Update-Archiv, ISO-Teile, ISO-Verifikation, Boot-/Installationstest, Schlüsselerzeugung |
| `design/` | HTML-Mockups und Schriften für das Control-Center-Design („Yozakura“); keine Laufzeitkomponente |
| `out/`, `work/`, `.cache/`, `.pkgcheck/` | Build-Artefakte und Caches; per `.gitignore` ausgeschlossen |

**Drei Regeln zur Ablage:**

- `profile/airootfs/` existiert **nur** im Live-System. Der Installer kopiert es
  nicht auf das Zielsystem.
- `overlay/` gilt für Live **und** Installation. Der Installer legt es
  zusätzlich unter `/usr/local/share/playforge/overlay` ab, damit
  `configure-target.sh` es nach `pacstrap` erneut anwenden kann.
- `packaging/pacman/*/stage/` wird von `stage.sh` bei jedem Lauf gelöscht und
  neu befüllt. `check-coverage.sh` vergleicht `git ls-files overlay` mit dem
  Staging und schlägt bei Abweichungen fehl.

## 5. Build-Pipeline

### 5.1 `build.sh` Schritt für Schritt

1. **Umgebung prüfen:** `/etc/arch-release`, `mkarchiso`, `pacman`, `awk`,
   `sed`, `find`, Releng-Profil, `packages.target`. Root-Build wird nur
   gewarnt, nicht abgebrochen.
2. **Arbeitsverzeichnis neu anlegen:** `work/` wird gelöscht (sonst würden
   `run_once`-Marker von `mkarchiso` wiederverwendet), `work/profile` aus
   `/usr/share/archiso/configs/releng/` kopiert, darüber `profile/`.
3. **Overlay einlegen:** `overlay/` landet unter
   `airootfs/usr/local/share/playforge/overlay/`; `overlay/etc/pacman.conf`
   wird zusätzlich als `pacman.conf` des Profils verwendet (multilib).
4. **Version schreiben:** `PLAYFORGE_VERSION` oder `git rev-parse
   --short=12 HEAD` → `/etc/playforge/version` im Overlay.
5. **Plymouth vorbereiten:** Theme-Dateien direkt ins `airootfs` kopieren,
   `plymouth`-Hook in alle `mkinitcpio.conf`/`mkinitcpio.conf.d`-Dateien
   eintragen, Theme über `FILES+=` in die Initramfs aufnehmen,
   Syslinux-Splash ersetzen.
6. **Rust-Apps bauen:** Falls `cargo` vorhanden ist,
   `cargo build --release --locked` für Control Center und Dateibrowser und
   Binaries ins Overlay kopieren. Ohne `cargo` baut das ISO ohne die beiden
   Apps weiter (Warnung).
7. **Paketliste erzeugen:** Releng-`packages.x86_64` + `packages.target`,
   Kommentare/Leerzeilen entfernen, Duplikate zugunsten des ersten Vorkommens
   entfernen. Dadurch sind `linux` (Releng) und `linux-zen` (Playforge) beide
   auf dem Live-Medium.
8. **Paketnamen prüfen:** `pacman -Si` gegen die Profil-`pacman.conf`;
   fehlende Namen brechen ab, außer bei `--no-check`.
9. **Bootmenü branden und Live-Dienste setzen:** „Arch Linux“ → „Playforge“
   in `.conf`/`.cfg` unter `efiboot`, `syslinux`, `grub`; Netzwerkdienste des
   Releng-Profils entfernen; `playforge-live-setup`, NetworkManager, BlueZ,
   power-profiles-daemon, `fstrim.timer` und SDDM aktivieren.
10. **`mkarchiso` ausführen**, ISO finden, Plymouth-Theme in der Initramfs
    prüfen (Microcode-CPIO + xz-Stream, Suche nach dem eingebetteten
    `background.png`), SHA256 schreiben, `work/` aufräumen (außer
    `--keep-work`).

Optionen: `--keep-work`, `--no-check`.

### 5.2 Container und Umgebungsvariablen

`scripts/build-iso-container.sh` baut mit Docker oder Podman
(`CONTAINER_ENGINE` überschreibt die Erkennung) und startet den Container
wegen `mkarchiso`-chroot und Mounts mit `--privileged`. Auf Windows/macOS
werden Pfade per `cygpath` für Docker Desktop umgewandelt.

| Variable | Standard | Wirkung |
| --- | --- | --- |
| `ARCHIVE_DATE` | aktuelle Mirrors | Arch-Archive-Snapshot `YYYY/MM/DD`; `latest`/leer = aktuelle Mirrors |
| `SOURCE_DATE_EPOCH` | Commit-Zeit, sonst `1795132800` | Zeitstempel im ISO |
| `PLAYFORGE_BASE_IMAGE` | gepinnter Digest | Basis-Image des Builders |
| `PLAYFORGE_PACMAN_CACHE` | `.cache/pacman` | Paketcache auf dem Host |
| `PLAYFORGE_BOOT_TIMEOUT` | `1200` | Timeout des QEMU-Boottests in Sekunden |
| `PLAYFORGE_SKIP_BOOT_TEST` | `0` | `1` überspringt den Boottest |
| `CONTAINER_ENGINE` | automatisch | `docker` oder `podman` |

Der Container installiert `archiso`, `qemu-system-x86`, `edk2-ovmf`, `grub`,
`mtools`, `dosfstools`, Rust und die Grafik-Dev-Pakete. Dieser Layer steht
bewusst **vor** `COPY` und `SOURCE_DATE_EPOCH`, damit ein neuer Commit den
teuren Paket-Layer nicht invalidiert. Das Basis-Image ist auf
`archlinux/archlinux@sha256:66876082fe42b95d8778e581395b4f4e73d7043491470276bb3aa5a1f2009b5b`
gepinnt. Schlägt der Archiv-Mirror fehl, fällt der Build auf
`https://geo.mirror.pkgbuild.com` zurück.

`scripts/container-entrypoint.sh` führt `build.sh`, `verify-iso.sh`,
`sha256sum -c`, den QEMU-Boottest und `BUILD-INFO.txt` aus. Mit
`PLAYFORGE_JOB=payload` baut derselbe Einstiegspunkt stattdessen nur die
Rust-Apps und das Tar-Update (`pack-update.sh`).

### 5.3 CI: `.github/workflows/build-iso.yml`

- **Trigger:** Push auf Tags `v*` und manueller Lauf mit optionalen Eingaben
  `archive_date`, `source_date_epoch`, `install_test`.
- **Runner:** `ubuntu-24.04`, 180 Minuten Timeout; vor dem Build werden
  unnötige vorinstallierte SDKs gelöscht und Docker nach `/mnt` verlegt, wenn
  dort mehr Platz ist.
- **Cache:** `.cache/pacman` über `actions/cache`, Key aus Snapshot,
  `build.sh`, `packages.target`, `profiledef.sh` und `pacman.conf`.
- **Ergebnis:** Artefakt `playforge-iso-<sha>` mit ISO, `.sha256`,
  `BUILD-INFO.txt`, `smoke-test.log` und optional `install-test.log`;
  14 Tage Aufbewahrung. Bei Fehlschlag werden die Logs separat hochgeladen.
- **Installationstest:** optional über `install_test=true`; startet
  `scripts/install-smoke-test.sh` im Builder-Container.

### 5.4 Prüfkette

- `scripts/verify-iso.sh` liest das ISO mit `bsdtar` und prüft
  `playforge/x86_64/airootfs.sfs`, Kernel, Initramfs, `EFI/BOOT/BOOTX64.EFI`
  und `boot/syslinux/isolinux.bin`; `xorriso` muss sowohl ein BIOS- als auch
  ein UEFI-El-Torito-Bootabbild melden.
- `scripts/boot-smoke-test.sh` bootet das ISO in QEMU (`q35`, TCG) mit OVMF und
  serieller Konsole. Es wartet auf `PLAYFORGE_LIVE_READY` und
  `PLAYFORGE_SESSION=…`, erkennt Kernel-Panics und endet nach
  `PLAYFORGE_BOOT_TIMEOUT` (Standard 1200 s). Das Protokoll landet in
  `out/smoke-test.log`.
- `scripts/install-smoke-test.sh` bootet Kernel und Initramfs direkt, hängt
  eine leere 40-GiB-Rohplatte an und setzt `playforge.install_test=1`. Die
  Live-Unit `playforge-install-test.service` ruft den echten Installer auf und
  prüft die Playforge-Paketquelle im Zielsystem; Marker sind
  `PLAYFORGE_INSTALL_TEST_OK` bzw. `PLAYFORGE_INSTALL_TEST_FAILED`
  (`PLAYFORGE_INSTALL_TIMEOUT`, Standard 3600 s).

### 5.5 Reproduzierbarkeit

Basis-Image-Digest und `SOURCE_DATE_EPOCH` sind festgelegt; mit gesetztem
`ARCHIVE_DATE` auch der Paketstand. Ohne `ARCHIVE_DATE` kommen die Pakete von
den aktuellen Mirrors – dann ist nur der Zeitstempel reproduzierbar.
Bit-identische ISOs sind mit `archiso` nicht garantiert (SquashFS-Reihenfolge
und Zeitstempel). Der Paketcache beschleunigt nur Downloads und verändert
weder Versionsauflösung noch Signaturprüfung. Bei festem Snapshot müssen
Basis-Image und Snapshot zusammen aktualisiert werden, sonst kann der ältere
Schlüsselring neuere Pakete nicht verifizieren.

## 6. Live-System

### 6.1 Bootkette

- **BIOS:** Syslinux; **UEFI:** GRUB. GRUB lädt Kernel und Initramfs selbst
  (`linux`/`initrd`), was Firmware-Probleme mit dem Arch-Kernel umgeht (u. a.
  VirtualBox mit aktivem EFI).
- Kernelparameter aus `profile/profiledef.sh`:
  `nowatchdog quiet loglevel=3 splash plymouth.ignore-serial-consoles
  console=tty0 console=ttyS0,115200n8`.
- `install_dir=playforge`; ISO-Label `PLAYFORGE_<YYYYMM>`; SquashFS mit
  xz/BCJ; Bootmodi `bios.syslinux` und `uefi.grub`.
- `build.sh` ersetzt „Arch Linux“ in Bootmenüs durch „Playforge“; die
  GRUB-Konfiguration setzt zusätzlich eine serielle Konsole auf.

### 6.2 `live-setup`

`profile/airootfs/usr/local/lib/playforge/live-setup` läuft vor dem
Display-Manager und ist damit der zentrale Live-Initialisierungsschritt:

1. `overlay/` nach `/` kopieren, Skripte ausführbar machen.
2. Wayland-Sitzung erkennen: `/usr/local/lib/playforge/wayland-session` nimmt
   `hyprland.desktop` und weicht sonst auf die erste installierte
   Sitzungsdatei aus.
3. `/etc/sddm.conf.d/15-playforge-session.conf` mit `[Autologin] Session=…`
   schreiben; das mitgelieferte `10-playforge-live.conf` enthält den
   Rückfall `Session=hyprland` und `User=gamer`.
4. Theme systemweit anwenden (`apply-theme.sh`).
5. Benutzer `gamer` anlegen (Gruppen `wheel,video,render,audio,input,storage`
   plus `gamemode`), Passwort löschen, passwortloses sudo über
   `/etc/sudoers.d/99-playforge-live`.
6. `tcp_bbr` laden, `sysctl --system`, udev-Regeln neu laden und USB-Geräte
   erneut auslösen.
7. Marker `PLAYFORGE_LIVE_READY` und `PLAYFORGE_SESSION=<name>` auf
   `/dev/console` und zusätzlich `/dev/ttyS0` schreiben.

Schlägt die Sitzungswahl fehl, läuft das Setup mit Warnung weiter; SDDM nutzt
dann seine Vorgabe. Der Boottest verlangt allerdings die SESSION-Zeile.

### 6.3 Sitzung und Grenzen

Sitzung ist **Hyprland** (Vorgabe in `/etc/playforge/session`); weitere
Wayland-Sitzungen bietet SDDM an, sobald sie installiert sind –
`sudo playforge-hyprland --off` löscht die Vorgabe, dann wählt SDDM selbst.
`wayland-session` liest die Vorgabe, prüft die installierten
`.desktop`-Dateien und weicht auf die erste gefundene aus. X11-Programme
(Steam, Proton, ältere Spiele) laufen über `xorg-xwayland`. Firefox wird per `MOZ_ENABLE_WAYLAND=1` festgelegt. Der
SDDM-Greeter bleibt X11; der Wayland-Greeter gilt in SDDM 0.21 als
experimentell. Auf NVIDIA nutzt das Live-Medium `nouveau`/NVK, nicht den
proprietären Treiber.

Der Boottest prüft den Abschluss des Live-Setups und die erkannte
Wayland-Sitzung – **nicht** die grafische Oberfläche, GPU-Treiber, Audio oder
Netzwerk. Welche Sitzung dabei herauskommt, hängt vom Paketstand ab; der Test
prüft nur, dass überhaupt eine erkannt wurde.

## 7. Installer

### 7.1 Ablauf

Start über das Desktop-Symbol oder `playforge-install`; das Skript hebt sich
selbst per `sudo` auf root. Vor dem eigentlichen Schreiben prüft es:

- benötigte Werkzeuge (`pacstrap`, `sgdisk`, `lsblk`, `blkid`, `mkfs.*`,
  `partprobe`, `wipefs`, `openssl`),
- vorhandene Paketliste und Overlay,
- ob `/mnt` bereits eingehängt ist,
- Internetzugang über `pacman -Sy`,
- dass der gewählte Datenträger ein ganzes Blockgerät ist, nicht das
  Live-Medium (`/run/archiso/bootmnt`) und keine Partitionen davon eingehängt
  sind,
- mindestens 32 GiB (34359738368 Bytes).

Danach folgen zwei getrennte Bestätigungen: der Gerätename muss exakt
eingegeben werden, anschließend `JA` für das vollständige Löschen. Erfragt
werden Hostname, Benutzername, Benutzerpasswort (doppelt), optional ein
Root-Passwort (leer = root wird gesperrt), Zeitzone, Locale, Konsolen-Keymap,
Dateisystem (ext4 oder btrfs) und Grafiktreiber (AMD, Intel, NVIDIA, Basis).
Die GPU-Vorauswahl kommt aus `lspci`; die Zusammenfassung muss mit `ja`
bestätigt werden.

### 7.2 Partitionierung und Dateisysteme

- **UEFI:** GPT mit 1-GiB-ESP (`ef00`) und Playforge-Root (`8300`);
  ESP wird mit `mkfs.fat -F32` formatiert und nach `/boot` eingehängt.
- **BIOS:** GPT mit 1-MiB-BIOS-Boot-Partition (`ef02`) und Root.
- **btrfs:** Subvolumes `@` und `@home`, eingehängt mit
  `compress=zstd:3,noatime`.
- **ext4:** eine Root-Partition, `noatime`.
- Die Root-UUID wird für die Bootloader-Konfiguration gespeichert.

`wipefs -a` und `sgdisk --zap-all` löschen die bisherige Partitionstabelle.
Es gibt keine LUKS-Verschlüsselung und kein Verkleinern bestehender
Partitionen; eine vorhandene Windows-Installation auf derselben Platte wird
nicht erhalten.

### 7.3 Installation

1. Overlay nach `/mnt` kopieren **und** zusätzlich unter
   `/mnt/usr/local/share/playforge/overlay` behalten, damit
   `configure-target.sh` es nach `pacstrap` erneut anwenden kann.
2. Ziel-Schlüsselring vorab aus dem `archlinux-keyring`-Paket aufbauen
   (`pacman-key --gpgdir /mnt/etc/pacman.d/gnupg --init/--populate
   archlinux`), weil der Live-Schlüsselring erst beim Booten entsteht.
3. `pacstrap -C /etc/pacman.conf /mnt <packages.target>`; danach im Ziel
   `pacman-key --populate archlinux`.
4. `genfstab -U` schreiben.
5. Konfigurationswerte als `/root/playforge-config.sh` im Ziel ablegen und
   `arch-chroot /mnt /bin/bash /usr/local/lib/playforge/configure-target.sh`
   ausführen.
6. Konfigurationsdatei löschen, Paketcache im Ziel leeren, Prozesse beenden,
   die noch aus dem Ziel laufen (z. B. `gpg-agent`), und `/mnt` mehrfach
   versuchen auszuhängen.

### 7.4 `configure-target.sh`

Läuft im chroot und richtet das Zielsystem ein:

- Overlay erneut über `/etc`, `/usr/local/bin`, `/usr/local/share` und
  `/usr/share` legen; `/usr/local/lib` wird ausgelassen, damit das laufende
  Skript nicht überschrieben wird.
- Theme systemweit anwenden, Zeitzone setzen, Locale generieren,
  `vconsole.conf` und X11-Tastatur schreiben.
- Hostname und `/etc/hosts`; Benutzer mit Gruppen
  `wheel,video,render,audio,input,storage` (plus `gamemode`), Home, Profilbild,
  Passwort-Hash; root sperren, wenn kein Root-Passwort gesetzt wurde;
  `%wheel`-sudo aktivieren und mit `visudo` prüfen.
- **NVIDIA:** `nvidia-open-dkms`, `nvidia-utils`, 32-Bit-Pakete,
  `nvidia-settings`, `libva-nvidia-driver`, `egl-wayland`, `nvidia-prime`;
  `MODULES=(nvidia nvidia_modeset nvidia_uvm nvidia_drm)` und
  `nvidia_drm.modeset=1`. Schlägt die Installation fehl, werden die Pakete
  entfernt und das System nutzt `nouveau`/NVK.
- Dienste aktivieren: NetworkManager, SDDM, BlueZ, `fstrim.timer`,
  power-profiles-daemon, `systemd-timesyncd`, `reflector.timer`,
  `playforge-profile.service`, `playforge-update-check.timer`;
  Standardziel `graphical.target`.
- SDDM-Vorauswahl in `/var/lib/sddm/state.conf` über den von
  `wayland-session` gelieferten Sitzungsnamen; ein Fehlschlag bricht die
  Installation nicht ab.
- Flathub als System-Remote, falls `flatpak` installiert ist.
- Plymouth-Hook und Theme-Dateien in `/etc/mkinitcpio.conf` ergänzen.
- `linux-lts` und `linux-lts-headers` als Fallback installieren, sofern
  verfügbar; bei Fehlschlag nur Warnung, dann `mkinitcpio -P`.
- **UEFI:** `bootctl --esp-path=/boot install` (bei NVRAM-Problemen
  `--no-variables`), `loader.conf` mit 4 s Timeout, Eintrag
  `playforge.conf` für `linux-zen` und optional `playforge-lts.conf`;
  Microcode (`intel-ucode`/`amd-ucode`) wird mitgeladen.
- **BIOS:** GRUB mit 3 s Timeout, Kernelzeile `nowatchdog splash quiet
  loglevel=3`, bei btrfs `rootflags=subvol=@`, `GRUB_DISABLE_OS_PROBER=false`,
  `grub-install --target=i386-pc` und `grub-mkconfig`.
- Playforge-Paketquelle über `playforge-repo-enable --yes` einrichten; ein
  Fehlschlag lässt die Dateien aus dem Image nutzbar und bricht nicht ab.

### 7.5 Was der Installer bewusst nicht kann

Keine LUKS-Verschlüsselung, kein Dual-Boot-Resize, kein Secure-Boot-Signing,
keine Offline-Installation, kein Erhalt vorhandener Betriebssysteme auf der
Zielplatte. Snapshots werden nur auf btrfs und nur vor pacman-Transaktionen
angelegt; zurückholen geht ausschließlich vom Live-Medium.

## 8. Paketquelle

### 8.1 Pakete

| Paket | Inhalt |
| --- | --- |
| `playforge-tools` | Skripte, systemd-Units, Systemkonfiguration, `packages.target`, Snapshot-Hook, Update-Schlüssel, Repository-Schlüssel, `playforge.conf` |
| `playforge-theme` | Wallpaper, Icons, SDDM-/Plymouth-/Bootmenü-Grafik, Schriften; KDE-Look-and-Feel und Farbschema für nachinstalliertes Plasma |
| `playforge-control-center` | Rust-Binary, Desktop-Eintrag, Icon |
| `playforge-files` | Rust-Binary, Desktop-Eintrag, Icon |

`playforge-tools` hängt von `bash`, `coreutils`, `curl`, `openssl`, `gnupg`,
`pacman`, `systemd` und `util-linux` ab; optional sind `btrfs-progs` und
`flatpak`. Die beiden App-Pakete hängen an `glibc`, `gcc-libs`,
`libxkbcommon`, `wayland`, `libx11`, `libxcursor`, `libxrandr` und `libxi`.
Die Pakete werden mit `arch=('any')` (Tools/Theme) bzw. `x86_64` (Apps)
gebaut und nicht gestrippt (`options=('!strip')`).

### 8.2 Staging und Abdeckung

`packaging/pacman/stage.sh` löscht alle vier `stage/`-Verzeichnisse und
verteilt die Inhalte:

- **tools:** `overlay/usr/local/bin`, `overlay/usr/local/lib/playforge`,
  `packages.target`, Signaturschlüssel, `pacman-repo.asc`, Snapshot-Hook,
  `etc/environment.d`, `gamemode.ini`, `modules-load.d`, `security`, `skel`,
  `sysctl.d`, `udev`, `playforge-*`-Units, `zram-generator.conf`,
  `etc/pacman.d/playforge.conf`.
- **theme:** `etc/plymouth`, `etc/xdg`, Farbschema, Icons, Pixmaps,
  Look-and-Feel, Plymouth-Theme, Wallpaper, Branding.
- **control-center/files:** Binaries (über
  `PLAYFORGE_CONTROL_CENTER`/`PLAYFORGE_FILE_BROWSER`), Desktop-Datei, Icon.

`check-coverage.sh` baut das Staging mit einem Dummy-Binary und vergleicht
`git ls-files overlay` (plus die zwei Dateien außerhalb von `overlay/`,
ohne `etc/pacman.conf`) gegen die gestagten Pfade. Jede versionierte
Overlay-Datei muss genau einem Paket zugeordnet sein. Der Check läuft in
`publish-pacman.yml` vor dem Build.

### 8.3 Bau und Veröffentlichung

`packaging/pacman/build-repo.sh` läuft als root in einem Arch-Container:

1. GPG-Schlüssel importieren, Fingerprint lesen, Benutzer `builder` anlegen.
2. Control Center und Dateibrowser mit `cargo build --release --locked`
   bauen.
3. `stage.sh` ausführen, Staging dem Builder übergeben.
4. Für jedes Paket `makepkg --noconfirm --nodeps --force` mit
   `PLAYFORGE_PKGVER` und `SOURCE_DATE_EPOCH`.
5. Jedes Paket mit `gpg --detach-sign` signieren.
6. `repo-add --sign playforge.db.tar.gz …`; die von `repo-add` erzeugten
   Symlinks `playforge.db`, `playforge.files` und `.sig` werden durch echte
   Kopien ersetzt, weil GitHub Pages keine Symlinks ausliefert.
7. Die Quelle lokal mit einem temporären pacman-Schlüsselring und
   `SigLevel = Required DatabaseRequired` prüfen (`pacman -Sy`, `-Si`, `-Sw`).

Die Version kommt in `publish-pacman.yml` aus
`git show -s --format=%cd --date=format:%Y.%m.%d`, der Commit-Anzahl
(`git rev-list --count HEAD`) und dem 7-stelligen SHA:
`YYYY.MM.DD.r<count>.g<sha>`. Sie steigt mit jedem Commit, unabhängig von der
ISO-Version.

Veröffentlicht wird in den Branch `gh-pages` (`x86_64/` plus `.nojekyll`);
GitHub Pages liefert daraus `https://inddytran.github.io/playforge-iso-build`.
Der Workflow legt Pages beim ersten Lauf per API an. Ein zweiter Job
installiert die Quelle in einem frischen Container über
`verify-published-repo.sh` und `playforge-repo-enable --yes` und prüft die
vier Pakete.

### 8.4 `playforge-repo-enable`

Das Skript ist idempotent und kopiert sich vor dem Lauf in eine temporäre
Datei, weil die Paketinstallation die laufende Datei ersetzen kann. Es bringt
den öffentlichen Repository-Schlüssel **eingebettet** mit (für die Migration
mit dem alten Tar-Updater), schreibt `/etc/pacman.d/playforge.conf`, importiert
und lokal signiert den Schlüssel (`pacman-key --add`, `--lsign-key`), hängt
`Include = /etc/pacman.d/playforge.conf` an `/etc/pacman.conf` und
installiert die vier Pakete mit einer langen `--overwrite`-Liste, damit die
bisherigen Overlay-Dateien ersetzt werden. `--no-install` richtet nur Quelle
und Schlüssel ein.

Downgrades laufen über den pacman-Cache oder direkt über eine ältere Datei
aus der Quelle (`pacman -U …`). Der private Repository-Schlüssel
(`PLAYFORGE_REPO_GPG_KEY`) und der Update-Schlüssel
(`PLAYFORGE_SIGNING_KEY`) sind verschieden; bei einer Rotation muss der neue
öffentliche Schlüssel zuerst ins Image und in `playforge-repo-enable`, dann
wird mit dem alten Schlüssel veröffentlicht, erst danach das Secret getauscht.

## 9. Update-Kanäle

### 9.1 pacman (Standard auf paketverwalteten Systemen)

Sobald `playforge-tools` installiert ist, gehören die Playforge-Dateien
pacman. `playforge-update` beendet sich dann mit einem Verweis auf
`sudo pacman -Syu` (oder Control Center → Updates) und schreibt den Status
`ok`. Der Tar-Weg bleibt nur über `PLAYFORGE_UPDATE_LEGACY=1` erreichbar.
`playforge-update-check.timer` prüft trotzdem täglich und 10 Minuten nach dem
Booten; der Dienst `playforge-update-check.service` ruft
`playforge-update --check --quiet` auf, `SuccessExitStatus=10` behandelt
„Update verfügbar“ als Erfolg. Das Ergebnis landet in
`/var/lib/playforge/update-status` und wird vom Control Center gelesen.

### 9.2 Tar-Update (Legacy/Notfall)

`playforge-update` liest `playforge-update.version` und deren Signatur aus
`releases/latest/download` (Repository `INDDYtran/playforge-iso-build`),
vergleicht mit `/etc/playforge/version` und lädt bei Bedarf
`playforge-update.tar.gz`, `.sha256` und `.sig`. Geprüft wird in dieser
Reihenfolge:

1. Signatur der Versionsdatei (Ed25519, `openssl pkeyutl -verify`),
2. Signatur des Archivs,
3. SHA256 des Archivs,
4. jede Datei gegen ihre SHA256 aus `manifest.tsv`; das Modusformat wird
   validiert und beim Schreiben angewendet, aber nicht mit der Zieldatei
   verglichen,
5. jeder Pfad gegen die Allowlist `allowed_prefixes` im Updater.

Erst dann wird geschrieben. Vorher sichert der Updater alle betroffenen und
zu entfernenden Dateien samt Rechten unter
`/var/lib/playforge/backups/<zeit>-<version>` (die letzten drei Stände).
Dateien, die aus dem Projekt verschwunden sind, werden entfernt. Der
Rollback (`--rollback`) ist nur ohne Paketquelle möglich, stellt die letzte
Sicherung wieder her, löscht vom Update eingeführte Dateien und entfernt die
verbrauchte Sicherung.

Erlaubte Bereiche sind ausschließlich: `usr/local/bin/`,
`usr/local/lib/playforge/`, `usr/local/share/playforge/`,
`usr/share/applications/`, `usr/share/color-schemes/`,
`usr/share/icons/Playforge/`, `usr/share/icons/hicolor/scalable/apps/`,
`usr/share/pixmaps/`, `usr/share/plymouth/themes/playforge/`,
`etc/plymouth/`, `usr/share/plasma/look-and-feel/org.playforge.desktop/`,
`usr/share/wallpapers/Playforge/`, `etc/environment.d/`, `etc/gamemode.ini`,
`etc/modules-load.d/`, `etc/security/limits.d/`, `etc/skel/.config/`,
`etc/sysctl.d/`, `etc/systemd/system/playforge-`,
`etc/systemd/zram-generator.conf`, `etc/udev/rules.d/`, `etc/xdg/`,
`usr/share/libalpm/hooks/` und `etc/playforge/`.

`scripts/pack-update.sh` baut das Archiv aus `overlay/` plus beiden
Rust-Binaries, entfernt `etc/pacman.conf` (die gehört dem Zielsystem), erzeugt
`manifest.tsv`, normalisiert Shebang-Dateien auf Modus 755 (Windows-Checkouts
verlieren das Ausführungsbit) und packt deterministisch
(`--sort=name`, `--owner=0`, `--group=0`, `--mtime=@epoch`). Die Allowlist
wird aus `playforge-update` gelesen, damit kein Archiv entsteht, das der
Updater später ablehnt. Die Version ist der 12-stellige Commit-SHA.

Für Tests lassen sich Quelle und Ziel umlenken:
`PLAYFORGE_UPDATE_REPO`, `PLAYFORGE_UPDATE_BASE` (auch `file://…`),
`PLAYFORGE_UPDATE_ROOT`.

### 9.3 ISO-Release

`publish-iso.yml` nimmt das Artefakt eines erfolgreichen ISO-Builds, zerlegt
das ISO mit `publish-iso-parts.sh` in 1800-MiB-Teile, kopiert SHA256-,
BUILD-INFO-, Smoke- und Installationslogs, signiert alle `.sha256`-Dateien
und legt das Release `iso-<sha>` mit `--latest=false` an. `REJOIN.txt`
beschreibt Reihenfolge, Zusammensetzen, Prüfen und `dd`; `RELEASE.md` ist die
Release-Beschreibung. Automatisch veröffentlicht wird nur, was aus `main`
oder einem `v*`-Tag gebaut wurde; ein manueller Dispatch bleibt möglich.
`prune-iso-releases.yml` löscht nach jeder Veröffentlichung alle älteren
`iso-*`-Releases samt Tags – es bleibt genau eines übrig. `system-update`
wird nie angefasst.

### 9.4 Vergleich

| | pacman | Tar-Update |
| --- | --- | --- |
| Zielgruppe | Systeme mit `playforge-tools` | ältere Systeme ohne Paketquelle, Notfall |
| Quelle | `gh-pages`/Pages | Release `system-update` (`releases/latest`) |
| Signatur | OpenPGP (DB + Pakete) | Ed25519 (Version + Archiv) |
| Umfang | vier Pakete, inkl. Dateien/Metadaten | Overlay + zwei Binaries |
| Rollback | `pacman -U` aus Cache/Quelle | `playforge-update --rollback` |
| Version | `YYYY.MM.DD.r<count>.g<sha7>` | 12-stelliger Commit-SHA |

## 10. Anwendungen

### 10.1 Control Center

`playforge-control-center` ist eine Rust-App mit egui 0.31 (`glow`, Wayland
und X11, eigene Fonts, `opt-level=s`, LTO, `strip`, `panic=abort`). Sie hat
elf Tabs:

1. **Übersicht** – Kernel, CPU, RAM/zram, GPU, Vulkan, Paketstand,
   Spielbereitschaft.
2. **Arch-Basis** – Kernel, Keyring, pacman, Mirrors, `pacman -Syu`,
   Wartung.
3. **Updates** – pacman/AUR/Flatpak-Prüfung, GitHub-Systemupdate, ISO-Download,
   Auto-Update-Timer.
4. **Gaming** – GameMode, MangoHud-Profile, `playforge-run`-Optionen.
5. **Leistung** – Profile, Live-Werte, Shader-Cache.
6. **Grafik** – GPUs, Treiber, Vulkan-ICDs, 32-Bit, `vulkaninfo`,
   `nvidia-smi`.
7. **Feintuning** – Governor/EPP, sysctl, Scheduler, Grafik-Umgebung.
8. **Presets** – Competitive, Balanced, Kino, Leise, Handheld.
9. **Dienste** – Start/Stopp/Autostart fester Units.
10. **Diagnose** – `playforge-doctor` nach OK/Warnung/Fehler.
11. **Protokolle** – `journalctl -b`, gefiltert.

Die App schreibt Systemänderungen **nie selbst**. Sie ruft
`/usr/local/lib/playforge/control-helper.sh` auf: zuerst mit einem
vorhandenen `sudo -n`-Ticket, sonst über `pkexec` (im Live-System über das
passwortlose sudo von `gamer`). Der Helfer verlangt
root, akzeptiert nur feste Befehle und Werte und keine freien Pfade oder
Unit-Namen. Seine Befehle sind: `profile`, `shader-cache`, `gamemode`,
`mangohud`, `service`, `cpu`, `cpu-restore`, `sysctl`, `io-scheduler`,
`graphics-env`, `updates`, `autoupdate`, `kernel`, `keyring`, `mirrors`,
`initramfs`, `update-archive`, `update-rollback`, `preset-apply`.
`service` erlaubt nur eine feste Unit-Liste; SDDM darf nicht gestoppt oder
deaktiviert werden, weil sonst keine Anmeldung mehr möglich wäre.

Vom Control Center bzw. Helfer verwaltete Dateien:
`/etc/playforge/cpu.conf`, `/etc/playforge/profile`,
`/etc/sysctl.d/99-playforge-zz-tuning.conf`,
`/etc/udev/rules.d/60-playforge-io-scheduler.rules`,
`/etc/environment.d/90-playforge.conf`, `/etc/playforge/updates.conf`,
`/etc/systemd/system/playforge-autoupdate.{service,timer}`,
`/var/lib/playforge/last-update`, `/var/lib/playforge/update-status`.
`playforge-profile.service` wendet das gespeicherte Profil beim Booten an;
`playforge-cpu-tune.service` stellt Governor/EPP wieder her.

### 10.2 Dateibrowser

`playforge-files` ist ebenfalls Rust/egui (gleiche Release-Einstellungen,
zusätzlich `chrono` und `image` ohne AVIF/EXR/Rayon). Funktionen:

- Seitenleiste mit Home, XDG-Ordnern (lokalisiert), Dateisystem und
  eingehängten Datenträgern; Zurück/Vorwärts/Hoch und klickbare Pfadleiste.
- Ordner zuerst, Sortierung nach Name/Größe/Datum, versteckte Dateien mit
  Strg+H, Filterfeld.
- Vorschau für Text/Quelltext bis 96 KB und Bilder bis 64 MB, Metadaten mit
  Größe, Datum und Unix-Rechten.
- Öffnen über `xdg-open`, Umbenennen (F2), neuer Ordner, Löschen (Entf),
  Pfad kopieren. Gelöscht wird über `gio trash` bzw. `trash-put`, nur ohne
  diese Werkzeuge endgültig.
- Tastatur: Pfeile, Enter, Rücktaste, F5, Strg+F, Esc.

Builds: `bash scripts/build-control-center.sh` und
`bash scripts/build-file-browser.sh` legen die Binaries unter
`out/control-center/` bzw. `out/file-browser/` ab.

### 10.3 Designunterscheidung

Alle sichtbaren Flächen folgen dem Design **„Yozakura“** (Nachtkirschblüte):
Nachtindigo `#120F24`, Karten `#221B3C`/`#2E264C`, Text `#FFF6EE`, Akzent
Kirschblüte `#F2A6B8`, Auszeichnung Gold `#F6D696`, Status
`#96D8B2`/`#F0C882`/`#EC828C`, deutliche Rundungen, weiche Schatten. Die
Rust-Apps, Hyprland, waybar, fuzzel, mako und kitty teilen dieselben Werte;
die Tokens liegen in
`control-center/src/theme.rs` und `file-browser/src/theme.rs` sowie in
`Playforge.colors`, `/etc/hypr`, `/etc/waybar`, `/etc/fuzzel`, `/etc/mako`.

## 11. Tuning und Defaults

| Datei / Ort | Wert / Inhalt | Wirkung | Zuständig |
| --- | --- | --- | --- |
| `overlay/etc/sysctl.d/90-playforge.conf` | `vm.max_map_count=2147483642`, `swappiness=10`, `vfs_cache_pressure=50`, `page-cluster=0`, Inotify-Limits, `file-max=2097152`, `fq` + BBR | Proton/Steam-Adressraum, wenig Swap, viele Watcher, niedrige Netzwerklatenz | Overlay |
| `overlay/etc/systemd/zram-generator.conf` | `zram-size=min(ram/2,16384)`, `zstd` | schneller Swap im RAM | Overlay |
| `overlay/etc/gamemode.ini` | GameMode-Grundkonfiguration | Performance-Governor während des Spiels | Overlay |
| `overlay/etc/skel/.config/MangoHud/MangoHud.conf` | Standard-HUD | FPS/Frametime/Temperaturen | Overlay |
| `overlay/etc/security/limits.d/20-playforge.conf` | `nofile=1048576`, `memlock=unlimited` für `@wheel` | hohe Datei-/Speicherlimits | Overlay |
| `overlay/etc/modules-load.d/playforge.conf` | `tcp_bbr` | BBR beim Booten | Overlay |
| `overlay/etc/environment.d/90-playforge.conf` | `MESA_SHADER_CACHE_MAX_SIZE=12G`, NVIDIA-Cache ohne Auto-Löschung, `MOZ_ENABLE_WAYLAND=1` | Shader-Cache, Firefox Wayland | Overlay |
| `overlay/etc/udev/rules.d/60-playforge-gamepads.rules` | USB-Power für Sony/Microsoft/Nintendo/Valve/Hori | Controller bleiben wach | Overlay |
| `/etc/playforge/cpu.conf` + `playforge-cpu-tune.service` | Governor + EPP | CPU-Tuning dauerhaft | Control Center |
| `/etc/sysctl.d/99-playforge-zz-tuning.conf` | vom Control Center gesetzte Werte | überschreibt Standard-Tuning | Control Center |
| `/etc/udev/rules.d/60-playforge-io-scheduler.rules` | Scheduler für SSD/NVMe | Datenträger-Tuning | Control Center |
| `/etc/playforge/updates.conf` + `playforge-autoupdate.timer` | tägliche/wöchentliche Automatik | System-/Flatpak-Updates | Control Center |
| `overlay/usr/share/libalpm/hooks/95-playforge-snapshot.hook` | `PreTransaction` → `playforge-snapshot --auto` | btrfs-Snapshot vor Paketänderungen | Paket |

`playforge-tweaks` kennt die Profile `performance`, `balanced` und `reset`,
speichert sie in `/etc/playforge/profile` und wendet sie über
`playforge-profile.service` an. Die Presets des Control Centers bündeln
Profil, CPU, Shader-Cache, GameMode, MangoHud und Kernel-Parameter; die
sichtbaren Namen sind Competitive, Balanced, Kino, Leise und Handheld.
Snapshots werden auf 10 Stände begrenzt (`PLAYFORGE_SNAPSHOT_KEEP`
überschreibt das).

## 12. Theme und Branding

Das Playforge-Theme heißt „Yozakura“: Anime-Nacht, Nachtindigo, Kirschblüte,
Mondlicht, weiche Rundungen. Hyprland, waybar, fuzzel, mako, hyprlock und kitty
nutzen es direkt aus `/etc`; zusätzlich liegt ein KDE-Look-and-Feel bei, falls
Plasma nachinstalliert wird. Es umfasst:

- **Farben:** Grundfläche `#120F24`, Karten `#221B3C`/`#2E264C`, Text
  `#FFF6EE`, Akzent `#F2A6B8`, Gold `#F6D696`, OK `#96D8B2`, Warnung
  `#F0C882`, Fehler `#EC828C` (siehe
  `overlay/usr/share/color-schemes/Playforge.colors`).
- **Wallpaper:** `overlay/usr/share/wallpapers/Playforge/` in 1920×1080,
  2560×1440 und 3840×2160 – Mond über Schichtbergen, Torii, Kirschzweig,
  treibende Blütenblätter, Wasser mit Mondstraße.
- **Plymouth:** `overlay/usr/share/plymouth/themes/playforge/` mit
  `playforge.plymouth`, `playforge.script`, Hintergrund und Glow; wird über
  `build.sh` bzw. `configure-target.sh` in die Initramfs aufgenommen.
- **KDE (optional):** Look-and-Feel, Splash, `kdeglobals`, `kwinrc`,
  `plasmarc`, `ksplashrc`, `kcminputrc` unter `overlay/etc/xdg` und
  `overlay/usr/share/plasma/look-and-feel/` – nur wirksam, wenn Plasma
  nachinstalliert wird.
- **Hyprland-Schicht:** `overlay/etc/hypr/hyprland.conf` (Ecken 14 px,
  Blur, Schatten, Kirschblüt-Rand, Dwindle-Layout, zehn benannte
  Workspaces, Spiele-Regeln), `hyprpaper.conf`, `hypridle.conf`,
  `overlay/etc/waybar/{config.jsonc,style.css}`,
  `overlay/etc/mako/config`, `overlay/etc/fuzzel/fuzzel.ini`,
  `overlay/etc/hypr/hyprlock.conf` und
  `overlay/etc/skel/.config/kitty/kitty.conf`.
- **Sitzungsvorgabe:** `/etc/playforge/session` enthält `hyprland`;
  `wayland-session` übersetzt das in `hyprland.desktop` und weicht sonst auf
  die erste installierte Sitzung aus. `playforge-hyprland` schaltet um
  (`--on`/`--off`), installiert (`--install`) und kopiert Vorgaben in den
  Nutzer (`--setup-user`).
- **Icons/Logo:** `overlay/usr/share/icons/Playforge/`,
  `hicolor/scalable/apps/`, `pixmaps/playforge-logo.{png,svg}` – Emblem ist
  Mondsichel über zwei Bergzügen mit drei Blütenblättern.
- **Schriften:** Geist und Geist Mono liegen in `design/`, in
  `control-center/assets/fonts/` (von den Rust-Programmen eingebettet) und
  systemweit in `overlay/usr/share/fonts/Geist/` (`playforge-theme`);
  fuzzel, kitty, mako, hyprlock und waybar verwenden genau diese Familien.
  `apply-theme.sh` baut den Fontconfig-Cache neu. Die Bildmarken erzeugt
  `scripts/generate-branding.py` deterministisch.

`apply-theme.sh` richtet das Theme systemweit ein (SDDM, Geist-Schriften);
Hyprland, waybar, mako und kitty lesen ihre Werte direkt aus `/etc`.
`apply-user-theme.sh` lädt das Wallpaper über hyprpaper neu (`playforge-theme`
erzwingt das mit `--force`; Log unter `~/.local/state/playforge/theme.log`).
Das KDE-Look-and-Feel bleibt unter Systemeinstellungen → Erscheinungsbild →
Globales Design auswählbar, wenn Plasma installiert ist.

## 13. Sicherheitsmodell

### 13.1 Vertrauensgrenzen und Schlüssel

| Objekt | Signiert mit | Geprüft von | Öffentlicher Schlüssel |
| --- | --- | --- | --- |
| ISO-Prüfsumme (`*.iso.sha256.sig`) | Ed25519 | Nutzer manuell per `openssl pkeyutl -verify` | `overlay/usr/local/share/playforge/signing/update-signing.pub` |
| Release-Teile (`*.parts.sha256.sig`) | Ed25519 | Nutzer manuell | derselbe |
| Tar-Update (`.version.sig`, `.tar.gz.sig`) | Ed25519 | `playforge-update` vor jedem Schreiben | derselbe, im Image unter `/usr/local/share/playforge/signing/update-signing.pub` |
| pacman-Datenbank und -Pakete | OpenPGP | pacman mit `SigLevel = Required DatabaseRequired` | `packaging/pacman/pacman-repo.asc`, installiert als `/usr/share/playforge/pacman-repo.asc` |

In CI liegen die privaten Schlüssel ausschließlich als GitHub-Secrets:
`PLAYFORGE_SIGNING_KEY` (Ed25519, PEM) für ISO- und Update-Prüfsummen,
`PLAYFORGE_REPO_GPG_KEY` (OpenPGP, ASCII-armored) für die Paketquelle. Lokal
legt `scripts/generate-signing-key.sh` den privaten Schlüssel unter
`.cache/playforge-signing-key.pem` ab, der Repository-Schlüssel liegt laut
`packaging/pacman/README.md` unter `.cache/playforge-repo-signing-key.asc`;
beides ist nicht versioniert. Die Schlüssel dürfen nie ins Repository, in
Logs oder in den Chat. `scripts/sign-release-assets.sh`
signiert mit `openssl pkeyutl -sign -rawin`; `playforge-update` prüft mit
`openssl pkeyutl -verify -pubin`. Die Paketquelle signiert Pakete und DB mit
`gpg`/`repo-add --sign`.

**Rotation:** Neues Schlüsselpaar erzeugen, den öffentlichen Schlüssel zuerst
ins Image bzw. nach `packaging/pacman/pacman-repo.asc` und in
`playforge-repo-enable` bringen, ein Update/Release noch mit dem **alten**
Schlüssel veröffentlichen und erst danach das jeweilige Secret tauschen.
Sonst können bestehende Systeme die neue Signatur nicht prüfen.

### 13.2 Was geprüft wird – und was nicht

- Die ISO-Struktur wird von `verify-iso.sh` geprüft (Bootabbilder, Kernel,
  Initramfs, SquashFS), aber **nicht** kryptografisch; die Signaturprüfung
  des Downloads ist ein manueller Schritt.
- Der Tar-Updater prüft Authentizität (Signatur) und Integrität (SHA256 je
  Datei), aber keine Frische im Sinne einer Mindestversion. Eine gültig
  signierte, ältere Version würde akzeptiert; der Vergleich mit
  `/etc/playforge/version` entscheidet nur über „gleich“ oder „anders“.
- pacman prüft Datenbank und Pakete; die offiziellen Arch-Repos und deren
  Schlüssel liegen außerhalb des Playforge-Vertrauensbereichs.
- AUR ist nicht eingerichtet; GE-Proton lädt von den offiziellen
  GE-Releases und prüft die SHA512-Prüfsumme, bevor entpackt wird.
- Der Installer ist absichtlich destruktiv und verlangt zwei Bestätigungen.
  Es gibt keine Verschlüsselung (LUKS) und kein Secure-Boot-Signing.

### 13.3 Root-Helfer

Das Control Center läuft als Benutzer; jede Systemänderung geht über
`/usr/local/lib/playforge/control-helper.sh` per `pkexec`. Der Helfer:

- verlangt `EUID 0`,
- akzeptiert nur die feste Befehlsliste aus Abschnitt 10,
- validiert Werte gegen feste Mengen und Bereiche (z. B. Profile,
  Shader-Cache-Größen, Governor/EPP, sysctl-Grenzen, GameMode-Schlüssel),
- erlaubt nur eine feste Liste von systemd-Units und verweigert das Stoppen
  oder Deaktivieren von SDDM,
- nimmt keine freien Pfade, Dateinamen oder Unit-Namen entgegen.

Im Live-System hat `gamer` passwortloses sudo; das ist für den Installer
nötig und auf das Live-Medium beschränkt (SSH ist nicht aktiviert).

### 13.4 Pfad-Allowlist

Der Tar-Updater schreibt nur in die in Abschnitt 9.2 genannten Präfixe.
`pack-update.sh` liest dieselbe Liste aus dem Updater, sodass ein Archiv gar
nicht erst entstehen kann, das der Updater ablehnt. Zusätzlich verhindert der
Updater absolute Pfade und `..` in Manifest-Einträgen sowie ungültige
Prüfsummen oder Modi.

## 14. CI/CD-Matrix

**`build-iso.yml`**
- Trigger: Push auf Tag `v*`; manueller Lauf.
- Eingaben: `archive_date`, `source_date_epoch`, `install_test`; keine
  Secrets.
- Ergebnis: ISO, `.sha256`, `BUILD-INFO.txt`, `smoke-test.log` als Artefakt
  (14 Tage); optional Installationstest.

**`publish-iso.yml`**
- Trigger: `workflow_run` nach erfolgreichem ISO-Build aus `main`/`v*`;
  manueller Lauf mit `run_id`.
- Secrets: `PLAYFORGE_SIGNING_KEY`.
- Ergebnis: Release `iso-<sha>` mit Teilen, Prüfsummen, Signaturen,
  `REJOIN.txt`, Logs; `--latest=false`; prüft anschließend, dass
  `system-update` `latest` bleibt.

**`publish-pacman.yml`**
- Trigger: Push auf `main` bei Änderungen an `overlay/`, `control-center/`,
  `file-browser/`, `packaging/pacman/`, `scripts/build-file-browser.sh`;
  manuell.
- Secrets: `PLAYFORGE_REPO_GPG_KEY`.
- Ergebnis: Pakete + signierte DB im Branch `gh-pages`, GitHub Pages;
  zweiter Job installiert und prüft die veröffentlichte Quelle.

**`publish-update.yml`**
- Trigger: Push auf `main` bei Änderungen an `overlay/`, `control-center/`,
  `file-browser/`, `scripts/pack-update.sh`,
  `scripts/build-control-center.sh`, `scripts/build-file-browser.sh`,
  `scripts/container-entrypoint.sh`; manuell.
- Secrets: `PLAYFORGE_SIGNING_KEY`.
- Ergebnis: `playforge-update.tar.gz`, `.sha256`, `.sig`, `.version`,
  `.version.sig` im Release `system-update`; setzt `--latest`.

**`prune-iso-releases.yml`**
- Trigger: `workflow_run` nach erfolgreicher ISO-Veröffentlichung; manuell.
- Secrets: keine.
- Ergebnis: löscht alle älteren `iso-*`-Releases samt Tags; `system-update`
  bleibt.

**Abhängigkeiten:**

```
build-iso ──success──► publish-iso ──success──► prune-iso-releases
publish-pacman   (unabhängig, Push/Manuell)
publish-update   (unabhängig, Push/Manuell)
```

`publish-pacman` und `publish-update` laufen bei denselben Pushes parallel;
beide bauen die Rust-Apps im Builder-Container getrennt. Der ISO-Build ist
nicht von ihnen abhängig. Berechtigungen: `build-iso` nur `contents: read`;
`publish-iso` `contents: write` + `actions: read`; `publish-pacman`
`contents: write` + `pages: write`; `publish-update` und `prune`
`contents: write`.

## 15. Lokale Entwicklung

### 15.1 Voraussetzungen

- Arch Linux x86_64, aktuell, mit `archiso`, aktiviertem `[multilib]`,
  `rust`/`cargo` (für die Apps) und ca. 25 GB freiem Platz.
- Alternativ Docker Desktop (Linux-Container) oder Podman; der Container
  bringt `archiso`, QEMU, OVMF und Rust mit und läuft wegen der chroot-Mounts
  mit `--privileged`.
- Für den Boottest direkt auf Arch: `qemu-system-x86` und `edk2-ovmf`.

### 15.2 Typische Aufgaben

| Aufgabe | Befehl | Ergebnis / Prüfung |
| --- | --- | --- |
| Komplettes ISO im Container | `bash scripts/build-iso-container.sh` | `out/playforge-*.iso`, `.sha256`, `BUILD-INFO.txt`, `smoke-test.log` |
| ISO auf Arch-Host | `bash build.sh` | ISO und `.sha256`; `BUILD-INFO.txt` und `smoke-test.log` entstehen nur im Container-Einstiegspunkt |
| Nur Control Center | `bash scripts/build-control-center.sh` | `out/control-center/playforge-control-center` |
| Nur Dateibrowser | `bash scripts/build-file-browser.sh` | `out/file-browser/playforge-files` |
| Tar-Update paketieren | `bash scripts/pack-update.sh` | `out/playforge-update.tar.gz` + Manifest |
| Paketabdeckung | `git add overlay packaging/pacman && bash packaging/pacman/check-coverage.sh` | jede Overlay-Datei genau einem Paket zugeordnet |
| ISO-Struktur | `bash scripts/verify-iso.sh out/playforge-*.iso` | BIOS-/UEFI-Bootabbild, Kernel, Initramfs, SquashFS |
| Boottest | `bash scripts/boot-smoke-test.sh out/playforge-*.iso` | `out/smoke-test.log` mit `PLAYFORGE_LIVE_READY` |
| Installationstest | `bash scripts/install-smoke-test.sh out/playforge-*.iso` | `out/install-test.log` mit `PLAYFORGE_INSTALL_TEST_OK` |

### 15.3 Änderungsfälle

| Änderung | Zusätzlich nötig |
| --- | --- |
| Datei unter `overlay/` | `check-coverage.sh`; `publish-pacman` und `publish-update` greifen automatisch |
| Neues Paket in `packages.target` | ISO-Build; Paketname muss in den offiziellen Repos existieren |
| Neuer Paketinhalt außerhalb `overlay/` | `stage.sh` und ggf. `check-coverage.sh` anpassen; ggf. `playforge-update`-Allowlist |
| Control-Center-/Dateibrowser-Code | `cargo build --release --locked`; `pack-update.sh` und `publish-update` bauen neu |
| Neuer Helper-Befehl | Allowlist im Helfer, Aufruf im Control Center, ggf. Doku in Abschnitt 10/13 |
| Workflow-Änderung | Pfade/Trigger prüfen; `workflow_dispatch` zum Testen; Secrets unverändert lassen |
| Theme/Branding | `scripts/generate-branding.py`, Overlay-Dateien, ggf. `playforge-theme`-Paket |

### 15.4 Updater lokal testen

Der Updater lässt sich ohne Root und ohne echtes Release testen:

```bash
PLAYFORGE_UPDATE_BASE=file:///tmp/release \
PLAYFORGE_UPDATE_ROOT=/tmp/testwurzel \
    ./overlay/usr/local/bin/playforge-update --dry-run
```

`PLAYFORGE_UPDATE_REPO` überschreibt das Repository,
`PLAYFORGE_UPDATE_LEGACY=1` erzwingt den Tar-Weg auch auf paketverwalteten
Systemen.

### 15.5 Windows-/Git-Bash-Hinweise

- `.gitattributes` erzwingt LF für Skripte, Konfiguration und Markdown;
  CRLF würde Shebangs und `systemd`-Units brechen.
- `scripts/build-iso-container.sh` erkennt `cygpath` und übergibt
  Docker-Desktop-taugliche Pfade.
- Bei `core.fileMode=false` (typisch auf Windows) landen `chmod`-Änderungen
  nicht im Index; nötigenfalls `git update-index --chmod=+x <pfad>` nutzen.
  `pack-update.sh` normalisiert Shebang-Dateien deshalb zusätzlich auf 755.

## 16. Invarianten und Stolperfallen

1. **`latest` gehört `system-update`.** ISO-Releases werden mit
   `--latest=false` erstellt; `publish-update` setzt `system-update` auf
   `latest`. Ein Bruch dieser Regel macht `playforge-update` blind.
2. **2-GiB-Grenze pro Asset.** Teile sind 1800 MiB; `REJOIN.txt` und
   `*.parts.sha256` gehören zum Release. Ein einzelner Teil ist nicht
   bootfähig.
3. **Zwei Schlüssel, zwei Formate.** Ed25519 (OpenSSL, rohe Signatur) für
   ISO/Update, OpenPGP für pacman. Verwechslung führt zu
   „Signature Verified“-Fehlern bzw. pacman-Trust-Fehlern.
4. **Staging nie von Hand ändern.** `stage.sh` löscht und erzeugt es neu;
   `check-coverage.sh` vergleicht gegen `git ls-files overlay`.
5. **`overlay/` ist Tar-Payload.** Neue Dateien außerhalb der Allowlist
   lassen `pack-update.sh` abbrechen; `etc/pacman.conf` wird bewusst
   ausgeschlossen.
6. **Allowlist nur an einer Stelle pflegen.** `pack-update.sh` liest die
   Präfixe aus `playforge-update`; wer nur eine der beiden Stellen ändert,
   bricht den Update-Build oder den Updater.
7. **Paketverwaltete Systeme nicht per Tar überschreiben.**
   `playforge-update` erkennt `playforge-tools`; `PLAYFORGE_UPDATE_LEGACY=1`
   ist ein bewusster Notfall, kein Standard.
8. **Versionen nicht vermischen.** ISO-Datum, 12-stelliger Commit-SHA
   (Update/ISO-Version) und `YYYY.MM.DD.r<count>.g<sha7>` (Pakete) haben
   unterschiedliche Quellen.
9. **Sitzungsdatei nie hartkodieren.** `wayland-session` liefert die
   `.desktop`-Datei der Vorgabe und weicht sonst auf die erste installierte
   Sitzung aus; SDDM liest die Vorauswahl aus `state.conf`, nicht aus
   `DefaultSession`.
10. **SDDM bleibt X11-Greeter, die Sitzung läuft Wayland.** `xorg-xwayland` ist
    für Steam/Proton nötig; bei NVIDIA muss `nvidia_drm.modeset=1` in der
    Kernelzeile stehen.
11. **Shebang-Dateien brauchen 755.** Windows-Checkouts und
    `core.fileMode=false` können das Bit verlieren; `pack-update.sh` und der
    Installer normalisieren es.
12. **Bootmarker sind kein GUI-Test.** `PLAYFORGE_LIVE_READY` belegt das
    Live-Setup, `PLAYFORGE_SESSION` die Sitzungswahl. Grafik, GPU, Audio und
    Netzwerk werden nicht geprüft.
13. **Nur ein ISO-Release bleibt.** `prune-iso-releases.yml` löscht ältere
    `iso-*`-Tags; `system-update` ist ausgenommen.
14. **Repo-Schlüssel steckt doppelt.** `pacman-repo.asc` und der eingebettete
    Block in `playforge-repo-enable` müssen bei Rotation gemeinsam
    aktualisiert werden.
15. **Live-ISO enthält zwei Kernel.** Releng liefert `linux`, Playforge
    ergänzt `linux-zen`; das Zielsystem nutzt `linux-zen` mit
    `linux-lts`-Fallback.
16. **Testwurzel schützt das System.** `PLAYFORGE_UPDATE_ROOT` lenkt alle
    Schreibpfade um; ohne sie schreibt ein Test als root ins echte System.

## 17. Bekannte Grenzen und offene Punkte

### 17.1 Im Code so

- Nur x86_64; kein ARM.
- Installation nur online (`pacstrap`), kein Offline-ISO.
- Der Installer löscht die gesamte Zielplatte; kein Dual-Boot-Resize, keine
  Auswahl einzelner Partitionen.
- Keine LUKS-Verschlüsselung, kein Secure-Boot-Signing; NVIDIA-DKMS-Module
  müssen bei aktivem Secure Boot manuell signiert oder Secure Boot muss
  deaktiviert werden.
- Snapshots nur auf btrfs und nur vor pacman-Transaktionen; Rollback nur vom
  Live-Medium, keine grafische Snapshot-Verwaltung.
- Die eigene Paketquelle enthält nur vier Pakete; AUR ist nicht
  vorkonfiguriert. GE-Proton und Flathub sind vorbereitet.
- Live-NVIDIA nutzt `nouveau`/NVK, nicht den proprietären Treiber.
- Der Boot-Smoke-Test prüft nur Live-Setup und Sitzungswahl; der
  Installationstest läuft nur auf Anforderung und prüft eine minimale
  Installation.
- Reproduzierbarkeit ist zeitstempel-/digest-basiert, aber nicht
  bit-identisch garantiert.
- GitHub begrenzt Assets auf 2 GiB und Actions-Artefakte auf 10 GB; deshalb
  Release-Teile und externes Release statt nur Artefakt.

### 17.2 Nicht in diesem Repo verifiziert

- Boot auf echter Hardware, Grafiktreiber, Audio, WLAN/Bluetooth und
  Suspend/Resume.
- Vollständige Installation mit allen GPU-Varianten und Secure Boot.
- Verhalten der Release-Assets nach GitHub-Aufräumläufen außerhalb der
  Workflow-Logik.
- Obsolete `ARCHIVE_DATE`-Snapshots: Ältere Schlüsselringe können neuere
  Pakete nicht verifizieren; das ist eine bekannte Betriebsgrenze, kein
  Codefehler.
- Rolling-Release-Updates können manuelle Eingriffe erfordern; Playforge
  testet nicht jede Arch-Änderung vorab.

## 18. Glossar und Pflegehinweise

| Begriff | Bedeutung |
| --- | --- |
| archiso / Releng | Offizielles Arch-Werkzeug und Referenzprofil, aus dem das ISO gebaut wird |
| airootfs | Wurzeldateisystem des Live-Systems im archiso-Profil |
| SquashFS | Komprimiertes Live-Dateisystem (`airootfs.sfs`) |
| ESP | EFI-Systempartition (FAT32, hier 1 GiB) |
| systemd-boot | Bootloader für UEFI; GRUB für BIOS |
| DKMS | Baut Kernelmodule (NVIDIA) bei Kernelupdates neu |
| Plymouth | Grafik-Splash während des Boots |
| SDDM | Display-Manager/Anmeldebildschirm |
| XWayland | X11-Kompatibilitätsschicht für Wayland |
| GameMode | Optimiert CPU/Governor während Spielen |
| MangoHud | Overlay für FPS, Frametimes und Temperaturen |
| Gamescope | Mikro-Compositor für Spiele |
| GE-Proton | Community-Proton-Build für Steam |
| zram | Komprimierter Swap im RAM |
| BBR | TCP-Congestion-Control für niedrigere Latenz |
| pacman / PKGBUILD | Arch-Paketmanager und Paket-Buildrezept |
| repo-add | Erzeugt und signiert die pacman-Datenbank |
| gh-pages | Branch, aus dem GitHub Pages die Paketquelle ausliefert |
| Ed25519 | Signaturverfahren für ISO-/Update-Prüfsummen (OpenSSL) |
| OpenPGP | Signaturverfahren für pacman-Pakete und -DB (GnuPG) |

### Pflege dieses Dokuments

| Wenn sich das ändert … | … dann aktualisieren |
| --- | --- |
| Bootmodi, Kernelparameter, `profiledef.sh` | Abschnitte 1, 5, 6, 16 |
| `packages.target` oder Paketgruppen | Abschnitte 5, 7, 11, 17 |
| Installer/`configure-target.sh` | Abschnitte 7, 13, 17 |
| `overlay/`-Struktur oder Allowlist | Abschnitte 4, 8, 9, 13, 16 |
| Paketquelle, `stage.sh`, `PKGBUILD`s | Abschnitte 8, 14, 16 |
| Updater, Signaturen, Releases | Abschnitte 1, 9, 13, 14, 16 |
| Control Center, Dateibrowser, Helper | Abschnitte 10, 13, 15 |
| Workflows | Abschnitt 14 |
| Theme/Branding | Abschnitte 11, 12 |
| Grenzen oder neue Funktionen | Abschnitte 2, 16, 17 |

**Prüfen nach Änderungen:**

```bash
git add -N PROJECT-CONTEXT.md        # neue Datei für diff sichtbar machen
git diff --check -- PROJECT-CONTEXT.md
# Code-Fences müssen gerade sein:
grep -c '^```' PROJECT-CONTEXT.md
```

Dieses Dokument ist ein Snapshot von `main` @ `a3556a8` (7. Dezember 2026).
Es ersetzt nicht die README und nicht den Code; bei Widersprüchen gilt der
Code. Änderungen an diesem Dokument gehören in denselben Commit wie die
strukturelle Änderung, die sie beschreibt.
